//! Spectral features and energy sections consumed by the automatic drop finder.
use crate::analyze::{self, FFT, Levels, SR, quantile};
use crate::onsets::percentile;

pub(crate) const BANDS: usize = 128;
pub(crate) type Spectrum = [f32; BANDS];

#[derive(Default)]
pub(crate) struct Music {
    pub loud: Vec<f64>,
    pub bass: Vec<f64>,
    pub sub: Vec<f64>,
    pub air: Vec<f64>,
    pub spec: Vec<Spectrum>,
    pub sections: Vec<(usize, usize)>,
    pub energy: Vec<f32>,
    pub flow: Vec<f32>,
    pub loudness: Vec<f32>,
}

fn center(i: usize) -> f64 {
    30. * (16000_f64 / 30.).powf(i as f64 / (BANDS + 1) as f64)
}
pub(crate) fn melody() -> std::ops::Range<usize> {
    let count = |limit| (1..=BANDS).take_while(|&i| center(i) < limit).count();
    count(250.)..count(4000.)
}

fn a_weight(hz: f64) -> f64 {
    let f = hz.max(1.).powi(2);
    let c = 12194_f64.powi(2);
    (c * f * f / ((f + 20.6_f64.powi(2)) * ((f + 107.7_f64.powi(2)) * (f + 737.9_f64.powi(2))).sqrt() * (f + c))).powi(2)
}

fn filterbank() -> Vec<Vec<(usize, f32)>> {
    let df = SR as f64 / FFT as f64;
    (1..=BANDS)
        .map(|i| {
            let c = center(i);
            let lo = center(i - 1).min(c - df);
            let hi = center(i + 1).max(c + df);
            let mut weights: Vec<_> = ((lo / df).ceil() as usize..(hi / df).ceil() as usize)
                .map(|j| {
                    let f = j as f64 * df;
                    (j, ((f - lo) / (c - lo)).min((hi - f) / (hi - c)).max(0.) as f32)
                })
                .collect();
            let total: f32 = weights.iter().map(|x| x.1).sum();
            for (_, w) in &mut weights {
                *w /= total;
            }
            weights
        })
        .collect()
}

fn normalize(spec: &mut [Spectrum]) {
    let global = percentile(spec.as_flattened(), 0.98);
    let reference: [f64; BANDS] = std::array::from_fn(|i| {
        let band: Vec<_> = spec.iter().map(|r| r[i]).collect();
        0.6 * percentile(&band, 0.98).max(global - 25.) + 0.4 * global
    });
    let mut prev = [0_f64; BANDS];
    let decay = (-1_f64 / (60. * 0.14)).exp();
    for row in spec {
        for i in 0..BANDS {
            let x = ((row[i] as f64 - reference[i] + 40.) / 40.).clamp(0., 1.).powf(1.5);
            prev[i] = x + decay * (prev[i] - x).max(0.);
        }
        *row = std::array::from_fn(|i| if i == 0 || i + 1 == BANDS { prev[i] as f32 } else { (0.2 * prev[i - 1] + 0.6 * prev[i] + 0.2 * prev[i + 1]) as f32 });
    }
}

pub(crate) fn measure(mono: &[f32], trim: bool, percussion: &[f32]) -> Result<(Levels, Music), String> {
    let filters = filterbank();
    let tilt: [f32; BANDS] = std::array::from_fn(|i| (3. * (center(i + 1) / 1000.).log2()) as f32);
    let weights: Vec<_> = (0..=FFT / 2).map(|j| a_weight((j * SR) as f64 / FFT as f64)).collect();
    let mut music = Music::default();
    let mut level = Vec::new();
    let mut bass = Vec::new();
    let levels = analyze::measure(mono, trim, |pw, l, b| {
        level.push(l);
        bass.push(b);
        let db = |lo: usize, hi: usize| {
            let sl = &pw[(lo * FFT).div_ceil(SR)..(hi * FFT).div_ceil(SR)];
            (10. * (sl.iter().sum::<f32>() / sl.len() as f32 + 1e-12).log10()) as f64
        };
        music.loud.push(10. * (pw.iter().zip(&weights).map(|(&x, w)| x as f64 * w).sum::<f64>() + 1e-12).log10());
        music.bass.push(db(45, 160));
        music.sub.push(db(30, 70));
        music.air.push(db(5000, 16000));
        music.spec.push(std::array::from_fn(|i| {
            let energy = filters[i].iter().map(|&(j, w)| pw[j] * w).sum::<f32>();
            10. * (energy + 1e-12).log10() + tilt[i]
        }));
    })?;
    let n = levels.curve.len();
    normalize(&mut music.spec);
    music.spec.truncate(n);
    let l98 = quantile(&level, 0.98);
    let b98 = quantile(&bass, 0.98);
    let perc = gaussian(percussion, 30);
    let p95 = percentile(&perc, 0.95) + 1e-9;
    let energy: Vec<_> = (0..level.len())
        .map(|i| {
            let l = ((level[i] - l98 + 36.) / 36.).clamp(0., 1.) as f32;
            let b = ((bass[i] - b98 + 24.) / 24.).clamp(0., 1.) as f32;
            0.35 * l + 0.30 * b + 0.35 * (perc[i] as f64 / p95).clamp(0., 1.3) as f32
        })
        .collect();
    let slow = gaussian(&energy, 60);
    let lo = percentile(&slow, 0.1);
    let range = (percentile(&slow, 0.98) - lo).max(1e-6);
    let normalize = |x: &f32| ((*x as f64 - lo) / range).clamp(0., 1.) as f32;
    let fast: Vec<_> = gaussian(&energy, 6).iter().map(normalize).collect();
    music.energy = slow.iter().map(normalize).collect();
    music.sections = sections(&fast, &music.energy).into_iter().filter(|&(a, _)| a + 240 < n).map(|(a, b)| (a, b.min(n))).collect();
    music.energy.truncate(n);
    let mut flow = 0_f32;
    music.flow = gaussian(&fast, 15)
        .into_iter()
        .take(n)
        .map(|v| {
            flow += (0.4 + 1.2 * v) / 60.;
            flow
        })
        .collect();
    music.loudness = loudness(&music.loud, n);
    Ok((levels, music))
}

// A-weighted power over 300 ms, relative to the mean of audible frames.
fn loudness(db: &[f64], n: usize) -> Vec<f32> {
    let power: Vec<_> = db.iter().map(|v| 10_f64.powf(v / 10.)).collect();
    let smoothed: Vec<_> = (0..db.len())
        .map(|i| {
            let mean = power[i.saturating_sub(9)..(i + 9).min(db.len())].iter().sum::<f64>() / 18.;
            10. * (mean + 1e-12).log10()
        })
        .collect();
    let threshold = quantile(&smoothed, 0.98) - 40.;
    let mut count = 0;
    let sum = smoothed
        .iter()
        .filter(|&&v| v > threshold)
        .map(|v| {
            count += 1;
            10_f64.powf(v / 10.)
        })
        .sum::<f64>();
    let avg = 10. * (sum / count.max(1) as f64 + 1e-12).log10();
    let raw = smoothed.into_iter().take(n).map(|v| 10_f64.powf((v - avg) / 20.).min(2.) as f32);
    analyze::follow(raw, 60, 0.05, 0.4)
}

fn gaussian(x: &[f32], sigma: usize) -> Vec<f32> {
    let radius = 3 * sigma;
    let kernel: Vec<_> = (0..=2 * radius).map(|i| (-0.5 * ((i as f64 - radius as f64) / sigma as f64).powi(2)).exp()).collect();
    let total: f64 = kernel.iter().sum();
    let period = (2 * x.len() - 2).max(1);
    let padded: Vec<_> = (0..x.len() + 2 * radius)
        .map(|i| {
            let k = i.abs_diff(radius) % period;
            x[k.min(period - k)] as f64
        })
        .collect();
    padded.windows(kernel.len()).map(|w| (w.iter().zip(&kernel).map(|(a, b)| a * b).sum::<f64>() / total) as f32).collect()
}

// Locate the largest jumps over four seconds, then align to the sharpest
// quarter-second edge. Python's energy prefix sums accumulate in float32.
fn sections(fast: &[f32], slow: &[f32]) -> Vec<(usize, usize)> {
    let n = slow.len();
    if n < 480 {
        return vec![];
    }
    let prefix = |x: &[f32]| {
        let mut sum = 0_f32;
        std::iter::once(0.)
            .chain(x.iter().map(|&v| {
                sum += v;
                sum as f64
            }))
            .collect::<Vec<_>>()
    };
    let c = prefix(slow);
    let cf = prefix(fast);
    let mean = |a: usize, b: usize| (c[b] - c[a]) / (b - a).max(1) as f64;
    let jump: Vec<_> = (0..n).map(|i| mean(i, (i + 240).min(n)) - mean(i.saturating_sub(240), i)).collect();
    let fine = |i: usize| cf[(i + 15).min(n)] - 2. * cf[i] + cf[i.saturating_sub(15)];
    let mut cuts = vec![0];
    for (i, &v) in jump.iter().enumerate() {
        if v.abs() <= 0.15 || jump[i.saturating_sub(120)..(i + 121).min(n)].iter().any(|j| j.abs() > v.abs()) {
            continue;
        }
        let a = i.saturating_sub(45);
        let edge = (a..(i + 46).min(n)).fold(a, |best, k| if (fine(k) - fine(best)) * v > 0. { k } else { best });
        if edge > cuts.last().unwrap() + 60 {
            cuts.push(edge);
        }
    }
    cuts.push(n);
    let segments: Vec<_> = cuts
        .windows(2)
        .map(|w| {
            let (a, b) = (w[0], w[1]);
            let avg = slow[a..b].iter().map(|&x| x as f64).sum::<f64>() / (b - a) as f64;
            (a, b, avg)
        })
        .collect();
    let threshold = segments.iter().map(|s| s.2 - 0.15).fold(0.6, f64::max);
    let mut out: Vec<(usize, usize)> = vec![];
    for (a, b, avg) in segments.into_iter().skip(1) {
        if avg < threshold {
            continue;
        }
        if let Some(last) = out.last_mut()
            && a - last.1 < 180
        {
            last.1 = b;
        } else {
            out.push((a, b));
        }
    }
    out.retain(|&(a, b)| b - a >= 480);
    out
}
