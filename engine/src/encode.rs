//! ffmpeg/ffprobe wrapper, GPU encoder probing, and audio clip cutting (port of `stviz/encode.py` + `api.audio`).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

#[cfg(windows)]
use std::os::windows::process::CommandExt;

use regex::Regex;

#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(windows)]
pub const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuEncoder {
    pub maker: &'static str,
    pub codec: &'static str,
    pub args: &'static [&'static str],
}

/// Hardware H.264 encoders tried in priority order (`encode.GPU_ENCODERS`).
pub const GPU_ENCODERS: &[(&str, &str, &[&[&str]])] = &[
    (
        "NVIDIA",
        "h264_nvenc",
        &[
            &[
                "-preset", "p7", "-tune", "hq", "-rc", "constqp", "-qp", "{qp}", "-i_qfactor", "1", "-i_qoffset", "0", "-b_qfactor", "1",
                "-b_qoffset", "0", "-bf", "2",
            ],
            &["-preset", "slow", "-rc", "constqp", "-qp", "{qp}", "-i_qfactor", "1", "-i_qoffset", "0", "-b_qfactor", "1", "-b_qoffset", "0"],
        ],
    ),
    (
        "AMD",
        "h264_amf",
        &[
            &["-usage", "high_quality", "-quality", "quality", "-rc", "cqp", "-qp_i", "{qp}", "-qp_p", "{qp}", "-qp_b", "{qp}", "-bf", "2"],
            &["-usage", "transcoding", "-quality", "quality", "-rc", "cqp", "-qp_i", "{qp}", "-qp_p", "{qp}", "-qp_b", "{qp}"],
        ],
    ),
    (
        "Intel",
        "h264_qsv",
        &[
            &["-preset", "veryslow", "-q:v", "{qp}", "-i_qfactor", "1", "-i_qoffset", "0", "-b_qfactor", "1", "-b_qoffset", "0", "-bf", "2"],
            &["-q:v", "{qp}", "-i_qfactor", "1", "-i_qoffset", "0", "-b_qfactor", "1", "-b_qoffset", "0"],
        ],
    ),
];

/// Create a `Command` that hides console windows on Windows.
pub fn quiet_command(program: &str) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Run a command with a wall-clock timeout, killing the child if it expires.
pub fn run_with_timeout(mut cmd: Command, timeout: Duration) -> Result<std::process::Output, String> {
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    let start = Instant::now();
    loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(_) => return child.wait_with_output().map_err(|e| e.to_string()),
            None if start.elapsed() >= timeout => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("timed out".to_string());
            }
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

/// Check if an executable is available on `PATH`.
pub fn which(tool: &str) -> bool {
    let exts: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string())
            .split(';')
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect()
    } else {
        vec![String::new()]
    };
    let Some(path_var) = std::env::var_os("PATH") else {
        return false;
    };
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(tool);
        if candidate.is_file() {
            return true;
        }
        if cfg!(windows) {
            for ext in &exts {
                let with_ext = dir.join(format!("{tool}{ext}"));
                if with_ext.is_file() {
                    return true;
                }
            }
        }
    }
    false
}

/// Return the audio codec name of the first audio stream via `ffprobe`.
pub fn audio_codec(path: &Path) -> String {
    let mut cmd = quiet_command("ffprobe");
    cmd.args(["-v", "error", "-select_streams", "a:0", "-show_entries", "stream=codec_name", "-of", "csv=p=0"]).arg(path);
    run_with_timeout(cmd, Duration::from_secs(30))
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_default()
}

/// Return a song file's length in seconds via `ffprobe`; `180.0` if unknown.
pub fn duration(path: &Path) -> f64 {
    let mut cmd = quiet_command("ffprobe");
    cmd.args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"]).arg(path);
    run_with_timeout(cmd, Duration::from_secs(30))
        .ok()
        .and_then(|out| String::from_utf8_lossy(&out.stdout).trim().parse::<f64>().ok())
        .filter(|d| d.is_finite() && *d >= 0.0)
        .unwrap_or(180.0)
}

fn with_qp(args: &[&str], qp: i64) -> Vec<String> {
    let qp_s = qp.to_string();
    args.iter().map(|a| a.replace("{qp}", &qp_s)).collect()
}

struct TempDirGuard(PathBuf);

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn encoder_works(codec: &str, args: &[&str]) -> bool {
    let src = ["-f", "lavfi", "-i", "testsrc2=size=640x360:rate=30:duration=1"];
    let dir = std::env::temp_dir().join(format!("wf-enc-probe-{}-{}", std::process::id(), codec));
    let _ = fs::remove_dir_all(&dir);
    if fs::create_dir_all(&dir).is_err() {
        return false;
    }
    let _guard = TempDirGuard(dir.clone());
    let out = dir.join("probe.mp4");

    let mut enc = quiet_command("ffmpeg");
    enc.args(["-y", "-hide_banner", "-loglevel", "error"]);
    enc.args(src);
    enc.args(["-vf", "format=nv12", "-c:v", codec]);
    enc.args(with_qp(args, 20));
    enc.args(["-g", "15"]).arg(&out);
    let Ok(r) = run_with_timeout(enc, Duration::from_secs(60)) else {
        return false;
    };
    let ok_size = fs::metadata(&out).map(|m| m.len() >= 2000).unwrap_or(false);
    if !r.status.success() || !ok_size {
        return false;
    }

    let mut psnr = quiet_command("ffmpeg");
    psnr.args(["-hide_banner", "-i"]).arg(&out);
    psnr.args(src);
    psnr.args(["-lavfi", "[0:v]setpts=N/(30*TB)[a];[1:v]setpts=N/(30*TB)[b];[a][b]psnr", "-f", "null", "-"]);
    let Ok(r2) = run_with_timeout(psnr, Duration::from_secs(60)) else {
        return false;
    };
    let stderr = String::from_utf8_lossy(&r2.stderr);
    let re = Regex::new(r"PSNR .*average:(inf|[\d.]+)").expect("valid regex");
    if let Some(cap) = re.captures(&stderr) {
        let val = &cap[1];
        return val == "inf" || val.parse::<f64>().map(|v| v > 30.0).unwrap_or(false);
    }
    false
}

/// First working hardware H.264 encoder, probed once per process (`encode.gpu_encoder`).
pub fn gpu_encoder() -> Option<&'static GpuEncoder> {
    static FOUND: OnceLock<Option<GpuEncoder>> = OnceLock::new();
    FOUND
        .get_or_init(|| {
            let mut cmd = quiet_command("ffmpeg");
            cmd.args(["-hide_banner", "-encoders"]);
            let listed = run_with_timeout(cmd, Duration::from_secs(30))
                .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
                .unwrap_or_default();
            for (maker, codec, modes) in GPU_ENCODERS {
                let needle = format!(" {codec} ");
                if !listed.contains(&needle) {
                    continue;
                }
                for args in *modes {
                    if encoder_works(codec, args) {
                        return Some(GpuEncoder { maker, codec, args });
                    }
                }
            }
            None
        })
        .as_ref()
}

pub fn video_args(fps: u32, crf: i64, preset: &str, gpu: Option<&GpuEncoder>, qp: i64) -> (Vec<String>, &'static str) {
    let gop = (fps / 2).to_string();
    if let Some(g) = gpu {
        let mut args = vec!["-c:v".to_string(), g.codec.to_string()];
        args.extend(with_qp(g.args, qp));
        args.extend(
            [
                "-profile:v", "high", "-g", &gop, "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-color_range", "tv",
            ]
            .into_iter()
            .map(str::to_string),
        );
        (args, "nv12")
    } else {
        let args = ["-c:v", "libx264", "-preset", preset, "-crf", &crf.to_string(), "-g", &gop, "-bf", "2"]
            .into_iter()
            .map(str::to_string)
            .collect();
        (args, "yuv420p")
    }
}

pub fn describe(gpu: Option<&GpuEncoder>, crf: i64, qp: i64) -> String {
    match gpu {
        Some(g) => format!("{} graphics card ({}, QP {qp})", g.maker, g.codec),
        None => format!("CPU (x264, CRF {crf})"),
    }
}

#[allow(clippy::too_many_arguments)]
pub fn open_encoder(
    out: &Path,
    w: u32,
    h: u32,
    fps: u32,
    audio: &Path,
    dur: f64,
    start: f64,
    crf: i64,
    preset: &str,
    gpu: Option<&GpuEncoder>,
    qp: i64,
) -> std::io::Result<Child> {
    let acodec = if audio_codec(audio) == "aac" { vec!["copy"] } else { vec!["aac", "-b:a", "384k"] };
    let (video, pix) = video_args(fps, crf, preset, gpu, qp);
    let mut cmd = Command::new("ffmpeg");
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NEW_PROCESS_GROUP);
    cmd.args([
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgb24",
        "-s",
        &format!("{w}x{h}"),
        "-r",
        &fps.to_string(),
        "-i",
        "-",
        "-ss",
        &format!("{start:.3}"),
        "-i",
    ])
    .arg(audio)
    .args([
        "-map",
        "0:v:0",
        "-map",
        "1:a:0",
        "-vf",
        &format!(
            "scale=out_color_matrix=bt709:out_range=tv:flags=accurate_rnd+full_chroma_int,format={pix},setparams=range=tv:colorspace=bt709:color_primaries=bt709:color_trc=bt709"
        ),
    ])
    .args(video)
    .arg("-c:a")
    .args(acodec)
    .args(["-t", &format!("{dur:.3}"), "-movflags", "+faststart"])
    .arg(out)
    .stdin(Stdio::piped());
    cmd.spawn()
}

struct PartFileGuard(PathBuf);

impl Drop for PartFileGuard {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Cut a stretch of `song` as 16-bit stereo WAV (`api.audio`).
pub fn cut_audio_wav(song: &Path, start: f64, dur: f64, out: &Path) -> Result<(f64, f64), String> {
    if let Some(parent) = out.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let start = start.max(0.0);
    let dur = dur.clamp(0.5, 1800.0);
    let mut rate = 48000;
    if dur > 900.0 {
        let mut probe = quiet_command("ffprobe");
        probe.args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"]).arg(song);
        let long_clip = run_with_timeout(probe, Duration::from_secs(30))
            .ok()
            .and_then(|r| String::from_utf8_lossy(&r.stdout).trim().parse::<f64>().ok())
            .map(|total| total - start > 900.0)
            .unwrap_or(true);
        if long_clip {
            rate = 24000;
        }
    }
    let stem = out.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let part = out.with_file_name(format!("{stem}.{}.part.wav", std::process::id()));
    let _guard = PartFileGuard(part.clone());
    let mut cmd = quiet_command("ffmpeg");
    cmd.args([
        "-y",
        "-v",
        "error",
        "-ss",
        &format!("{start:.3}"),
        "-t",
        &format!("{dur:.3}"),
        "-i",
    ])
    .arg(song)
    .args(["-vn", "-ac", "2", "-ar", &rate.to_string(), "-c:a", "pcm_s16le"])
    .arg(&part);
    let output = run_with_timeout(cmd, Duration::from_secs(120)).map_err(|e| {
        if e == "timed out" {
            "cutting the song took too long: is the drive it is on still there?".to_string()
        } else {
            e
        }
    })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let trimmed = stderr.trim();
        let tail = if trimmed.len() > 300 { &trimmed[trimmed.len() - 300..] } else { trimmed };
        return Err(format!("ffmpeg could not cut the song: {tail}"));
    }
    crate::config::replace_retry(&part, out, 20).map_err(|e| e.to_string())?;
    Ok((start, dur))
}
