//! Convert a single audio analysis into the frame data for each output quality.
use crate::analyze::{Levels, RATE, follow};
use crate::beats::{self, BeatMap};
use crate::{api, config, drops, drums, hits, onsets, structure};
use serde::Serialize;
use serde_json::Value;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

pub(crate) const FINE: usize = 240;
pub const EXACT: usize = 3000;

/// Retain both channels for scene effects. The editor can use Analysis alone.
pub struct Track {
    pub analysis: Analysis,
    pub(crate) pcm: Vec<[f32; 2]>,
    pub(crate) punch: OnceLock<Result<crate::badge::Punch, String>>,
    pub(crate) tone: OnceLock<Result<f64, String>>,
    pub(crate) peak: OnceLock<f32>,
    pub(crate) discharge: Mutex<Option<crate::voltage::Kept>>,
}

impl Track {
    pub fn decode(path: &Path, trim: bool) -> Result<Self, String> {
        Self::listen(crate::analyze::decode_stereo(path)?, trim)
    }

    /// Where the settings ask for real drums (`[timing] real_drums`), only those are the song's hits from here on. Without the model
    /// for it all sudden sounds stay.
    pub fn hear_drums(&mut self, root: &Path, song: &Path, cfg: &Value) -> Result<(), String> {
        if cfg["timing"]["real_drums"] == true && drums::ready() {
            self.analysis.only(drums::hits(root, song, &self.pcm)?);
        }
        Ok(())
    }

    pub fn listen(pcm: Vec<[f32; 2]>, trim: bool) -> Result<Self, String> {
        let signal: Vec<_> = pcm.iter().copied().map(crate::analyze::mono).collect();
        let analysis = Analysis::listen(&signal, trim)?;
        Ok(Self { analysis, pcm, punch: OnceLock::new(), tone: OnceLock::new(), peak: OnceLock::new(), discharge: Mutex::new(None) })
    }
}

/// Integer nearest frame. Exactly half a frame goes to the later frame.
pub(crate) fn frame_at(tick: usize, rate: usize, fps: usize) -> usize {
    ((2 * tick as u128 * fps as u128 + rate as u128) / (2 * rate as u128)) as usize
}

/// Source boundaries in 1/3000 s, the common clock for 60 Hz and milliseconds.
#[derive(Debug, Clone, Copy, Default, Serialize, PartialEq, Eq)]
pub struct ExactEvent {
    pub start: usize,
    pub end: usize,
    pub main: bool,
    /// A main drop the owner calls the song's climax (`Climax`).
    pub climax: bool,
}

/// Start frame, exclusive end frame, and whether the event gets a ring.
pub type Event = (usize, usize, bool);

fn events_on(source: &[ExactEvent], fps: usize, n: usize) -> Vec<Event> {
    let mut frames: Vec<_> = source.iter().map(|e| (frame_at(e.start, EXACT, fps), frame_at(e.end, EXACT, fps), e.main)).collect();
    frames.sort_unstable();
    let mut result: Vec<Event> = vec![];
    for (a, b, main) in frames {
        if a >= n {
            continue;
        }
        let end = b.clamp(a + 1, n);
        if let Some(last) = result.last_mut()
            && a == last.0
        {
            last.1 = last.1.max(end);
            last.2 |= main;
        } else {
            result.push((a, end, main));
        }
    }
    result
}

/// Audio-rate data retained across changes to quality, settings and manual pins.
pub struct Analysis {
    pub(crate) levels: Levels,
    pub(crate) music: structure::Music,
    pub(crate) hits: Vec<[f32; 6]>,
    /// Whether the hits are the song's real drums and nothing else.
    real: bool,
    high: Vec<(usize, f32)>,
    pub found: Vec<drops::Found>,
    beats: OnceLock<BeatMap>,
}

impl Analysis {
    pub fn listen(mono: &[f32], trim: bool) -> Result<Self, String> {
        let events = onsets::detect(mono)?;
        let (levels, music) = structure::measure(mono, trim, &events.percussion)?;
        let found = drops::detect(&music, &events.drums);
        let n = levels.curve.len();
        let mut hits = hits::detect(mono)?;
        hits.retain(|h| frame_at(h[0] as usize, FINE, RATE) < n);
        let high = events.high.into_iter().filter(|h| h.0 < n).collect();
        Ok(Self { levels, music, hits, real: false, high, found, beats: OnceLock::new() })
    }

    /// These are the hits, and no other sudden sounds. The beats stay those of all of them: the music goes on where the drums rest.
    fn only(&mut self, hits: Vec<[f32; 6]>) {
        self.picture_beats();
        let n = self.levels.curve.len();
        self.real = true;
        self.hits = hits.into_iter().filter(|h| frame_at(h[0] as usize, FINE, RATE) < n).collect();
    }

    pub fn automatic(&self) -> Vec<ExactEvent> {
        self.found.iter().map(|d| ExactEvent { start: d.tick * 50, end: d.end * 50, main: d.main, climax: false }).collect()
    }

    /// Use the merged project config. An empty pin list disables automatic drops.
    pub fn events(&self, song: &Path, cfg: &Value) -> Result<Vec<ExactEvent>, String> {
        if cfg["timing"]["drops"] == false {
            return Ok(vec![]);
        }
        let title = config::stem_str(song);
        let pins = &cfg["drops"][&title];
        if pins.is_null() {
            return Ok(self.automatic());
        }
        let kept = api::kept_ticks(song, cfg).unwrap_or_default();
        drops::placed(&self.music, pins.as_array().ok_or("expected a drop list")?, &kept)
    }

    /// Each drum hit: when, how strong, and how much of a kick drum it is, both 0 to 1.
    pub fn drums(&self) -> impl Iterator<Item = (f64, f32, f32)> {
        self.hits.iter().map(|h| (f64::from(h[0]) / FINE as f64, h[1], h[3]))
    }

    /// The beats a metronome swings to in this song (`BeatMap::swings`).
    pub fn swings(&self, lead: f64, seconds: f64) -> Vec<f64> {
        self.picture_beats().swings(lead, seconds)
    }

    fn picture_beats(&self) -> &BeatMap {
        self.beats.get_or_init(|| {
            let rows: Vec<_> = self.hits.iter().map(|h| [frame_at(h[0] as usize, FINE, RATE) as f32, h[1], h[2], h[3]]).collect();
            beats::beat_map(&rows, RATE as u32)
        })
    }

    pub fn project(&self, source: &[ExactEvent], fps: usize) -> Result<Frames, String> {
        if !matches!(fps, 24 | 25 | 30 | 50 | 60) {
            return Err("expected 24, 25, 30, 50 or 60 fps".into());
        }
        let n = frame_at(self.levels.curve.len(), RATE, fps).max(1);
        let events = events_on(source, fps, n);
        let mut hits = Vec::new();
        let mut ticks = Vec::new();
        for &raw in &self.hits {
            let tick = raw[0] as usize;
            let frame = frame_at(tick, FINE, fps);
            if frame < n {
                let mut row = raw;
                row[0] = frame as f32;
                hits.push(row);
                ticks.push(tick);
            }
        }
        let peaks: Vec<_> = hits
            .iter()
            .map(|h| {
                let x = ((h[1] - 0.4) / 0.5).clamp(0., 1.);
                (h[0] as usize, x * x * (3. - 2. * x))
            })
            .collect();
        let high: Vec<_> = self.high.iter().map(|&(q, a)| (frame_at(q, RATE, fps), a)).filter(|&(k, _)| k < n).collect();
        let (kick, kick_acc) = impulses(n, fps, &peaks, 0.18);
        let (hit, hit_acc) = impulses(n, fps, &high, 0.12);
        let (drop, build, impact) = drop_curves(&events, n, fps);
        let sample = |x: &[f32]| sample_curve(x, n, fps);
        let scalars = Scalars {
            level: sample(&self.levels.curve),
            bass: sample(&self.levels.bass),
            mid: sample(&self.levels.mid),
            high: sample(&self.levels.high),
            energy: sample(&self.music.energy),
            flow: sample(&self.music.flow),
            loud: sample(&self.music.loudness),
            kick,
            kick_acc,
            hit,
            hit_acc,
            drop,
            build,
            impact,
        };
        let weights = crate::rings::weights(&hits, &ticks, &self.levels.bass, self.picture_beats(), self.real);
        Ok(Frames { fps, n, events, hits, ticks, scalars, weights })
    }
}

#[derive(Serialize)]
pub struct Frames {
    pub fps: usize,
    pub n: usize,
    pub events: Vec<Event>,
    pub hits: Vec<[f32; 6]>,
    pub ticks: Vec<usize>,
    pub scalars: Scalars,
    #[serde(skip)]
    pub(crate) weights: Vec<crate::rings::Weight>,
}

impl Frames {
    /// Per frame, how much of the drop's scene shows. It gets at most `share` of the song (`[look] drop_scene_share`).
    pub fn mix(&self, share: f64) -> Vec<f32> {
        drop_mix(&self.events, &self.scalars.kick, self.fps, share, 12.)
    }

    /// The same for a drop look that was asked for, which has the whole of every drop. A main drop cuts to it under its
    /// flash, a soft drop fades to it, and between two drops less than 2 s apart it stays.
    pub fn whole_drops(&self) -> Vec<f32> {
        let fps = self.fps as f64;
        let rise = |main: bool| if main { 0.05 } else { 0.5 };
        let mut mix = vec![0_f64; self.n];
        for (k, &(a, b, main)) in self.events.iter().enumerate() {
            let end = match self.events.get(k + 1) {
                // It stays until the next drop has come in all the way, so the first look never shows through.
                Some(&(next, _, main)) if (next as f64 - b as f64) / fps < 2. => (next as f64 + rise(main) * fps).max(b as f64),
                _ => b as f64,
            };
            for (i, x) in mix.iter_mut().enumerate().skip(a) {
                let come = hits::ease((i - a + 1) as f64 / fps / rise(main));
                let go = hits::ease((i as f64 - end) / fps / 1.2);
                *x = x.max(come.min(1. - go));
            }
        }
        mix.into_iter().map(|x| x as f32).collect()
    }
}

#[derive(Serialize)]
pub struct Scalars {
    pub level: Vec<f32>,
    pub bass: Vec<f32>,
    pub mid: Vec<f32>,
    pub high: Vec<f32>,
    pub energy: Vec<f32>,
    pub flow: Vec<f32>,
    pub loud: Vec<f32>,
    pub kick: Vec<f32>,
    pub hit: Vec<f32>,
    pub kick_acc: Vec<f32>,
    pub hit_acc: Vec<f32>,
    pub drop: Vec<f32>,
    pub build: Vec<f32>,
    pub impact: Vec<f32>,
}

fn sample_curve(x: &[f32], n: usize, fps: usize) -> Vec<f32> {
    (0..n)
        .map(|i| {
            let a = (i * RATE / fps).min(x.len() - 1);
            let b = (a + 1).min(x.len() - 1);
            let f = (i * RATE % fps) as f64 / fps as f64;
            (x[a] as f64 * (1. - f) + x[b] as f64 * f) as f32
        })
        .collect()
}

fn impulses(n: usize, fps: usize, peaks: &[(usize, f32)], tau: f64) -> (Vec<f32>, Vec<f32>) {
    let mut impulse = vec![0_f32; n];
    let mut acc = vec![0_f32; n];
    let m = (fps * 12 / 100).max(1);
    let ramp = |i: usize| {
        let t = i as f64 / m as f64;
        t * t * (3. - 2. * t)
    };
    for &(p, amp) in peaks {
        impulse[p] = impulse[p].max(amp);
        for (j, x) in acc[p..].iter_mut().take(m).enumerate() {
            *x = (*x as f64 + amp as f64 * (ramp(j + 1) - ramp(j))) as f32;
        }
    }
    let k = (-1. / (fps as f64 * tau)).exp();
    let mut v = 0_f64;
    let mut sum = 0_f32;
    for (x, a) in impulse.iter_mut().zip(&mut acc) {
        v = (v * k).max(*x as f64);
        *x = v as f32;
        sum += *a;
        *a = sum;
    }
    (impulse, acc)
}

pub(crate) fn drop_curves(events: &[Event], n: usize, fps: usize) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
    let mut mask = vec![0.; n];
    let mut build = vec![0.; n];
    let mut impact = vec![0.; n];
    let mut end = 0;
    for &(a, b, _) in events {
        mask[a..b].fill(1.);
        let m = (8 * fps).min(a.saturating_sub(end));
        if m > fps {
            for (i, x) in build[a - m..a].iter_mut().enumerate() {
                *x = (i as f64 / m as f64).powi(2) as f32;
            }
        }
        impact[a] = 1.;
        end = b;
    }
    // The most recent start always dominates earlier exponential tails.
    let mut last = None;
    for (i, x) in impact.iter_mut().enumerate() {
        if *x == 1. {
            last = Some(i);
        }
        if let Some(j) = last {
            *x = (-2. * (i - j) as f64 / fps as f64).exp() as f32;
        }
    }
    (follow(mask.into_iter(), fps, 0.06, 1.2), build, impact)
}

/// A scene change shows the opening of each drop and leaves on a strong hit.
fn drop_mix(events: &[Event], kick: &[f32], fps: usize, share: f64, min_seconds: f64) -> Vec<f32> {
    let mut mask = vec![0.; kick.len()];
    if events.is_empty() {
        return mask;
    }
    let budget = min_seconds.max(share * kick.len() as f64 / fps as f64 / events.len() as f64);
    for &(a, b, _) in events {
        let mut end = b;
        if (b - a) as f64 / fps as f64 - budget >= 6. {
            let j = a + (budget * fps as f64 + 0.5 + 1e-6).floor() as usize;
            let lo = j.saturating_sub(fps / 3);
            end = (lo..(j + fps / 3).min(kick.len())).fold(lo, |best, k| if kick[k] > kick[best] { k } else { best });
        }
        if end > a {
            mask[a..end].fill(1.);
        }
    }
    follow(mask.into_iter(), fps, 0.03, 0.8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_marks_land_on_their_own_frames_across_qualities() {
        // Use the shipped timestamps on neutral curves. This tests the editor's
        // projection contract independently of any particular recording.
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let cfg = config::load(None, root, false).unwrap();
        let lists = cfg["drops"].as_object().unwrap();
        let parse = |v: &Value| {
            if let Some(t) = v.as_f64() {
                return (t, true);
            }
            let s = v.as_str().unwrap();
            (s.split_whitespace().next().unwrap().parse::<f64>().unwrap(), !s.ends_with("soft"))
        };
        let last = lists.values().flat_map(|v| v.as_array().unwrap()).map(|v| parse(v).0).fold(0., f64::max);
        assert!(last > 0.);
        let n = (last.ceil() as usize + 5) * RATE;
        let zero = || vec![0.; n];
        let analysis = Analysis {
            levels: Levels { curve: zero(), bass: zero(), mid: zero(), high: zero() },
            music: structure::Music {
                loud: vec![0.; n],
                bass: vec![0.; n],
                sub: vec![0.; n],
                air: vec![0.; n],
                spec: vec![[0.; structure::BANDS]; n],
                energy: zero(),
                flow: zero(),
                loudness: zero(),
                sections: vec![],
            },
            hits: vec![],
            real: false,
            high: vec![],
            found: vec![],
            beats: OnceLock::new(),
        };
        for (title, marks) in lists {
            let song = format!("{title}.wav");
            let exact = analysis.events(Path::new(&song), &cfg).unwrap();
            assert_eq!(exact.len(), marks.as_array().unwrap().len());
            for fps in [24, 25, 30, 50, 60] {
                let f = analysis.project(&exact, fps).unwrap();
                let table = f.hit_table(crate::rings::Style::default());
                let mut expected = std::collections::BTreeMap::new();
                for (t, main) in marks.as_array().unwrap().iter().map(parse) {
                    let frame = (t * fps as f64 + 0.5 + 1e-6).floor() as usize;
                    *expected.entry(frame).or_insert(false) |= main;
                }
                let events: Vec<_> = f.events.iter().map(|&(a, _, m)| (a, m)).collect();
                assert_eq!(events, expected.iter().map(|(&i, &m)| (i, m)).collect::<Vec<_>>());
                let rings: Vec<_> = table.rows.iter().filter(|r| r[2] > 0.).map(|r| r[0] as usize).collect();
                assert_eq!(rings, expected.iter().filter_map(|(&i, &m)| m.then_some(i)).collect::<Vec<_>>());
                assert!(expected.keys().all(|&i| f.scalars.impact[i] == 1. && f.drop_age(i) == 0.));
                if let Some(&first) = expected.keys().next().filter(|&&i| i > 0) {
                    assert_eq!((f.drop_age(first - 1), f.drop_age(first + 1)), (99., 1. / fps as f32));
                }
            }
        }
    }

    #[test]
    fn draft_preserves_a_finder_tie_and_a_typed_millisecond() {
        assert_eq!(frame_at(1805 * 50, EXACT, 30), 903);
        assert_eq!(frame_at(30083 * 3, EXACT, 30), 902);
        assert_eq!(frame_at(30084 * 3, EXACT, 30), 903);
        for fps in [24, 25, 30, 50, 60] {
            for q in 0..2400 {
                assert_eq!(frame_at(q, 240, fps), (q as f64 * fps as f64 / 240.).round() as usize);
            }
        }
    }

    #[test]
    fn collisions_keep_the_main_ring_and_longer_end() {
        let ev = [(30030, 45000, false), (30000, 42000, true), (60000, 60001, false), (63000, 72000, true)].map(|(start, end, main)| ExactEvent {
            start,
            end,
            main,
            climax: false,
        });
        assert_eq!(events_on(&ev, 30, 630), [(300, 450, true), (600, 601, false)]);
    }

    #[test]
    fn soft_starts_reset_impact_and_build_stays_outside_drops() {
        let (_, build, impact) = drop_curves(&[(300, 400, true), (421, 500, false)], 550, 30);
        assert_eq!(build[180], 0.25);
        assert!(build[300..].iter().all(|&v| v == 0.));
        assert_eq!((impact[300], impact[421]), (1., 1.));
        assert!((impact[315] - (-1_f32).exp()).abs() < 1e-6);
    }

    #[test]
    fn the_second_look_stays_between_close_drops() {
        let track = Track::listen(vec![[0.; 2]; 48_000 * 60], false).unwrap();
        for fps in [30, 60] {
            let mut f = track.analysis.project(&[], fps).unwrap();
            // A soft drop half a second after a main one, a main one a second after that, and one 3 s later.
            f.events = [(10., 20., true), (20.5, 30., false), (31., 40., true), (43., 50., false)]
                .map(|(a, b, main)| ((a * fps as f64) as usize, (b * fps as f64) as usize, main))
                .to_vec();
            let mix = f.whole_drops();
            assert_eq!(mix[10 * fps - 1], 0.);
            assert!(mix[10 * fps + fps / 10..=40 * fps].iter().all(|&x| x == 1.), "the first look shows through");
            assert_eq!((mix[42 * fps], mix[44 * fps], mix[52 * fps]), (0., 1., 0.));
        }
    }

    #[test]
    fn coincident_hits_use_the_stronger_impulse_and_accumulate_both() {
        let (impulse, acc) = impulses(20, 60, &[(3, 0.8), (3, 0.2)], 0.18);
        assert_eq!(impulse[3], 0.8);
        assert!((acc[19] - 1.).abs() < 1e-6);
    }
}
