//! The 43 vec4 rows of Voltage's u_discharge, evaluated on the 60 Hz clock.
use crate::analyze::{HOP, RATE, SR, follow, mono, stft};
use crate::onsets::percentile;
use crate::projection::{Event, Frames, Track, drop_curves, frame_at};
use crate::sampling::Stream;
use realfft::RealFftPlanner;
use std::sync::{Arc as Shared, PoisonError};

const ARCS: usize = 12;
const SKY: usize = 10;
const NOTES: usize = 5;
const SKY_START: usize = 4 + 2 * ARCS;
const NOTE_START: usize = SKY_START + SKY;
pub const ROWS: usize = NOTE_START + NOTES;
/// One frame of u_discharge. Four mix and attack rows, twelve arc states,
/// twelve arc destinations, ten sky bolts and five pitch tracks.
pub type Discharge = [[f32; 4]; ROWS];

/// The last table made of a song, with everything in the frames it came from.
pub(crate) struct Kept {
    fps: usize,
    events: Vec<Event>,
    hits: Vec<[f32; 6]>,
    weights: Vec<f32>,
    table: Shared<Vec<Discharge>>,
}

fn ramp(x: f32, lo: f32, hi: f32) -> f32 {
    let t = ((x - lo) / (hi - lo)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn level(power: &[f32], span: f32) -> Vec<f32> {
    let mut db: Vec<_> = power.iter().map(|&p| 10. * (p + 1e-12).log10()).collect();
    let top = percentile(&db, 0.97).max(-60.) as f32;
    for x in &mut db {
        *x = (1. + (*x - top) / span).clamp(0., 1.);
    }
    db
}

struct Stereo {
    quick: Vec<f32>,
    voice: Vec<f32>,
    syllable: Vec<f32>,
    starts: Vec<bool>,
    pan: Vec<[f32; 16]>,
}

fn listen(pcm: &[[f32; 2]], n: usize) -> Result<Stereo, String> {
    const SIZE: usize = 2048;
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(SIZE);
    let mut scratch = fft.make_scratch_vec();
    let mut input = fft.make_input_vec();
    let mut left = fft.make_output_vec();
    let mut right = fft.make_output_vec();
    let mut prev = vec![0.; left.len()];
    let window: Vec<_> = (0..SIZE).map(|i| ((0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / (SIZE - 1) as f64).cos()) / SIZE as f64) as f32).collect();
    let hz = |i: usize| (i * SR) as f64 / SIZE as f64;
    let group: Vec<_> = (0..left.len()).map(|i| (16. * (hz(i).max(1.) / 70.).log2() / (5200_f64 / 70.).log2()).clamp(0., 15.) as usize).collect();
    let mut rms = vec![0.; n];
    let mut mid = vec![0.; n];
    let mut flux = vec![0.; n];
    let mut pan = vec![[0.; 16]; n];
    for i in 0..n {
        let mut power = 0_f64;
        for (ch, out) in [&mut left, &mut right].into_iter().enumerate() {
            for (k, x) in input.iter_mut().enumerate() {
                let sample = pcm.get((i * HOP + k).wrapping_sub(SIZE / 2)).map_or(0., |pair| pair[ch]);
                *x = sample * window[k];
                power += (sample * sample) as f64;
            }
            fft.process_with_scratch(&mut input, out, &mut scratch).map_err(|e| e.to_string())?;
        }
        rms[i] = (power / (2 * SIZE) as f64) as f32;
        let mut bands = [[0_f64; 2]; 16];
        for k in 0..left.len() {
            let (l, r) = (left[k], right[k]);
            bands[group[k]][0] += l.norm_sqr() as f64;
            bands[group[k]][1] += r.norm_sqr() as f64;
            if (210.0..3200.).contains(&hz(k)) {
                let common = (l + r).norm_sqr();
                let p = (common - 0.65 * (l - r).norm_sqr()).max(0.06 * common);
                let mag = p.sqrt();
                flux[i] += (mag - prev[k]).max(0.).powi(2);
                mid[i] += p;
                prev[k] = mag;
            }
        }
        pan[i] = bands.map(|[l, r]| ((r - l) / (r + l + 1e-12)) as f32);
    }
    let quick = follow(level(&rms, 21.).into_iter(), RATE, 0.012, 0.092);
    let voice = follow(level(&mid, 22.).into_iter(), RATE, 0.014, 0.073);
    let syllable = follow(level(&flux, 16.).into_iter().map(|x| x * x), RATE, 0., 0.067);
    let fresh = level(&flux, 24.);
    let starts = (0..n)
        .map(|i| {
            let usual = (0..21).map(|k| fresh[(i + k).saturating_sub(10).min(n - 1)]).sum::<f32>() / 21.;
            fresh[i] > 0.15 && fresh[i] > usual + 0.10 && fresh[i.saturating_sub(4)..(i + 5).min(n)].iter().all(|&x| x <= fresh[i])
        })
        .collect();
    Ok(Stereo { quick, voice, syllable, starts, pan })
}

// Sample 24 pitches per octave, widening the upper bands to span multiple bins.
fn note_levels(pcm: &[[f32; 2]], n: usize) -> Result<(Vec<f64>, Vec<f32>), String> {
    const SIZE: usize = 4096;
    let mono: Vec<_> = pcm.iter().take(n * HOP).copied().map(mono).collect();
    let hz = SR as f64 / SIZE as f64;
    let half = 2_f64.powf(0.5 / 24.);
    let centers: Vec<_> = (0..).map(|i| 70. * 2_f64.powf(i as f64 / 24.)).take_while(|&x| x <= 5200.).collect();
    let mut db = Vec::with_capacity(n * centers.len());
    stft::<SIZE>(&mono, HOP, n, |bins| {
        for &c in &centers {
            let k = (c / hz) as usize;
            let w = (c / hz - k as f64) as f32;
            let mag = if c * (half * half - 1.) > 1.5 * hz {
                bins[(c / half / hz) as usize..(c * half / hz) as usize + 2].iter().map(|z| z.norm()).fold(0., f32::max)
            } else {
                bins[k].norm() * (1. - w) + bins[k + 1].norm() * w
            };
            db.push(((20. * (mag + 1e-7).log10()) as f64 + 3. * (c / 1000.).log2()) as f32);
        }
    })?;
    Ok((centers, db))
}

#[derive(Clone, Copy)]
struct Note {
    place: f64,
    level: f64,
    born: usize,
    lost: usize,
    number: usize,
    peak: f64,
    leap: f64,
    pan: f64,
}
impl Note {
    fn tired(&self, i: usize) -> f64 {
        self.level * (0.35 + 0.65 * 0.965_f64.powf((i - self.born) as f64))
    }
}

fn notes(pcm: &[[f32; 2]], stereo: &Stereo, out: &mut [Discharge]) -> Result<(), String> {
    let n = out.len();
    let (centers, db) = note_levels(pcm, n)?;
    let bands = centers.len();
    let top = percentile(&db, 0.995) as f32;
    let mut held: [Option<Note>; NOTES] = [None; NOTES];
    let (mut number, mut next_start) = (0, 0);
    let mut worth = vec![0.; bands];
    let mut free = vec![];
    for i in 0..n {
        let begins = stereo.starts[i.saturating_sub(3)..(i + 3).min(n)].iter().any(|&s| s);
        let row = &db[i * bands..(i + 1) * bands];
        let lv = |k: usize| (1_f32 + (row[k] - top) / 42.).clamp(0., 1.) as f64;
        let up = |k: usize| if i < 4 { 0. } else { (row[k] - db[(i - 4) * bands + k]) as f64 };
        let pan = |k: usize| stereo.pan[i][16 * k / bands] as f64;
        free.clear();
        for k in 1..bands - 1 {
            if row[k] < row[k - 1] || row[k] <= row[k + 1] || lv(k) <= 0.22 {
                continue;
            }
            let avg = (0..25).map(|j| row[(k + j).saturating_sub(12).min(bands - 1)] as f64).sum::<f64>() / 25.;
            let stands = row[k] as f64 - avg;
            if stands <= 5.5 {
                continue;
            }
            worth[k] = lv(k) * ((stands - 3.) / 12.).clamp(0., 1.3) * if centers[k] > 170. && centers[k] < 1900. { 1. } else { 0.78 };
            free.push(k);
        }
        // Follow glides and allow five missing ticks before releasing a slot.
        for slot in &mut held {
            let Some(t) = slot.as_mut() else { continue };
            let mut best = None;
            let mut score = -1.;
            for (j, &q) in free.iter().enumerate() {
                let d = (q as f64 - t.place).abs();
                if d <= 2.5 && worth[q] - 0.08 * d > score {
                    best = Some(j);
                    score = worth[q] - 0.08 * d;
                }
            }
            let Some(j) = best else {
                t.lost += 1;
                t.level *= 0.86;
                if t.lost > 5 {
                    *slot = None;
                }
                continue;
            };
            let q = free.remove(j);
            t.place += 0.45 * (q as f64 - t.place);
            let now = lv(q);
            if begins && up(q) > 7. && i - t.born >= 9 {
                number += 1;
                t.born = i;
                t.number = number;
                t.peak = now;
                t.leap = ((up(q) - 4.) / 14.).min(1.) * now;
            }
            t.level += 0.6 * (now - t.level);
            t.peak = t.peak.max(now);
            t.pan += 0.1 * (pan(q) - t.pan);
            t.lost = 0;
            if t.level < 0.60 * t.peak {
                *slot = None;
            }
        }
        if begins && i >= next_start {
            free.retain(|&q| worth[q] > 0.24 && up(q) > 5.);
            let score = |k: usize| worth[k] * (0.5 + up(k).min(16.) / 16.);
            free.sort_by(|&a, &b| score(b).total_cmp(&score(a)));
            for &q in free.iter().take(3) {
                if held.iter().flatten().any(|t| (t.place - q as f64).abs() < 4.) {
                    continue;
                }
                let empty: Vec<_> = (0..NOTES).filter(|&s| held[s].is_none()).collect();
                let s = if empty.is_empty() {
                    let tired = held.map(|t| t.unwrap().tired(i));
                    let j = (0..NOTES).min_by(|&a, &b| tired[a].total_cmp(&tired[b])).unwrap();
                    if i - held[j].unwrap().born < 8 || lv(q) < 1.2 * tired[j] {
                        continue;
                    }
                    j
                } else {
                    empty[number % empty.len()]
                };
                number += 1;
                next_start = i + 4;
                let now = lv(q);
                held[s] =
                    Some(Note { place: q as f64, level: now, born: i, lost: 0, number, peak: now, leap: ((up(q) - 2.) / 14.).min(1.) * now, pan: pan(q) });
            }
        }
        for (s, note) in held.iter().enumerate() {
            let Some(t) = note else { continue };
            let age = (i - t.born) as f64 / RATE as f64;
            let reach = t.level.powf(1.5) * (0.22 + 0.26 * (-age / 0.35).exp()) + 0.86 * t.leap * (-age / 0.085).exp();
            out[i][NOTE_START + s] = [t.place as f32, reach as f32 * (0.34 + 0.86 * out[i][0][0]), age as f32, (t.number as f64 + 0.5 + 0.45 * t.pan) as f32];
        }
    }
    // Distribute pitches around the cage by their rank in this recording.
    let mut pitches: Vec<_> = out.iter().flat_map(|r| &r[NOTE_START..]).filter(|r| r[1] > 0.).map(|r| r[0]).collect();
    if pitches.is_empty() {
        return Ok(());
    }
    pitches.sort_unstable_by(f32::total_cmp);
    let edges: [f64; 33] = std::array::from_fn(|j| {
        let p = (pitches.len() - 1) as f64 * j as f64 / 32.;
        pitches[p.floor() as usize] as f64 * (1. - p.fract()) + pitches[p.ceil() as usize] as f64 * p.fract() + j as f64 * 1e-4
    });
    for row in out {
        let max = row[NOTE_START..].iter().map(|r| r[1]).fold(1e-6, f32::max);
        for note in &mut row[NOTE_START..] {
            if note[1] <= 0. {
                continue;
            }
            let x = note[0] as f64;
            let j = edges.partition_point(|&v| v < x).clamp(1, 32);
            let lower = ((j - 1) as f64 + (x - edges[j - 1]) / (edges[j] - edges[j - 1])) / 32.;
            note[0] = (0.8 * lower + 0.2 * x / (bands - 1) as f64) as f32;
            note[1] = (note[1] * (0.66 + 0.62 * ramp(note[1] / max, 0.7, 1.))).min(1.);
        }
    }
    Ok(())
}

#[derive(Clone, Copy)]
struct Arc {
    born: usize,
    size: f64,
    land: f64,
    hold: usize,
    stop: usize,
    cool: usize,
    end: usize,
    fed: f64,
}

fn landing(land: f64, arcs: &[Option<Arc>]) -> f64 {
    let mut best = land;
    let mut widest = -1.;
    for d in [0., 0.11, -0.11, 0.21, -0.21, 0.32, 0.43] {
        let x = land + d;
        let gap = arcs.iter().flatten().map(|a| ((x - a.land + 0.5).rem_euclid(1.) - 0.5).abs()).fold(0.5, f64::min);
        if gap > widest {
            best = x;
            widest = gap;
        }
        if gap > 0.085 {
            break;
        }
    }
    best.rem_euclid(1.)
}

fn ticks(seconds: f64) -> usize {
    (RATE as f64 * seconds).round_ties_even() as usize
}

fn arcs(wanted: &[f32], strike: &[f32], drop: &[bool], out: &mut [Discharge]) {
    let mut rng: [Stream; ARCS] = std::array::from_fn(Stream::arc);
    let gate: [f64; ARCS] = std::array::from_fn(|k| k as f64 + rng[k].uniform(0.32, 0.83));
    let mut active: [Option<Arc>; ARCS] = [None; ARCS];
    let mut beats = 0;
    for (i, row) in out.iter_mut().enumerate() {
        let w = wanted[i] as f64;
        let hard = strike[i] as f64 > 0.30 || drop[i];
        beats += usize::from(hard);
        let mut new = 0;
        for k in 0..ARCS {
            let r = &mut rng[k];
            if active[k].is_some_and(|a| i >= a.stop + a.cool) {
                active[k] = None;
            }
            let mut t = if let Some(mut a) = active[k] {
                if i < a.stop {
                    if i >= a.hold && w < gate[k] - 0.27 {
                        a.stop = i;
                    }
                } else if w >= gate[k] && hard && i < a.end && ((i - a.stop) as f64) < 0.45 * a.cool as f64 {
                    a.stop = i + ticks(r.uniform(0.12, 0.34));
                    a.hold = i + ticks(0.075);
                }
                a
            } else {
                if w < gate[k] {
                    continue;
                }
                let long = k < 3 && (new > 0 || !hard);
                let (hold, life) = if long { (r.uniform(0.10, 0.24), r.uniform(0.50, 1.30)) } else { (r.uniform(0.07, 0.15), r.uniform(0.20, 0.55)) };
                let (size, land) = if hard {
                    let main = f64::from(drop[i]);
                    let power = (strike[i] as f64).max(main);
                    (
                        (0.70 + 0.55 * power + 0.45 * main) * [1., 0.60, 0.46, 0.38, 0.33][new.min(4)],
                        0.56 * beats as f64 + 0.381966 * new as f64 + r.uniform(-0.035, 0.035),
                    )
                } else {
                    (r.uniform(0.36, 0.56), r.uniform(0., 1.))
                };
                new += 1;
                Arc {
                    born: i,
                    size,
                    land: landing(land, &active),
                    hold: i + ticks(hold),
                    stop: i + ticks(life),
                    cool: ticks(if long { r.uniform(0.34, 0.62) } else { r.uniform(0.24, 0.46) }),
                    end: i + ticks(if long { 1.9 } else { 1.1 }),
                    fed: 1.,
                }
            };
            if i < t.stop {
                t.fed += 0.5 * ((w - gate[k] + 0.65).clamp(0., 1.) - t.fed);
            }
            let spent = i.saturating_sub(t.stop);
            row[4 + k] = [
                (t.born * (ARCS + 1) + k + 1) as f32,
                (i - t.born) as f32 / RATE as f32,
                ((0.46 + 0.54 * t.fed) * (0.55 + 0.45 * t.size.min(1.6))) as f32,
                spent as f32 / t.cool as f32,
            ];
            row[4 + ARCS + k] = [t.land as f32, t.size as f32, spent as f32 / RATE as f32, 0.];
            active[k] = Some(t);
        }
        let load = row[4..4 + ARCS].iter().map(|a| a[2] * (1. - a[3])).sum::<f32>();
        let scale = (1. + 0.42 * (load - 2.1).max(0.)).sqrt();
        for a in &mut row[4..4 + ARCS] {
            a[2] /= scale;
        }
    }
}

fn sky(kicks: &[f32], snap: &[f32], drop: &[bool], out: &mut [Discharge]) {
    let mut until = [0_usize; SKY];
    let mut strong = [0_f64; SKY];
    let mut prev = None;
    let mut count = 0;
    for i in 0..out.len() {
        if kicks[i] <= 0.025 && snap[i] <= 0.30 && !drop[i] {
            continue;
        }
        let v = out[i][0][0] as f64;
        let drum = (kicks[i] as f64).max(f64::from(drop[i]));
        let accent = drum.max(snap[i] as f64 * (0.48 + 0.30 * out[i][0][2] as f64));
        if drum == 0. && (prev.is_some_and(|j| i - j < 10) || accent * v < 0.14) {
            continue;
        }
        prev = Some(i);
        count += 1;
        if count % 5 == 0 && !drop[i] {
            continue;
        }
        let bolts = if drum > 0. { 1 + (4.8 * v.powf(1.5) * drum + 0.25) as usize + 2 * usize::from(drop[i]) } else { 1 + (1.5 * v * accent) as usize };
        let power = 0.8 * (0.20 + 0.80 * v.powf(1.2)) * (0.35 + 0.65 * accent);
        for j in 0..bolts {
            let weight = power / (1. + 0.36 * j as f64);
            let left = |k: usize| strong[k] * until[k].saturating_sub(i) as f64;
            let s = (0..SKY).min_by(|&a, &b| left(a).total_cmp(&left(b))).unwrap();
            if until[s] > i && !drop[i] && weight * RATE as f64 * 0.3 < left(s) {
                break;
            }
            let life = ticks(0.22 + 0.42 * v - 0.025 * j as f64).max(2);
            let end = out.len().min(i + life);
            if end < until[s] {
                for row in &mut out[end..until[s]] {
                    row[SKY_START + s] = [0.; 4];
                }
            }
            until[s] = end;
            strong[s] = weight;
            for (age, row) in out[i..end].iter_mut().enumerate() {
                row[SKY_START + s] = [(i * (SKY + 1) + j + 1) as f32, age as f32 / RATE as f32, weight as f32, age as f32 / life as f32];
            }
        }
    }
}

impl Track {
    /// Compute a seekable shader table. Feed the badge's adjusted weights so
    /// recovered kicks can strike without adding rows to the camera hit table.
    /// The table is kept until it is asked for with other drops, another frame rate or other hits: it takes half a second.
    pub fn voltage(&self, f: &Frames, badge: &crate::badge::Motion) -> Result<Shared<Vec<Discharge>>, String> {
        let mut kept = self.discharge.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(k) = &*kept
            && (k.fps, &k.events, &k.hits, &k.weights) == (f.fps, &f.events, &f.hits, &badge.weights)
        {
            return Ok(k.table.clone());
        }
        let table = Shared::new(self.discharges(f, badge)?);
        *kept = Some(Kept { fps: f.fps, events: f.events.clone(), hits: f.hits.clone(), weights: badge.weights.clone(), table: table.clone() });
        Ok(table)
    }

    fn discharges(&self, f: &Frames, badge: &crate::badge::Motion) -> Result<Vec<Discharge>, String> {
        if badge.weights.len() != f.n {
            return Err("badge and video lengths differ".into());
        }
        let frames: Vec<_> = (0..f.n).map(|i| frame_at(i, f.fps, RATE)).collect();
        let n = frames[f.n - 1] + 1;
        let events: Vec<_> = f.events.iter().map(|&(a, b, m)| (frames[a], frames[b.min(f.n - 1)] + usize::from(b >= f.n), m)).collect();
        let (_, build, _) = drop_curves(&events, n, RATE);
        let stereo = listen(&self.pcm, n)?;
        let mut drops = vec![false; n];
        let mut section = vec![0.; n];
        for &(a, b, main) in &events {
            drops[a] = true;
            section[a..b].fill(if main { 1. } else { 0.70 });
        }
        let mut kicks = vec![0_f32; n];
        let mut snap = vec![0_f32; n];
        for (&i, &v) in frames.iter().zip(&badge.weights) {
            kicks[i] = kicks[i].max(v.clamp(0., 1.));
        }
        for hit in &f.hits {
            let i = frames[hit[0] as usize];
            snap[i] = snap[i].max(ramp(hit[1], 0.45, 1.35) * (0.42 + 0.58 * hit[2]));
        }
        let mut pull = vec![0_f32; n];
        let lead = ticks(0.085);
        for i in 0..n {
            snap[i] *= 1. - kicks[i];
            if kicks[i] > 0.42 || drops[i] {
                let start = i.saturating_sub(lead);
                for (k, v) in pull[start..i].iter_mut().enumerate() {
                    *v = v.max(kicks[i].max(f32::from(drops[i])) * ((k + 1) as f32 / lead as f32).powi(2));
                }
            }
        }
        let thump = follow(kicks.iter().copied(), RATE, 0., 0.088);
        let crack = follow(snap.iter().copied(), RATE, 0., 0.061);
        let strikes = follow(drops.iter().copied().map(f32::from), RATE, 0., 0.092);
        let mut wanted = vec![0.; n];
        let mut out = vec![[[0.; 4]; ROWS]; n];
        let mut recent = [0; 2];
        for i in 0..n {
            let at = i.min(self.analysis.levels.curve.len() - 1);
            let energy = self.analysis.music.energy[at];
            let bass = self.analysis.levels.bass[at];
            let volume = 0.50 * stereo.quick[i] + 0.29 * ramp(self.analysis.music.loudness[at], 0.33, 1.39) + 0.21 * energy;
            let field = 0.55 * energy + 0.27 * volume + 0.18 * bass;
            let steady = (6.8 * (field - 0.50)).max(0.) + section[i] * (0.38 + 0.82 * volume);
            let thrust = thump[i] * (1.9 + 3.6 * volume) + 1.27 * crack[i] + 0.82 * stereo.syllable[i];
            let supply = (steady + thrust * ramp(field + 0.16 * section[i], 0.29, 0.88)) * (1. - 0.65 * build[i].powi(3));
            wanted[i] = supply.max(strikes[i] * (6.8 + 4.7 * field));
            out[i][0] = [volume, stereo.voice[i], stereo.syllable[i], 0.];
            out[i][1] = [thump[i], crack[i], pull[i] * (1. - thump[i]), 0.];
            for (k, (values, threshold)) in [(&kicks, 0.025), (&snap, 0.28)].into_iter().enumerate() {
                if values[i] > threshold {
                    recent[k] = i;
                }
                let last = recent[k];
                let value = if values[last] > threshold { values[last] } else { 0. };
                out[i][2 + k] = [last as f32, (i - last) as f32 / RATE as f32, value, out[last][0][0]];
            }
        }
        arcs(&wanted, &kicks, &drops, &mut out);
        sky(&kicks, &snap, &drops, &mut out);
        notes(&self.pcm, &stereo, &mut out)?;
        if f.fps == RATE { Ok(out) } else { Ok(frames.iter().map(|&i| out[i]).collect()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discharge_matches_shader_uniform() {
        assert!(include_str!("../../shaders/lib/common.glsl").contains(&format!("uniform vec4 u_discharge[{ROWS}];")));
    }

    #[test]
    fn a_strike_holds_then_cools_and_expires() {
        let mut out = vec![[[0.; 4]; ROWS]; RATE * 2];
        let mut wanted = vec![0.; out.len()];
        let mut drops = vec![false; out.len()];
        wanted[1] = 7.;
        drops[1] = true;
        arcs(&wanted, &vec![0.; out.len()], &drops, &mut out);
        assert_eq!(out[0][4], [0.; 4]);
        assert!(out[1][4][0] > 0.);
        assert_eq!(out[1][4][0], out[4][4][0]);
        assert_eq!(out[4][4][3], 0.);
        assert!(out.iter().any(|row| row[4][3] > 0. && row[4][3] < 1.));
        assert_eq!(out.last().unwrap()[4], [0.; 4]);
    }
}
