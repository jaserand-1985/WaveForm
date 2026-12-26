//! How often a video flashes, measured on every frame that is made (`thumb` to `flash_rate` in `stviz/preview.py`).

use std::sync::OnceLock;

/// The picture in 16 x 9 cells.
pub const CELLS: usize = 144;
/// More flashes than this in a second are told of: they can set off seizures in some viewers. Nothing is held back for them.
pub const LIMIT: f64 = 3.;
/// Flashes whose darker side is brighter than this do not count, in cd/m2.
pub const CEILING: f32 = 160.;

const WIDE: usize = 160;
const HIGH: usize = 90;

/// Each cell's luminance in cd/m2 on a screen of 200, read from 160 x 90 points of an RGB frame.
pub fn luminance(rgb: &[u8], width: usize, height: usize) -> [f32; CELLS] {
    static LIGHT: OnceLock<[f32; 256]> = OnceLock::new();
    let light = LIGHT.get_or_init(|| std::array::from_fn(|v| ((v as f64 / 255.).powf(2.2) * 200.) as f32));
    let mut cells = [0_f64; CELLS];
    for y in 0..HIGH {
        let row = &rgb[y * height / HIGH * width * 3..][..width * 3];
        for x in 0..WIDE {
            let p = &row[x * width / WIDE * 3..][..3];
            let [r, g, b] = [0, 1, 2].map(|c| f64::from(light[p[c] as usize]));
            cells[y / 10 * 16 + x / 10] += 0.2126 * r + 0.7152 * g + 0.0722 * b;
        }
    }
    cells.map(|sum| (sum / 100.) as f32)
}

/// Per frame: the flashes in the second that starts there which cover over a quarter of the picture.
///
/// This is the broadcast guideline (ITU-R BT.1702, Ofcom, WCAG 2.3.1): a flash is a pair of opposing changes of 20 cd/m2
/// or more whose darker side is below 160 cd/m2. It counts when over a quarter of the picture does it within 0.1 s, so a
/// pulse that travels across the picture is fine. A rise over several frames counts once.
pub fn rate(frames: &[[f32; CELLS]], fps: usize, ceiling: f32) -> Vec<f64> {
    let Some(first) = frames.first() else { return vec![] };
    let n = frames.len();
    let (mut high, mut low) = (*first, *first);
    // The way each cell swung last.
    let mut last = [0_i8; CELLS];
    // The share of the picture that completes a swing in each frame, up and down.
    let mut swings = [vec![0.; n], vec![0.; n]];
    for (t, cells) in frames.iter().enumerate().skip(1) {
        let mut count = [0_u32; 2];
        for (k, &x) in cells.iter().enumerate() {
            (high[k], low[k]) = (high[k].max(x), low[k].min(x));
            if last[k] >= 0 && x <= high[k] - 20. && x < ceiling {
                (last[k], low[k]) = (-1, x);
                count[1] += 1;
            } else if last[k] <= 0 && x >= low[k] + 20. && low[k] < ceiling {
                (last[k], high[k]) = (1, x);
                count[0] += 1;
            }
        }
        for (share, count) in swings.iter_mut().zip(count) {
            share[t] = f64::from(count) / CELLS as f64;
        }
    }

    let span = ((0.1 * fps as f64).round_ties_even() as usize).max(3);
    let (before, after) = (span / 2, (span - 1) / 2);
    let wide = swings.map(|share| (0..n).map(|t| share[t.saturating_sub(before)..(t + after + 1).min(n)].iter().sum::<f64>() > 0.25).collect::<Vec<_>>());
    let begins = |t: usize| wide.iter().any(|on| t > 0 && on[t] && !on[t - 1]);
    let mut sum = vec![0.; n + 1];
    for t in 0..n {
        sum[t + 1] = sum[t] + f64::from(u8::from(begins(t)));
    }
    // Two opposing swings make one flash.
    (0..n).map(|t| (sum[(t + fps).min(n)] - sum[t]) / 2.).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn blinking(share: usize, bright: f32, period: usize) -> Vec<f64> {
        let frame = |t: usize| std::array::from_fn(|k| if k < share && t % period < period / 2 { bright } else { 10. });
        rate(&(0..120).map(frame).collect::<Vec<_>>(), 60, CEILING)
    }

    #[test]
    fn wide_flashes_count_and_small_or_faint_ones_do_not() {
        assert_eq!(blinking(CELLS, 120., 12)[10], 5.);
        assert_eq!(blinking(37, 120., 12)[10], 5.);
        assert_eq!(blinking(36, 120., 12), [0.; 120]);
        assert_eq!(blinking(CELLS, 29., 12), [0.; 120]);
    }

    #[test]
    fn luminance_reads_the_cell_it_belongs_to() {
        let (w, h) = (320, 180);
        let mut rgb = vec![0; w * h * 3];
        for y in 20..40 {
            rgb[(y * w + 300) * 3..][..60].fill(255);
        }
        let cells = luminance(&rgb, w, h);
        assert!((cells[16 + 15] - 200.).abs() < 1e-3);
        assert_eq!(cells.iter().filter(|&&c| c > 0.).count(), 1);
    }
}
