//! The climax Phoenix Rising saves its bird for (`shaders/scenes/phoenix_rising.glsl`), found once a song.
//!
//! Its volcano erupts on every drop but one: on the last big one, the ball of fire that has grown over the crater bursts into
//! the phoenix. The owner can say another one is it, and more than one: on each one after the first, the bird has folded itself
//! into a ball of fire again and is born once more. A shader sees one frame and the last 4.27 s of sound, so when that is, how
//! the ball grows up to it and where the cover hangs all the while are worked out here. So are the two slow things of the song:
//! how the mountain wakes before it, and how the bird climbs away from it into the night.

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
/// The bird folds itself up when the music stops before it is born again: the bass gone for `STILL` seconds, this many dB under
/// what comes after, within `BREATH` seconds of it. Music that does not stop has it fold `FOLDS` seconds before.
const STILL: f64 = 0.6;
const UNDER: f64 = 15.;
const BREATH: (f64, f64) = (6., 1.2);
const FOLDS: f64 = 2.;
/// Once the drop it is born on is over, and not sooner or later than this after it, the bird climbs into the night. Seconds it
/// takes to go up and to come down again, and the least it has to have between the two.
const SOARS: (f64, f64) = (16., 40.);
const CLIMB: f64 = 10.;
const SINK: f64 = 12.;
const ALOFT: f64 = 10.;
/// Seconds into the growing of the next ball that it is down again.
const DOWN: f64 = 4.;
/// How fast it climbs by itself, and with one beat of its wings, in its own measure a second.
const GLIDE: f64 = 0.07;
const BEAT: f64 = 0.55;

/// Seconds since something that does not come.
const NEVER: f64 = -1e3;

/// A ball of fire, and the moment it bursts into the bird. All in seconds into the song.
struct Birth {
    at: f64,
    /// When the ball begins to grow.
    begins: f64,
    /// When the bird that is there folds itself up for it.
    folds: f64,
    /// How big the ball is from `begins` on, 0 to 1, at each tick of the analysis' rate.
    ball: Vec<f64>,
}

impl Birth {
    /// How far the ball has grown, 0 to 1, and its pace a second.
    fn grown(&self, t: f64) -> [f64; 2] {
        let x = (t - self.begins) * RATE as f64;
        let (now, next) = (sample(&self.ball, x), sample(&self.ball, x + 1.));
        [now, (next - now) * RATE as f64]
    }
}

/// A flight into the night: seconds into the song.
struct Soar {
    up: f64,
    down: f64,
    /// How far it has climbed at each tick from `up` on.
    way: Vec<f64>,
}

impl Soar {
    fn new(up: f64, down: f64, kicks: &[(f64, f64)]) -> Self {
        let n = ((down + SINK - up) * RATE as f64).ceil() as usize + 1;
        let mut pace = vec![GLIDE; n];
        for &(at, heavy) in kicks.iter().filter(|k| k.0 >= up - 2.) {
            let first = ((at - up) * RATE as f64).ceil().max(0.) as usize;
            for (i, v) in pace.iter_mut().enumerate().skip(first).take(2 * RATE) {
                let t = i as f64 / RATE as f64 + up - at;
                *v += BEAT * heavy * (1. - (-t / 0.07).exp()) * (-t / 0.30).exp();
            }
        }
        let height = |i: usize| Self::height(up, down, up + i as f64 / RATE as f64);
        let mut way = 0.;
        Self { up, down, way: pace.iter().enumerate().map(|(i, v)| (way, way += v * height(i) / RATE as f64).0).collect() }
    }

    /// How far up it is, 0 over the mountain to 1.
    fn height(up: f64, down: f64, t: f64) -> f64 {
        smoother((t - up) / CLIMB) * (1. - smoother((t - down) / SINK))
    }
}

/// What a climax is told about its song.
pub struct Heard<'a> {
    /// Seconds.
    pub long: f64,
    /// The start and end of each drop in seconds, and whether it is a big one.
    pub drops: &'a [(f64, f64, bool)],
    /// The drops that the owner says are it, in seconds, in order.
    pub marked: &'a [f64],
    /// The sections' intensity, and how loud the bass is in dB, at the analysis' rate.
    pub energy: &'a [f32],
    pub bass: &'a [f64],
    /// The drum hits: seconds, and how heavy.
    pub kicks: &'a [(f64, f64)],
}

pub struct Climax {
    /// Seconds into the song.
    pub at: f64,
    /// It, and each time after it that the bird is born again.
    births: Vec<Birth>,
    soars: Vec<Soar>,
    /// How far the mountain has woken, 0 to 1, at each tick of the analysis' rate.
    wakes: Vec<f64>,
    long: f64,
}

impl Climax {
    pub fn new(song: &Heard) -> Self {
        let (long, drops) = (song.long, song.drops);
        let last = |big: bool, room: f64| drops.iter().rev().find(|d| (d.2 || !big) && long - d.0 >= room).map(|d| d.0);
        let found = || last(true, ROOM).or_else(|| last(false, ROOM)).or_else(|| last(true, 0.)).or_else(|| last(false, 0.));
        let at = song.marked.first().copied().or_else(found).unwrap_or_else(|| strongest(long, song.energy, song.kicks));
        let birth = |at: f64| {
            let before = drops.iter().filter(|d| d.0 < at).map(|d| d.1.min(at)).fold(0., f64::max);
            let begins = (at - (SHARE * (at - before)).clamp(GROWS.0, GROWS.1)).max(0.);
            Birth { at, begins, folds: stops(at, song.bass).unwrap_or(at - FOLDS).max(begins), ball: swell(begins, at, song.kicks) }
        };
        // The bird has to have been there for a while before it can go back into the fire.
        let mut births = vec![birth(at)];
        for next in song.marked.iter().filter(|&&t| t > at).map(|&t| birth(t)) {
            if next.begins >= births.last().expect("the first").at + THROWN {
                births.push(next);
            }
        }
        let soars = births.iter().enumerate().filter_map(|(k, birth)| {
            let over = drops.iter().find(|d| d.0 <= birth.at && d.1 > birth.at).map_or(0., |d| d.1);
            let up = over.clamp(birth.at + SOARS.0, birth.at + SOARS.1);
            let down = births.get(k + 1).map_or(long - HOME.0, |next| next.begins + DOWN) - SINK;
            (down - up - CLIMB >= ALOFT).then(|| Soar::new(up, down, song.kicks))
        });
        let awake = drops.iter().map(|d| d.0).fold(births[0].begins, f64::min);
        Self { at, soars: soars.collect(), wakes: waking(awake, song.energy), births, long }
    }

    /// How far the mountain has woken, 0 to 1: all of it by the first drop, or as the ball begins to grow.
    pub fn woken(&self, i: usize, fps: usize) -> f64 {
        sample(&self.wakes, i as f64 / fps as f64 * RATE as f64)
    }

    /// The bird's flight into the night: how high it is, 0 over the mountain to 1; how far it has climbed, in its own measure,
    /// and its pace a second.
    pub fn soar(&self, i: usize, fps: usize) -> [f64; 3] {
        let t = i as f64 / fps as f64;
        let Some(s) = self.soars.iter().rev().find(|s| s.up <= t) else { return [0.; 3] };
        let x = (t - s.up) * RATE as f64;
        let way = sample(&s.way, x);
        [Soar::height(s.up, s.down, t), way, (sample(&s.way, x + 1.) - way) * RATE as f64]
    }

    /// Seconds since the climax, less than 0 before it; how far the ball has grown, 0 to 1, and its pace a second; seconds
    /// since it began to.
    pub fn at(&self, i: usize, fps: usize) -> [f64; 4] {
        let (t, first) = (i as f64 / fps as f64, &self.births[0]);
        let [grown, pace] = first.grown(t);
        [t - self.at, grown, pace, t - first.begins]
    }

    /// The same for a bird that is born again: seconds since it last was born, less than 0 before the climax; how far the ball
    /// it is born from next has grown, and its pace; seconds since that next time, so less than 0, and far less when there is
    /// none.
    pub fn again(&self, i: usize, fps: usize) -> [f64; 4] {
        let t = i as f64 / fps as f64;
        let [grown, pace] = self.next(t).map_or([0.; 2], |b| b.grown(t));
        [t - self.last(t).at, grown, pace, self.next(t).map_or(NEVER, |b| t - b.at)]
    }

    /// Seconds since the ball it is born from next began to grow, and since the bird began to fold itself up for it. Less than 0
    /// before, and when there is no next time.
    pub fn next_ball(&self, i: usize, fps: usize) -> [f64; 2] {
        let t = i as f64 / fps as f64;
        self.next(t).map_or([NEVER; 2], |b| [t - b.begins, t - b.folds])
    }

    fn last(&self, t: f64) -> &Birth {
        self.births.iter().rev().find(|b| b.at <= t).unwrap_or(&self.births[0])
    }

    /// The next time the bird that is there is born.
    fn next(&self, t: f64) -> Option<&Birth> {
        self.births[1..].iter().find(|b| b.at > t && self.at <= t)
    }

    /// The cover's middle and its resting radius. `rest` is where it hangs over the crater until the ball grows round it.
    pub fn disc(&self, i: usize, fps: usize, rest: [f64; 3]) -> [f64; 3] {
        let t = i as f64 / fps as f64;
        let mut y = rest[1] + (BURST - rest[1]) * ease(self.births[0].grown(t)[0]);
        let mut r = rest[2];
        if t > self.at {
            let last = self.last(t).at;
            let from = (self.long - HOME.0).max(last + 2.);
            let lasts = self.long - HOME.1 - from;
            let home = if lasts > 0. { smoother((t - from) / lasts) } else { 0. };
            let far = thrown(t - last);
            y += (HEART.0 - y) * far;
            r += (HEART.1 - r) * far;
            if let Some(next) = self.next(t) {
                let near = ease(next.grown(t)[0]);
                y += (BURST - y) * near;
                r += (rest[2] - r) * near;
            }
            y += (rest[1] - y) * home;
            r += (rest[2] - r) * home;
        }
        [rest[0], y, r]
    }
}

/// When the music stops before `at`: the first of its bass being gone.
fn stops(at: f64, bass: &[f64]) -> Option<f64> {
    let tick = |t: f64| ((t.max(0.) * RATE as f64) as usize).min(bass.len());
    let after = &bass[tick(at)..tick(at + 4.)];
    let least = after.iter().sum::<f64>() / after.len().max(1) as f64 - UNDER;
    let (from, to, still) = (tick(at - BREATH.0), tick(at - BREATH.1), (STILL * RATE as f64) as usize);
    let gone = |i: usize| bass.get(i..i + still).is_some_and(|b| b.iter().all(|&v| v < least));
    // Not music that has had no bass all along: it has to stop.
    (from + 1..to).find(|&i| bass[i - 1] >= least && gone(i)).map(|i| i as f64 / RATE as f64)
}

/// How far the mountain has woken at each tick until it is awake: the louder the song, the faster.
fn waking(awake: f64, energy: &[f32]) -> Vec<f64> {
    let n = ((awake * RATE as f64) as usize).max(1);
    let mut sum = 0.;
    let mut way: Vec<f64> = (0..n).map(|i| (sum, sum += 0.25 + energy.get(i).map_or(0., |&v| f64::from(v))).0).collect();
    way.push(sum);
    way.into_iter().map(|v| v / sum).collect()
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

    fn of(long: f64, drops: &[(f64, f64, bool)], energy: &[f32], kicks: &[(f64, f64)]) -> Climax {
        Climax::new(&Heard { long, drops, marked: &[], energy, bass: &[], kicks })
    }

    fn kicks(from: f64, to: f64) -> Vec<(f64, f64)> {
        (0..).map(|k| (from + 0.5 * k as f64, 0.8)).take_while(|k| k.0 < to).collect()
    }

    #[test]
    fn it_is_the_last_big_drop_that_leaves_the_bird_time() {
        let at = |long: f64, drops: &[(f64, f64, bool)]| of(long, drops, &[], &[]).at;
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
        assert_eq!(of(120., &[], &energy, &hits).at, 70.4);
        assert!((of(120., &[], &energy, &[]).at - 70.).abs() < 0.3);
        for long in [0.1, 3., 20.] {
            let c = of(long, &[], &[], &[]);
            assert!((0. ..=long).contains(&c.at) && c.disc(1, 60, [0., 0.46, 0.2]).iter().chain(&c.at(1, 60)).all(|v| v.is_finite()), "{long}");
        }
    }

    #[test]
    fn the_ball_grows_with_the_hits_and_is_whole_on_the_climax_at_every_rate() {
        let c = of(150., &[(40., 60., true), (90., 120., true)], &[], &kicks(80., 90.));
        let first = &c.births[0];
        assert_eq!((first.begins, c.at), (74., 90.));
        assert!(first.ball.is_sorted() && first.ball[0] == 0. && first.ball[first.ball.len() - 1] == 1.);
        let pace = |t: f64| c.at((t * 60.) as usize, 60)[2];
        assert!(pace(85.1) > 1.5 * pace(85.45), "a gulp on the hit, less between two: {} {}", pace(85.1), pace(85.45));
        for fps in [24, 25, 30, 50, 60] {
            let [age, grown, _, since] = c.at(90 * fps, fps);
            assert!(age == 0. && grown == 1. && since == 16., "{fps}: {age} {grown} {since}");
            assert!((c.at(82 * fps, fps)[1] - c.at(82 * 60, 60)[1]).abs() < 1e-9, "{fps}");
        }
        // Close to the drop before it there is less time, but enough to see it.
        assert_eq!(of(150., &[(40., 60., true), (61., 90., true)], &[], &[]).births[0].begins, 57.);
    }

    #[test]
    fn the_cover_goes_into_the_ball_becomes_the_heart_and_comes_home_without_a_jump() {
        let rest = [0., 0.46, 0.2];
        for (long, start) in [(150., 90.), (93., 88.), (101., 90.)] {
            let c = of(long, &[(start, long, true)], &[], &[]);
            let place = |t: f64| c.disc((t * 60.) as usize, 60, rest);
            assert_eq!(place(start - 20.), rest);
            assert!((place(start)[1] - BURST).abs() < 1e-9 && place(start)[2] == rest[2]);
            let path: Vec<_> = (0..(long * 60.) as usize).map(|i| c.disc(i, 60, rest)).collect();
            let step = |k: usize| path.windows(2).map(|w| (w[1][k] - w[0][k]).abs()).fold(0., f64::max);
            assert!(step(1) < 0.012 && step(2) < 0.002, "{long}: {} {}", step(1), step(2));
        }
        let c = of(150., &[(90., 120., true)], &[], &[]);
        let near = |t: usize, y: f64, r: f64| (c.disc(t, 60, rest)[1] - y).abs() < 1e-9 && (c.disc(t, 60, rest)[2] - r).abs() < 1e-9;
        assert!(near(120 * 60, HEART.0, HEART.1) && near(150 * 60 - 1, rest[1], rest[2]));
    }

    #[test]
    fn the_owner_says_which_drop_it_is_and_the_bird_is_born_again_on_the_ones_after_it() {
        let rest = [0., 0.46, 0.2];
        // The bass stops 4 s before the second one and comes back with it.
        let bass: Vec<f64> = (0..228 * S).map(|i| if (164 * S..168 * S).contains(&i) || i < 16 * S { -60. } else { -12. }).collect();
        let drops = [(80., 112., true), (120., 124., true), (168., 200., true)];
        let song = |marked: &[f64]| Climax::new(&Heard { long: 228., drops: &drops, marked, energy: &[], bass: &bass, kicks: &kicks(60., 164.) });
        assert_eq!(song(&[]).at, 168.);
        let (once, twice) = (song(&[80.]), song(&[80., 168.]));
        assert_eq!((once.at, once.births.len(), twice.at, twice.births.len()), (80., 1, 80., 2));
        assert_eq!((twice.births[1].begins, twice.births[1].folds), (152., 164.));
        assert_eq!(song(&[80., 86.]).births.len(), 1, "no time to go back into the fire");
        for fps in [24, 30, 60] {
            for i in 0..228 * fps {
                let t = i as f64 / fps as f64;
                let ([age, grown, pace, until], [near, folds]) = (twice.again(i, fps), twice.next_ball(i, fps));
                assert_eq!(age, t - if t < 168. { 80. } else { 168. });
                assert_eq!((grown > 0., near > 0.), (t > 152. && t < 168., t > 152. && t < 168.), "{t}");
                assert_eq!(folds >= 0., (164. ..168.).contains(&t), "{t}");
                assert_eq!(until, if (80. ..168.).contains(&t) { t - 168. } else { NEVER });
                assert!((0. ..=1.).contains(&grown) && pace >= 0.);
                assert_eq!((once.again(i, fps), once.next_ball(i, fps)), ([t - 80., 0., 0., NEVER], [NEVER; 2]));
                assert!(t > 152. || twice.disc(i, fps, rest) == once.disc(i, fps, rest), "nothing changes before it: {t}");
                assert_eq!(twice.at(i, fps), once.at(i, fps));
            }
        }
        // It bursts where it did the first time, and on the way there and back the cover never jumps.
        let near = |t: usize| twice.disc(t * 60, 60, rest);
        assert!((near(168)[1] - BURST).abs() < 1e-9 && (near(168)[2] - rest[2]).abs() < 1e-9);
        let path: Vec<_> = (0..228 * 60).map(|i| twice.disc(i, 60, rest)).collect();
        assert!(path.windows(2).all(|w| (w[1][1] - w[0][1]).abs() < 0.012 && (w[1][2] - w[0][2]).abs() < 0.002));
        // Between the two it climbs into the night and is down again for the second, and nothing of it jumps.
        let [fly, still] = [112., 156.].map(|t| twice.soar((t * 60.) as usize, 60));
        assert_eq!((twice.soar(111 * 60, 60), twice.soar(130 * 60, 60)[0], still[0]), ([0.; 3], 1., 0.));
        assert!(fly[0] == 0. && still[1] > 1.5 && twice.soar(200 * 60, 60)[0] == 0., "{still:?}");
        let way: Vec<_> = (0..228 * 60).map(|i| twice.soar(i, 60)).collect();
        assert!(way.windows(2).all(|w| w[1][1] >= w[0][1] - 1e-9 && (w[1][0] - w[0][0]).abs() < 0.005 && (w[1][1] - w[0][1]).abs() < 0.02));
        // The mountain is awake for the first drop, and asleep at first.
        assert_eq!((twice.woken(0, 60), twice.woken(64 * 60, 60), twice.woken(200 * 60, 60)), (0., 1., 1.));
        assert!((twice.woken(32 * 60, 60) - 0.5).abs() < 0.01);
        // Music that does not stop.
        let on = Climax::new(&Heard { long: 228., drops: &drops, marked: &[80., 168.], energy: &[], bass: &[-12.; 228 * S], kicks: &[] });
        assert_eq!(on.births[1].folds, 166.);
    }
}
