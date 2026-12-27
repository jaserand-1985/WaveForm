//! The real drums of a song: which of its sudden sounds are a kick, a snare or a tom, and not a note, a voice or a click. The
//! drums are taken out of the rest (`separate.rs`) and only what is struck there counts. The model for it is downloaded once,
//! on request, to `%LOCALAPPDATA%\WaveForm\drums`. It is Deezer's Spleeter (MIT), and only its drum network is kept.

use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use serde_json::{Value, json};

use crate::analyze::{self, SR};
use crate::api::say;
use crate::projection::FINE;
use crate::separate::{self, Network};
use crate::{config, hits, speech};

const URL: &str = "https://github.com/deezer/spleeter/releases/download/v1.4.0/4stems.tar.gz";
const BYTES: u64 = 146_308_147;
const SHA256: &str = "3adb4a50ad4eb18c7c4d65fcf4cf2367a07d48408a5eb7d03cd20067429dfaa8";
/// The file of the archive that holds the numbers of all its networks.
const TABLES: &str = "model.data-00000-of-00001";

/// Where the model is kept.
pub fn model() -> PathBuf {
    speech::local().join("drums").join("spleeter-1.4.0-drums.bin")
}

/// Real drums can be told from other sounds.
pub fn ready() -> bool {
    let bytes = separate::tables(separate::DRUMS).values().map(|t| t.end).max().unwrap_or(0) * 4;
    fs::metadata(model()).is_ok_and(|m| m.is_file() && m.len() == bytes as u64)
}

/// How many bytes `fetch` still has to download (0: ready).
pub fn to_fetch() -> u64 {
    if ready() { 0 } else { BYTES }
}

/// Downloads the model and keeps the drums of it; `say`: bytes done and bytes in all, as it goes.
pub fn fetch(say: &mut dyn FnMut(u64, u64)) -> Result<(), String> {
    if ready() {
        return Ok(());
    }
    let (to, mut done) = (model(), 0);
    let archive = to.with_file_name("4stems.tar.gz");
    fs::create_dir_all(to.parent().unwrap_or(&to)).map_err(|e| format!("{}: {e}", to.display()))?;
    speech::download(URL, &archive, SHA256, &mut |bytes| {
        done += bytes;
        say(done, BYTES);
    })?;
    let all = fs::File::open(&archive).and_then(|file| untar(flate2::read::GzDecoder::new(io::BufReader::new(file)), TABLES));
    let all = all.map_err(|e| format!("the drum model cannot be unpacked: {e}"))?;
    let kept = drums_of(&all).ok_or("the drum model is not the one this engine knows")?;
    config::write_atomic(&to, &kept).map_err(|e| format!("{}: {e}", to.display()))?;
    let _ = fs::remove_file(archive);
    Ok(())
}

/// One file of a tar archive.
fn untar(mut tar: impl Read, name: &str) -> io::Result<Vec<u8>> {
    let mut head = [0; 512];
    loop {
        tar.read_exact(&mut head)?;
        let text = |from: usize, to: usize| String::from_utf8_lossy(&head[from..to]).trim_matches(['\0', ' ']).to_string();
        let size = u64::from_str_radix(&text(124, 136), 8).map_err(io::Error::other)?;
        if text(0, 100).trim_start_matches("./") == name {
            let mut file = Vec::new();
            tar.take(size).read_to_end(&mut file)?;
            return Ok(file);
        }
        io::copy(&mut tar.by_ref().take(size.next_multiple_of(512)), &mut io::sink())?;
    }
}

/// The tables of the drums out of those of all networks.
fn drums_of(all: &[u8]) -> Option<Vec<u8>> {
    let places = separate::tables(separate::ALL);
    let kept: Option<Vec<_>> = separate::tables(separate::DRUMS).keys().map(|name| all.get(4 * places[name].start..4 * places[name].end)).collect();
    Some(kept?.concat())
}

/// The `drums` command: whether real drums can be told here. `"fetch": true` downloads what that needs first.
pub fn command(req: &Value) -> Result<i32, String> {
    if req["fetch"] == true {
        speech::telling(fetch)?;
    }
    say(&json!({ "ready": ready(), "to_fetch": to_fetch() }));
    Ok(0)
}

/// The drum hits of a song, in rows like those of `hits::detect`. They are kept for the next time.
pub fn hits(root: &Path, song: &Path, pcm: &[[f32; 2]]) -> Result<Vec<[f32; 6]>, String> {
    static NETWORK: OnceLock<Result<Network, String>> = OnceLock::new();
    let kept = analyze::cache_path(root, song, false, "drums-v3")?;
    if let Some(rows) = fs::read(&kept).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()) {
        return Ok(rows);
    }
    let network = NETWORK.get_or_init(|| fs::read(model()).map_err(|e| format!("{}: {e}", model().display())).and_then(|bytes| Network::new(&bytes)));
    let mono: Vec<f32> = pcm.iter().copied().map(analyze::mono).collect();
    let rows = struck(&mono, &separate::separate(pcm, network.as_ref().map_err(Clone::clone)?))?;
    let _ = config::write_atomic(&kept, json!(rows).to_string().as_bytes());
    Ok(rows)
}

/// How loud a sound is from one moment to another, by the thousandth of a second.
struct Loudness(Vec<f64>);

impl Loudness {
    fn new(sound: &[f32]) -> Self {
        let (mut sum, step) = (0., SR / 1000);
        let steps = sound.chunks(step).map(|part| {
            sum += part.iter().map(|&v| f64::from(v).powi(2)).sum::<f64>() / step as f64;
            sum
        });
        Self(std::iter::once(0.).chain(steps).collect())
    }

    /// The mean power; `from` and `to` in thousandths of a second.
    fn between(&self, from: f64, to: f64) -> f64 {
        let [a, b] = [from, to].map(|ms| (ms.round().max(0.) as usize).min(self.0.len() - 1));
        (self.0[b] - self.0[a]) / b.saturating_sub(a).max(1) as f64 + 1e-12
    }

    /// How long what sounds between two moments takes, from a tenth of its power to a larger part of it.
    fn length(&self, from: f64, to: f64, part: f64) -> f64 {
        let [a, b] = [from, to].map(|ms| (ms.round().max(0.) as usize).min(self.0.len() - 1));
        let all = self.0[b] - self.0[a];
        let when = |part: f64| {
            let sum = self.0[a] + part * all;
            let i = a + self.0[a..=b].partition_point(|&s| s < sum).clamp(1, b - a);
            i as f64 - (self.0[i] - sum) / (self.0[i] - self.0[i - 1])
        };
        if all > 0. { when(part) - when(0.1) } else { 0. }
    }
}

/// What is struck in the drums of a song (`drums`: their sound alone, `mono`: the song's).
///
/// The hits are found as they are in any sound. But a separated sound is never quite empty: a note leaves a trace of itself,
/// and often the whole of the click it starts with. A drum is a good part of what is heard at that moment, and starts from less.
/// It may be soft, in a soft part of the song or under loud music, but then it starts from far less, and lasts longer than the knock
/// a plucked note starts with. And whatever it is, it has a body: a click is over at once, and a hi-hat has nothing but its highs.
fn struck(mono: &[f32], drums: &[f32]) -> Result<Vec<[f32; 6]>, String> {
    let (song, own) = (Loudness::new(mono), Loudness::new(drums));
    let below = |hz: f32| {
        let (pass, mut one, mut two) = (1. - (-std::f32::consts::TAU * hz / SR as f32).exp(), 0., 0.);
        let low = drums.iter().map(|v| {
            one += pass * (v - one);
            two += pass * (one - two);
            two
        });
        Loudness::new(&low.collect::<Vec<f32>>())
    };
    // Below 130 Hz a kick drum or a low tom is there, a snare hardly. Below 2500 Hz every drum is there, a hi-hat hardly.
    let (deep, body) = (below(130.), below(2500.));
    let parts: Vec<f64> = (0..mono.len() * 1000 / SR / 50).map(|i| song.between(50. * i as f64, 50. * i as f64 + 50.)).collect();
    if parts.is_empty() {
        return Ok(vec![]);
    }
    let (loud, db) = (analyze::quantile(&parts, 0.95), |power: f64| 10. * power.log10());
    let mut found: Vec<([f32; 6], f64)> = hits::detect(drums)?
        .into_iter()
        .filter_map(|mut row| {
            let ms = f64::from(row[0]) * 1000. / FINE as f64;
            let after = own.between(ms - 3., ms + 30.);
            let (level, share, rise) = (db(after / loud), after / song.between(ms - 3., ms + 30.), db(after / own.between(ms - 30., ms - 6.)));
            // Nine tenths of a click take 4 to 7.5 thousandths of a second, of the shortest drum 9.6. Under a soft hit lie the remains
            // of a note, so that only its first part tells: seven tenths of a click or a knock take 1.5 to 5, of a drum 5.7 or more.
            let long = |part: f64| own.length(ms - 10., ms + 60., part);
            let plain = level > -20. && share > 0.22 && rise > 5. && long(0.9) > 8.5;
            let soft = level > -36. && share > 0.09 && rise > 10. && long(0.7) > 5.;
            let part = |low: &Loudness| low.between(ms, ms + 60.) / own.between(ms, ms + 60.);
            if part(&deep) < 0.18 {
                row[3] = 0.;
            }
            ((plain || soft) && part(&body) > 0.09).then_some((row, level))
        })
        .collect();
    // How hard each was struck, next to the hard ones of the song.
    let levels: Vec<f64> = found.iter().map(|f| f.1).collect();
    let hard = if levels.is_empty() { 0. } else { analyze::quantile(&levels, 0.9).clamp(-10., 0.) };
    for (row, level) in &mut found {
        row[1] = (0.4 + 1.1 * 10_f64.powf((*level - hard).min(0.) / 20.)) as f32;
        row[3] = if row[3] > 0. { row[1] } else { 0. };
    }
    Ok(found.into_iter().map(|f| f.0).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(sound: &mut [f32], at: f64, long: f64, wave: impl Fn(f64) -> f64) {
        let start = (at * SR as f64) as usize;
        for (i, v) in sound[start..].iter_mut().take((long * SR as f64) as usize).enumerate() {
            *v += wave(i as f64 / SR as f64) as f32;
        }
    }

    fn kick(t: f64) -> f64 {
        0.8 * (std::f64::consts::TAU * (48. * t + 3.3 * (1. - (-t / 0.03).exp()))).sin() * (-t / 0.13).exp()
    }

    /// Noise that is the same each time.
    fn noise(t: f64) -> f64 {
        ((t * 48_000.).round() * 12.9898).sin() * 43758.5453 % 1.
    }

    fn snare(t: f64) -> f64 {
        0.35 * (std::f64::consts::TAU * 190. * t).sin() * (-t / 0.06).exp() + 0.4 * noise(t) * (-t / 0.09).exp()
    }

    fn note(t: f64, hz: f64) -> f64 {
        (1..12).map(|k| (std::f64::consts::TAU * hz * f64::from(k) * t).sin() / f64::from(k) * (-t * 4.).exp()).sum::<f64>() * 0.3 * (t / 0.002).min(1.)
    }

    fn tom(t: f64, hz: f64) -> f64 {
        0.6 * (std::f64::consts::TAU * (hz * t + 0.015 * hz * (1. - (-t / 0.03).exp()))).sin() * (-t / 0.16).exp()
    }

    /// Kicks and snares count, each as hard as it was struck; what notes and a click leave behind does not.
    #[test]
    fn only_what_is_struck_counts() {
        let (mut drums, mut rest) = (vec![0.; SR * 12], vec![0.; SR * 12]);
        for i in 0..8 {
            let at = 2. + f64::from(i);
            put(&mut drums, at, 0.5, |t| kick(t) * if i == 3 { 0.4 } else { 1. });
            put(&mut drums, at + 0.5, 0.4, snare);
        }
        for i in 0..44 {
            put(&mut rest, 0.35 + 0.25 * f64::from(i), 0.25, |t| note(t, 220. + 30. * f64::from(i % 5)));
        }
        put(&mut drums, 11.2, 0.01, |t| 0.1 * noise(t) * (-t / 0.002).exp());
        let song: Vec<f32> = drums.iter().zip(&rest).map(|(d, r)| d + r).collect();
        let heard: Vec<f32> = drums.iter().zip(&rest).map(|(d, r)| d + 0.04 * r).collect();
        let rows = struck(&song, &heard).unwrap();
        assert_eq!(rows.len(), 16, "{rows:?}");
        for (i, row) in rows.iter().enumerate() {
            assert!((f64::from(row[0]) / FINE as f64 - 2. - 0.5 * i as f64).abs() < 0.012, "{i}: {row:?}");
            assert_eq!(row[3] > 0., i % 2 == 0, "only a kick is deep: {row:?}");
        }
        assert!(rows[6][1] < 0.75 * rows[4][1], "struck softly: {:?}", rows[6]);
        let mut toms = vec![0.; SR * 5];
        for (i, hz) in [210., 170., 100., 80.].into_iter().enumerate() {
            put(&mut toms, 0.5 + i as f64, 0.5, |t| tom(t, hz));
        }
        let rows = struck(&toms, &toms).unwrap();
        assert!(rows.len() == 4 && rows[0][3] == 0. && rows[2][3] > 0. && rows[3][3] > 0., "every tom counts, the low ones are deep: {rows:?}");
        assert_eq!(struck(&rest, &rest.iter().map(|v| 0.04 * v).collect::<Vec<_>>()).unwrap().len(), 0);
        assert_eq!(struck(&[0.; 4800], &[0.; 4800]).unwrap().len(), 0);
    }

    /// Drums struck softly in a soft opening count, though the song is far louder later. What its soft notes leave behind does not,
    /// nor the short knock some of them start with.
    #[test]
    fn soft_drums_count_in_a_soft_opening() {
        let (mut drums, mut rest) = (vec![0.; SR * 12], vec![0.; SR * 12]);
        for i in 0..22 {
            let (at, hard) = (0.5 + 0.5 * f64::from(i), if i < 14 { 0.05 } else { 1. });
            put(&mut rest, at + 0.2, 0.25, |t| hard * note(t, 220. + 30. * f64::from(i % 5)));
            if i % 2 == 0 {
                put(&mut drums, at, 0.45, |t| hard * if i % 4 == 0 { kick(t) } else { snare(t) });
            } else {
                put(&mut rest, at, 0.25, |t| 2. * hard * note(t, 330.));
                put(&mut drums, at, 0.1, |t| 1.1 * hard * (std::f64::consts::TAU * 1700. * t).sin() * (-t / 0.005).exp());
            }
        }
        let song: Vec<f32> = drums.iter().zip(&rest).map(|(d, r)| d + r).collect();
        let heard: Vec<f32> = drums.iter().zip(&rest).map(|(d, r)| d + 0.15 * r).collect();
        let rows = struck(&song, &heard).unwrap();
        let times: Vec<f64> = rows.iter().map(|r| f64::from(r[0]) / FINE as f64).collect();
        assert!(times.len() == 11 && times.iter().enumerate().all(|(i, t)| (t - 0.5 - i as f64).abs() < 0.012), "{times:?}");
        assert!(rows[0][1] < 0.6 * rows[8][1], "a soft one stays soft: {rows:?}");
    }

    /// A click, a metronome's too, and a hi-hat are no drums, however quiet it is around them. A rim shot is one, short as it is,
    /// whenever it starts: hits are found in steps of four thousandths of a second.
    #[test]
    fn clicks_and_hats_are_no_drums() {
        let (mut drums, mut want) = (vec![0.; SR * 16], vec![]);
        for i in 0..20 {
            let at = 0.5 + 0.5011 * f64::from(i);
            match i % 5 {
                0 => put(&mut drums, at, 0.02, |t| 0.5 * noise(t) * (-t / 0.002).exp()),
                1 => put(&mut drums, at, 0.04, |t| 0.4 * (std::f64::consts::TAU * 1900. * t).sin() * (-t / 0.005).exp()),
                2 => put(&mut drums, at, 0.1, |t| 0.3 * (noise(t) - noise(t + 1. / SR as f64)) * (-t / 0.03).exp()),
                _ => {
                    put(&mut drums, at, 0.1, |t| 0.4 * ((3000. * t).sin() + (10_800. * t).sin()) * (-t / 0.01).exp());
                    want.push(at);
                }
            }
        }
        for i in 0..5 {
            put(&mut drums, 11. + f64::from(i), 0.5, kick);
            want.push(11. + f64::from(i));
        }
        let times: Vec<f64> = struck(&drums, &drums).unwrap().iter().map(|r| f64::from(r[0]) / FINE as f64).collect();
        assert!(times.len() == want.len() && times.iter().zip(&want).all(|(t, w)| (t - w).abs() < 0.012), "{times:.2?}\n{want:.2?}");
    }

    #[test]
    fn the_drums_are_taken_out_of_the_archive() {
        let entry = |name: &str, body: &[u8]| {
            let mut head = [0; 512];
            head[..name.len()].copy_from_slice(name.as_bytes());
            head[124..136].copy_from_slice(format!("{:011o}\0", body.len()).as_bytes());
            [&head[..], body, &vec![0; body.len().next_multiple_of(512) - body.len()]].concat()
        };
        let tar = [entry("./._checkpoint", b"x"), entry("checkpoint", &[7; 600]), entry(TABLES, b"numbers"), entry("model.index", b"")].concat();
        assert_eq!(untar(&tar[..], TABLES).unwrap(), b"numbers");
        assert!(untar(&tar[..], "another").is_err() && untar(&tar[..700], TABLES).is_err());

        // Each table is the one of its name, and together they are as long as the archive says.
        let places = separate::tables(separate::ALL);
        let mut all = vec![0; 157_228_144];
        assert_eq!(places.values().map(|t| 4 * t.end).max(), Some(all.len()));
        let one = &places["conv2d_transpose_6/kernel"];
        assert_eq!(4 * one.start, 135_518_448);
        all[4 * one.start..4 * one.end].fill(9);
        let kept = drums_of(&all).unwrap();
        let there = &separate::tables(separate::DRUMS)["conv2d_transpose_6/kernel"];
        assert!(kept[4 * there.start..4 * there.end].iter().all(|&b| b == 9) && kept.iter().filter(|&&b| b == 9).count() == 13_107_200);
        assert!(drums_of(&all[..1000]).is_none());
    }

    /// The model on a made-up song: its kicks and snares are found and its notes are not. Where it is not downloaded, nothing is tested.
    #[test]
    #[ignore = "needs the drum model"]
    fn the_model_tells_drums_from_notes() {
        if !ready() {
            eprintln!("not tested: the drum model is not here");
            return;
        }
        let mut song = vec![0.; SR * 24];
        for i in 0..46 {
            let at = 0.5 + 0.5 * f64::from(i);
            put(&mut song, at, 0.5, |t| 0.7 * note(t, [110., 165., 131., 196.][i as usize % 4]));
            put(&mut song, at + 0.25, 0.25, |t| 0.6 * note(t, 440.));
            if (16..32).contains(&i) {
                put(&mut song, at, 0.45, |t| 0.8 * if i % 2 == 0 { kick(t) } else { snare(t) });
            }
        }
        let pcm: Vec<[f32; 2]> = song.iter().map(|&v| [0.6 * v; 2]).collect();
        let network = Network::new(&fs::read(model()).unwrap()).unwrap();
        let mono: Vec<f32> = pcm.iter().copied().map(analyze::mono).collect();
        let rows = struck(&mono, &separate::separate(&pcm, &network)).unwrap();
        let times: Vec<f64> = rows.iter().map(|r| f64::from(r[0]) / FINE as f64).collect();
        for i in 16..32 {
            let at = 0.5 + 0.5 * f64::from(i);
            assert!(times.iter().any(|t| (t - at).abs() < 0.02), "no drum at {at}: {times:?}");
        }
        assert!(times.len() <= 18, "{times:?}");
    }
}
