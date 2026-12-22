//! The climax Phoenix Rising saves its bird for (`shaders/scenes/phoenix_rising.glsl`), found once a song.
//!
//! Its volcano erupts on every drop but one: on the last big one, the ball of fire that has grown over the crater bursts into
//! the phoenix. A shader sees one frame and the last 4.27 s of sound, so when that is, how the ball grows up to it and where
//! the cover hangs all the while are worked out here.

use std::f64::consts::PI;

use crate::analyze::RATE;

/// Seconds the bird should have. A drop with less of the song after it is not the climax while another one has more.
const ROOM: f64 = 12.;
/// The ball grows for this share of the time since the drop before, within these seconds.
const SHARE: f64 = 0.7;
const GROWS: (f64, f64) = (4., 16.);
/// The share of its growth that the drum hits give it, and the seconds each one takes to do so.
const FED: f64 = 0.5;
const GULP: f64 = 0.3;
/// Where the cover hangs as the ball bursts, and as the heart of the bird, with its size there. The shader's `aim` moves the
/// mountain with it.
const BURST: f64 = 0.415;
const HEART: (f64, f64) = (0.15, 0.185);
/// Seconds the burst throws the view back for (`thrown` in the shader), and when the way home begins and ends, in seconds
/// before the end (`home` in the shader).
const THROWN: f64 = 2.4;
const HOME: (f64, f64) = (10., 1.);

pub struct Climax {
    /// Seconds into the song.
    pub at: f64,
    /// When the ball begins to grow, and how long the song is.
    begins: f64,
    long: f64,
    /// How big the ball is from then on, 0 to 1, at each tick of the analysis' rate.
    ball: Vec<f64>,
}

impl Climax {
    /// `drops` are the start and end of each drop in seconds, and whether it is a big one. `energy` is the sections'
    /// intensity at the analysis' rate, `kicks` the drum hits: seconds, and how heavy.
    pub fn new(long: f64, drops: &[(f64, f64, bool)], energy: &[f32], kicks: &[(f64, f64)]) -> Self {
        let last = |big: bool, room: f64| drops.iter().rev().find(|d| (d.2 || !big) && long - d.0 >= room).map(|d| d.0);
        let at = last(true, ROOM).or_else(|| last(false, ROOM)).or_else(|| last(true, 0.)).or_else(|| last(false, 0.));
        let at = at.unwrap_or_else(|| strongest(long, energy, kicks));
        let before = drops.iter().filter(|d| d.0 < at).map(|d| d.1.min(at)).fold(0., f64::max);
        let begins = (at - (SHARE * (at - before)).clamp(GROWS.0, GROWS.1)).max(0.);
        Self { at, begins, long, ball: swell(begins, at, kicks) }
    }

    /// Seconds since the climax, less than 0 before it; how far the ball has grown, 0 to 1, and its pace a second; seconds
    /// since it began to.
    pub fn at(&self, i: usize, fps: usize) -> [f64; 4] {
        let t = i as f64 / fps as f64;
        let x = (t - self.begins) * RATE as f64;
        let (now, next) = (sample(&self.ball, x), sample(&self.ball, x + 1.));
        [t - self.at, now, (next - now) * RATE as f64, t - self.begins]
    }

    /// The cover's middle and its resting radius. `rest` is where it hangs over the crater until the ball grows round it.
    pub fn disc(&self, i: usize, fps: usize, rest: [f64; 3]) -> [f64; 3] {
        let [age, grown, ..] = self.at(i, fps);
        let mut y = rest[1] + (BURST - rest[1]) * ease(grown);
        let mut r = rest[2];
        if age > 0. {
            let from = (self.long - HOME.0).max(self.at + 2.);
            let lasts = self.long - HOME.1 - from;
            let home = if lasts > 0. { smoother((self.at + age - from) / lasts) } else { 0. };
            let far = thrown(age);
            y += (HEART.0 - y) * far;
            r += (HEART.1 - r) * far;
            y += (rest[1] - y) * home;
            r += (rest[2] - r) * home;
        }
        [rest[0], y, r]
    }
}

/// A song without a drop: where it steps up to its strongest, on a hit.
fn strongest(long: f64, energy: &[f32], kicks: &[(f64, f64)]) -> f64 {
    let mut total = vec![0.; energy.len() + 1];
    for (i, &v) in energy.iter().enumerate() {
        total[i + 1] = total[i] + f64::from(v);
    }
    let mean = |from: f64, to: f64| {
        let [a, b] = [from, to].map(|t| ((t.max(0.) * RATE as f64) as usize).min(energy.len()));
        if b > a { (total[b] - total[a]) / (b - a) as f64 } else { 0. }
    };
    let (from, to) = (0.35 * long, (long - ROOM).max(0.6 * long));
    let worth = |t: f64| 1.6 * mean(t, t + 8.) - 0.6 * mean(t - 8., t);
    let places = (0..=((to - from) * 4.) as usize).map(|k| from + k as f64 / 4.);
    let best = places.max_by(|&a, &b| worth(a).total_cmp(&worth(b)).then(b.total_cmp(&a))).unwrap_or(from);
    kicks.iter().filter(|k| (k.0 - best).abs() < 1.).max_by(|a, b| a.1.total_cmp(&b.1)).map_or(best, |k| k.0)
}

/// How big the ball is at each tick from `begins` to `at`: it grows by itself, by a gulp with every hit, and ever faster.
fn swell(begins: f64, at: f64, kicks: &[(f64, f64)]) -> Vec<f64> {
    let n = ((at - begins) * RATE as f64).ceil() as usize + 1;
    let hits: Vec<_> = kicks.iter().filter(|k| k.0 >= begins && k.0 < at - GULP).collect();
    let weight: f64 = hits.iter().map(|k| k.1).sum();
    let mut pace = vec![if weight > 0. { 1. - FED } else { 1. }; n];
    if weight > 0. {
        let lasts = (GULP * RATE as f64) as usize;
        for &&(when, heavy) in &hits {
            let first = ((when - begins) * RATE as f64) as usize;
            for (k, v) in pace.iter_mut().skip(first).take(lasts).enumerate() {
                *v += FED * heavy / weight * n as f64 * 2. / lasts as f64 * (PI * (k as f64 + 0.5) / lasts as f64).sin().powi(2);
            }
        }
    }
    let mut sum = 0.;
    let ball: Vec<_> = pace.iter().map(|v| (sum, sum += v).0).collect();
    let end = ball[n - 1].max(1e-9);
    ball.into_iter().map(|v| (v / end).powf(1.3)).collect()
}

fn sample(curve: &[f64], x: f64) -> f64 {
    let last = curve.len() - 1;
    let x = x.clamp(0., last as f64);
    let lo = x as usize;
    let hi = (lo + 1).min(last);
    curve[lo] + (curve[hi] - curve[lo]) * (x - lo as f64)
}

fn ease(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * (3. - 2. * x)
}

fn smoother(x: f64) -> f64 {
    let x = x.clamp(0., 1.);
    x * x * x * (x * (x * 6. - 15.) + 10.)
}

/// How far the view has been thrown back: at full speed almost at once, then gliding out.
fn thrown(age: f64) -> f64 {
    let x = (age / THROWN).clamp(0., 1.);
    1. - (1. - x * x / (x + 0.05) * 1.05).max(0.).powi(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: usize = RATE;

    fn kicks(from: f64, to: f64) -> Vec<(f64, f64)> {
        (0..).map(|k| (from + 0.5 * k as f64, 0.8)).take_while(|k| k.0 < to).collect()
    }

    #[test]
    fn it_is_the_last_big_drop_that_leaves_the_bird_time() {
        let at = |long: f64, drops: &[(f64, f64, bool)]| Climax::new(long, drops, &[], &[]).at;
        let three = [(30., 45., true), (70., 90., true), (100., 110., false)];
        assert_eq!(at(140., &three), 70.);
        assert_eq!(at(80., &three[..2]), 30., "10 s are not enough while another has more");
        assert_eq!(at(35., &three[..1]), 30., "but better than none");
        assert_eq!(at(140., &three[2..]), 100.);
    }

    #[test]
    fn a_song_without_a_drop_has_it_where_it_steps_up_to_its_strongest_on_a_hit() {
        let energy: Vec<_> = (0..120 * S).map(|i| if (70 * S..95 * S).contains(&i) { 0.8 } else { 0.3 }).collect();
        let hits = [(20., 1.), (70.4, 0.6), (71.5, 1.)];
        assert_eq!(Climax::new(120., &[], &energy, &hits).at, 70.4);
        assert!((Climax::new(120., &[], &energy, &[]).at - 70.).abs() < 0.3);
        for long in [0.1, 3., 20.] {
            let c = Climax::new(long, &[], &[], &[]);
            assert!((0. ..=long).contains(&c.at) && c.disc(1, 60, [0., 0.46, 0.2]).iter().chain(&c.at(1, 60)).all(|v| v.is_finite()), "{long}");
        }
    }

    #[test]
    fn the_ball_grows_with_the_hits_and_is_whole_on_the_climax_at_every_rate() {
        let c = Climax::new(150., &[(40., 60., true), (90., 120., true)], &[], &kicks(80., 90.));
        assert_eq!((c.begins, c.at), (74., 90.));
        assert!(c.ball.is_sorted() && c.ball[0] == 0. && c.ball[c.ball.len() - 1] == 1.);
        let pace = |t: f64| c.at((t * 60.) as usize, 60)[2];
        assert!(pace(85.1) > 1.5 * pace(85.45), "a gulp on the hit, less between two: {} {}", pace(85.1), pace(85.45));
        for fps in [24, 25, 30, 50, 60] {
            let [age, grown, _, since] = c.at(90 * fps, fps);
            assert!(age == 0. && grown == 1. && since == 16., "{fps}: {age} {grown} {since}");
            assert!((c.at(82 * fps, fps)[1] - c.at(82 * 60, 60)[1]).abs() < 1e-9, "{fps}");
        }
        // Close to the drop before it there is less time, but enough to see it.
        assert_eq!(Climax::new(150., &[(40., 60., true), (61., 90., true)], &[], &[]).begins, 57.);
    }

    #[test]
    fn the_cover_goes_into_the_ball_becomes_the_heart_and_comes_home_without_a_jump() {
        let rest = [0., 0.46, 0.2];
        for (long, start) in [(150., 90.), (93., 88.), (101., 90.)] {
            let c = Climax::new(long, &[(start, long, true)], &[], &[]);
            let place = |t: f64| c.disc((t * 60.) as usize, 60, rest);
            assert_eq!(place(start - 20.), rest);
            assert!((place(start)[1] - BURST).abs() < 1e-9 && place(start)[2] == rest[2]);
            let path: Vec<_> = (0..(long * 60.) as usize).map(|i| c.disc(i, 60, rest)).collect();
            let step = |k: usize| path.windows(2).map(|w| (w[1][k] - w[0][k]).abs()).fold(0., f64::max);
            assert!(step(1) < 0.012 && step(2) < 0.002, "{long}: {} {}", step(1), step(2));
        }
        let c = Climax::new(150., &[(90., 120., true)], &[], &[]);
        let near = |t: usize, y: f64, r: f64| (c.disc(t, 60, rest)[1] - y).abs() < 1e-9 && (c.disc(t, 60, rest)[2] - r).abs() < 1e-9;
        assert!(near(120 * 60, HEART.0, HEART.1) && near(150 * 60 - 1, rest[1], rest[2]));
    }
}
