//! The 60 Hz level curve and trim boundary used by the drop editor.
use crate::config;
use crate::encode;
use realfft::RealFftPlanner;
use sha1::{Digest, Sha1};
use std::{path::Path, time::Duration};

pub const RATE: usize = 60;
pub(crate) const SR: usize = 48000;
pub(crate) const HOP: usize = SR / RATE;
pub(crate) const FFT: usize = 4096;

/// Millisecond display time. Keep the source tick for later frame projection.
pub(crate) fn tick_seconds(tick: usize) -> f64 {
    (tick as f64 * 1000. / RATE as f64).round() / 1000.
}

fn decode_bytes(path: &Path) -> Result<Vec<u8>, String> {
    let mut cmd = encode::quiet_command("ffmpeg");
    cmd.args(["-v", "error", "-i"]).arg(path).args(["-vn", "-ac", "2", "-ar", "48000", "-f", "f32le", "-"]);
    let out = encode::run_with_timeout(cmd, Duration::from_secs(300))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    if out.stdout.is_empty() || out.stdout.len() % 8 != 0 {
        return Err("expected stereo PCM samples".into());
    }
    Ok(out.stdout)
}

fn stereo(p: &[u8]) -> [f32; 2] {
    [f32::from_le_bytes(p[..4].try_into().unwrap()), f32::from_le_bytes(p[4..].try_into().unwrap())]
}

pub fn decode_stereo(path: &Path) -> Result<Vec<[f32; 2]>, String> {
    Ok(decode_bytes(path)?.chunks_exact(8).map(stereo).collect())
}

pub(crate) fn mono([l, r]: [f32; 2]) -> f32 {
    (l + r) * 0.5
}

pub fn decode_mono(path: &Path) -> Result<Vec<f32>, String> {
    Ok(decode_bytes(path)?.chunks_exact(8).map(|p| mono(stereo(p))).collect())
}

pub struct Levels {
    pub curve: Vec<f32>,
    pub bass: Vec<f32>,
    pub mid: Vec<f32>,
    pub high: Vec<f32>,
}

impl Levels {
    pub fn last_ms(&self) -> i64 {
        (2000 * (self.curve.len() as i64 - 2 * RATE as i64) - 1001).div_euclid(2 * RATE as i64)
    }
}

/// Drop edits are separate CLI processes. Reuse the trim boundary for the same
/// recording and settings, as the Python editor reuses its analysis cache.
pub fn last_start_ms(root: &Path, song: &Path, trim: bool) -> Result<i64, String> {
    let cache = cache_path(root, song, trim, "last")?;
    if let Ok(data) = std::fs::read(&cache)
        && let Ok(ms) = serde_json::from_slice::<i64>(&data)
    {
        return Ok(ms);
    }
    let mono = decode_mono(song)?;
    let ms = levels(&mono, trim)?.last_ms();
    let _ = config::write_atomic(&cache, ms.to_string().as_bytes());
    Ok(ms)
}

pub(crate) fn cache_path(root: &Path, song: &Path, trim: bool, kind: &str) -> Result<std::path::PathBuf, String> {
    let (bytes, _, stamp) = config::stat_key(song).map_err(|e| e.to_string())?;
    let source = format!("v1|{}|{bytes}|{stamp}|{trim}", config::real_path(song).display());
    let key = Sha1::digest(source.as_bytes());
    Ok(root.join(".cache/analysis-rs").join(format!("{kind}-{key:x}.json")))
}

/// Frame zero is centered on sample zero. Samples outside the recording are silent.
pub(crate) fn stft<const FFT: usize>(mono: &[f32], hop: usize, count: usize, mut visit: impl FnMut(&[realfft::num_complex::Complex32])) -> Result<(), String> {
    if mono.is_empty() || mono.iter().any(|x| !x.is_finite()) {
        return Err("analysis needs finite PCM samples".into());
    }
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(FFT);
    let mut frame = fft.make_input_vec();
    let mut spectrum = fft.make_output_vec();
    let mut scratch = fft.make_scratch_vec();
    let window: Vec<_> = (0..FFT).map(|i| (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / (FFT - 1) as f64).cos()) as f32).collect();
    for center in (0..count).map(|i| i * hop) {
        for (i, sample) in frame.iter_mut().enumerate() {
            *sample = mono.get((center + i).wrapping_sub(FFT / 2)).copied().unwrap_or(0.) * window[i];
        }
        fft.process_with_scratch(&mut frame, &mut spectrum, &mut scratch).map_err(|e| e.to_string())?;
        visit(&spectrum);
    }
    Ok(())
}

pub fn levels(mono: &[f32], trim: bool) -> Result<Levels, String> {
    measure(mono, trim, |_, _, _| {})
}

/// Collect extra spectrum features for a timeline in the same pass as the editor levels.
pub(crate) fn measure(mono: &[f32], trim: bool, mut visit: impl FnMut(&[f32], f64, f64)) -> Result<Levels, String> {
    let bands = [(30, 16000), (30, 150), (250, 2000), (4000, 16000)].map(|(lo, hi)| (lo * FFT).div_ceil(SR)..(hi * FFT).div_ceil(SR));
    let mut curves: [Vec<f64>; 4] = std::array::from_fn(|_| Vec::with_capacity(mono.len().div_ceil(HOP)));
    let mut power = vec![0.; FFT / 2 + 1];
    stft::<FFT>(mono, HOP, mono.len().div_ceil(HOP), |spectrum| {
        for (p, z) in power.iter_mut().zip(spectrum) {
            *p = z.norm_sqr();
        }
        for (db, band) in curves.iter_mut().zip(&bands) {
            let avg = power[band.clone()].iter().map(|&x| x as f64).sum::<f64>() / band.len() as f64;
            db.push(10.0 * (avg + 1e-12).log10());
        }
        visit(&power, *curves[0].last().unwrap(), *curves[1].last().unwrap());
    })?;
    let references = curves.each_ref().map(|db| percentile98(db));
    let n = if trim { curves[0].iter().rposition(|d| *d > references[0] - 50.).map_or(curves[0].len(), |i| i + 2 * RATE) } else { curves[0].len() };
    let [broad, bass, mid, high] = curves;
    Ok(Levels {
        curve: envelope(&broad, n, references[0], 36., 0.020, 0.30),
        bass: envelope(&bass, n, references[1], 24., 0.010, 0.20),
        mid: envelope(&mid, n, references[2], 30., 0.020, 0.25),
        high: envelope(&high, n, references[3], 30., 0.010, 0.18),
    })
}

fn percentile98(db: &[f64]) -> f64 {
    quantile(db, 0.98)
}

pub(crate) fn quantile(db: &[f64], q: f64) -> f64 {
    let mut sorted = db.to_vec();
    let pos = (sorted.len() - 1) as f64 * q;
    let (lower, hi, _) = sorted.select_nth_unstable_by(pos.ceil() as usize, f64::total_cmp);
    if pos.fract() == 0. {
        return *hi;
    }
    let lo = lower.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    lo + pos.fract() * (*hi - lo)
}

fn envelope(db: &[f64], n: usize, reference: f64, range: f64, rise: f64, fall: f64) -> Vec<f32> {
    let values = db.iter().take(n).map(|d| ((d - reference + range) / range).clamp(0., 1.) as f32);
    follow(values, RATE, rise, fall)
}

pub(crate) fn follow(values: impl Iterator<Item = f32>, fps: usize, rise: f64, fall: f64) -> Vec<f32> {
    let attack = 1.0 - (-1.0 / (fps as f64 * rise)).exp();
    let release = 1.0 - (-1.0 / (fps as f64 * fall)).exp();
    let mut previous = None;
    values
        .map(|raw| {
            let prev = previous.unwrap_or(raw);
            let delta = raw - prev;
            let next = (prev as f64 + delta as f64 * if delta > 0. { attack } else { release }) as f32;
            previous = Some(next);
            next
        })
        .collect()
}
