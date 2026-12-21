//! Estimate the steady beat grid from the drop finder's drum candidates.
use rayon::prelude::*;
use std::f64::consts::TAU;

fn coherence(hits: &[(f64, f64)], period: f64) -> (f64, f64) {
    let mut real = 0.;
    let mut imag = 0.;
    for &(time, weight) in hits {
        let (sin, cos) = (2. * TAU * time / period).sin_cos();
        real += weight * cos;
        imag += weight * sin;
    }
    (real, imag)
}

fn scan(hits: &[(f64, f64)], start: f64, spacing: f64, count: usize) -> (f64, f64) {
    // Keep the earliest period on a tie, as in numpy.argmax.
    let scores: Vec<_> = (0..count)
        .into_par_iter()
        .map(|i| {
            let period = start + i as f64 * spacing;
            let (re, im) = coherence(hits, period);
            (period, re.hypot(im))
        })
        .collect();
    scores.into_iter().reduce(|a, b| if b.1 > a.1 { b } else { a }).unwrap()
}

/// Period, phase and step in seconds. On ambiguous tracks either eighth can carry the beat.
pub fn beat_grid(drums: &[[f32; 4]], fps: u32, period: Option<f64>) -> Option<[f64; 3]> {
    if fps == 0 {
        return None;
    }
    let strong: Vec<_> = drums.iter().filter(|row| row[1] >= 0.6).map(|r| ((r[0] / fps as f32) as f64, r[1].min(1.5) as f64)).collect();
    if strong.len() < 40 {
        return None;
    }
    let period = match period {
        Some(p) if p > 0. && p.is_finite() => p,
        Some(_) => return None,
        None => {
            let (coarse, _) = scan(&strong, 0.30, 0.00005, 9000);
            let (fine, score) = scan(&strong, coarse - 0.0001, 0.000005, 40);
            if score < 0.35 * strong.iter().map(|x| x.1).sum::<f64>() {
                return None;
            }
            let bpm = 60. / fine;
            let rounded = (bpm * 2.).round_ties_even() / 2.;
            if (bpm - rounded).abs() < 0.04 { 60. / rounded } else { fine }
        }
    };
    let (real, imag) = coherence(&strong, period);
    let half = period / 2.;
    let phase = (imag.atan2(real) / TAU).rem_euclid(1.) * half;
    let votes = [phase, phase + half].map(|phase| {
        drums
            .iter()
            .filter(|r| r[1] >= 0.7)
            .filter(|r| {
                let t = (r[0] / fps as f32) as f64;
                ((t - phase + half).rem_euclid(period) - half).abs() < 0.05
            })
            .map(|r| r[1].powi(3) as f64)
            .sum::<f64>()
    });
    let step = if votes[0].max(votes[1]) >= 1.5 * votes[0].min(votes[1]) { period } else { half };
    Some([period, (if votes[0] >= votes[1] { phase } else { phase + half }).rem_euclid(step), step])
}
