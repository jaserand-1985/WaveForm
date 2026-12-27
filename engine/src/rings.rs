//! Frame reactions consumed by the renderer. Keep kick decisions on the
//! source clock even when a different video frame carries the ring.
use crate::{analyze::quantile, beats::BeatMap, projection::Frames};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Deserialize)]
#[serde(default)]
pub struct Style {
    pub song: f32,
    pub soft: f32,
    pub ring_soft: f32,
    pub ring_hold: f32,
    pub soft_rise: f32,
}

impl Default for Style {
    fn default() -> Self {
        Self { song: 1., soft: 0., ring_soft: 0., ring_hold: 0., soft_rise: 0. }
    }
}

pub(crate) struct Weight {
    light: f32,
    zoom: f32,
    snap: f32,
    wind: f32,
}

fn smooth(x: f32) -> f32 {
    let v = x.clamp(0., 1.);
    v * v * (3. - 2. * v)
}

fn lift_runs(values: &mut [f32], times: &[f64]) {
    let nonzero: Vec<_> = (0..values.len()).filter(|&i| values[i] > 0.).collect();
    for run in nonzero.chunk_by(|&a, &b| times[b] - times[a] < 0.2) {
        if run.len() >= 3 {
            let floor = 0.6 * run.iter().map(|&i| values[i]).fold(0., f32::max);
            for &i in run {
                values[i] = values[i].max(floor);
            }
        }
    }
}

/// How much each hit moves a look: the deep ones do. Where the hits are the song's `real` drums, a snare or a high tom
/// lights it too, softer than a kick and without a push of the camera.
pub(crate) fn weights(hits: &[[f32; 6]], ticks: &[usize], bass: &[f32], beats: &BeatMap, real: bool) -> Vec<Weight> {
    let times: Vec<_> = ticks.iter().map(|&t| t as f64 / 240.).collect();
    let on: Vec<_> = times.iter().map(|&t| beats.offset(t).is_none_or(|d| d.abs() < 0.05)).collect();
    let jumps: Vec<_> = hits.iter().filter(|h| h[3] > 0.).map(|h| h[3] as f64).collect();
    let heavy = if jumps.is_empty() { 0.65 } else { quantile(&jumps, 0.9).max(0.65) as f32 };
    // A fast attack and decay can reveal a kick masked by sustained bass.
    let kicks: Vec<_> = hits
        .iter()
        .enumerate()
        .map(|(i, h)| if !real && h[3] <= 0. && on[i] && h[4] >= 15. && h[5] >= 12. { 0.4 + 0.5 * ((h[4] - 15.) / 15.).clamp(0., 1.) } else { h[3] })
        .collect();
    let peak: Vec<_> = ticks
        .iter()
        .map(|&tick| {
            let start = ((tick + 2) / 4).min(bass.len() - 1);
            bass[start..(start + 6).min(bass.len())].iter().copied().fold(0., f32::max) as f64
        })
        .collect();
    let levels: Vec<_> = (0..hits.len()).filter(|&i| kicks[i] > 0.).map(|i| peak[i]).collect();
    let reference = if levels.is_empty() { 1. } else { quantile(&levels, 0.95).max(1e-6) };
    let mut light: Vec<_> = kicks.iter().map(|&k| ((k - 0.4) / (heavy - 0.4)).clamp(0., 1.)).collect();
    let mut zoom: Vec<_> = (0..hits.len())
        .map(|i| {
            let strength = 0.45 * light[i] + 0.55 * (peak[i] / reference).clamp(0., 1.) as f32;
            if kicks[i] <= 0. {
                0.
            } else if on[i] {
                0.4 + 0.6 * strength
            } else {
                0.85 * strength
            }
        })
        .collect();
    let snares: Vec<_> = hits.iter().filter(|h| real && h[3] <= 0.).map(|h| h[1] as f64).collect();
    if !snares.is_empty() {
        let hard = quantile(&snares, 0.9).max(0.65) as f32;
        for (light, h) in light.iter_mut().zip(hits).filter(|(_, h)| h[3] <= 0.) {
            *light = 0.6 * ((h[1] - 0.4) / (hard - 0.4)).clamp(0., 1.);
        }
    }
    lift_runs(&mut light, &times);
    lift_runs(&mut zoom, &times);
    let mut out: Vec<Weight> = Vec::with_capacity(hits.len());
    let mut prev: Option<usize> = None;
    for i in 0..hits.len() {
        let mut wind = 0.;
        if zoom[i] > 0. {
            let gap = prev.map_or(f64::INFINITY, |p| times[i] - times[p]);
            if let Some(p) = prev {
                out[p].snap = (gap / 0.25).clamp(0.2, 1.) as f32;
            }
            if on[i] && gap >= 0.25 {
                wind = 1.;
            }
            prev = Some(i);
        }
        out.push(Weight { light: light[i], zoom: zoom[i], snap: 1., wind });
    }
    out
}

/// Frame, light, ring brightness, softness, size, camera weight, snap, wind-up.
pub type Row = [f32; 8];
pub struct HitTable {
    pub rows: Vec<Row>,
    pub push: Vec<f32>,
    fps: usize,
    hold: f32,
}

#[derive(Serialize)]
pub struct Reaction {
    pub kick: f32,
    pub rings: [[f32; 4]; 8],
    pub zoom: f32,
}

fn impulse(age: f32, soft: f32, snap: f32, fps: usize) -> f32 {
    let peak = 0.09 * soft * snap;
    let tau = (0.18 + 0.20 * soft) * snap;
    let dt = 1. / fps as f32;
    let rise = if age >= peak { 1. } else { smooth((age + dt) / (peak + dt)) };
    rise * (-(age - peak).max(0.) / tau).exp()
}

fn gain(energy: f32, drop: f32) -> f32 {
    0.04 + 0.22 * smooth((energy - 0.35) / 0.55) + 0.74 * drop
}

impl Frames {
    /// A main drop shares its frame's strongest hit. A nearby hit may lend
    /// softness to a standalone ring but keeps its own weight and frame.
    pub fn hit_table(&self, style: Style) -> HitTable {
        let mut rows: Vec<Row> =
            self.hits.iter().zip(&self.weights).map(|(h, w)| [h[0], w.light, 0., 1. - h[2] * (1. - 0.8 * style.soft), 1., w.zoom, w.snap, w.wind]).collect();
        let brightness = 1.25 * (0.45 + 0.55 * style.song);
        let softness = |punch: f32| 1. - punch * (1. - 0.8 * style.soft.max(style.ring_soft));
        for &(a, _, main) in &self.events {
            if !main {
                continue;
            }
            let strongest = |radius: f32| {
                let lo = self.hits.partition_point(|h| h[0] < a as f32 - radius);
                let hi = self.hits.partition_point(|h| h[0] <= a as f32 + radius);
                (lo..hi).reduce(|best, i| if self.hits[i][1] > self.hits[best][1] { i } else { best })
            };
            if let Some(i) = strongest(0.) {
                rows[i][1] = 1.;
                rows[i][2] = brightness;
                rows[i][3] = softness(self.hits[i][2]);
                rows[i][4] = 1.8;
            } else {
                let punch = strongest(0.05 * self.fps as f32).map_or(1., |i| self.hits[i][2]);
                rows.push([a as f32, 1., brightness, softness(punch), 1.8, 0., 1., 0.]);
            }
        }
        rows.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut push = vec![0_f32; self.n];
        for &[fr, _, _, sm, _, zoom, snap, _] in &rows {
            if zoom <= 0. {
                continue;
            }
            let a = fr as usize;
            for (j, v) in push[a..].iter_mut().take(11 * self.fps / 5 + 1).enumerate() {
                *v = v.max(zoom * impulse(j as f32 / self.fps as f32, sm, snap, self.fps));
            }
        }
        let mut sum = 0_f64;
        for (i, v) in push.iter_mut().enumerate() {
            let big = style.song * gain(self.scalars.energy[i], self.scalars.drop[i]);
            sum += *v as f64 * (0.25 + 0.75 * big as f64);
            *v = (sum / self.fps as f64) as f32;
        }
        HitTable { rows, push, fps: self.fps, hold: style.ring_hold }
    }

    /// Impact, drop, build and overall gain as a scene sees them. A soft
    /// entrance starts at the previous frame's values, preserving any tail.
    pub fn scene_at(&self, i: usize, style: Style) -> [f32; 4] {
        let s = &self.scalars;
        let (mut impact, mut drop, mut build) = (s.impact[i], s.drop[i], s.build[i]);
        if style.soft_rise > 0.
            && let Some(&(a, _, false)) = self.events.iter().rev().find(|e| e.0 <= i)
        {
            let age = (i - a) as f32 / self.fps as f32;
            if age < style.soft_rise {
                let prev = a.saturating_sub(1);
                let g = smooth(age / style.soft_rise);
                impact = s.impact[prev] + g * (impact - s.impact[prev]);
                drop = s.drop[prev] + g * (drop - s.drop[prev]);
                build = build.max((1. - g) * s.build[prev]);
            }
        }
        [impact, drop, build, style.song * gain(s.energy[i], drop)]
    }

    /// Seconds since the last drop began, a soft one too, however its light comes in. 99 before the first.
    pub fn drop_age(&self, i: usize) -> f32 {
        self.events.iter().rev().find(|e| e.0 <= i).map_or(99., |e| (i - e.0) as f32 / self.fps as f32)
    }
}

impl HitTable {
    /// Newest rings first, up to the eight shader slots. Unused rows have age 99.
    pub fn at(&self, i: usize) -> Reaction {
        let mut result = Reaction { kick: 0., zoom: 0., rings: [[99., 0., 0., 0.]; 8] };
        let end = self.rows.partition_point(|row| row[0] <= i as f32);
        let mut count = 0;
        for &[fr, amp, ring, soft, size, zoom, snap, _] in self.rows[end.saturating_sub(40)..end].iter().rev() {
            let age = (i as f32 - fr) / self.fps as f32;
            if age > 2.2 {
                break;
            }
            result.kick = result.kick.max(amp * impulse(age, soft, 1., self.fps));
            result.zoom = result.zoom.max(zoom * impulse(age, soft, snap, self.fps));
            if ring > 0.003 && count < 8 && age < 1.25 * size {
                result.rings[count] = [age, ring, soft, size];
                count += 1;
            }
        }
        if self.hold > 0.
            && count < 8
            && let Some(&[fr, _, ring, soft, size, ..]) = self.rows[..end].iter().rev().find(|r| r[2] > 0.003)
        {
            let age = (i as f32 - fr) / self.fps as f32;
            if age < self.hold && !result.rings[..count].iter().any(|r| r[0] == age) {
                result.rings[count] = [age, ring, soft, size];
            }
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::beats::beat_map;

    fn rings(births: &[usize], hold: f32) -> HitTable {
        let rows = births.iter().map(|&fr| [fr as f32, 1., 1.25, 0., 1.8, 0., 1., 0.]).collect();
        HitTable { rows, push: vec![], fps: 60, hold }
    }

    #[test]
    fn a_standalone_ring_has_light_but_no_camera_kick() {
        let t = rings(&[120], 0.);
        assert_eq!(t.at(119).kick, 0.);
        let birth = t.at(120);
        assert_eq!(birth.rings[0], [0., 1.25, 0., 1.8]);
        assert_eq!((birth.kick, birth.zoom), (1., 0.));
        assert_eq!(t.at(253).rings[0][1], 0.);
    }

    #[test]
    fn hold_keeps_only_the_newest_ring_and_expires_at_the_limit() {
        let t = rings(&[12, 60], 6.);
        let visible = |fr| t.at(fr).rings.iter().filter(|r| r[1] > 0.).count();
        assert_eq!(visible(60), 2);
        assert_eq!(visible(300), 1);
        assert_eq!(t.at(300).rings[0][0], 4.);
        assert_eq!(visible(419), 1);
        assert_eq!(visible(420), 0);
    }

    #[test]
    fn overlapping_rings_fill_eight_slots_newest_first() {
        let t = rings(&[0, 6, 12, 18, 24, 30, 36, 42, 48, 54], 6.);
        let now = t.at(54);
        for (i, row) in now.rings.iter().enumerate() {
            assert_eq!(row[0], i as f32 / 10.);
        }
    }

    #[test]
    fn quick_kicks_share_weight_but_wind_up_only_with_room() {
        let hits = [[60., 1., 1., 1., 0., 0.], [66., 0.5, 0.5, 0.42, 0., 0.], [72., 0.4, 0.2, 0.41, 0., 0.]];
        let w = weights(&hits, &[240, 264, 288], &[1.; 90], &beat_map(&[], 60), false);
        assert!(w[1].light >= 0.6 * w[0].light && w[2].light >= 0.6 * w[0].light);
        assert_eq!((w[0].snap, w[1].snap, w[2].snap), (0.4, 0.4, 1.));
        assert_eq!((w[0].wind, w[1].wind, w[2].wind), (1., 0., 0.));
    }

    #[test]
    fn hidden_kicks_need_attack_decay_and_beat_alignment() {
        let drums: Vec<_> = (0..80).map(|i| [(i * 30) as f32, 1., 1., 1.]).collect();
        let hits = [[60., 0.5, 0.6, 0., 25., 22.], [69., 0.5, 0.6, 0., 25., 22.], [90., 0.5, 0.6, 0., 25., 8.]];
        let w = weights(&hits, &[240, 276, 360], &[0.8; 120], &beat_map(&drums, 60), false);
        assert!(w[0].zoom > 0.);
        assert_eq!((w[1].zoom, w[2].zoom), (0., 0.));
    }

    /// A kick, a hard snare and a soft one, struck on the beat. The snares are such that the test above would take them for hidden kicks.
    #[test]
    fn among_real_drums_a_snare_gives_light_and_no_push() {
        let drums: Vec<_> = (0..80).map(|i| [(i * 30) as f32, 1., 1., 1.]).collect();
        let hits = [[60., 1.4, 1., 1.4, 25., 22.], [90., 1., 1., 0., 25., 22.], [120., 0.6, 1., 0., 25., 22.]];
        let w = |real| weights(&hits, &[240, 360, 480], &[0.8; 160], &beat_map(&drums, 60), real);
        let [kick, hard, soft] = &w(true)[..] else { panic!() };
        assert!(kick.light == 1. && (hard.light - 0.6).abs() < 0.07 && soft.light < 0.4 * hard.light && soft.light > 0., "{} {}", hard.light, soft.light);
        assert!(kick.zoom > 0. && hard.zoom == 0. && soft.zoom == 0.);
        assert!(w(false)[1].zoom > 0.);
    }
}
