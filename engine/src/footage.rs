//! A video made elsewhere (in Unreal Engine, with a camera) as the picture of a look: at every moment of the song the frame
//! that it has there. `[footage]` in the settings names each song's (`"<title>" = "<file>"`), and a look shows it by
//! reading `u_footage` (`shaders/scenes/footage.glsl`).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Stdio};
use std::sync::mpsc::{Receiver, sync_channel};
use std::time::Duration;

use serde_json::{Value, json};

use crate::encode;

/// Frames read ahead while the last one is drawn.
const AHEAD: usize = 3;
/// A frame this far on is come to by reading: opening the file again takes longer.
const NEAR: usize = 90;
/// Footage may end this much sooner than its song, in seconds. Its last frame stays till then.
const SHORT: f64 = 1.;

/// What a video file is.
#[derive(Clone, Debug, PartialEq)]
pub struct About {
    pub size: (u32, u32),
    pub fps: f64,
    pub seconds: f64,
    /// ffmpeg's word for how its colors are written, where the file does not say.
    matrix: Option<&'static str>,
}

impl About {
    pub fn read(path: &Path) -> Result<Self, String> {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if !path.is_file() {
            return Err(format!("The footage \"{name}\" is not there any more. Choose it again."));
        }
        let mut cmd = encode::quiet_command("ffprobe");
        cmd.args(["-v", "error", "-select_streams", "v:0", "-show_entries"])
            .args(["stream=width,height,avg_frame_rate,duration,color_space,pix_fmt:format=duration", "-of", "json"])
            .arg(path);
        let out = encode::run_with_timeout(cmd, Duration::from_secs(60)).map_err(|e| format!("The footage \"{name}\" could not be read ({e})."))?;
        let told: Value = serde_json::from_slice(&out.stdout).unwrap_or_default();
        Self::parse(&told).ok_or_else(|| format!("\"{name}\" is no video that ffmpeg can read."))
    }

    fn parse(told: &Value) -> Option<Self> {
        let stream = &told["streams"][0];
        let side = |key: &str| stream[key].as_u64().and_then(|n| u32::try_from(n).ok()).filter(|n| *n > 0);
        let (over, under) = stream["avg_frame_rate"].as_str()?.split_once('/')?;
        let fps = over.parse::<f64>().ok()? / under.parse::<f64>().ok()?;
        let length = |of: &Value| of["duration"].as_str()?.parse::<f64>().ok();
        let seconds = length(stream).or_else(|| length(&told["format"]))?;
        let size = (side("width")?, side("height")?);
        let written = |key: &str| stream[key].as_str().unwrap_or("");
        let rgb = ["rgb", "bgr", "gbr", "pal8", "gray"].iter().any(|kind| written("pix_fmt").contains(kind));
        // As players do: a file that does not say is taken for what files of its size are.
        let matrix = (!rgb && matches!(written("color_space"), "" | "unknown")).then_some(if size.1 >= 720 { "bt709" } else { "bt601" });
        (fps.is_finite() && fps > 0. && seconds > 0.).then_some(Self { size, fps, seconds, matrix })
    }

    /// Why it cannot be the picture of a song this long, in words for the owner.
    pub fn too_short(&self, song: f64) -> Option<String> {
        let clock = |t: f64| format!("{}:{:02}", t.round() as u64 / 60, t.round() as u64 % 60);
        (self.seconds + SHORT < song)
            .then(|| format!("The footage lasts {} and the song {}. It has to last as long as the song.", clock(self.seconds), clock(song)))
    }

    pub fn told(&self) -> Value {
        json!({ "width": self.size.0, "height": self.size.1, "fps": (self.fps * 1000.).round() / 1000., "seconds": (self.seconds * 1000.).round() / 1000. })
    }
}

/// The file with a song's footage, if it has any.
pub fn of(cfg: &Value, title: &str) -> Option<PathBuf> {
    cfg["footage"][title].as_str().filter(|path| !path.is_empty()).map(PathBuf::from)
}

/// ffmpeg at work, and the frames that come from it. Dropping it stops it.
struct Reading {
    ffmpeg: Child,
    frames: Receiver<Vec<u8>>,
    /// The number of the frame that comes next.
    next: usize,
}

impl Drop for Reading {
    fn drop(&mut self) {
        let _ = self.ffmpeg.kill();
        let _ = self.ffmpeg.wait();
    }
}

/// Footage that is being shown, at the size it is shown at.
pub struct Footage {
    path: PathBuf,
    pub about: About,
    size: (u32, u32),
    reading: Option<Reading>,
    /// The number of the frame that was given last.
    shown: Option<usize>,
}

impl Footage {
    pub fn open(path: &Path, size: (u32, u32)) -> Result<Self, String> {
        Ok(Self { path: path.to_path_buf(), about: About::read(path)?, size, reading: None, shown: None })
    }

    /// Whether this is the same file, shown at the same size.
    pub fn is(&self, path: &Path, size: (u32, u32)) -> bool {
        self.path == path && self.size == size
    }

    /// The frame at `t` seconds as RGBA from the top row down, or nothing if it is the one that was given last.
    pub fn at(&mut self, t: f64) -> Result<Option<Vec<u8>>, String> {
        let last = ((self.about.seconds * self.about.fps).round() as usize).saturating_sub(1);
        let wanted = ((t.max(0.) * self.about.fps + 1e-4) as usize).min(last);
        if self.shown == Some(wanted) {
            return Ok(None);
        }
        let near = |r: &Reading| (r.next..=r.next + NEAR).contains(&wanted);
        if !self.reading.as_ref().is_some_and(near) {
            self.reading = None;
            self.reading = Some(self.read(wanted)?);
        }
        let reading = self.reading.as_mut().expect("just opened");
        let mut frame = None;
        while reading.next <= wanted {
            match reading.frames.recv() {
                Ok(next) => frame = Some(next),
                // The file says it is a frame or two longer than it is.
                Err(_) if wanted + 3 > last && (frame.is_some() || self.shown.is_some()) => break,
                Err(_) => return Err(format!("The footage could not be read at {t:.1} s. Is the file whole?")),
            }
            reading.next += 1;
        }
        self.shown = Some(wanted);
        Ok(frame)
    }

    /// Read from frame `first` on.
    fn read(&self, first: usize) -> Result<Reading, String> {
        let (w, h) = self.size;
        let mut cmd = encode::quiet_command("ffmpeg");
        cmd.args(["-v", "error", "-nostdin"]);
        if first > 0 {
            // Half a frame early, so that rounding never lands behind the frame.
            cmd.args(["-ss", &format!("{:.6}", (first as f64 - 0.5) / self.about.fps)]);
        }
        let matrix = self.about.matrix.map(|m| format!(":in_color_matrix={m}")).unwrap_or_default();
        // It fills the frame. What is too much on one side is cut off.
        let fill = format!(
            "scale={w}:{h}:force_original_aspect_ratio=increase:flags=lanczos+accurate_rnd+full_chroma_int+full_chroma_inp{matrix}:out_range=pc,crop={w}:{h},format=rgba"
        );
        cmd.arg("-i").arg(&self.path).args(["-map", "0:v:0", "-fps_mode", "passthrough", "-vf", &fill, "-f", "rawvideo", "-"]);
        let mut ffmpeg = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).spawn().map_err(|e| format!("ffmpeg: {e}"))?;
        let mut pipe = ffmpeg.stdout.take().expect("piped");
        let (send, frames) = sync_channel(AHEAD);
        let bytes = 4 * w as usize * h as usize;
        std::thread::spawn(move || {
            loop {
                let mut frame = vec![0; bytes];
                if pipe.read_exact(&mut frame).is_err() || send.send(frame).is_err() {
                    return;
                }
            }
        });
        Ok(Reading { ffmpeg, frames, next: first })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_says_what_it_is() {
        let told = |space: &str, pixels: &str, height: u32| {
            json!({ "streams": [{ "width": 2560, "height": height, "avg_frame_rate": "60000/1001", "color_space": space, "pix_fmt": pixels }],
                    "format": { "duration": "12.5" } })
        };
        let about = About::parse(&told("bt709", "yuv420p", 1440)).unwrap();
        assert_eq!((about.size, about.seconds, about.matrix), ((2560, 1440), 12.5, None));
        assert!((about.fps - 59.94).abs() < 0.001);
        assert_eq!(About::parse(&told("unknown", "yuv420p", 1440)).unwrap().matrix, Some("bt709"));
        assert_eq!(About::parse(&told("", "yuv420p", 480)).unwrap().matrix, Some("bt601"));
        assert_eq!(About::parse(&told("unknown", "gbrp", 1440)).unwrap().matrix, None);
        assert_eq!(About::parse(&json!({ "streams": [] })), None);
        assert_eq!(about.too_short(13.4), None);
        assert_eq!(about.too_short(198.).unwrap(), "The footage lasts 0:13 and the song 3:18. It has to last as long as the song.");
        assert_eq!(of(&json!({ "footage": { "A": "a.mp4", "B": "" } }), "A"), Some("a.mp4".into()));
        assert_eq!([of(&json!({ "footage": { "B": "" } }), "B"), of(&json!({}), "A")], [None, None]);
    }

    /// Whatever order they are asked for in, and at whatever rate, each moment has its own frame.
    #[test]
    #[ignore = "needs ffmpeg"]
    fn each_moment_has_its_own_frame() {
        let dir = std::env::temp_dir().join(format!("waveform-footage-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let clip = dir.join("clip.mp4");
        let mut cmd = encode::quiet_command("ffmpeg");
        // Frame n is a gray of 2 n.
        cmd.args(["-v", "error", "-f", "lavfi", "-i", "color=black:s=160x90:r=30:d=4,geq=lum=16+N*1.5:cb=128:cr=128", "-crf", "4", "-g", "50"]).arg(&clip);
        assert!(encode::run_with_timeout(cmd, Duration::from_secs(60)).unwrap().status.success());
        let mut film = Footage::open(&clip, (64, 48)).unwrap();
        assert_eq!((film.about.size, film.about.fps, film.about.seconds), ((160, 90), 30., 4.));
        let gray = |n: usize| (n as f64 * 1.5 * 255. / 219.).round() as i32;
        for (n, half) in [(0, 0), (0, 1), (1, 0), (2, 0), (50, 0), (7, 0), (7, 1), (8, 0), (119, 0), (30, 0), (31, 0)] {
            let same = film.shown == Some(n);
            match film.at((2 * n + half) as f64 / 60.).unwrap() {
                None => assert!(same, "nothing at {n}"),
                Some(frame) => {
                    assert_eq!(frame.len(), 64 * 48 * 4);
                    assert!((i32::from(frame[4 * 1000]) - gray(n)).abs() <= 1 && !same, "{} is not {} at {n}", frame[4000], gray(n));
                }
            }
        }
        // After its end the last one stays.
        assert!(film.at(4.5).unwrap().is_some_and(|f| (i32::from(f[0]) - gray(119)).abs() <= 1));
        assert!(film.at(9.).unwrap().is_none());
        assert!(Footage::open(&dir.join("none.mp4"), (64, 48)).err().unwrap().contains("not there any more"));
        std::fs::write(dir.join("text.mp4"), "no video").unwrap();
        assert!(Footage::open(&dir.join("text.mp4"), (64, 48)).err().unwrap().contains("no video"));
        drop(film);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
