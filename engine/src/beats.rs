//! Estimate the steady beat grid and, where tempo moves, local beat windows.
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

fn scan(hits: &[(f64, f64)], start: f64, stop: f64, spacing: f64) -> (f64, f64) {
    // Match numpy.arange's exclusive end and the first maximum in numpy.argmax.
    let count = ((stop - start) / spacing).ceil() as usize;
    let stride = (start + spacing) - start;
    let score = |i| {
        let period = start + i as f64 * stride;
        let (re, im) = coherence(hits, period);
        (period, re.hypot(im))
    };
    let best = |a: (f64, f64), b: (f64, f64)| if b.1 > a.1 || (a.1 == b.1 && b.0 < a.0) { b } else { a };
    if count > 1000 { (0..count).into_par_iter().map(score).reduce_with(best).unwrap() } else { (0..count).map(score).reduce(best).unwrap() }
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
            let (coarse, _) = scan(&strong, 0.30, 0.75, 0.00005);
            let (fine, score) = scan(&strong, coarse - 0.0001, coarse + 0.0001, 0.000005);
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
    Some(choose_phase(drums, fps, period, phase, None))
}

type Grid = [f64; 3];

fn choose_phase(drums: &[[f32; 4]], fps: u32, period: f64, phase: f64, global: Option<Grid>) -> Grid {
    let half = period / 2.;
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
    let full = global.map_or_else(|| votes[0].max(votes[1]) >= 1.5 * votes[0].min(votes[1]), |[p, _, step]| step > 0.75 * p);
    let step = if full { period } else { half };
    [period, (if votes[0] >= votes[1] { phase } else { phase + half }).rem_euclid(step), step]
}

const HALF_WINDOW: f64 = 6.;
const STRIDE: f64 = 4.;

#[derive(serde::Serialize)]
pub struct BeatMap {
    pub grid: Option<Grid>,
    start: f64,
    pieces: Vec<Option<Grid>>,
}

impl BeatMap {
    /// Signed distance from the nearest beat. A sparse window has no beat,
    /// even when another part of a changing song has a clear tempo.
    pub fn offset(&self, seconds: f64) -> Option<f64> {
        let [_, phase, step] = self.near(seconds)?;
        Some((seconds - phase + step / 2.).rem_euclid(step) - step / 2.)
    }

    fn near(&self, seconds: f64) -> Option<Grid> {
        if self.pieces.is_empty() {
            return self.grid;
        }
        let i = ((seconds - self.start) / STRIDE).round_ties_even() as usize;
        self.pieces[i.min(self.pieces.len() - 1)]
    }

    /// The beats a metronome swings to, from `lead` seconds before a song of so many seconds, which it counts in, to past its
    /// end. Of quick ones it takes every second one. Where the song has none it goes on as it was.
    pub fn swings(&self, lead: f64, seconds: f64) -> Vec<f64> {
        // Near the usual pace of one: 63 to 143 swings a minute.
        let apart = |[_, _, step]: Grid| [step / 2., step, 2. * step, 4. * step].into_iter().find(|s| *s >= 0.42).unwrap_or(step);
        // The song's first beats, as if they had begun before it.
        let first = self.near(0.).or(self.pieces.iter().flatten().next().copied()).or(self.grid);
        let mut gap = first.map_or(0.75, apart);
        let mut t = first.map_or(0., |[_, phase, step]| (phase + step / 2.).rem_euclid(step) - step / 2.);
        let before = ((t + lead) / gap).ceil().max(0.) as usize + 1;
        let mut beats: Vec<f64> = (1..=before).rev().map(|k| t - k as f64 * gap).collect();
        while t < seconds + 2. * gap {
            beats.push(t);
            let grid = self.near(t + gap);
            gap = grid.map_or(gap, apart);
            t += gap;
            // Onto the song's beat, a little at a time when it is far off.
            t -= self.offset(t).map_or(0., |off| off.clamp(-0.2 * gap, 0.2 * gap));
        }
        beats
    }

    pub fn on(&self, seconds: f64, tolerance: f64) -> bool {
        self.offset(seconds).is_none_or(|d| d.abs() <= tolerance)
    }
}

fn related(ratio: f64) -> bool {
    [0.5, 2. / 3., 1., 1.5, 2.].iter().any(|r| (ratio - r).abs() < 0.03)
}

struct Window<'a> {
    center: f64,
    drums: &'a [[f32; 4]],
    hits: Vec<(f64, f64)>,
    weight: f64,
}

impl Window<'_> {
    fn disputes(&self, [period, phase, _]: Grid) -> bool {
        let (re, im) = coherence(&self.hits, period);
        let score = re.hypot(im) / self.weight;
        if score >= 0.35 {
            let half = period / 2.;
            let shift = self.center - phase + im.atan2(re) / TAU * half;
            return ((shift + half / 2.).rem_euclid(half) - half / 2.).abs() > 0.025;
        }
        let (other, best) = scan(&self.hits, 0.30, 0.75, 0.001);
        best / self.weight >= 0.65 && best / self.weight >= score + 0.25 && !related(other / period)
    }

    fn local(&self, fps: u32, global: Option<Grid>, prev: Option<Grid>) -> Option<Grid> {
        let reference = prev.or(global).map(|g| g[0]);
        let (mut period, mut score) = if let Some(p) = reference { scan(&self.hits, 0.88 * p, 1.12 * p, 0.0005) } else { scan(&self.hits, 0.30, 0.75, 0.0005) };
        if let Some(p) = reference
            && score < 0.35 * self.weight
        {
            // Avoid an octave jump when the old tempo explains the hits nearly as well.
            (period, score) = scan(&self.hits, 0.30, 0.75, 0.0005);
            let mut near = (0., 0.);
            for i in 0..900 {
                let candidate = 0.30 + i as f64 * 0.0005;
                if related(candidate / p) {
                    let (re, im) = coherence(&self.hits, candidate);
                    let strength = re.hypot(im);
                    if strength > near.1 {
                        near = (candidate, strength);
                    }
                }
            }
            if near.1 >= 0.8 * score {
                (period, score) = near;
            }
        }
        if score < 0.5 * self.weight {
            return None;
        }
        let (p, _) = scan(&self.hits, period - 0.0005, period + 0.0005, 0.00002);
        let (re, im) = coherence(&self.hits, p);
        let eighth = self.center + (im.atan2(re) / TAU).rem_euclid(1.) * p / 2.;
        let [_, mut phase, step] = choose_phase(self.drums, fps, p, eighth, global);
        let anchor = prev.filter(|g| (p / g[0] - 1.).abs() < 0.06).or_else(|| global.filter(|g| (p / g[0] - 1.).abs() < 0.03));
        if let Some([_, old, spacing]) = anchor
            && step == p
        {
            let nearest = old + ((self.center - old) / spacing).round_ties_even() * spacing;
            if ((phase - nearest + step / 2.).rem_euclid(step) - step / 2.).abs() > step / 4. {
                phase = (phase + p / 2.).rem_euclid(step);
            }
        }
        Some([p, phase, step])
    }
}

/// Input candidates must be in chronological order. Keep the global grid
/// unless at least two clear windows disagree with it.
pub fn beat_map(drums: &[[f32; 4]], fps: u32) -> BeatMap {
    let grid = beat_grid(drums, fps, None);
    let steady = BeatMap { grid, start: 0., pieces: Vec::new() };
    let strong: Vec<_> = drums.iter().filter(|r| r[1] >= 0.6).copied().collect();
    if strong.len() < 40 || fps == 0 {
        return steady;
    }
    let time = |r: &[f32; 4]| (r[0] / fps as f32) as f64;
    let start = time(&strong[0]) + HALF_WINDOW;
    let end = (time(strong.last().unwrap()) - HALF_WINDOW).max(start);
    let windows: Vec<_> = (0..=(((end - start + 1e-9) / STRIDE).floor() as usize))
        .map(|i| {
            let center = start + i as f64 * STRIDE;
            let lo = strong.partition_point(|r| time(r) <= center - HALF_WINDOW);
            let hi = strong.partition_point(|r| time(r) < center + HALF_WINDOW);
            let drums = &strong[lo..hi];
            if drums.len() < 20 {
                return None;
            }
            let hits: Vec<_> = drums.iter().map(|r| (time(r) - center, r[1].min(1.5) as f64)).collect();
            let weight = hits.iter().map(|h| h.1).sum();
            Some(Window { center, drums, hits, weight })
        })
        .collect();
    if let Some(g) = grid
        && windows.iter().flatten().filter(|w| w.disputes(g)).take(2).count() < 2
    {
        return steady;
    }
    let mut prev = None;
    let mut pieces = Vec::with_capacity(windows.len());
    for window in windows {
        let piece = window.and_then(|w| w.local(fps, grid, prev));
        prev = piece.or(prev);
        pieces.push(piece);
    }
    // Discard isolated estimates in the same left-to-right order as Python.
    for i in 0..pieces.len() {
        if let Some([p, _, _]) = pieces[i] {
            let mut neighbors = [i.checked_sub(1), Some(i + 1)].into_iter().flatten().filter_map(|j| pieces.get(j).copied().flatten());
            if !neighbors.any(|g| (g[0] / p - 1.).abs() < 0.04) {
                pieces[i] = None;
            }
        }
    }
    if pieces.iter().any(Option::is_some) { BeatMap { grid, start, pieces } } else { steady }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sparse_drums_do_not_reject_transients() {
        let map = beat_map(&[[0., 1., 0., 0.]; 39], 60);
        assert_eq!(map.offset(0.35), None);
        assert!(map.on(0.35, 0.));
    }

    #[test]
    fn nearest_window_ties_round_to_even_and_silence_stays_unknown() {
        let grid = Some([0.5, 0., 0.5]);
        let map = BeatMap { grid, start: 6., pieces: vec![grid, None, grid] };
        assert_eq!(map.offset(8.), Some(0.));
        assert_eq!(map.offset(12.), Some(0.));
        assert_eq!(map.offset(10.), None);
        assert!(map.on(10.125, 0.01));
        assert_eq!(map.offset(5.875), Some(-0.125));
        assert!(!map.on(14.125, 0.01));
    }

    #[test]
    fn a_metronome_swings_on_the_beat_and_goes_on_where_there_is_none() {
        let on = |t: f64, phase: f64, step: f64| ((t - phase + step / 2.).rem_euclid(step) - step / 2.).abs() < 1e-9;
        let steady = BeatMap { grid: Some([0.5, 0.2, 0.5]), start: 0., pieces: vec![] }.swings(4., 60.);
        assert!(steady.iter().all(|&t| on(t, 0.2, 0.5)) && steady.windows(2).all(|w| (w[1] - w[0] - 0.5).abs() < 1e-9));
        assert!(steady[0] < -4. && *steady.last().unwrap() > 60.);
        // Every second one of quick beats.
        let quick = BeatMap { grid: Some([0.3, 0., 0.3]), start: 0., pieces: vec![] }.swings(0., 60.);
        assert!(quick.windows(2).all(|w| (w[1] - w[0] - 0.6).abs() < 1e-9));
        // Beats that end after 14 s of 30, ones that begin late, and a song with none.
        let piece = Some([0.5, 0.1, 0.5]);
        for pieces in [vec![piece, piece, None, None, None, None], vec![None, None, piece, piece]] {
            let some = BeatMap { grid: piece, start: 6., pieces }.swings(3., 30.);
            assert!(some.iter().all(|&t| on(t, 0.1, 0.5)) && some.windows(2).all(|w| (w[1] - w[0] - 0.5).abs() < 1e-9));
        }
        assert_eq!(BeatMap { grid: None, start: 0., pieces: vec![] }.swings(0.5, 2.), [-1.5, -0.75, 0., 0.75, 1.5, 2.25, 3.]);
    }
}
