//! What Shieldwall has to know ahead (`shaders/scenes/shieldwall.glsl`), worked out once a song.
//!
//! It tells one story, and each part of the song is a part of it: which one a moment belongs to depends on the drops still to
//! come, on which of the breaks is the longest, and on where the music stops. A shader sees one frame and the last 4.27 s of sound.

use crate::analyze::RATE;

/// The parts of the story in the order it is told. The shader numbers them the same way (`tests/every_scene.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Act {
    /// The song's quiet beginning.
    Hill,
    /// The last of it before the first drop, from where the drums come in.
    Rise,
    /// The first drop.
    Host,
    /// Between drops, before the fall.
    March,
    /// The drops between the first one and the fall.
    Crescent,
    /// The longest break: the fall. And from where the music gets up again in it.
    Rain,
    Sunbreak,
    /// The drop after it, when it is not the last.
    Count,
    /// The band stops after that.
    Dark,
    /// Between drops, after the fall.
    Night,
    /// The last drop.
    Sunrise,
    /// All that comes after it.
    Home,
}
use Act::*;

/// Names of the acts in the shader, in the same order.
pub const NAMES: [&str; 12] = ["HILL", "RISE", "HOST", "MARCH", "CRESCENT", "RAIN", "SUNBREAK", "COUNT", "DARK", "NIGHT", "SUNRISE", "HOME"];

/// Drops closer than this are one.
const CLOSE: f64 = 3.5;
/// Beats in a phrase. A drop is over with its last whole phrase, when what is left of it is under this share of one.
const PHRASE: usize = 16;
const LEFT: f64 = 0.65;
/// The bass is gone under this, and the band has stopped when it is gone for so long, beginning this long before a drop is over
/// or after it.
const GONE: f64 = 0.45;
const STOPPED: f64 = 1.2;
const ROUND: (f64, f64) = (1.5, 3.);
/// Where the drums come in: so long before the first drop, and at most this share of what is before it.
const RISES: (f64, f64) = (8., 24.);
const RISE_SHARE: f64 = 0.55;
/// Where the music gets up again in the fall: between these shares of it.
const BREAKS: (f64, f64) = (0.45, 0.88);
/// Seconds before and after a moment that say how far the music steps up there.
const STEP: f64 = 5.;
/// The music holds its breath before a drop: within these seconds, when it is under this share of what it was.
const HUSH: f64 = 3.;
const HUSHED: (f64, f64) = (0.86, 0.55);
/// Seconds a hit takes to count.
const COUNTS: f64 = 0.42;
/// Hits lighter than this do not.
const LIGHT: f64 = 0.4;

/// What there is to hear, each curve at the analysis' rate.
pub struct Heard<'a> {
    /// Seconds the song lasts.
    pub long: f64,
    /// The start and end of each drop in seconds, and whether it is a big one.
    pub drops: &'a [(f64, f64, bool)],
    /// The beats a metronome swings to (`BeatMap::swings`).
    pub beats: &'a [f64],
    /// The drum hits: seconds, and how hard.
    pub hits: &'a [(f64, f64)],
    pub bass: &'a [f64],
    pub level: &'a [f64],
}

/// What the shader is told about one frame.
pub struct Cue {
    /// The act, seconds since it began, seconds it lasts, how much the music holds its breath, 0 to 1.
    pub act: [f64; 4],
    /// Beats since the one nearest to its beginning, their pace a second; how far its hits have counted, 0 to 1, the pace of that.
    pub beat: [f64; 4],
    /// How much of its sound has been heard, 0 to 1, the pace of that; the act before and the one after, −1 if there is none.
    pub heard: [f64; 4],
}

pub struct Muster {
    /// Each act and when it begins, and at last the song's end.
    acts: Vec<(Act, f64)>,
    long: f64,
    /// At every tick: beats since the act began, how far its hits have counted, how much of it has been heard, the hush.
    beats: Vec<f64>,
    count: Vec<f64>,
    heard: Vec<f64>,
    hush: Vec<f64>,
}

impl Muster {
    pub fn new(song: &Heard) -> Self {
        let n = (song.long * RATE as f64).ceil().max(1.) as usize + 1;
        let acts = acts(song);
        let place = |t: f64| acts.iter().rposition(|a| t >= a.1).unwrap_or(0);
        let ends = |k: usize| acts.get(k + 1).map_or(song.long, |a| a.1);
        // Beats since the song began. An act counts its own from the beat nearest to where it begins, so that a whole number is always a beat.
        let steady: Vec<f64> = (0..n).map(|i| number(song.beats, i as f64 / RATE as f64)).collect();
        let (mut count, mut heard) = (vec![0.; n], vec![0.; n]);
        for (k, &(act, from)) in acts.iter().enumerate() {
            let (a, b) = (tick(from, n), tick(ends(k), n));
            let inside = |t: &f64| (from - 0.05..ends(k) - 0.05).contains(t);
            let struck: Vec<_> = song.hits.iter().filter(|h| inside(&h.0) && h.1 >= LIGHT).copied().collect();
            let even: Vec<_> = song.beats.iter().filter(|b| inside(b)).map(|&b| (b, 1.)).collect();
            // A quiet beginning has few drums: there each beat counts.
            let steps = if act == Hill || struck.len() * 2 < even.len() / 2 { even } else { struck };
            let all: f64 = steps.iter().map(|s| s.1).sum();
            let (mut sum, floor) = (0., if act == Dark { 0.55 } else { 0. });
            for i in a..b {
                let t = i as f64 / RATE as f64;
                count[i] =
                    if all > 0. { steps.iter().map(|s| s.1 * ease((t - s.0) / COUNTS)).sum::<f64>() / all } else { (t - from) / (ends(k) - from).max(1e-3) };
                heard[i] = sum;
                sum += (at(song.level, i) - floor).max(0.);
            }
            for v in &mut heard[a..b] {
                *v /= sum.max(1e-9);
            }
        }
        let beats = (0..n).map(|i| steady[i] - number(song.beats, acts[place(i as f64 / RATE as f64)].1).round()).collect();
        Self { hush: hush(n, &acts, song.level), acts, long: song.long, beats, count, heard }
    }

    pub fn at(&self, i: usize, fps: usize) -> Cue {
        let t = i as f64 / fps as f64;
        // A frame that is the act's first counts as in it, whatever the last bit of its time says.
        let k = self.acts.iter().rposition(|a| t >= a.1 - 1e-6).unwrap_or(0);
        let (act, from) = self.acts[k];
        let to = self.acts.get(k + 1).map_or(self.long, |a| a.1);
        let last = tick(to, self.beats.len()).max(1) - 1;
        let x = t * RATE as f64;
        // Each with its pace, both of this act alone.
        let read = |curve: &[f64]| {
            let (now, next) = (sample(curve, x, last), sample(curve, x + 1., last));
            [now, (next - now) * RATE as f64]
        };
        let ([beats, pace], [count, counting], [heard, hearing]) = (read(&self.beats), read(&self.count), read(&self.heard));
        let other = |k: Option<usize>| k.and_then(|k| self.acts.get(k)).map_or(-1., |a| a.0 as usize as f64);
        Cue {
            act: [act as usize as f64, t - from, to - from, sample(&self.hush, x, last)],
            beat: [beats, pace, count, counting],
            heard: [heard, hearing, other(k.checked_sub(1)), other(Some(k + 1))],
        }
    }
}

fn tick(t: f64, n: usize) -> usize {
    ((t.max(0.) * RATE as f64).round() as usize).min(n)
}

fn at(curve: &[f64], i: usize) -> f64 {
    curve.get(i.min(curve.len().saturating_sub(1))).copied().unwrap_or(0.)
}

fn sample(curve: &[f64], x: f64, last: usize) -> f64 {
    let last = last.min(curve.len() - 1);
    let x = x.clamp(0., last as f64);
    let lo = x as usize;
    curve[lo] + (curve[(lo + 1).min(last)] - curve[lo]) * (x - lo as f64)
}

fn ease(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

fn mean(curve: &[f64], from: f64, to: f64) -> f64 {
    let (a, b) = (tick(from, curve.len()), tick(to, curve.len()));
    if b > a { curve[a..b].iter().sum::<f64>() / (b - a) as f64 } else { 0. }
}

/// The beat a moment is, with what of the next one has gone by.
fn number(beats: &[f64], t: f64) -> f64 {
    let k = beats.partition_point(|b| *b <= t);
    match (k.checked_sub(1).map(|j| beats[j]), beats.get(k)) {
        (Some(a), Some(&b)) => k as f64 - 1. + (t - a) / (b - a).max(1e-6),
        (Some(a), None) => k as f64 - 1. + (t - a) / 0.5,
        (None, Some(&b)) => (t - b) / 0.5,
        (None, None) => t / 0.5,
    }
}

/// The parts of the song.
fn acts(song: &Heard) -> Vec<(Act, f64)> {
    let long = song.long;
    let mut parts: Vec<(f64, f64)> = vec![];
    for &(from, to, _) in song.drops {
        match parts.last_mut() {
            Some(last) if from - last.1 < CLOSE => last.1 = last.1.max(to),
            _ => parts.push((from, to)),
        }
    }
    for part in &mut parts {
        part.1 = whole(song.beats, *part);
    }
    if parts.is_empty() {
        // No drop: the hill, a march, a night and home again.
        let shares = [(Hill, 0.), (March, 0.28), (Night, 0.58), (Home, 0.86)];
        return shares.map(|(act, share)| (act, share * long)).into_iter().filter(|a| a.0 == Hill || a.1 < long).collect();
    }

    let first = parts[0].0;
    let mut out = vec![(Hill, 0.)];
    let earliest = (first - RISES.1).max((1. - RISE_SHARE) * first);
    if let Some(from) = steps_up(song, earliest, first - RISES.0.min(0.5 * first), first) {
        out.push((Rise, from));
    }
    // The longest break is the fall.
    let gaps: Vec<f64> = parts.windows(2).map(|w| w[1].0 - w[0].1).collect();
    let fall = (0..gaps.len()).max_by(|&a, &b| gaps[a].total_cmp(&gaps[b]).then(b.cmp(&a)));
    for (k, &(from, to)) in parts.iter().enumerate() {
        let after = fall.is_some_and(|f| k > f);
        out.push(match k {
            0 => (Host, from),
            _ if k + 1 == parts.len() => (Sunrise, from),
            _ if fall.is_some_and(|f| k == f + 1) => (Count, from),
            _ => (Crescent, from),
        });
        let Some(next) = parts.get(k + 1).map(|p| p.0) else {
            out.push((Home, to));
            continue;
        };
        if fall == Some(k) {
            out.push((Rain, to));
            let gap = next - to;
            if let Some(up) = steps_up(song, to + BREAKS.0 * gap, to + BREAKS.1 * gap, to) {
                out.push((Sunbreak, up));
            }
        } else if after {
            match stands(song, to, next) {
                Some((gone, back)) => out.extend([(Dark, gone), (Night, back)]),
                None => out.push((Night, to)),
            }
        } else {
            out.push((March, to));
        }
    }
    out.retain(|a| a.1 < long);
    out
}

/// When a drop's last whole phrase is over, or its end when that is not near.
fn whole(beats: &[f64], (from, to): (f64, f64)) -> f64 {
    let first = number(beats, from).round();
    let phrases = ((number(beats, to) + 0.6 - first) / PHRASE as f64).floor();
    let over = first + phrases * PHRASE as f64;
    let left = (number(beats, to) - over) / PHRASE as f64;
    if phrases < 1. || left > LEFT || over < 0. { to } else { beats.get(over as usize).map_or(to, |b| b.min(to)) }
}

/// The hit between two moments that the music steps up most on, rather one that is whole bars from `bar`.
fn steps_up(song: &Heard, from: f64, to: f64, bar: f64) -> Option<f64> {
    let struck = |a: f64, b: f64| song.hits.iter().filter(|h| (a..b).contains(&h.0)).map(|h| h.1).sum::<f64>();
    let worth = |&(t, weight): &(f64, f64)| {
        let (before, after) = (mean(song.level, t - STEP, t), mean(song.level, t, t + STEP));
        let (few, many) = (struck(t - STEP, t - 0.05), struck(t - 0.05, t + STEP));
        let bars = (number(song.beats, t) - number(song.beats, bar)) / 4.;
        let on = if (bars - bars.round()).abs() < 0.05 { 0.9 } else { 0. };
        on + (after - before) + 0.7 * mean(song.bass, t, t + STEP) - 0.7 * mean(song.bass, t - STEP, t) + 0.12 * (many - few) + 0.25 * weight
    };
    let some = song.hits.iter().filter(|h| (from..to).contains(&h.0) && h.1 >= LIGHT);
    some.max_by(|a, b| worth(a).total_cmp(&worth(b))).map(|h| h.0)
}

/// When the band stops as a drop is over, and when it comes in again.
fn stands(song: &Heard, over: f64, next: f64) -> Option<(f64, f64)> {
    let n = song.bass.len();
    let (from, to) = (tick(over - ROUND.0, n), tick((over + ROUND.1).min(next), n));
    let still = (STOPPED * RATE as f64) as usize;
    let gone = |i: usize| song.bass.get(i..i + still).is_some_and(|b| b.iter().all(|&v| v < GONE));
    let first = (from + 1..to).find(|&i| song.bass[i - 1] >= GONE && gone(i))?;
    let back = (first..n).find(|&i| song.bass[i] >= GONE)?;
    let back = back as f64 / RATE as f64;
    // On the hit that brings it back.
    let hit = song.hits.iter().map(|h| h.0).filter(|h| (h - back).abs() < 0.2).min_by(|a, b| (a - back).abs().total_cmp(&(b - back).abs()));
    (back < next - 2.).then_some((first as f64 / RATE as f64, hit.unwrap_or(back)))
}

/// How much the music holds its breath before a drop at each tick.
fn hush(n: usize, acts: &[(Act, f64)], level: &[f64]) -> Vec<f64> {
    let mut out = vec![0.; n];
    for &(act, at_) in acts {
        if !matches!(act, Host | Crescent | Count | Sunrise) {
            continue;
        }
        let usual = mean(level, at_ - HUSH - 4., at_ - HUSH).max(0.05);
        for (i, v) in out.iter_mut().enumerate().take(tick(at_, n)).skip(tick(at_ - HUSH, n)) {
            *v = 1. - ease((at(level, i) / usual - HUSHED.1) / (HUSHED.0 - HUSHED.1));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: usize = RATE;

    /// 240 s at 120 beats a minute, with four drops, the longest break after the second one, and the band silent after the third.
    fn song() -> Muster {
        let loud = |i: usize| match i as f64 / S as f64 {
            t if t < 30. => 0.3,
            t if (46.5..48.).contains(&t) => 0.1,
            t if (112. ..140.).contains(&t) => 0.35,
            t if (170. ..173.).contains(&t) => 0.6,
            t if t > 230. => 0.2,
            _ => 0.9,
        };
        let deep = |i: usize| match i as f64 / S as f64 {
            t if t < 30. || (46. ..48.).contains(&t) || (112. ..140.).contains(&t) || (170. ..173.).contains(&t) || t > 230. => 0.1,
            _ => 0.9,
        };
        let n = 240 * S;
        let (level, bass): (Vec<_>, Vec<_>) = ((0..n).map(loud).collect(), (0..n).map(deep).collect());
        let beats: Vec<f64> = (0..480).map(|k| 0.5 * k as f64).collect();
        let hits: Vec<_> = beats.iter().map(|&b| (b, if deep((b * S as f64) as usize) > 0.5 { 0.9 } else { 0. })).collect();
        let drops = [(48., 74.5, true), (88., 112., true), (152., 169.8, true), (198., 230., true)];
        Muster::new(&Heard { long: 240., drops: &drops, beats: &beats, hits: &hits, bass: &bass, level: &level })
    }

    #[test]
    fn a_song_is_cut_into_the_acts_of_the_story() {
        let want = [
            (Hill, 0.),
            (Rise, 30.),
            (Host, 48.),
            (March, 72.),
            (Crescent, 88.),
            (Rain, 112.),
            (Sunbreak, 140.),
            (Count, 152.),
            (Dark, 170.),
            (Night, 173.),
            (Sunrise, 198.),
            (Home, 230.),
        ];
        let got = song().acts;
        assert_eq!(got.len(), want.len(), "{got:?}");
        for (g, w) in got.iter().zip(want) {
            assert!(g.0 == w.0 && (g.1 - w.1).abs() < 0.02, "{got:?}");
        }
    }

    #[test]
    fn every_act_counts_from_nothing_to_all_of_it() {
        let m = song();
        for (k, &(act, from)) in m.acts.iter().enumerate() {
            let to = m.acts.get(k + 1).map_or(m.long, |a| a.1);
            let (first, last) = (m.at((from * 60.).round() as usize, 60), m.at((to * 60.).round() as usize - 1, 60));
            assert_eq!((first.act[0], last.act[0]), (act as usize as f64, act as usize as f64), "{act:?}");
            assert!(first.act[1].abs() < 0.02 && (first.act[2] - (to - from)).abs() < 1e-9);
            assert!(first.beat[0].abs() < 0.05 && first.beat[2] < 0.05 && first.heard[0] < 0.01, "{act:?} {:?}", first.beat);
            assert!(last.beat[2] > 0.93 && last.heard[0] > 0.97, "{act:?} {:?} {:?}", last.beat, last.heard);
        }
        // Nothing runs backwards inside an act.
        let ticks: Vec<_> = (0..240 * 60).map(|i| m.at(i, 60)).collect();
        assert!(ticks.windows(2).all(|w| w[0].act[0] != w[1].act[0] || w[1].beat[2] >= w[0].beat[2] - 1e-9 && w[1].heard[0] >= w[0].heard[0] - 1e-9));
        assert!((ticks[60 * 60].beat[1] - 2.).abs() < 1e-6);
    }

    #[test]
    fn the_music_holds_its_breath_before_a_drop_only() {
        let hush = |t: f64| song().at((t * 60.) as usize, 60).act[3];
        assert!(hush(47.5) == 1. && hush(46.) == 0. && hush(49.) == 0. && hush(171.) == 0. && hush(10.) == 0.);
    }

    #[test]
    fn any_song_has_a_story() {
        for (long, drops) in [
            (0., vec![]),
            (0.4, vec![]),
            (90., vec![]),
            (14., vec![(7., 12., true)]),
            (100., vec![(0.2, 99.9, true)]),
            (200., vec![(60., 90., false), (150., 180., true)]),
            (400., vec![(20., 60., true), (90., 100., true), (101., 130., true), (200., 260., true), (300., 340., true), (350., 390., true)]),
        ] {
            let beats: Vec<f64> = (0..(2. * long) as usize).map(|k| 0.5 * k as f64).collect();
            let hits: Vec<_> = beats.iter().map(|&b| (b, 0.8)).collect();
            let flat = vec![0.6; (long * S as f64) as usize + 1];
            let m = Muster::new(&Heard { long, drops: &drops, beats: &beats, hits: &hits, bass: &flat, level: &flat });
            assert_eq!(m.acts[0], (Hill, 0.));
            assert!(m.acts.windows(2).all(|w| w[0].1 < w[1].1), "{long} s: {:?}", m.acts);
            for i in 0..(long * 24.) as usize {
                let c = m.at(i, 24);
                assert!([c.act, c.beat, c.heard].as_flattened().iter().all(|v| v.is_finite()), "{long} s, frame {i}");
            }
        }
    }
}
