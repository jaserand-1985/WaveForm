//! What Inscribed has to know ahead (`shaders/scenes/inscribed.glsl`), worked out once a song.
//!
//! Words are painted on a torn cloth all song long, a letter at a time, and each letter is begun on a beat. The clouds before the
//! sun open on the drops and close again after them, the wind goes with the music, and the eye is near the brush while the song is
//! quiet and thrown back to the whole cloth by a drop, which is raised high on it. A shader sees one frame and the last 4.27 s of
//! sound: it knows neither the beat that is still to come nor how long ago the last drop was over.

use crate::analyze::RATE;

/// Letters there are to paint. The shader has the words.
pub const LETTERS: usize = 70;
/// Seconds at the song's end in which nothing is painted any more and light goes through the words, and the most of a short song.
pub const REST: f64 = 10.6;
pub const REST_SHARE: f64 = 0.12;
/// How far from its even place a letter may be begun, as a share of the time it has.
const EARLY: f64 = 0.4;

/// Drops closer than this are one, for the light and for the view.
const CLOSE: f64 = 3.5;
/// How near the eye is at first, and the seconds it takes to its usual place near the brush (1). 0 is the whole cloth.
const FIRST: f64 = 1.6;
const RETREAT: f64 = 15.;
/// Seconds the eye takes: thrown back by a big drop, back by itself, and near again.
const THROWN: f64 = 2.8;
const BACK: f64 = 5.;
const COMES: f64 = 7.;
/// Drops that go on for longer than this have the eye come nearer once, where they are calmest: how near, for what share of them,
/// within these seconds.
const LONG: f64 = 44.;
const VISIT: f64 = 0.5;
const STAYS: f64 = 0.28;
const STAY: (f64, f64) = (14., 30.);

/// How light it is before the first drop (at the song's start, and as the drop nears), between drops, and after the last one.
/// 1 is the sun with the clouds away from it.
const NIGHT: (f64, f64) = (0.04, 0.24);
const CLOUDED: f64 = 0.10;
const EVENING: f64 = 0.46;
/// What the last drops have more than those before them.
const GLORY: f64 = 0.16;
/// How far up the staff is held between drops: 0 as before the first one, 1 raised high.
const HELD: f64 = 0.4;
/// The light bursts out this many seconds before a big drop lands, so that it is there on the beat.
const SOONER: f64 = 0.07;
/// The words catch fire on a drop: how brightly on one that is not big, and the seconds they take to cool.
const SOFTLY: f64 = 0.5;
const COOLS: f64 = 2.2;

/// What the shader is told about one frame: each value, and how fast it changes a second.
pub struct Page {
    /// x: letters the painting is ahead of an even pace, y its pace. z: how near the eye is, w its pace.
    pub quill: [f64; 4],
    /// x: how light it is, y its pace. z: how hard the wind blows, w its pace.
    pub weather: [f64; 4],
    /// x: how far up the staff is raised, y its pace. z: how much the words are on fire, w its pace.
    pub banner: [f64; 4],
}

/// Each at every tick of the analysis' rate.
pub struct Quill {
    ahead: Vec<f64>,
    near: Vec<f64>,
    day: Vec<f64>,
    wind: Vec<f64>,
    raised: Vec<f64>,
    fire: Vec<f64>,
}

impl Quill {
    /// `long` seconds of a song, the `beats` a metronome swings to in it (`BeatMap::swings`), the start and end of each drop in
    /// seconds and whether it is a big one, and the sections' intensity at the analysis' rate.
    pub fn new(long: f64, beats: &[f64], drops: &[(f64, f64, bool)], energy: &[f32]) -> Self {
        let n = (long * RATE as f64).ceil().max(1.) as usize + 1;
        let energy: Vec<_> = (0..n).map(|i| energy.get(i.min(energy.len().saturating_sub(1))).copied().map_or(0., f64::from)).collect();
        let mut parts: Vec<(f64, f64, bool)> = vec![];
        for &(from, to, big) in drops {
            match parts.last_mut() {
                Some(last) if from - last.1 < CLOSE => last.1 = last.1.max(to),
                _ => parts.push((from, to, big)),
            }
        }
        let letters = letters(long, beats);
        let near = near(n, long, &parts, &energy, letters[LETTERS - 1]);
        let [day, wind, raised] = weather(n, long, &parts, &energy);
        Self { ahead: ahead(n, &letters), near, day, wind, raised, fire: fire(n, drops) }
    }

    pub fn at(&self, i: usize, fps: usize) -> Page {
        let x = i as f64 * RATE as f64 / fps as f64;
        let read = |curve: &[f64]| {
            let (now, next) = (sample(curve, x), sample(curve, x + 1.));
            [now, (next - now) * RATE as f64]
        };
        let pair = |a: &[f64], b: &[f64]| {
            let ([a, b], [c, d]) = (read(a), read(b));
            [a, b, c, d]
        };
        Page { quill: pair(&self.ahead, &self.near), weather: pair(&self.day, &self.wind), banner: pair(&self.raised, &self.fire) }
    }
}

fn sample(curve: &[f64], x: f64) -> f64 {
    let last = curve.len() - 1;
    let x = x.clamp(0., last as f64);
    let lo = x as usize;
    curve[lo] + (curve[(lo + 1).min(last)] - curve[lo]) * (x - lo as f64)
}

fn smoother(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * x * (x * (x * 6. - 15.) + 10.)
}

/// Seconds each letter has. The shader's `each` is the same (`tests/every_scene.rs`).
fn each(long: f64) -> f64 {
    (long - REST.min(REST_SHARE * long)) / LETTERS as f64
}

/// When each letter is begun, on the beat nearest to its even place, and at last when all are done.
fn letters(long: f64, beats: &[f64]) -> Vec<f64> {
    let each = each(long);
    let on = |even: f64| {
        let near = beats.iter().copied().min_by(|a, b| (a - even).abs().total_cmp(&(b - even).abs()));
        near.filter(|b| *b >= 0. && (b - even).abs() <= EARLY * each).unwrap_or(even)
    };
    (0..LETTERS).map(|i| on(i as f64 * each)).chain([LETTERS as f64 * each]).collect()
}

/// How many letters the painting is ahead of an even pace at each tick.
fn ahead(n: usize, letters: &[f64]) -> Vec<f64> {
    let each = letters[LETTERS] / LETTERS as f64;
    let mut k = 0;
    (0..n)
        .map(|i| {
            let t = i as f64 / RATE as f64;
            while k < LETTERS && t >= letters[k + 1] {
                k += 1;
            }
            if each <= 0. || k == LETTERS {
                return 0.;
            }
            let painted = if t < letters[0] { (t - letters[0]) / each } else { k as f64 + (t - letters[k]) / (letters[k + 1] - letters[k]) };
            painted - t / each
        })
        .collect()
}

/// The mean of `x` over `wide` ticks from each one on.
fn means(x: &[f64], wide: usize) -> Vec<f64> {
    let mut total = vec![0.; x.len() + 1];
    for (i, v) in x.iter().enumerate() {
        total[i + 1] = total[i] + v;
    }
    (0..=x.len().saturating_sub(wide)).map(|i| (total[(i + wide).min(x.len())] - total[i]) / wide.max(1) as f64).collect()
}

/// How near the eye is at each tick.
fn near(n: usize, long: f64, parts: &[(f64, f64, bool)], energy: &[f64], last_letter: f64) -> Vec<f64> {
    let tick = |t: f64| ((t * RATE as f64) as usize).min(n - 1);
    // Ways, each from wherever the one before it left off: when, how long, where to, and whether a drop throws it there.
    let first = parts.first().map_or(0.22 * long, |p| p.0);
    let mut ways = vec![(0., RETREAT.min(0.5 * first), 1., false)];
    // Nearer for a while where it is calmest between two moments.
    let visit = |ways: &mut Vec<_>, from: f64, to: f64, how: f64| {
        let stays = (STAYS * (to - from)).clamp(STAY.0, STAY.1);
        let (lo, hi) = (from + 13., to - 13. - stays);
        if hi <= lo {
            return;
        }
        let mean = means(energy, (stays * RATE as f64) as usize);
        let best = (tick(lo)..=tick(hi).min(mean.len() - 1)).min_by(|&a, &b| mean[a].total_cmp(&mean[b])).expect("lo is before hi");
        let at = best as f64 / RATE as f64;
        ways.push((at - 1., COMES, how, false));
        ways.push((at + stays, BACK + 1., 0., false));
    };
    if parts.is_empty() {
        ways.push((first, 2. * BACK, 0., false));
        visit(&mut ways, first, long - REST, 0.8);
    }
    for (k, &(from, to, big)) in parts.iter().enumerate() {
        ways.push((from, if big { THROWN } else { BACK }, 0., big));
        if to - from > LONG {
            visit(&mut ways, from, to, VISIT);
        }
        let (gap, how) = parts.get(k + 1).map_or((last_letter - to, 0.62), |next| (next.0 - to, 1.));
        // Half of a way that is cut short would be a jerk.
        if gap > 4. {
            ways.push((to - 0.2, COMES.min(0.85 * gap), how, false));
        }
    }
    // It ends with the whole of it, before the credit.
    let done = last_letter + 1.9_f64.min(0.6 * each(long));
    ways.retain(|w| w.0 < done - 0.5);
    ways.push((done, 4.2_f64.min(0.6 * (long - done)), 0., false));
    ways.sort_by(|a, b| a.0.total_cmp(&b.0));

    let (mut k, mut start, mut now) = (0, FIRST, FIRST);
    (0..n)
        .map(|i| {
            let t = i as f64 / RATE as f64;
            while k < ways.len() && t >= ways[k].0 {
                (start, k) = (now, k + 1);
            }
            let (from, lasts, to, thrown) = ways[k.max(1) - 1];
            let x = ((t - from) / lasts.max(1e-3)).clamp(0., 1.);
            // A throw is at full speed almost at once and glides to its place.
            let go = if thrown { 1. - (1. - x * x / (x + 0.06) * 1.06).max(0.).powi(3) } else { smoother(x) };
            now = start + (to - start) * go;
            now
        })
        .collect()
}

/// How much the words are on fire at each tick.
fn fire(n: usize, drops: &[(f64, f64, bool)]) -> Vec<f64> {
    let lit = |t: f64, &(from, _, big): &(f64, f64, bool)| if t < from { 0. } else { (if big { 1. } else { SOFTLY }) * (-(t - from) / COOLS).exp() };
    (0..n).map(|i| drops.iter().map(|d| lit(i as f64 / RATE as f64, d)).fold(0., f64::max)).collect()
}

/// Something heavy that goes to a value without a jerk: where it is, and how fast it goes.
struct Heavy(f64, f64);

impl Heavy {
    /// One tick nearer to `to`, about 2 / `ease` seconds away. With `stiff` under 1 it goes past it once.
    fn toward(&mut self, to: f64, ease: f64, stiff: f64) -> f64 {
        self.1 += (ease * ease * (to - self.0) - 2. * stiff * ease * self.1) / RATE as f64;
        self.0 += self.1 / RATE as f64;
        self.0
    }
}

/// How light it is, how hard the wind blows and how far up the staff is raised, at each tick.
fn weather(n: usize, long: f64, parts: &[(f64, f64, bool)], energy: &[f64]) -> [Vec<f64>; 3] {
    let first = parts.first().map_or(0.8 * long, |p| p.0).max(1e-3);
    let after = |t: f64| parts.last().is_some_and(|p| t >= p.1);
    let (mut light, mut air, mut staff) = (Heavy(NIGHT.0, 0.), Heavy(0.35, 0.), Heavy(0., 0.));
    let mut out = [0; 3].map(|_| Vec::with_capacity(n));
    for (i, e) in energy.iter().enumerate().take(n) {
        let t = i as f64 / RATE as f64;
        let inside = parts.iter().position(|p| (p.0..p.1).contains(&t));
        let lit = parts.iter().position(|p| (p.0 - if p.2 { SOONER } else { 0. }..p.1).contains(&t));
        let big = inside.is_some_and(|k| parts[k].2);
        // Without a drop it is day by and by.
        let dawn = if parts.is_empty() { smoother(t / first) } else { 0. };
        let (to, ease) = match lit {
            Some(k) => {
                let last = if k > 0 && k + 1 == parts.len() { GLORY } else { 0. };
                let bursts = t - parts[k].0 < 2.5;
                ((0.42 + 0.58 * e).max(if bursts { 0.9 } else { 0. }) + last, [1.2, if parts[k].2 { 14. } else { 3. }][usize::from(bursts)])
            }
            None if parts.is_empty() => (NIGHT.0 + (1. - NIGHT.0) * dawn, 2.),
            None if t < first => (NIGHT.0 + (NIGHT.1 - NIGHT.0) * (t / first).powf(1.5), 2.),
            None if after(t) => (EVENING, 0.9),
            None => (CLOUDED, 1.7),
        };
        out[0].push(light.toward(to, ease, 1.));
        let gust = inside.filter(|_| big).map_or(0., |k| 0.5 * (-(t - parts[k].0) / 1.5).exp());
        let blows = if inside.is_some() { 0.72 + 0.28 * e + gust } else { [0.36, 0.60][usize::from(after(t))] + 0.30 * e };
        out[1].push(air.toward(blows, if blows > air.0 { 5. } else { 1.3 }, 1.));
        out[2].push(match inside {
            Some(_) => staff.toward(1., if big { 3.6 } else { 2. }, 0.62),
            None if parts.is_empty() => staff.toward(dawn, 2., 1.),
            None if t < first => staff.toward(0., 2., 1.),
            None => staff.toward(if after(t) { 1. } else { HELD }, 1.1, 1.),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: usize = RATE;

    /// 200 s: quiet, a drop from 50 to 140 s that is calmer between 80 and 100 s, quiet, a drop from 150 to 180 s, quiet.
    fn song() -> Quill {
        let energy: Vec<f32> = (0..200 * S)
            .map(|i| match i / S {
                50..80 | 100..140 | 150..180 => 0.9,
                80..100 => 0.6,
                _ => 0.1,
            })
            .collect();
        let beats: Vec<f64> = (0..400).map(|k| 0.1 + 0.5 * k as f64).collect();
        Quill::new(200., &beats, &[(50., 90., true), (90.2, 140., false), (150., 180., true)], &energy)
    }

    #[test]
    fn every_letter_is_begun_on_a_beat_and_the_last_before_the_rest() {
        let (q, each) = (song(), (200. - REST) / LETTERS as f64);
        let painted = |i: usize| i as f64 / S as f64 / each + q.ahead[i];
        for k in 0..LETTERS {
            let begun = (0..200 * S).find(|&i| painted(i) >= k as f64 - 1e-9).unwrap() as f64 / S as f64;
            assert!((begun - k as f64 * each).abs() < 0.26, "letter {k} at {begun}");
            let off = (begun - 0.1).rem_euclid(0.5);
            assert!(off.min(0.5 - off) < 0.018, "letter {k} at {begun}");
        }
        assert!((0..200 * S - 1).all(|i| painted(i + 1) > painted(i)));
        assert!((painted(190 * S) - 190. / each).abs() < 1e-9);
    }

    #[test]
    fn a_drop_shows_the_whole_cloth_and_the_quiet_the_brush() {
        let q = song();
        let near = |t: f64| q.at((t * 60.) as usize, 60).quill[2];
        assert_eq!((near(0.), near(20.), near(49.9)), (FIRST, 1., 1.));
        assert!(near(50.8) < 0.5 && near(53.) < 1e-9 && near(149.) > 0.99 && near(153.) < 1e-9, "{} {}", near(50.8), near(149.));
        // Nearer where the long drop is calm, but not as near.
        assert!((near(90.) - VISIT).abs() < 1e-9 && near(125.) < 1e-9, "{} {}", near(90.), near(125.));
        assert!(near(188.) > 0.5 && near(196.) < 1e-9);
        assert!(q.near.windows(2).all(|w| (w[1] - w[0]).abs() < 0.04));
    }

    #[test]
    fn the_clouds_open_on_a_drop_and_most_on_the_last() {
        let q = song();
        let day = |t: f64| q.at((t * 60.) as usize, 60).weather[0];
        assert!(day(0.) < 0.05 && day(49.9) > 0.15 && day(49.9) < 0.3 && day(50.8) > 0.9, "{} {}", day(49.9), day(50.8));
        assert!(day(149.) < 0.15 && day(160.) > day(60.) + 0.1 && (day(196.) - EVENING).abs() < 0.02);
        let wind = |t: f64| q.at((t * 60.) as usize, 60).weather[2];
        assert!(wind(40.) < 0.5 && wind(51.) > 1.1 && wind(70.) > 0.9 && wind(149.) < 0.5);
        for curve in [&q.day, &q.wind, &q.raised] {
            assert!(curve.iter().all(|v| (0. ..1.5).contains(v)) && curve.windows(3).all(|w| (w[2] - 2. * w[1] + w[0]).abs() < 0.06));
        }
    }

    #[test]
    fn it_is_raised_on_a_drop_and_the_words_catch_fire() {
        let q = song();
        let raised = |t: f64| q.at((t * 60.) as usize, 60).banner[0];
        assert!(raised(49.9) == 0. && raised(50.3) < 0.5 && raised(51.) > 0.9 && (raised(70.) - 1.).abs() < 1e-6);
        assert!((raised(149.) - HELD).abs() < 0.02 && raised(151.) > 0.9 && (raised(199.) - 1.).abs() < 0.01, "{}", raised(149.));
        let fire = |t: f64| q.at((t * 60.) as usize, 60).banner[2];
        assert_eq!((fire(49.9), fire(50.), fire(150.)), (0., 1., 1.));
        assert!((fire(50. + COOLS) - (-1_f64).exp()).abs() < 1e-3 && (fire(90.25) - SOFTLY).abs() < 0.02);
    }

    #[test]
    fn any_song_can_be_painted_to_and_every_rate_reads_the_same() {
        for (long, drops) in [(0., vec![]), (0.4, vec![]), (14., vec![(7., 12., true)]), (90., vec![]), (400., vec![(20., 390., false)])] {
            let q = Quill::new(long, &[0.3, 0.9], &drops, &[0.5; 30]);
            for curve in [&q.ahead, &q.near, &q.day, &q.wind, &q.raised, &q.fire] {
                assert!(curve.iter().all(|v| v.is_finite()), "{long} s");
            }
        }
        let q = song();
        for fps in [24, 25, 30, 50] {
            assert!((q.at(51 * fps, fps).quill[2] - q.at(51 * 60, 60).quill[2]).abs() < 1e-9, "{fps}");
        }
    }
}
