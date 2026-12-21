//! Picture hits for editor snapping. Detect at 240 Hz before projecting onto 60 Hz ticks.
use crate::analyze::{SR, quantile, stft};
use crate::onsets::percentile;
use realfft::RealFftPlanner;
use std::collections::BTreeMap;

const HOP: usize = SR / 240;

fn percussion(mono: &[f32], n: usize) -> Result<Vec<f32>, String> {
    const FFT: usize = 1024;
    let edges = (0..=44).map(|i| (150. * (16000_f64 / 150.).powf(i as f64 / 44.) * FFT as f64 / SR as f64).ceil() as usize).collect::<Vec<_>>();
    let bands: Vec<_> = edges.windows(2).filter(|w| w[1] > w[0]).map(|w| w[0]..w[1]).collect();
    let mut curves = vec![Vec::with_capacity(n); bands.len()];
    stft::<FFT>(mono, HOP, n, |bins| {
        for (curve, r) in curves.iter_mut().zip(&bands) {
            curve.push(bins[r.clone()].iter().map(|z| z.norm_sqr()).sum::<f32>() / r.len() as f32);
        }
    })?;
    for curve in &mut curves {
        let floor = percentile(curve, 0.99) * 10_f64.powf(-4.5) + 1e-20;
        for x in curve {
            *x = (10. * (*x as f64 + floor).log10()) as f32;
        }
    }
    let mut out = vec![0.; n];
    let mut changes = vec![0.; bands.len()];
    for (k, value) in out.iter_mut().enumerate().skip(3) {
        for (d, c) in changes.iter_mut().zip(&curves) {
            *d = (c[k] - c[k - 2].min(c[k - 3])).max(0.);
        }
        *value = percentile(&changes, 0.5) as f32;
    }
    Ok(out)
}

pub(crate) fn ease(t: f64) -> f64 {
    let u = t.clamp(0., 1.);
    u * u * (3. - 2. * u)
}

// Share one long transform between the bass and punch filters. The soft
// band edges avoid introducing a transient just before the actual kick.
fn low_curves(mono: &[f32], n: usize) -> Result<(Vec<f32>, Vec<f32>), String> {
    let size = mono.len().next_power_of_two();
    let mut planner = RealFftPlanner::<f32>::new();
    let forward = planner.plan_fft_forward(size);
    let inverse = planner.plan_fft_inverse(size);
    let mut samples = forward.make_input_vec();
    samples[..mono.len()].copy_from_slice(mono);
    let mut spectrum = forward.make_output_vec();
    forward.process(&mut samples, &mut spectrum).map_err(|e| e.to_string())?;
    let mut filtered = inverse.make_input_vec();
    let mut db = |lo: f64, hi: f64, width: f64, half: usize| -> Result<Vec<f64>, String> {
        filtered.fill(Default::default());
        for (i, y) in filtered.iter_mut().enumerate().take((hi * size as f64 / SR as f64).ceil() as usize) {
            let hz = i as f64 * SR as f64 / size as f64;
            *y = spectrum[i] * (ease((hz - lo) / 30.) * ease((hi - hz) / width) / size as f64) as f32;
        }
        inverse.process(&mut filtered, &mut samples).map_err(|e| e.to_string())?;
        let mut energy: Vec<f64> = (0..n)
            .map(|k| {
                let slice = &samples[(k * HOP).saturating_sub(half)..(k * HOP + half).min(mono.len())];
                slice.iter().map(|&x| (x as f64).powi(2)).sum::<f64>() / slice.len() as f64
            })
            .collect();
        let floor = quantile(&energy, 0.99) * 1e-4 + 1e-20;
        for e in &mut energy {
            *e = 10. * (*e + floor).log10();
        }
        Ok(energy)
    };
    let bass = db(18., 230., 110., SR / 100)?;
    let punch = db(90., 250., 100., SR / 200)?;
    let mut rise = Vec::with_capacity(n);
    for i in 0..n {
        let recent = (1..=7).map(|k| bass[i.saturating_sub(k)]).fold(f64::INFINITY, f64::min);
        let prior: [f64; 20] = std::array::from_fn(|k| bass[i.saturating_sub(10 + k)]);
        rise.push((bass[i] - recent.max(quantile(&prior, 0.5))).max(0.) as f32);
    }
    Ok((rise, punch.into_iter().map(|x| x as f32).collect()))
}

fn maxima(x: &[f32]) -> impl Iterator<Item = usize> + '_ {
    (0..x.len()).filter(|&k| x[k] > 0. && x[k.saturating_sub(12)..(k + 13).min(x.len())].iter().all(|&y| y <= x[k]))
}

/// Fine tick, strength, punch, kick, attack and decay, as in analyze._hits.
pub fn detect(mono: &[f32]) -> Result<Vec<[f32; 6]>, String> {
    let n = mono.len() / HOP;
    if n == 0 {
        return Ok(Vec::new());
    }
    let perc = percussion(mono, n)?;
    let (rise, punch) = low_curves(mono, n)?;
    let mut events = BTreeMap::new();
    for k in maxima(&perc) {
        let x = (perc[k] - 3.) / 1.6;
        if x > 0. {
            events.insert(k, [(0.4 + 0.5 * x).min(1.5), x.min(1.), 0.]);
        }
    }
    let clicks: Vec<_> = events.keys().copied().collect();
    for k in maxima(&rise) {
        let x = (rise[k] - 6.) / 7.;
        if x <= 0. {
            continue;
        }
        let strength = (0.4 + 0.5 * x).min(1.5);
        let mut on = k;
        while on > k.saturating_sub(8) && rise[on - 1] >= 0.5 * rise[k] {
            on -= 1;
        }
        on += 1;
        let j = clicks.partition_point(|&b| b < on);
        let nearest = clicks[j.saturating_sub(1)..(j + 1).min(clicks.len())].iter().copied().min_by_key(|b| b.abs_diff(on));
        if let Some(b) = nearest.filter(|b| b.abs_diff(on) <= 9) {
            let e = events.get_mut(&b).unwrap();
            *e = [e[0].max(strength), e[1].max(x.min(1.)), strength];
        } else {
            events.insert(on, [strength, x.min(1.), strength]);
        }
    }
    let mut out: Vec<[f32; 6]> = Vec::new();
    for (k, [s, mut pu, mut lo]) in events {
        if let Some(prev) = out.last()
            && k - (prev[0] as usize) < 14
        {
            if s <= prev[1] {
                continue;
            }
            pu = pu.max(prev[2]);
            lo = lo.max(prev[3]);
            out.pop();
        }
        let top = if k < n { punch[k..(k + 10).min(n)].iter().copied().fold(f32::NEG_INFINITY, f32::max) } else { 0. };
        let before = punch[k.saturating_sub(6)..k.max(1)].iter().copied().fold(f32::INFINITY, f32::min);
        let decay = if k + 29 < n { (top - percentile(&punch[k + 29..(k + 53).min(n)], 0.5) as f32).max(0.) } else { 0. };
        out.push([k as f32, s, pu, lo, (top - before).max(0.), decay]);
    }
    Ok(out)
}
