//! What Heartwood's tree remembers (`shaders/scenes/heartwood.glsl`, `stviz/growth.py`), worked out once a song.
//!
//! A shader sees one frame and the last 4.27 s of sound. The tree has to know the whole song so far, because each of its
//! blossoms is a note that was played and stays on it. The song is written down here by growth, not by seconds.

use crate::analyze::RATE;
use crate::projection::frame_at;
use crate::structure::BANDS;

/// Steps of growth in `u_memory`, and bands (each the mean of four of the spectrum's).
pub const ROWS: usize = 256;
pub const COLS: usize = 32;
const WIDE: usize = BANDS / COLS;
/// How fast it grows in silence, against the song's own average.
const REST: f64 = 0.35;

pub struct Growth {
    /// 0 to 1, never falling: how far the tree has grown at each of the analysis' ticks. Loud music grows it faster.
    grown: Vec<f64>,
    /// `ROWS` rows of `COLS` bytes, like a tree's rings: the loudest each band was in each equal step of growth.
    pub rings: Vec<u8>,
}

impl Growth {
    pub fn new(spec: &[[f32; BANDS]]) -> Self {
        let grown = grown(spec);
        let rings = rings(spec, &grown);
        Self { grown, rings }
    }

    /// How far it has grown at a video's frame `i`.
    pub fn at(&self, i: usize, fps: usize) -> f64 {
        self.grown.get(frame_at(i, fps, RATE)).or(self.grown.last()).copied().unwrap_or_default()
    }
}

fn grown(spec: &[[f32; BANDS]]) -> Vec<f64> {
    let (n, half) = (spec.len(), RATE / 2);
    let mut total = vec![0.; n + 1];
    for (i, row) in spec.iter().enumerate() {
        total[i + 1] = total[i] + row.iter().map(|&v| f64::from(v)).sum::<f64>() / BANDS as f64;
    }
    // The level of the second around each tick: the tree swells, it does not twitch.
    let mut sum = 0.;
    let mut out: Vec<_> = (0..n)
        .map(|i| {
            let (lo, hi) = (i.saturating_sub(half), (i + half).min(n));
            sum += (total[hi] - total[lo]) / (hi - lo) as f64 + REST * total[n] / n as f64 + 1e-4;
            sum
        })
        .collect();
    let (first, last) = (out.first().copied().unwrap_or_default(), sum);
    for x in &mut out {
        *x = (*x - first) / (last - first).max(1e-9);
    }
    out
}

fn rings(spec: &[[f32; BANDS]], grown: &[f64]) -> Vec<u8> {
    let mut out = vec![0; ROWS * COLS];
    if spec.is_empty() {
        return out;
    }
    let first = |k: usize| grown.partition_point(|&g| g < k as f64 / ROWS as f64);
    for (k, ring) in out.chunks_exact_mut(COLS).enumerate() {
        // A step no tick falls in has the next one's.
        let a = first(k).min(spec.len() - 1);
        let ticks = &spec[a..first(k + 1).max(a + 1)];
        for (c, v) in ring.iter_mut().enumerate() {
            let loud = |row: &[f32; BANDS]| row[c * WIDE..][..WIDE].iter().map(|&x| f64::from(x)).sum::<f64>() / WIDE as f64;
            *v = (ticks.iter().map(loud).fold(0., f64::max).min(1.) * 255. + 0.5) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A quiet half and a loud one, with a note in band 40 (ring column 10) near the end.
    fn song() -> Vec<[f32; BANDS]> {
        (0..600)
            .map(|i| {
                let mut row = [if i < 300 { 0.1 } else { 0.6 }; BANDS];
                if (540..560).contains(&i) {
                    row[40..44].fill(1.0);
                }
                row
            })
            .collect()
    }

    /// Reference values: `Growth` in `stviz/growth.py` on the same song.
    #[test]
    fn the_tree_matches_python() {
        let tree = Growth::new(&song());
        for (i, want) in [(1, 0.000785892684733635), (200, 0.15717853694672662), (330, 0.3131496941446909), (598, 0.9974500054076404)] {
            assert!((tree.at(i, 60) - want).abs() < 1e-9, "tick {i}: {}", tree.at(i, 60));
        }
        assert_eq!(tree.at(300, 30), tree.at(599, 60));
        let sum = |rows: std::ops::Range<usize>| tree.rings[rows.start * COLS..rows.end * COLS].iter().map(|&v| u32::from(v)).sum::<u32>();
        assert_eq!([sum(0..64), sum(64..128), sum(128..256)], [57312, 313344, 628014]);
    }

    #[test]
    fn a_note_stays_where_it_was_played() {
        let tree = Growth::new(&song());
        let lit: Vec<_> = (0..ROWS).filter(|k| tree.rings[k * COLS + 10] == 255).collect();
        let place = |tick: usize| (tree.at(tick, 60) * ROWS as f64) as usize;
        assert_eq!((lit[0], *lit.last().unwrap()), (place(540), place(559)));
        assert!((0..ROWS).all(|k| tree.rings[k * COLS + 11] < 255));
    }

    #[test]
    fn silence_and_a_single_tick_still_make_a_tree() {
        let quiet = Growth::new(&vec![[0.; BANDS]; 200]);
        assert!(quiet.grown.is_sorted() && (quiet.at(199, 60) - 1.).abs() < 1e-12);
        assert!(quiet.rings.iter().all(|&v| v == 0));
        assert_eq!(Growth::new(&[[0.5; BANDS]]).at(0, 60), 0.);
        assert_eq!(Growth::new(&[]).at(5, 60), 0.);
    }
}
