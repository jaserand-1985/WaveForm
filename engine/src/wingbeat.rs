//! When Phoenix beats its wings (`shaders/scenes/phoenix.glsl`, `stviz/wingbeat.py`), worked out once a song from its
//! kicks.
//!
//! A wing that is thrown down on a kick has to be up again when the next one comes, so each beat must know how long it
//! has: one beat on every kick, the heavier of two that come too close together, and slow ones of its own where the kicks
//! leave the bird alone.

use crate::rings::Row;

/// Beats a frame is told of.
pub const ROWS: usize = 12;
/// Seconds between two beats: at least, and at most.
const APART: f64 = 0.30;
const GLIDE: f64 = 1.9;
/// A kick lighter than this moves no wing.
const LIGHT: f32 = 0.2;
/// What a beat of its own weighs.
const IDLE: f64 = 0.3;

/// Start in seconds, how long until the next, weight 0 to 1.
type Beat = [f64; 3];

pub struct Wingbeat(Vec<Beat>);

impl Wingbeat {
    pub fn new(table: &[Row], fps: usize, seconds: f64) -> Self {
        let mut kicks: Vec<_> = table.iter().filter(|row| row[5] >= LIGHT).map(|row| (f64::from(row[0]) / fps as f64, f64::from(row[5]).min(1.))).collect();
        // The heaviest first, in steps of an eighth, so that two all but equal ones are the earlier one's in either engine.
        let step = |weight: f64| (weight * 8. + 0.5).floor();
        kicks.sort_by(|a, b| step(b.1).total_cmp(&step(a.1)).then(a.0.total_cmp(&b.0)));
        let mut kept: Vec<(f64, f64)> = Vec::new();
        for kick in kicks {
            if kept.iter().all(|other| (kick.0 - other.0).abs() > APART - 1e-6) {
                kept.push(kick);
            }
        }
        kept.sort_by(|a, b| a.0.total_cmp(&b.0));
        if kept.first().is_none_or(|first| first.0 > APART) {
            kept.insert(0, (0., IDLE));
        }
        let mut beats = Vec::new();
        for (i, &(start, weight)) in kept.iter().enumerate() {
            let end = kept.get(i + 1).map_or_else(|| seconds.max(start + APART), |next| next.0);
            let pieces = ((end - start) / GLIDE - 1e-6).ceil().max(1.) as usize;
            let lasts = (end - start) / pieces as f64;
            beats.extend((0..pieces).map(|k| [start + k as f64 * (end - start) / pieces as f64, lasts, if k == 0 { weight } else { IDLE }]));
        }
        Self(beats)
    }

    /// Newest first: seconds since the beat began, how long it lasts, its weight, 0.
    pub fn at(&self, seconds: f64) -> [[f32; 4]; ROWS] {
        let mut rows = [[99., 1., 0., 0.]; ROWS];
        let begun = self.0.partition_point(|beat| beat[0] <= seconds + 1e-6);
        for (row, beat) in rows.iter_mut().zip(self.0[..begun].iter().rev()) {
            *row = [(seconds - beat[0]).max(0.) as f32, beat[1] as f32, beat[2] as f32, 0.];
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kick(frame: f32, weight: f32) -> Row {
        [frame, 0., 0., 0., 1., weight, 1., 0.]
    }

    /// Reference values: `strokes` in `stviz/wingbeat.py` on the same rows.
    #[test]
    fn a_beat_starts_on_each_kick_and_lasts_until_the_next() {
        let table = [kick(60., 0.8), kick(75., 0.5), kick(88., 0.9), kick(90., 0.1), kick(118., 0.9), kick(400., 0.6)];
        let beats = Wingbeat::new(&table, 60, 8.).0;
        let starts: Vec<_> = beats.iter().map(|b| (b[0] * 1000.).round() as i64).collect();
        assert_eq!(starts, [0, 1000, 1467, 1967, 3533, 5100, 6667]);
        assert!(beats.windows(2).all(|pair| (pair[0][0] + pair[0][1] - pair[1][0]).abs() < 1e-9));
        assert!(beats.iter().all(|b| b[1] <= GLIDE + 1e-6 && b[1] >= APART));
        let weights: Vec<_> = beats.iter().map(|b| (b[2] * 100.).round() as i64).collect();
        assert_eq!(weights, [30, 80, 90, 90, 30, 30, 60]);
    }

    #[test]
    fn a_frame_sees_the_newest_beats_first() {
        let beats = Wingbeat::new(&[kick(60., 0.8), kick(90., 0.9)], 60, 3.);
        let rows = beats.at(1.75);
        assert_eq!(rows[0].map(|v| (v * 100.).round()), [25., 150., 90., 0.]);
        assert_eq!(rows[1].map(|v| (v * 100.).round()), [75., 50., 80., 0.]);
        assert_eq!(rows[3], [99., 1., 0., 0.]);
        assert_eq!(beats.at(1.5)[0][0], 0.);
    }

    #[test]
    fn a_song_without_kicks_still_flies() {
        for seconds in [0., 0.1, 12.] {
            let beats = Wingbeat::new(&[], 60, seconds);
            assert_eq!(beats.at(0.)[0][2], IDLE as f32);
        }
        assert_eq!(Wingbeat::new(&[], 60, 12.).0.len(), 7);
    }
}
