//! The record Revolution plays (`shaders/scenes/revolution.glsl`), cut once a song.
//!
//! The whole song is one long strip of land, wound from the record's rim to its label: along the strip runs the song, across
//! it the pitch. A shader sees one frame and the last 4.27 s of sound, so the land, and the flight over it, which has to know
//! a drop before it comes, are worked out here.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::analyze::{RATE, SR};
use crate::structure::BANDS;

/// Places along the whole strip in `u_land`, and pitches across it (each the mean of four of the spectrum's).
pub const ROWS: usize = 8192;
pub const COLS: usize = 32;
const WIDE: usize = BANDS / COLS;
/// Seconds a turn takes on average, and the fewest and most turns of a record.
const TURN: f64 = 12.;
const TURNS: (f64, f64) = (9., 26.);
/// Seconds the flight takes up to the sky on a drop, and down again.
const UP: f64 = 2.7;
const UP_SOFTLY: f64 = 4.5;
const DOWN: f64 = 7.;
/// The flight stays up between drops closer than this, and to the end when the song has no more than that left.
const CLOSE: f64 = 3.5;
const LAST: f64 = 24.;
/// A stretch without a drop as long as this gets a look from above where it is most intense: seconds it stays there, and the
/// way up and down.
const LONELY: f64 = 75.;
const VISIT: f64 = 14.;
const GENTLY: f64 = 7.;

/// What the shader is told about one frame: each value, and how fast it changes a second.
pub struct Heading {
    /// Turns played, their pace, the turns the song has, seconds a turn takes on average.
    pub spin: [f64; 4],
    /// x: 0 low over the land .. 1 high over the record, y its pace. z: 0 .. 1 down between the ridges as a drop builds, w its pace.
    pub shot: [f64; 4],
    /// x: 0 straight over the record .. 1 leaning over it, y its pace. z: how high over the land the low flight is, in ridges,
    /// w its pace.
    pub lean: [f64; 4],
}

pub struct Record {
    /// No two are the same: the renderer hands the land to the graphics card once.
    pub id: u64,
    turns: f64,
    spin: Vec<f64>,
    rise: Vec<f64>,
    dive: Vec<f64>,
    lean: Vec<f64>,
    over: Vec<f64>,
    /// `ROWS` rows of `COLS` RGBA pixels, the song's beginning first. Red: how loud that pitch was there. Green and blue: the
    /// left and the right channel, alpha: how intense the song was, the same for every pitch.
    pub land: Vec<u8>,
}

impl Record {
    /// `flow` is the musical clock and `energy` the sections' intensity, both at the analysis' rate like `spec`. `drops` are
    /// the start and end of each drop in seconds, and whether it is a big one.
    pub fn new(spec: &[[f32; BANDS]], flow: &[f32], energy: &[f32], pcm: &[[f32; 2]], drops: &[(f64, f64, bool)]) -> Self {
        let n = spec.len().max(2);
        let long = n as f64 / RATE as f64;
        let turns = (long / TURN).clamp(TURNS.0, TURNS.1);
        let spin = spin(flow, n, turns);
        let [rise, dive, lean] = flight(n, energy, drops);
        let sides = sides(pcm, n);
        let over = over(spec, &sides);
        let land = land(spec, energy, &sides, drops, &spin, turns);
        static MADE: AtomicU64 = AtomicU64::new(1);
        Self { id: MADE.fetch_add(1, Ordering::Relaxed), turns, spin, rise, dive, lean, over, land }
    }

    pub fn at(&self, i: usize, fps: usize) -> Heading {
        let x = i as f64 * RATE as f64 / fps as f64;
        let read = |curve: &[f64]| {
            let (now, next) = (sample(curve, x), sample(curve, x + 1.));
            [now, (next - now) * RATE as f64]
        };
        let ([a, b], [c, d], [e, f], [g, h], [j, k]) = (read(&self.spin), read(&self.rise), read(&self.dive), read(&self.lean), read(&self.over));
        Heading { spin: [a, b, self.turns, self.spin.len() as f64 / RATE as f64 / self.turns], shot: [c, d, e, f], lean: [g, h, j, k] }
    }
}

fn sample(curve: &[f64], x: f64) -> f64 {
    let last = curve.len() - 1;
    let x = x.clamp(0., last as f64);
    let lo = x as usize;
    let hi = (lo + 1).min(last);
    curve[lo] + (curve[hi] - curve[lo]) * (x - lo as f64)
}

fn smoother(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * x * (x * (x * 6. - 15.) + 10.)
}

/// The mean of the values up to `half` before and after each one.
fn blurred(x: &[f64], half: usize) -> Vec<f64> {
    let mut total = vec![0.; x.len() + 1];
    for (i, v) in x.iter().enumerate() {
        total[i + 1] = total[i] + v;
    }
    (0..x.len())
        .map(|i| {
            let (lo, hi) = (i.saturating_sub(half), (i + half + 1).min(x.len()));
            (total[hi] - total[lo]) / (hi - lo) as f64
        })
        .collect()
}

/// Turns played at each tick: loud passages turn the record faster. It ends on its last turn whatever the song did.
fn spin(flow: &[f32], n: usize, turns: f64) -> Vec<f64> {
    let at = |i: usize| flow.get(i.min(flow.len().saturating_sub(1))).copied().map_or(0., f64::from);
    let pace: Vec<_> = (0..n).map(|i| 0.55 + 0.45 * ((at(i + 1) - at(i)) * RATE as f64).clamp(0.4, 1.6)).collect();
    let pace = blurred(&blurred(&pace, RATE), RATE / 2);
    let mut sum = 0.;
    let mut out: Vec<_> = pace.iter().map(|v| (sum, sum += v).0).collect();
    let last = out[n - 1].max(1e-9);
    for v in &mut out {
        *v *= turns / last;
    }
    out
}

/// The flight: how high, how deep between the ridges, how far leaned over, at each tick.
fn flight(n: usize, energy: &[f32], drops: &[(f64, f64, bool)]) -> [Vec<f64>; 3] {
    let long = n as f64 / RATE as f64;
    let ticks = || (0..n).map(|i| i as f64 / RATE as f64);
    // Moves, each from wherever the one before it left off: when, how long, where to, and whether it is a leap.
    let mut moves = vec![];
    let mut dives = vec![];
    for (k, &(from, to, big)) in drops.iter().enumerate() {
        moves.push((from, if big { UP } else { UP_SOFTLY }, 1., big));
        let next = drops.get(k + 1).map_or(long, |d| d.0);
        let gap = next - to;
        if k + 1 == drops.len() && gap < LAST || gap < CLOSE {
            continue;
        }
        moves.push((to, DOWN.min(0.82 * gap), 0., false));
    }
    // A song that ends low is seen whole at last.
    if long > 40. && moves.last().is_none_or(|m| m.2 < 0.5) {
        moves.push((long - 15., 10., 1., false));
    }
    let strong: Vec<_> = (0..n).map(|i| energy.get(i).copied().map_or(0., f64::from)).collect();
    let strong = blurred(&strong, (VISIT / 2.) as usize * RATE);
    let mut end = 0.;
    for k in 0..=drops.len() {
        // After the last drop comes the climb the song ends with.
        let (from, to) = drops.get(k).map_or((long - 15., long), |d| (d.0, d.1));
        let gap = from - end;
        if gap > LONELY {
            // Clear of what was before it and of the build after it. Of equals, the one nearest the middle.
            let (mid, half) = (0.5 * (end + from), 0.5 * gap);
            let worth = |t: f64| strong[((t * RATE as f64) as usize).min(n - 1)] - 0.08 * (t - mid).abs() / half;
            let best = (0..).map(|k| end + 28. + k as f64 * 0.5).take_while(|t| t + 30. < from).max_by(|&a, &b| worth(a).total_cmp(&worth(b)));
            if let Some(at) = best {
                moves.push((at - 0.5 * VISIT, GENTLY, 1., false));
                moves.push((at + 0.5 * VISIT, GENTLY, 0., false));
            }
        }
        if k < drops.len() && gap.min(8.) > CLOSE {
            dives.push((from - gap.min(8.), from));
        }
        end = to;
    }
    moves.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut rise = Vec::with_capacity(n);
    let (mut k, mut start, mut now) = (0, 0., 0.);
    for t in ticks() {
        while k < moves.len() && t >= moves[k].0 {
            (start, k) = (now, k + 1);
        }
        if k > 0 {
            let (from, lasts, to, leap) = moves[k - 1];
            let x = ((t - from) / lasts).clamp(0., 1.);
            // A leap is at full speed almost at once and glides to its height.
            let go = if leap { 1. - (1. - x * x / (x + 0.06) * 1.06).max(0.).powi(3) } else { smoother(x) };
            now = start + (to - start) * go;
        }
        rise.push(now);
    }
    let deep = |t: f64, (from, drop): (f64, f64)| if t < drop { smoother((t - from) / (drop - from - 0.6)) } else { 1. - smoother((t - drop - 0.6) / 2.4) };
    let dive = ticks().map(|t| dives.iter().map(|&d| deep(t, d)).fold(0., f64::max)).collect();
    // Straight over the record when it is first seen whole and at the very end, leaning over it in between.
    let mut lean = Vec::with_capacity(n);
    let (mut at, mut speed, ease) = (1., 0., 1.3);
    for t in ticks() {
        let over = drops.iter().any(|&(from, _, big)| big && (from - 1. ..from + 4.2).contains(&t)) || t > long - 9.;
        let to = if over { 0. } else { 1. };
        speed += (ease * ease * (to - at) - 2. * ease * speed) / RATE as f64;
        at += speed / RATE as f64;
        lean.push(at);
    }
    [rise, dive, lean]
}

/// The left and the right channel's loudness at each tick, 1 the loudest there is in the song.
fn sides(pcm: &[[f32; 2]], n: usize) -> [Vec<f64>; 2] {
    let hop = SR / RATE;
    let loud = [0, 1].map(|c| {
        let at = |i: usize| {
            let piece = &pcm[(i * hop).min(pcm.len())..((i + 1) * hop).min(pcm.len())];
            (piece.iter().map(|x| f64::from(x[c]).powi(2)).sum::<f64>() / piece.len().max(1) as f64).sqrt()
        };
        blurred(&(0..n).map(at).collect::<Vec<_>>(), 2)
    });
    let top = loud.iter().flatten().copied().fold(1e-6, f64::max);
    loud.map(|side| side.into_iter().map(|v| v / top).collect())
}

fn pitch(row: &[f32; BANDS], c: usize) -> f64 {
    row[c * WIDE..][..WIDE].iter().map(|&v| f64::from(v)).sum::<f64>() / WIDE as f64
}

/// How high over the land the low flight is at each tick, in ridges: lower where the land about it lies low, so that a quiet song has
/// mountains too.
fn over(spec: &[[f32; BANDS]], sides: &[Vec<f64>; 2]) -> Vec<f64> {
    let n = sides[0].len();
    let ridge = |i: usize| 0.20 + 0.31 * (sides[0][i] + sides[1][i]) + 0.45 * spec.get(i).map_or(0., |row| pitch(row, 9)).powi(2);
    // The land in view was played since 4 s ago or will be within 18 s. Its high places count most.
    let about = blurred(&(0..n).map(|i| ridge(i).powi(4)).collect::<Vec<_>>(), 11 * RATE);
    let high: Vec<_> = (0..n).map(|i| (0.78 + 1.15 * about[(i + 7 * RATE).min(n - 1)].powf(0.25)).min(1.72)).collect();
    blurred(&blurred(&high, 2 * RATE), 2 * RATE)
}

fn land(spec: &[[f32; BANDS]], energy: &[f32], sides: &[Vec<f64>; 2], drops: &[(f64, f64, bool)], spin: &[f64], turns: f64) -> Vec<u8> {
    let mut out = vec![0; ROWS * COLS * 4];
    if spec.is_empty() {
        return out;
    }
    let n = spec.len();
    let heat: Vec<_> = (0..n)
        .map(|i| {
            let t = i as f64 / RATE as f64;
            let drop = drops.iter().any(|&(a, b, _)| (a..b).contains(&t));
            0.55 * energy.get(i).copied().map_or(0., f64::from).clamp(0., 1.) + if drop { 0.45 } else { 0. }
        })
        .collect();
    let heat = blurred(&heat, 4);
    let byte = |v: f64| (v.clamp(0., 1.) * 255. + 0.5) as u8;
    for (k, row) in out.chunks_exact_mut(4 * COLS).enumerate() {
        let edge = |k: usize| spin.partition_point(|&s| s < k as f64 / ROWS as f64 * turns);
        // Where the middle of this row was played, between two ticks, and every tick inside the row.
        let mid = (k as f64 + 0.5) / ROWS as f64 * turns;
        let hi = spin.partition_point(|&s| s < mid).clamp(1, spin.len() - 1);
        let part = ((mid - spin[hi - 1]) / (spin[hi] - spin[hi - 1]).max(1e-12)).clamp(0., 1.);
        let inside = edge(k)..edge(k + 1);
        let read = |of: &dyn Fn(usize) -> f64| {
            let between = of(hi - 1) * (1. - part) + of(hi) * part;
            inside.clone().map(of).fold(between, f64::max)
        };
        let shared = [read(&|i| sides[0][i.min(n - 1)].sqrt()), read(&|i| sides[1][i.min(n - 1)].sqrt()), read(&|i| heat[i.min(n - 1)])].map(byte);
        for (c, pixel) in row.chunks_exact_mut(4).enumerate() {
            pixel[0] = byte(read(&|i| pitch(&spec[i.min(n - 1)], c)));
            pixel[1..].copy_from_slice(&shared);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: usize = RATE;

    /// 100 s: quiet, a drop from 40 to 55 s, a close one from 57 to 65 s, quiet to the end.
    fn song() -> Record {
        let loud = |i: usize| (40 * S..65 * S).contains(&i);
        let spec: Vec<_> = (0..100 * S)
            .map(|i| {
                let mut row = [if loud(i) { 0.6 } else { 0.1 }; BANDS];
                if (20 * S..20 * S + 30).contains(&i) {
                    row[40..44].fill(1.);
                }
                row
            })
            .collect();
        let mut sum = 0.;
        let flow: Vec<_> = (0..100 * S).map(|i| (sum += if loud(i) { 1.4 } else { 0.5 } / S as f32, sum).1).collect();
        let energy: Vec<_> = (0..100 * S).map(|i| if loud(i) { 1. } else { 0.2 }).collect();
        let pcm: Vec<_> = (0..100 * SR).map(|i| if loud(i * S / SR) { [0.5, 0.25] } else { [0.05, 0.] }).collect();
        Record::new(&spec, &flow, &energy, &pcm, &[(40., 55., true), (57., 65., true)])
    }

    #[test]
    fn the_whole_song_is_on_the_record_and_a_note_is_where_it_was_played() {
        let r = song();
        assert!(r.spin.is_sorted() && r.spin[0] == 0. && (r.spin.last().unwrap() - r.turns).abs() < 1e-9);
        let lit: Vec<_> = (0..ROWS).filter(|k| r.land[(k * COLS + 10) * 4] == 255).collect();
        let place = |tick: usize| (r.spin[tick] / r.turns * ROWS as f64) as usize;
        assert!(lit[0].abs_diff(place(20 * S)) <= 1 && lit.last().unwrap().abs_diff(place(20 * S + 29)) <= 1, "{lit:?}");
        let there = |s: usize| &r.land[place(s * S) * COLS * 4..][..4];
        assert!(there(50)[1] > there(50)[2] && there(50)[3] > there(30)[3], "{:?} {:?}", there(50), there(30));
    }

    #[test]
    fn the_flight_goes_up_on_a_drop_stays_up_for_a_close_one_and_never_jumps() {
        let r = song();
        let at = |t: f64| r.at((t * 60.) as usize, 60);
        assert_eq!((at(39.9).shot[0], at(43.).shot[0], at(56.5).shot[0], at(64.).shot[0]), (0., 1., 1., 1.));
        assert!(at(40.5).shot[0] > 0.3, "{}", at(40.5).shot[0]);
        assert_eq!((at(73.).shot[0], at(99.).shot[0]), (0., 1.));
        assert!(at(39.8).shot[2] == 1. && at(31.).shot[2] == 0. && at(56.5).shot[2] == 0.);
        assert!(at(43.).lean[0] < 0.25 && at(54.).lean[0] > 0.9);
        // Lower over the quiet land than over the loud.
        assert!((0.9..1.2).contains(&at(5.).lean[2]) && at(50.).lean[2] > at(5.).lean[2] + 0.2, "{} {}", at(5.).lean[2], at(50.).lean[2]);
        for curve in [&r.rise, &r.dive, &r.lean, &r.over] {
            assert!(curve.windows(2).all(|w| (w[1] - w[0]).abs() < 0.035), "{:?}", curve.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0., f64::max));
        }
    }

    #[test]
    fn a_long_way_without_a_drop_is_seen_from_above_where_it_is_strongest() {
        let long = 200;
        let flow: Vec<_> = (0..long * S).map(|i| i as f32 / S as f32).collect();
        let energy: Vec<_> = (0..long * S).map(|i| if (120 * S..140 * S).contains(&i) { 0.9 } else { 0.3 }).collect();
        let r = Record::new(&vec![[0.3; BANDS]; long * S], &flow, &energy, &vec![[0.2; 2]; long * SR], &[]);
        let high = |t: usize| r.at(t * 60, 60).shot[0];
        assert_eq!((high(110), high(131), high(150), high(180), high(199)), (0., 1., 0., 0., 1.));
        assert!(r.rise.windows(2).all(|w| (w[1] - w[0]).abs() < 0.01));
    }

    #[test]
    fn it_reads_the_same_at_every_rate_and_a_short_silence_is_a_record_too() {
        let r = song();
        for fps in [24, 25, 30, 50] {
            assert!((r.at(41 * fps, fps).shot[0] - r.at(41 * 60, 60).shot[0]).abs() < 1e-9, "{fps}");
        }
        let none = Record::new(&[], &[], &[], &[], &[]);
        assert!(none.at(3, 60).spin.iter().all(|v| v.is_finite()) && none.land.iter().all(|&v| v == 0));
    }
}
