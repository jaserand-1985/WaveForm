//! One song's video: drawn, encoded, checked for flashing and saved with its look (port of `stviz/pipeline.py`).

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::config;
use crate::cover;
use crate::encode::{self, GpuEncoder};
use crate::flash::{self, CELLS};
use crate::logo::Signs;
use crate::looks::Look;
use crate::overlay::{title_alpha, title_card};
use crate::stage::{Song, Stage};

/// What to make: `song` with `look`, into `out` (an .mp4) and its .look.json. `cfg` is the merged settings.
pub struct Film<'a> {
    pub root: &'a Path,
    pub cfg: &'a Value,
    /// A key of the settings' `quality` table.
    pub quality: &'a str,
    pub song: &'a Song,
    pub look: &'a Look,
    pub out: &'a Path,
}

pub struct Made {
    pub seconds: f64,
    /// The most flashes in any second.
    pub flash: f64,
    /// For how many seconds there were more than `flash::LIMIT`.
    pub flash_over: f64,
    /// What encoded it, in words.
    pub encoder: String,
    /// Why the video was made twice.
    pub note: Option<String>,
}

enum Trouble {
    /// The graphics card's encoder stopped, or its video does not show what was drawn. The CPU can make it instead.
    Card(String),
    Other(String),
}

impl From<String> for Trouble {
    fn from(message: String) -> Self {
        Self::Other(message)
    }
}

impl From<Trouble> for String {
    fn from(trouble: Trouble) -> Self {
        let (Trouble::Card(message) | Trouble::Other(message)) = trouble;
        message
    }
}

/// ffmpeg at work on a .part.mp4. Dropping it stops ffmpeg and takes the unfinished file away.
struct Encoding {
    ffmpeg: Child,
    part: PathBuf,
}

impl Drop for Encoding {
    fn drop(&mut self) {
        let _ = self.ffmpeg.kill();
        let _ = self.ffmpeg.wait();
        let _ = fs::remove_file(&self.part);
    }
}

/// A song whose first line comes sooner than this, in seconds, leaves its title no time at the start.
const SOON: f64 = 5.;
/// Such a song shows it at the end, when this long is left between the last line and the fade.
const LEFT: f64 = 2.5;

/// What lies over a video's picture: the dark it comes from and goes into, and the song's title at its start.
pub struct Curtain {
    fade_in: f64,
    fade_out: f64,
    duration: f64,
    /// "intro", "always" or "off".
    title: String,
    /// When the title comes instead, in a song that is sung from its first seconds.
    late: Option<f64>,
    /// Where the owner's logo is in the video.
    signs: Signs,
}

impl Curtain {
    /// `sung` is when the first of the lyrics shown comes and when the last has gone, `signs` is `Act::signs`.
    pub fn new(cfg: &Value, duration: f64, sung: Option<(f64, f64)>, signs: Signs) -> Self {
        let [fade_in, fade_out] = ["fade_in", "fade_out"].map(|k| cfg["timing"][k].as_f64().unwrap_or(0.));
        let late = sung.filter(|(first, last)| *first < SOON && duration - fade_out - last >= LEFT).map(|(_, last)| last);
        Self { fade_in, fade_out, duration, title: cfg["title"]["show"].as_str().unwrap_or("intro").to_string(), late, signs }
    }

    /// Give the stage the title it shows, or none where the settings leave titles out: at the start and under the logo.
    pub fn hang(&self, stage: &mut Stage, cfg: &Value, title: &str) -> Result<(), String> {
        if self.title == "off" {
            return stage.draw.set_overlay(None);
        }
        let words = |key: &str| cfg["title"][key].as_str().unwrap_or("");
        let (w, h) = stage.size;
        // The logo has just said who made it. At the end the title is under the logo.
        let artist = if self.signs.opening { "" } else { words("artist") };
        stage.draw.set_overlay(Some(&title_card(w, h, title, artist, words("font"), self.signs.credits)?))
    }

    /// `t` seconds into the video: how much light is let through, and how much of the title shows. The title gives way to
    /// `lyrics`, which is how much of a sung line shows.
    pub fn at(&self, t: f64, lyrics: f64) -> (f64, f64) {
        let title = match self.late {
            Some(_) if self.title == "off" || self.signs.credits => 0.,
            Some(from) => ramp(1.2, t - from),
            None => title_alpha(t, &self.title) * (1. - lyrics),
        };
        (ramp(self.fade_in, t) * ramp(self.fade_out, self.duration - t), title)
    }
}

/// 0 to 1 over the first `length` seconds, eased. No length means no fade.
fn ramp(length: f64, t: f64) -> f64 {
    if length <= 0. {
        return 1.;
    }
    let x = (t / length).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

impl Film<'_> {
    /// Make the video. `progress` hears the frames made so far and their number after each one.
    ///
    /// With `[video] encoder = "gpu"` the graphics card encodes. If its encoder stops, or the video does not show the
    /// frames that were drawn, the song is made again on the CPU and `Made::note` says why.
    pub fn make(&self, progress: &mut dyn FnMut(usize, usize)) -> Result<Made, String> {
        let asked = self.cfg["video"]["encoder"] == "gpu";
        let gpu = if asked { encode::gpu_encoder() } else { None };
        if asked && gpu.is_none() {
            eprintln!("warning: no graphics card encoder works on this computer: the CPU encodes");
        }
        self.make_with(gpu, progress)
    }

    fn make_with(&self, gpu: Option<&'static GpuEncoder>, progress: &mut dyn FnMut(usize, usize)) -> Result<Made, String> {
        match self.encode(gpu, progress) {
            Err(Trouble::Card(why)) => {
                eprintln!("warning: {}: {why}; made again on the CPU", self.song.title);
                let made = self.encode(None, progress)?;
                Ok(Made { note: Some(format!("The graphics card's video was not right ({why}): made again on the CPU.")), ..made })
            }
            made => Ok(made?),
        }
    }

    fn encode(&self, gpu: Option<&'static GpuEncoder>, progress: &mut dyn FnMut(usize, usize)) -> Result<Made, Trouble> {
        let started = Instant::now();
        let Self { cfg, song, look, .. } = *self;
        let quality = &cfg["quality"][self.quality];
        let number = |v: &Value, name: &str| v.as_f64().ok_or_else(|| format!("the settings give no {name}"));
        let [w, h, fps, samples] = ["width", "height", "fps", "samples"].map(|k| number(&quality[k], k).map(|x| x as u32));
        let (w, h, fps, samples) = (w?, h?, fps?, samples?);

        let mut stage = Stage::new(self.root, w, h, samples as usize)?;
        eprintln!("gpu: {} | {w}x{h} x{samples}", stage.draw.card());
        let own = match &look.appearance {
            Some(asked) => cover::tuning(self.root, Some(asked))?,
            None => cover::song_tuning(self.root, cfg, &song.title),
        };
        let act = stage.prepare(cfg, song, look, own.as_ref(), fps as usize)?;
        // The video may begin before its music.
        let (opening, n) = (act.opening(), act.show.frames.n);
        let lead = opening as f64 / f64::from(fps);
        let duration = act.show.at(0).duration;
        let curtain = Curtain::new(cfg, duration, stage.draw.sung(), act.signs());
        curtain.hang(&mut stage, cfg, &song.title)?;

        let (crf, qp) = (cfg["video"]["crf"].as_i64().unwrap_or(16), quality["gpu_qp"].as_i64().unwrap_or(16));
        let preset = cfg["video"]["preset"].as_str().unwrap_or("medium");
        let part = self.out.with_extension("part.mp4");
        let ffmpeg = encode::open_encoder(&part, w, h, fps, &song.path, duration, lead, crf, preset, gpu, qp).map_err(|e| format!("ffmpeg: {e}"))?;
        let mut job = Encoding { ffmpeg, part };
        let mut pipe = job.ffmpeg.stdin.take().ok_or_else(|| "ffmpeg has no input".to_string())?;
        // Each frame's light, for the flash check and the check of a graphics card's video.
        let mut light = Vec::with_capacity(opening + n);
        for i in 0..opening + n {
            let frame = match i.checked_sub(opening) {
                Some(i) => {
                    let t = i as f64 / f64::from(fps);
                    let (fade, overlay) = curtain.at(t, stage.draw.lyrics_presence(t));
                    stage.frame(&act, i, fade, overlay)?
                }
                None => stage.opening(&act, opening - i)?,
            };
            light.push(flash::luminance(&frame, w as usize, h as usize));
            if pipe.write_all(&frame).is_err() {
                return Err(match gpu {
                    Some(g) => Trouble::Card(format!("the {} encoder stopped at frame {i}", g.maker)),
                    None => Trouble::Other("ffmpeg stopped while encoding (disk full? see its message above)".into()),
                });
            }
            progress(i + 1, opening + n);
        }
        drop(pipe);
        let status = job.ffmpeg.wait().map_err(|e| e.to_string())?;
        if !status.success() {
            let code = status.code().unwrap_or(-1);
            return Err(match gpu {
                Some(g) => Trouble::Card(format!("the {} encoder failed (exit code {:#x})", g.maker, code as u32)),
                None => Trouble::Other(format!("ffmpeg failed with exit code {code}")),
            });
        }
        if gpu.is_some() {
            shows(&job.part, &light, fps, (w, h)).map_err(Trouble::Card)?;
        }

        let flashes = flash::rate(&light, fps as usize, flash::CEILING);
        let made = Made {
            seconds: started.elapsed().as_secs_f64(),
            flash: flashes.iter().copied().fold(0., f64::max),
            flash_over: flashes.iter().filter(|&&f| f > flash::LIMIT).count() as f64 / f64::from(fps),
            encoder: encode::describe(gpu, crf, qp),
            note: None,
        };
        let name = |path: &Path| path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        config::replace_retry(&job.part, self.out, 20).map_err(|e| match e.kind() {
            io::ErrorKind::PermissionDenied => format!("could not overwrite \"{}\": is it open in a video player?", name(self.out)),
            _ => format!("{}: {e}", name(self.out)),
        })?;
        let beside = self.out.with_extension("look.json");
        // The video is made, so a look that cannot be written beside it is only a warning.
        if let Err(e) = config::write_atomic(&beside, self.record(&beside, &made, &act.colors, own.as_ref(), duration, lead).to_string().as_bytes()) {
            eprintln!("warning: {} was not written ({e}); looks.json still keeps the look", name(&beside));
        }
        Ok(made)
    }

    /// What the .look.json beside the video says. The mood measures an older one holds stay.
    fn record(&self, beside: &Path, made: &Made, colors: &[String], own: Option<&Value>, duration: f64, lead: f64) -> Value {
        let old: Map<String, Value> = fs::read_to_string(beside).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        let mut all: Map<String, Value> = old.into_iter().filter(|(key, _)| key == "measures").collect();
        let look = self.look;
        let new = json!({
            "main": look.main, "drop": look.drop, "circle": look.circle.as_deref().unwrap_or("circle_none"),
            "palette": look.palette, "colors": colors, "own_colors": own, "seed": look.seed, "mood": look.mood,
            "drops": self.song.drops(), "duration": duration, "quality": self.quality, "encoder": made.encoder,
            "flash": made.flash, "flash_over_s": made.flash_over,
        });
        if let Value::Object(new) = new {
            all.extend(new);
        }
        // The song's times are not the video's then.
        if lead > 0. {
            all.insert("music_starts".into(), json!(lead));
        }
        all.extend(look.asked());
        Value::Object(all)
    }
}

/// Whether a video shows what was drawn: 12 frames spread over it, away from the fades, against the light measured from
/// the frames that were sent. Encoding moves a cell by a cd/m2 or two, a green or garbled picture by tens.
fn shows(video: &Path, light: &[[f32; CELLS]], fps: u32, (w, h): (u32, u32)) -> Result<(), String> {
    let mut worst = 0_f32;
    for k in 0..12 {
        let i = (light.len() as f64 * (0.1 + 0.8 * f64::from(k) / 11.)) as usize;
        let mut cmd = encode::quiet_command("ffmpeg");
        cmd.args(["-v", "error", "-ss", &format!("{:.4}", i as f64 / f64::from(fps)), "-i"]).arg(video).args([
            "-frames:v",
            "1",
            "-vf",
            "scale=in_color_matrix=bt709:in_range=tv:flags=accurate_rnd+full_chroma_int,format=rgb24",
            "-f",
            "rawvideo",
            "-",
        ]);
        let out = encode::run_with_timeout(cmd, Duration::from_secs(120)).map_err(|e| format!("its frame {i} could not be read ({e})"))?;
        let bytes = w as usize * h as usize * 3;
        if !out.status.success() || out.stdout.len() < bytes {
            return Err(format!("its frame {i} could not be decoded"));
        }
        let cells = flash::luminance(&out.stdout[..bytes], w as usize, h as usize);
        // Seeking may land on a neighbor.
        let near = &light[i.saturating_sub(1)..(i + 2).min(light.len())];
        let gap = |other: &[f32; CELLS]| cells.iter().zip(other).map(|(a, b)| (a - b).abs()).sum::<f32>() / CELLS as f32;
        worst = worst.max(near.iter().map(gap).fold(f32::INFINITY, f32::min));
    }
    eprintln!("video check: the decoded frames are within {worst:.1} cd/m2 of the rendered ones");
    if worst < 12. { Ok(()) } else { Err(format!("its picture differs from the rendered one by {worst:.0} cd/m2")) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projection::Track;
    use image::{Rgb, RgbImage, Rgba, RgbaImage};

    #[test]
    fn fades_ease_and_no_length_means_none() {
        assert_eq!([0., 0.5, 1., 3.].map(|t| ramp(1., t)), [0., 0.5, 1., 1.]);
        assert_eq!(ramp(0., 0.), 1.);
        assert_eq!(ramp(1., -0.2), 0.);
    }

    #[test]
    fn a_song_sung_from_its_first_seconds_has_its_title_at_the_end() {
        let signed = |signs: Signs, show: &str, sung: Option<(f64, f64)>, at: [f64; 5]| {
            let cfg = json!({ "timing": { "fade_in": 1.5, "fade_out": 3.0 }, "title": { "show": show } });
            let curtain = Curtain::new(&cfg, 200., sung, signs);
            let lyrics = |t: f64| if sung.is_some_and(|(first, _)| t > first) { 1. } else { 0. };
            at.map(|t| (curtain.at(t, lyrics(t)).1 * 1e6).round() / 1e6)
        };
        let title = |show: &str, sung: Option<(f64, f64)>, at: [f64; 5]| signed(Signs::default(), show, sung, at);
        let times = [0.5, 3., 100., 190.6, 194.];
        assert_eq!(title("intro", None, times), [0., 1., 0., 0., 0.]);
        assert_eq!(title("intro", Some((20., 190.)), times), [0., 1., 0., 0., 0.]);
        assert_eq!(title("intro", Some((1.5, 190.)), times), [0., 0., 0., 0.5, 1.]);
        assert_eq!(title("always", Some((1.5, 190.)), times), [0., 0., 0., 0.5, 1.]);
        assert_eq!(title("off", Some((1.5, 190.)), times), [0.; 5]);
        // Sung to its end: no title, as before.
        assert_eq!(title("intro", Some((1.5, 195.)), times), [0.; 5]);
        // Under the owner's logo at the end instead, which has a place for it of its own.
        let credits = Signs { opening: true, circle: true, credits: true };
        assert_eq!(signed(credits, "intro", Some((1.5, 190.)), times), [0.; 5]);
        assert_eq!(signed(credits, "intro", Some((20., 190.)), times), [0., 1., 0., 0., 0.]);
    }

    fn ffmpeg(args: &[&str], out: &Path) -> Vec<u8> {
        let mut cmd = encode::quiet_command("ffmpeg");
        cmd.args(["-v", "error", "-y"]).args(args).arg(out);
        let done = encode::run_with_timeout(cmd, Duration::from_secs(60)).unwrap();
        assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
        done.stdout
    }

    #[test]
    #[ignore = "needs ffmpeg and OpenGL 3.3"]
    fn a_wrong_video_from_a_graphics_card_is_noticed_and_made_again() {
        let dir = std::env::temp_dir().join(format!("waveform-video-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (w, h) = (640, 360);

        let [clip, negative, short] = ["clip.mp4", "negative.mp4", "short.mp4"].map(|name| dir.join(name));
        let (clip_name, stdout) = (clip.to_str().unwrap(), Path::new("-"));
        ffmpeg(&["-f", "lavfi", "-i", "testsrc2=s=640x360:r=30:d=4", "-pix_fmt", "yuv420p", "-colorspace", "bt709", "-color_range", "tv"], &clip);
        ffmpeg(&["-i", clip_name, "-vf", "negate"], &negative);
        ffmpeg(&["-i", clip_name, "-t", "2"], &short);
        let scale = "scale=in_color_matrix=bt709:in_range=tv:flags=accurate_rnd+full_chroma_int,format=rgb24";
        let raw = ffmpeg(&["-i", clip_name, "-vf", scale, "-f", "rawvideo"], stdout);
        let light: Vec<_> = raw.chunks_exact(w * h * 3).map(|f| flash::luminance(f, w, h)).collect();
        assert_eq!(light.len(), 120);
        let size = (w as u32, h as u32);
        assert_eq!(shows(&clip, &light, 30, size), Ok(()));
        assert!(shows(&negative, &light, 30, size).unwrap_err().contains("differs from the rendered one"));
        assert!(shows(&short, &light, 30, size).unwrap_err().contains("could not be decoded"));

        let sound = dir.join("Tone.wav");
        ffmpeg(&["-f", "lavfi", "-i", "aevalsrc=0.5*sin(400*t)*exp(-12*mod(t\\,0.5))|0.4*sin(400*t):s=48000:d=9"], &sound);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut cfg = config::load(None, root, false).unwrap();
        cfg["quality"]["test"] = json!({ "width": 320, "height": 180, "fps": 30, "samples": 1 });
        let track = Track::decode(&sound, true).unwrap();
        let song = Song::new(&sound, track, vec![], RgbImage::from_fn(64, 64, |x, y| Rgb([x as u8 * 3, y as u8 * 3, 90])));
        let look = Look { main: "ocean".into(), palette: "cover".into(), seed: 0.5, ..Look::default() };
        let film = Film { root, cfg: &cfg, quality: "test", song: &song, look: &look, out: &dir.join("Tone.mp4") };
        static MISSING: GpuEncoder = GpuEncoder { maker: "Test", codec: "h264_missing", args: &[] };
        let made = film.make_with(Some(&MISSING), &mut |_, _| {}).unwrap();
        assert!(made.note.unwrap().ends_with("made again on the CPU.") && made.encoder.starts_with("CPU"));
        let mut left: Vec<_> = fs::read_dir(&dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).filter(|n| n.starts_with("Tone")).collect();
        left.sort();
        assert_eq!(left, ["Tone.look.json", "Tone.mp4", "Tone.wav"]);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The video is longer by its opening, the sound comes as much later, and between them there is a moment of dark.
    #[test]
    #[ignore = "needs ffmpeg and OpenGL 3.3"]
    fn the_music_starts_after_the_opening() {
        let dir = std::env::temp_dir().join(format!("waveform-opening-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (sound, sign, out) = (dir.join("Tone.wav"), dir.join("sign.png"), dir.join("Tone.mp4"));
        ffmpeg(&["-f", "lavfi", "-i", "aevalsrc=0.5*sin(400*t)*exp(-12*mod(t\\,0.5)):s=48000:d=9"], &sound);
        let bars = |x: u32, y: u32| if x % 50 < 40 && (10..50).contains(&y) { Rgba([240, 245, 255, 255]) } else { Rgba([0; 4]) };
        RgbaImage::from_fn(240, 60, bars).save(&sign).unwrap();

        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut cfg = config::load(None, root, false).unwrap();
        cfg["quality"]["test"] = json!({ "width": 320, "height": 180, "fps": 30, "samples": 1 });
        cfg["logo"]["picture"] = json!(sign);
        let song = Song::new(&sound, Track::decode(&sound, true).unwrap(), vec![], RgbImage::from_pixel(64, 64, Rgb([90, 40, 160])));
        // A look with no circle that the logo would stay in.
        let look = Look { main: "aurora".into(), palette: "cover".into(), seed: 0.5, ..Look::default() };
        Film { root, cfg: &cfg, quality: "test", song: &song, look: &look, out: &out }.make_with(None, &mut |_, _| {}).unwrap();

        let beside: Value = serde_json::from_str(&fs::read_to_string(dir.join("Tone.look.json")).unwrap()).unwrap();
        let (lead, video, stdout) = (beside["music_starts"].as_f64().unwrap(), out.to_str().unwrap(), Path::new("-"));
        assert!((2.7..4.5).contains(&lead), "{lead}");
        let heard = ffmpeg(&["-i", video, "-f", "s16le", "-ac", "1", "-ar", "48000"], stdout);
        let first = heard.chunks_exact(2).position(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs() > 1000).unwrap() as f64 / 48000.;
        assert!((first - lead).abs() < 0.01, "heard from {first}, not from {lead}");
        let seen: Vec<u8> =
            ffmpeg(&["-i", video, "-f", "rawvideo", "-pix_fmt", "gray"], stdout).chunks_exact(320 * 180).map(|f| *f.iter().max().unwrap()).collect();
        let at = |t: f64| seen[(t * 30.).round() as usize];
        assert_eq!(seen.len(), ((lead + beside["duration"].as_f64().unwrap_or(9.)) * 30.).round() as usize);
        assert!(at(0.) < 24 && at(lead - 1.) > 150 && at(lead + 0.04) < 40 && at(lead + 4.) > 60, "{seen:?}");
        fs::remove_dir_all(&dir).unwrap();
    }
}
