//! Badge-only motion. Recover quieter copies of known kicks without changing the hit table.
use crate::analyze::{HOP, RATE, SR, follow, mono, quantile};
use crate::hits::ease;
use crate::projection::{EXACT, ExactEvent, FINE, Frames, Track, frame_at};
use crate::rings::{HitTable, Row, Style};
use realfft::RealFftPlanner;

pub(crate) struct Punch {
    wave: Vec<f64>,
    db: Vec<f64>,
    low: Vec<f64>,
}

fn power_db(x: &[f64]) -> Vec<f64> {
    (0..x.len())
        .step_by(5)
        .map(|i| {
            let power = x[i.saturating_sub(6)..(i + 6).min(x.len())].iter().map(|v| v * v).sum::<f64>() / 12.;
            10. * (power + 1e-14).log10()
        })
        .collect()
}

impl Punch {
    fn new(track: &Track) -> Result<Self, String> {
        const RATE_HZ: usize = FINE * 5;
        const STEP: usize = SR / RATE_HZ;
        let n = track.analysis.levels.curve.len() * HOP;
        let sample = |i: usize| track.pcm.get(i).copied().map_or(0., mono) as f64;
        // Center a 96-sample box average before decimating by 40.
        let mut sum = (0..48).map(sample).sum::<f64>();
        let mut low = Vec::with_capacity(n / STEP);
        let mut block = 0_f32;
        for i in 0..n {
            if i < track.pcm.len() {
                block += (sum / 96.) as f32;
            }
            if (i + 1) % STEP == 0 {
                low.push((block / STEP as f32) as f64);
                block = 0.;
            }
            sum += sample(i + 48) - sample(i.wrapping_sub(48));
        }
        let size = low.len().next_power_of_two();
        let mut fft = RealFftPlanner::<f64>::new();
        let forward = fft.plan_fft_forward(size);
        let mut wave = forward.make_input_vec();
        wave[..low.len()].copy_from_slice(&low);
        let mut bins = forward.make_output_vec();
        forward.process(&mut wave, &mut bins).map_err(|e| e.to_string())?;
        for (i, b) in bins.iter_mut().enumerate() {
            let hz = (i * RATE_HZ) as f64 / size as f64;
            *b *= ease((hz - 90.) / 30.) * ease((250. - hz) / 100.) / size as f64;
        }
        fft.plan_fft_inverse(size).process(&mut bins, &mut wave).map_err(|e| e.to_string())?;
        wave.truncate(low.len());
        Ok(Self { db: power_db(&wave), low: power_db(&low), wave })
    }

    fn transient(&self, tick: usize) -> f64 {
        let peak = |x: &[f64]| x[tick.saturating_sub(2).min(x.len() - 1)..(tick + 14).min(x.len())].iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let late = |x: &[f64]| -> [f64; 19] { std::array::from_fn(|i| x[(tick + 25 + i).min(x.len() - 1)]) };
        let tail = late(&self.low);
        let mean = tail.iter().sum::<f64>() / 19.;
        let std = (tail.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / 19.).sqrt();
        let (top, body) = (peak(&self.low), peak(&self.db));
        let fall = top - quantile(&tail, 0.5);
        let held = ((2.2 - fall) / 1.2).clamp(0., 1.) * ((1.2 - std) / 0.5).clamp(0., 1.);
        let bite = ((body - top + 20.) / 6.).clamp(0., 1.) * ((body - quantile(&late(&self.db), 0.5) - 4.) / 3.).clamp(0., 1.);
        1. - held * (1. - bite)
    }

    fn template(&self, start: usize) -> [f64; 144] {
        let wave = &self.wave[start..start + 144];
        let norm = wave.iter().map(|x| x * x).sum::<f64>().sqrt().max(1e-9);
        std::array::from_fn(|i| wave[i] / norm)
    }

    fn recover(&self, known: &[(usize, f64)], bass: &[f32]) -> Vec<(usize, f32)> {
        if known.iter().filter(|k| k.1 >= 0.60).count() < 2 {
            return vec![];
        }
        let db = &self.db;
        let floor = quantile(db, 0.98) - 9.;
        let mut refs = vec![];
        let mut previous = None;
        let mut missing = vec![];
        for peak in 16..db.len().saturating_sub(33) {
            let v = db[peak];
            if v <= floor || db[peak - 14..=peak + 14].iter().any(|&x| x > v) {
                continue;
            }
            let rise = v - quantile(&db[peak - 15..peak - 6], 0.5);
            let fall = v - quantile(&db[peak + 15..peak + 34], 0.5);
            if rise < 9. || fall < 6. {
                continue;
            }
            let tick = peak - 4;
            let at = known.partition_point(|k| k.0 < tick);
            let l = at.saturating_sub(1);
            let r = at.min(known.len() - 1);
            let j = if tick.abs_diff(known[l].0) < tick.abs_diff(known[r].0) { l } else { r };
            let gap = tick.abs_diff(known[j].0) as f64 / FINE as f64;
            if gap <= 0.04 && known[j].1 >= 0.6 && rise >= 11. && fall >= 9. && v >= floor + 4. && previous != Some(j) {
                refs.push(peak);
                previous = Some(j);
            }
            if gap >= 0.06 && bass[frame_at(tick, FINE, RATE).min(bass.len() - 1)] >= 0.45 {
                missing.push(peak);
            }
        }
        if refs.len() < 2 || missing.is_empty() {
            return vec![];
        }
        if refs.len() > 24 {
            refs = (0..24).map(|i| refs[i * (refs.len() - 1) / 23]).collect();
        }
        let templates: Vec<_> = refs.iter().map(|&p| self.template(p * 5 - 48)).collect();
        let reference = quantile(&refs.iter().map(|&p| db[p]).collect::<Vec<_>>(), 0.5);
        let mut recovered = vec![];
        for p in missing {
            let mut best = vec![f64::NEG_INFINITY; templates.len()];
            for start in p * 5 - 64..=p * 5 - 32 {
                let shape = self.template(start);
                for (score, t) in best.iter_mut().zip(&templates) {
                    *score = score.max(shape.iter().zip(t).map(|(x, y)| x * y).sum());
                }
            }
            // Two distinct reference attacks must support the match.
            best.sort_unstable_by(|a, b| b.total_cmp(a));
            if best[1] >= 0.78 {
                let rel = ((db[p] - reference + 10.) / 10.).clamp(0., 1.);
                recovered.push((p - 4, ((0.43 + 0.41 * rel) * best[1]) as f32));
            }
        }
        recovered
    }
}

#[derive(serde::Serialize)]
pub struct Motion {
    pub motion: Vec<f32>,
    pub weights: Vec<f32>,
}

impl Track {
    pub fn badge(&self, f: &Frames, source: &[ExactEvent], rows: &[Row]) -> Result<Motion, String> {
        let mut weights = vec![0.; f.n];
        let mut known = vec![];
        for row in rows.iter().filter(|r| r[5] > 0.) {
            let i = row[0] as usize;
            if i >= f.n {
                return Err("badge hit beyond video duration".into());
            }
            let j = f.hits.partition_point(|h| h[0] <= row[0]);
            let tick = if j > 0 && f.hits[j - 1][0] == row[0] { f.ticks[j - 1] } else { (i as f64 * FINE as f64 / f.fps as f64).round_ties_even() as usize };
            weights[i] = row[5];
            known.push((tick, row[5] as f64, i));
        }
        if !known.is_empty() && f.n >= f.fps {
            let punch = self.punch.get_or_init(|| Punch::new(self)).as_ref().map_err(Clone::clone)?;
            let end = self.analysis.levels.bass.len() as f64 / RATE as f64;
            let mut attacks = Vec::new();
            for (j, &(tick, mut w, i)) in known.iter().enumerate() {
                let t = tick as f64 / FINE as f64;
                let next = known.get(j + 1).map_or(end, |k| k.0 as f64 / FINE as f64);
                let main = source.iter().any(|e| e.main && (t - e.start as f64 / EXACT as f64).abs() <= 0.05 + 1e-9);
                if next - t >= 0.18 && !main {
                    w *= punch.transient(tick);
                }
                weights[i] = w as f32;
                attacks.push((tick, w));
            }
            attacks.sort_by_key(|x| x.0);
            for (tick, w) in punch.recover(&attacks, &self.analysis.levels.bass) {
                if let Some(v) = weights.get_mut(frame_at(tick, FINE, f.fps)) {
                    *v = w;
                }
            }
        }
        let motion = pulses(&f.scalars.bass, &weights, f.fps);
        Ok(Motion { motion, weights })
    }
}

fn pulses(bass: &[f32], weights: &[f32], fps: usize) -> Vec<f32> {
    let mut motion = follow(bass.iter().copied(), fps, 0.080, 0.090);
    for v in &mut motion {
        *v *= 0.025;
    }
    let attacks: Vec<_> = (0..weights.len()).filter(|&i| weights[i] > 0.).collect();
    for (j, &i) in attacks.iter().enumerate() {
        let stop = attacks.get(j + 1).copied().unwrap_or(weights.len());
        let end = ((0.18 * fps as f64).round_ties_even() as usize).min((stop - i - 1).max(1));
        let peak = usize::from(fps >= 50 && end >= 3);
        if peak > 0 {
            motion[i] += 0.055 * 0.60 * weights[i];
        }
        for k in peak..end {
            let t = (k - peak) as f64 / (end - peak) as f64;
            motion[i + k] += 0.055 * weights[i] * (1. - ease(t)) as f32;
        }
    }
    motion
}

impl Motion {
    fn dip(&self, table: &HitTable, i: usize, fps: usize) -> f32 {
        let k = table.rows.partition_point(|r| r[0] <= i as f32);
        for row in table.rows[k..].iter().take(6) {
            let j = row[0] as usize;
            let lead = (j - i) as f64 / fps as f64;
            if lead > 0.07 {
                break;
            }
            if row[5] > 0. {
                if row[7] <= 0.5 || self.weights[(j + 1).saturating_sub(fps / 4)..j].iter().any(|&v| v > 0.) {
                    break;
                }
                return self.weights[j] * ease(1. - lead / 0.07) as f32;
            }
        }
        0.
    }

    /// The disc radius for one scene frame, including the pre-kick contraction.
    pub fn radius(&self, f: &Frames, table: &HitTable, style: Style, i: usize, rest: f32, pulse: f32) -> f32 {
        let loud = ease((f.scalars.energy[i] as f64 - 0.45) / 0.2).max(ease((f.scalars.drop[i] as f64 - 0.6) / 0.35)) as f32;
        let quiet = 0.045 * f.scalars.bass[i] + 0.035 * table.at(i).zoom;
        let swell = quiet + loud * (self.motion[i] - quiet) - 0.035 * 0.15 * loud * self.dip(table, i, f.fps);
        rest * (1. + pulse * swell * (0.25 + 0.75 * f.scene_at(i, style)[3]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn close_attacks_leave_room_for_a_weaker_hit_and_the_last_frame() {
        let weights = [1., 0., 0., 0., 0.25, 0., 0.5];
        let high = pulses(&[0.; 7], &weights, 60);
        assert!(high[1] > high[0]);
        assert_eq!(high[3], 0.);
        assert_eq!(high[4], 0.055 * 0.25);
        assert_eq!(high[5], 0.);
        assert_eq!(high[6], 0.055 * 0.5);
        let draft = pulses(&[0.; 7], &weights, 30);
        assert!(draft[0] > draft[1]);
    }
}
