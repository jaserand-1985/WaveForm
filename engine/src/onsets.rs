//! Short-window onsets and drum candidates for the automatic drop finder (stviz/analyze.py).
use crate::analyze::stft;
use crate::analyze::{HOP, SR};

#[derive(serde::Serialize)]
pub struct Onsets {
    /// Rows of tick, strength, punch and low-band strength at 60 Hz.
    pub drums: Vec<[f32; 4]>,
    /// High-band onset ticks and normalized amplitudes used for hit impulses.
    pub high: Vec<(usize, f32)>,
    #[serde(skip)]
    pub(crate) percussion: Vec<f32>,
}

pub(crate) fn percentile(values: &[f32], q: f64) -> f64 {
    let mut sorted = values.to_vec();
    let pos = (sorted.len() - 1) as f64 * q;
    let (lower, value, _) = sorted.select_nth_unstable_by(pos.ceil() as usize, f32::total_cmp);
    let hi = *value as f64;
    if pos.fract() == 0. {
        return hi;
    }
    let lo = lower.iter().copied().fold(f32::NEG_INFINITY, f32::max) as f64;
    lo + pos.fract() * (hi - lo)
}

fn peaks(flux: &[f32]) -> Vec<usize> {
    let floor = percentile(flux, 0.99) * 0.08;
    let mut sums = vec![0.];
    for &x in flux {
        sums.push(sums.last().unwrap() + f64::from(x));
    }
    let mut selected = Vec::new();
    for (tick, &value) in flux.iter().enumerate() {
        let a = tick.saturating_sub(30);
        let b = (tick + 31).min(flux.len());
        let threshold = 1.4 * (sums[b] - sums[a]) / (b - a) as f64 + floor;
        let neighbors = &flux[tick.saturating_sub(6)..(tick + 7).min(flux.len())];
        if f64::from(value) > threshold && neighbors.iter().all(|v| *v <= value) && selected.last().is_none_or(|prev| tick - prev >= 6) {
            selected.push(tick);
        }
    }
    selected
}

pub fn detect(mono: &[f32]) -> Result<Onsets, String> {
    const FFT: usize = 2048;
    let bins = FFT / 2 + 1;
    let ticks = mono.len().div_ceil(HOP);
    let mut magnitude = Vec::with_capacity(ticks * bins);
    stft::<FFT>(mono, HOP, ticks, |spectrum| magnitude.extend(spectrum.iter().map(|c| c.norm())))?;
    let scale = (100. / (percentile(&magnitude, 0.999) + 1e-9)) as f32;
    let bands = [(30, 150), (200, 2000), (2000, 10000)].map(|(lo, hi)| (lo * FFT).div_ceil(SR)..(hi * FFT).div_ceil(SR));
    let mut low = vec![0.; ticks];
    let mut snare = vec![0.; ticks];
    let mut high = vec![0.; ticks];
    let mut db = Vec::with_capacity(ticks);
    let mut prev = vec![0.; bins];
    for (i, row) in magnitude.chunks_exact(bins).enumerate() {
        let bass = &row[bands[0].clone()];
        db.push(10. * (bass.iter().map(|x| x * x).sum::<f32>() / bass.len() as f32 + 1e-12).log10());
        let flux = bands.each_ref().map(|band| {
            let mut sum = 0.;
            for k in band.clone() {
                let log = (row[k] * scale).ln_1p();
                if i > 0 {
                    sum += (log - prev[k]).max(0.);
                }
                prev[k] = log;
            }
            sum
        });
        low[i] = flux[0] / bands[0].len() as f32;
        high[i] = flux[2];
        snare[i] = ((flux[1] / bands[1].len() as f32) * (flux[2] / bands[2].len() as f32)).sqrt();
    }
    let mut events = Vec::new();
    for (flux, kick) in [(&low, true), (&snare, false)] {
        let pk = peaks(flux);
        if pk.is_empty() {
            continue;
        }
        let reference = percentile(&pk.iter().map(|&i| flux[i]).collect::<Vec<_>>(), 0.9).max(if kick { 0.70 } else { 0.45 });
        for j in pk {
            let strength = (f64::from(flux[j]) / reference).min(1.5) as f32;
            let punch = if kick {
                let top = db[j..(j + 4).min(ticks)].iter().copied().fold(f32::NEG_INFINITY, f32::max);
                let bottom = db[j.saturating_sub(4)..j.saturating_sub(1).max(1)].iter().copied().fold(f32::INFINITY, f32::min);
                (top - bottom - 4.) / 8.
            } else {
                (flux[j] - 0.30) / 0.35
            };
            events.push([j as f32, strength, punch.clamp(0., 1.), if kick { strength } else { 0. }]);
        }
    }
    events.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let mut drums: Vec<[f32; 4]> = Vec::new();
    for e in events {
        if let Some(prev) = drums.last_mut()
            && e[0] - prev[0] < 7.
        {
            if e[0] - prev[0] > 3. && e[1] > prev[1] {
                prev[0] = e[0];
            }
            for c in 1..4 {
                prev[c] = prev[c].max(e[c]);
            }
        } else {
            drums.push(e);
        }
    }
    let lo = percentile(&low, 0.99) + 1e-9 / bands[0].len() as f64;
    let hi = percentile(&high, 0.99) + 1e-9;
    let percussion = low.iter().zip(&high).map(|(&l, &h)| (l as f64 / lo) as f32 + (h as f64 / hi) as f32).collect();
    let pk = peaks(&high);
    let high = if pk.is_empty() {
        Vec::new()
    } else {
        let reference = percentile(&pk.iter().map(|&i| high[i]).collect::<Vec<_>>(), 0.9) + 1e-9;
        pk.into_iter().map(|i| (i, (f64::from(high[i]) / reference).clamp(0., 1.).powf(1.5) as f32)).collect()
    };
    Ok(Onsets { drums, high, percussion })
}
