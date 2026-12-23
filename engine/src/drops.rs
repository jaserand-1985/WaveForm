//! Automatic main and soft drops. All windows use the analysis clock (60 ticks/s).
use crate::analyze::quantile;
use crate::beats::{BeatMap, beat_map};
use crate::structure::{BANDS, Music, melody};
use std::collections::VecDeque;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct Found {
    pub t: f64,
    pub main: bool,
    pub confidence: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub tick: usize,
    pub end: usize,
    pub next: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Kind {
    BigStep,
    Chorus,
    Edge,
    Open,
    Pre,
    Scan,
    Soft,
    Step,
}
use Kind::*;
type Section = (usize, usize, Kind);

fn mean(x: &[f64]) -> f64 {
    x.iter().sum::<f64>() / x.len().max(1) as f64
}
fn minimum(x: &[f64]) -> f64 {
    x.iter().copied().fold(f64::INFINITY, f64::min)
}
fn moving(x: &[f64], width: usize) -> Vec<f64> {
    (0..x.len()).map(|i| x[i.saturating_sub(width / 2)..(i + width / 2).min(x.len())].iter().sum::<f64>() / width as f64).collect()
}

struct Power(Vec<f64>);
impl Power {
    // The reference sums A-weighted loudness in double precision, but
    // per-band power in single precision. Quiet gaps depend on this choice.
    fn new(db: &[f64], single: bool) -> Self {
        let mut sum = 0.;
        Self(
            std::iter::once(0.)
                .chain(db.iter().map(|&d| {
                    sum = if single { (sum as f32 + 10_f32.powf(d as f32 / 10.)) as f64 } else { sum + 10_f64.powf(d / 10.) };
                    sum
                }))
                .collect(),
        )
    }
    fn db(&self, a: usize, b: usize) -> f64 {
        let b = b.min(self.0.len() - 1);
        if a >= b {
            return -120.;
        }
        10. * ((self.0[b] - self.0[a]) / (b - a) as f64 + 1e-12).log10()
    }
}

struct Candidate {
    ok: bool,
    light: bool,
    dip: f64,
    rise: f64,
    sub_before: f64,
    four: f64,
    before: f64,
    jump: f64,
}
struct Finder<'a> {
    music: &'a Music,
    n: usize,
    loud: Power,
    bass: Power,
    sub: Power,
    air: Power,
    plateau: f64,
    bass_ref: f64,
    sub_ref: f64,
    air_ref: f64,
    floor_ref: f64,
    smooth: Vec<f64>,
    floor: Vec<f64>,
    floor_avg: Vec<f64>,
    breath: Vec<f64>,
    sub_short: Vec<f64>,
    sub_long: Vec<f64>,
    beats: BeatMap,
    strong: Vec<(usize, f64, f32)>,
    openings: Vec<usize>,
}
impl<'a> Finder<'a> {
    fn new(m: &'a Music, drums: &[[f32; 4]]) -> Self {
        let n = m.loud.len();
        let loud = Power::new(&m.loud, false);
        let smooth: Vec<_> = (0..n).map(|i| loud.db(i.saturating_sub(60), i + 60)).collect();
        let plateau = quantile(&smooth, 0.95);
        let floor: Vec<_> = (0..n)
            .map(|i| {
                let mut window: [f64; 31] = std::array::from_fn(|j| m.bass[(i + j).saturating_sub(15).min(n - 1)]);
                *window.select_nth_unstable_by(6, f64::total_cmp).1
            })
            .collect();
        let floor_avg = moving(&floor, 60);
        let floor_ref = quantile(&floor_avg, 0.95);
        let breath = (0..n).map(|i| loud.db(i.saturating_sub(7), i + 7) - plateau + 0.5 * (floor[i] - floor_ref).min(0.)).collect();
        let peak = |x: &[f64]| quantile(&moving(x, 60), 0.95);
        let power: Vec<_> = m.sub.iter().map(|&v| 10_f32.powf(v as f32 / 10.) as f64).collect();
        let sub_long = moving(&power, 60).into_iter().map(|v| 10. * (v + 1e-12).log10()).collect();
        let mut f = Self {
            music: m,
            n,
            loud,
            bass: Power::new(&m.bass, true),
            sub: Power::new(&m.sub, true),
            air: Power::new(&m.air, true),
            plateau,
            bass_ref: peak(&m.bass),
            sub_ref: peak(&m.sub),
            air_ref: peak(&m.air),
            floor_ref,
            smooth,
            floor,
            floor_avg,
            breath,
            sub_short: moving(&m.sub, 18),
            sub_long,
            beats: beat_map(drums, 60),
            strong: drums.iter().filter(|r| r[1] >= 0.7 && r[0] > 120. && r[0] + 300. < n as f32).map(|r| (r[0] as usize, r[1] as f64, r[3])).collect(),
            openings: vec![],
        };
        f.openings = f.strong.iter().map(|r| r.0).filter(|&j| f.on(j) && f.test(j).ok).collect();
        f
    }
    fn on(&self, j: usize) -> bool {
        self.beats.on(j as f64 / 60., 0.045)
    }
    fn between(&self, a: usize, b: usize) -> impl Iterator<Item = usize> + '_ {
        self.openings.iter().copied().filter(move |&j| a <= j && j < b)
    }
    fn bright(&self, a: usize, b: usize) -> f64 {
        self.air.db(a, b) - self.air_ref
    }
    fn level(&self, a: usize, b: usize) -> f64 {
        quantile(&self.smooth[a..b], 0.5) - self.plateau
    }
    fn test(&self, j: usize) -> Candidate {
        let dip = minimum(&self.breath[j.saturating_sub(180)..j - 1]);
        let half = self.loud.db(j, j + 30) - self.plateau;
        let one = self.loud.db(j, j + 60) - self.plateau;
        let four = self.loud.db(j, j + 240) - self.plateau;
        let before = self.loud.db(j - 60, j) - self.plateau;
        let after = mean(&self.music.sub[j + 2..j + 20]) - self.sub_ref;
        let sub_before = mean(&self.music.sub[j - 30..j - 2]) - self.sub_ref;
        let sustained = quantile(&self.sub_short[j..j + 240], 0.75) - self.sub_ref;
        let median = quantile(&self.music.bass[j..j + 240], 0.5) - self.bass_ref;
        let front = quantile(&self.music.bass[j + 3..j + 27], 0.2) - self.bass_ref;
        let prior = mean(&self.floor[j - 60..j - 3]) - self.floor_ref;
        let sub_in = after >= -8. && sustained >= -8. && (after >= sustained - 4. || (after >= sustained - 7. && half >= four - 1.5));
        let bass = front >= median - 8. && median >= -8.;
        let rise = after - sub_before;
        let jump = half.max(one) - before;
        let arrives = rise >= 5. || front - prior >= 8. || (jump >= 3. && one >= four - 3.);
        let opens = (dip <= -12. || rise >= 10.) && four >= -5. && arrives;
        Candidate { ok: opens && sub_in && bass, light: opens && !(sub_in && bass), dip, rise, sub_before, four, before, jump }
    }
    fn settle(&self, start: usize) -> usize {
        let mut j = start;
        for k in self.between(start + 9, start + 180) {
            let f = self.test(k);
            if f.before <= f.four - 4.5 && f.sub_before <= -15. {
                j = k;
            }
        }
        self.strong
            .iter()
            .find(|&&(k, _, lo)| k + 8 >= j && k + 2 < j && lo >= 0.6 && self.music.bass[k..j].iter().any(|&v| v >= self.bass_ref - 12.))
            .map_or(j, |x| x.0)
    }
    fn breakdown(&self, j: usize, b: usize) -> Option<usize> {
        if b <= j + 480 {
            return None;
        }
        let reference = quantile(&self.smooth[j..j + 480], 0.5);
        let mut counts = [0; 3];
        for e in j + 480..b {
            let low = [self.smooth[e] < reference - 4., self.floor_avg[e] < self.floor_ref - 20., self.sub_long[e] < self.sub_ref - 8.];
            for i in 0..3 {
                counts[i] = if low[i] { counts[i] + 1 } else { 0 };
                if counts[i] >= [300, 180, 240][i] {
                    return Some(e + 1 - counts[i]);
                }
            }
        }
        None
    }
    fn gain(&self, j: usize, k: usize) -> bool {
        if k < j + 180 || minimum(&self.breath[k - 90..k]) > -12. {
            return false;
        }
        let prior = self.loud.db(j + 30, k - 60);
        self.sub.db(k, k + 480) - self.sub.db(j + 30, k - 60) >= 2. || (self.loud.db(k, k + 480) - prior >= 2. && prior - self.plateau <= -3.5)
    }
    fn real(&self, j: usize, b: usize) -> bool {
        b >= j + 360 && self.loud.db(j, (j + 480).min(b)) - self.plateau >= -2.5 && self.test(j).rise >= 5.
    }
    fn step(&self, j: usize) -> f64 {
        self.loud.db(j, j + 480) - self.loud.db(j - 540, j - 60)
    }

    // Follow each energy edge to its first opening. A bigger arrival can
    // turn it into a pre-drop, and a breakdown can split the section.
    fn sections(&self) -> Vec<Section> {
        let mut found = vec![];
        let mut todo: VecDeque<_> = self.music.sections.iter().map(|&(a, b)| (a, b, Edge)).collect();
        while let Some((a, mut b, mut kind)) = todo.pop_front() {
            let mut j = a;
            if kind == Edge {
                let mut opening = self.between(a.saturating_sub(240), (a + 240).min(b.saturating_sub(240)).max(a + 60)).next();
                if opening.is_none() {
                    let score = |(k, s, _): &(usize, f64, f32)| k.abs_diff(a) as f64 / 60. - 0.5 * s;
                    j = self
                        .strong
                        .iter()
                        .filter(|&&(k, _, lo)| lo >= 0.6 && k.abs_diff(a) <= 24)
                        .min_by(|x, y| score(x).total_cmp(&score(y)))
                        .map_or(a, |r| r.0);
                    opening = self.between(j + 60, (j + 1920).min(b.saturating_sub(360))).next();
                }
                if let Some(k) = opening {
                    j = self.settle(k);
                    kind = Open;
                }
                while let Some(k) = self.between(j + 180, (j + 1200).min(b.saturating_sub(360))).find(|&k| self.gain(j, k)) {
                    let rise = self.test(k).rise;
                    let arrival = self.between(k - 60, k).find(|&p| self.test(p).rise >= rise + 6.).unwrap_or(k);
                    if kind == Open && self.real(j, arrival - 30) {
                        found.push((j, arrival - 30, Pre));
                    }
                    j = self.settle(arrival);
                    kind = Open;
                }
            }
            let stop = self.breakdown(j, b);
            let up = self.between(j + 720, stop.unwrap_or(b).saturating_sub(480)).find(|&k| minimum(&self.breath[k - 90..k]) <= -12. && self.step(k) >= 2.);
            if let Some(k) = up {
                todo.push_front((self.settle(k), b, if self.step(k) >= 2.5 { BigStep } else { Step }));
                b = k - 30;
            } else if let Some(e) = stop {
                if let Some(k) = self.between(e, b.saturating_sub(480)).next() {
                    todo.push_front((self.settle(k), b, Open));
                }
                b = e;
            }
            if b >= j + 360 {
                found.push((j, b, kind));
            }
        }
        found
    }

    fn scan(&self, found: &mut Vec<Section>) {
        for k in self.between(1200, self.n.saturating_sub(720)) {
            let j = self.settle(k);
            if found.iter().any(|&(a, b, _)| [k, j].iter().any(|&x| a <= x + 180 && x <= b + 120)) {
                continue;
            }
            let plateau = minimum(&self.breath[j - 90..j - 1]) <= -30. && self.test(j).four >= -1.5;
            if self.loud.db(j, j + 480) - self.plateau < -2.5 || (self.step(j) < 3. && self.sub.db(j, j + 480) - self.sub.db(j - 540, j - 60) < 5. && !plateau)
            {
                continue;
            }
            let after = found.iter().enumerate().filter(|(_, x)| x.0 > j).min_by_key(|(_, x)| **x).map(|(i, x)| (i, *x));
            let limit = after.map_or(self.n, |(_, x)| x.0) - 60;
            let end = if let Some(e) = self.breakdown(j, limit) {
                e
            } else if let Some((i, (a, b, _))) = after {
                if self.gain(j, a) {
                    continue;
                }
                found.remove(i);
                b
            } else {
                limit
            };
            if end >= j + 480 {
                found.push((j, end, Scan));
            }
        }
    }

    fn next_limit(&self, found: &[Section], j: usize) -> usize {
        found.iter().map(|x| x.0).filter(|&a| a > j).min().unwrap_or(self.n) - 60
    }
    fn soft_returns(&self, found: &mut Vec<Section>) {
        for j in self.between(1200, self.n.saturating_sub(720)) {
            if found.iter().any(|&(a, b, _)| a <= j + 360 && j <= b) {
                continue;
            }
            let f = self.test(j);
            if f.dip <= -24. || self.bright(j, j + 480) > -4.5 || f.four < -3.5 {
                continue;
            }
            let before = self.loud.db(j - 240, j - 15);
            if self.loud.db(j, j + 240) - before < 1. || self.loud.db(j, j + 480) - before < 1. || self.sub.db(j, j + 240) - self.sub.db(j - 240, j - 15) < 2. {
                continue;
            }
            let limit = self.next_limit(found, j).min(j + 1800);
            let e = self.breakdown(j, limit).unwrap_or(limit);
            if e >= j + 360 {
                found.push((j, e, Soft));
            }
        }
    }

    // Correlate eight seconds of centered mid-band motion, allowing a
    // half-second lag in either direction for a bass-light chorus.
    fn pattern(&self, j: usize) -> Option<Vec<f64>> {
        let frames = self.music.spec.get(j..j + 477)?;
        let bands = melody();
        let mut avg = [0.; BANDS];
        for row in frames.iter().step_by(4) {
            for i in bands.clone() {
                avg[i] += row[i] as f64 / 120.;
            }
        }
        let mut pattern = Vec::with_capacity(120 * bands.len());
        for row in frames.iter().step_by(4) {
            for i in bands.clone() {
                pattern.push(row[i] as f64 - avg[i]);
            }
        }
        let norm = pattern.iter().map(|v| v * v).sum::<f64>().sqrt() + 1e-9;
        for v in &mut pattern {
            *v /= norm;
        }
        Some(pattern)
    }
    fn repeats(&self, j: usize, refs: &[usize]) -> bool {
        refs.iter()
            .filter(|&&r| r.abs_diff(j) >= 240)
            .filter_map(|&r| self.pattern(r))
            .any(|p| (j - 30..=j + 30).step_by(4).filter_map(|k| self.pattern(k)).any(|q| p.iter().zip(q).map(|(x, y)| x * y).sum::<f64>() >= 0.6))
    }
    fn choruses(&self, found: &mut Vec<Section>) {
        let refs: Vec<_> = found.iter().filter(|x| !matches!(x.2, Pre | Step)).map(|x| x.0).collect();
        for &(j, _, _) in &self.strong {
            if j < 1200 || j + 720 > self.n || !self.on(j) || found.iter().any(|&(a, b, _)| a <= j + 180 && j <= b) {
                continue;
            }
            let f = self.test(j);
            if !f.light || f.dip > -20. || f.four < -3. || !self.repeats(j, &refs) {
                continue;
            }
            let k = self
                .strong
                .iter()
                .map(|r| r.0)
                .filter(|&p| p >= j && p <= j + 60 && self.on(p))
                .fold(j, |best, p| if self.test(p).jump > self.test(best).jump { p } else { best });
            let limit = self.next_limit(found, k);
            let e = self.breakdown(k, limit).unwrap_or(limit);
            if e >= k + 360 {
                found.push((k, e, Chorus));
            }
        }
    }

    fn doubt(&self, a: usize, kind: Kind, flip: Option<f64>, gap: Option<f64>) -> Option<&'static str> {
        if kind == Soft {
            return Some("Soft drop or none");
        }
        if kind == Chorus {
            return Some("A chorus with little bass");
        }
        let f = self.test(a);
        if self.between(a.saturating_sub(180), a + 61).any(|k| k.abs_diff(a) > 10 && self.test(k).rise >= f.rise - 6.) {
            return Some("Two possible starts");
        }
        if kind == Pre {
            return Some("Runs into the next drop");
        }
        if gap.is_some_and(|g| g < 4.) {
            return Some("Right after another drop");
        }
        if flip.is_some_and(|v| v < 1.) {
            return Some("Main and soft are close");
        }
        if !f.ok || f.four < -4. {
            return Some("A weak arrival");
        }
        if self.beats.offset(a as f64 / 60.).is_none() {
            return Some("No clear beat");
        }
        None
    }

    fn classify(&self, found: &[Section]) -> Vec<Found> {
        let mut out = Vec::new();
        let mut end = None;
        let mut led = false;
        let mut first = true;
        let mut previous = 0.;
        for (i, &(a, b, mut kind)) in found.iter().enumerate() {
            if kind == Soft {
                out.push(Found::new(a, b, false, self.doubt(a, kind, None, None)));
                continue;
            }
            let level = self.level(a, b);
            if !matches!(kind, Pre | Step | BigStep | Chorus)
                && let Some(&(x, y, next)) = found[i + 1..].iter().find(|r| r.2 != Soft)
                && !matches!(next, Pre | Step | BigStep)
                && x < b + 360
            {
                let dl = self.level(x, y) - level;
                let ds = self.sub.db(x, y) - self.sub.db(a, b);
                if (b - a < 1800 && dl >= 1.5) || (b - a < 1200 && ds >= 1. && dl + ds >= 2.) {
                    if kind != Open || !self.real(a, b) {
                        continue;
                    }
                    kind = Pre;
                }
            }
            if a < 1200 && level < -1. && kind != Pre {
                continue;
            }
            let bright = self.bright(a, (a + 480).min(b));
            let gap = end.map(|e: usize| (a as f64 - e as f64) / 60.);
            let eligible = !matches!(kind, Pre | Step);
            let main = eligible && (first || (bright >= -2.7 && (gap.is_some_and(|g| g >= 5.) || led || kind == BigStep || level >= previous + 2.5)));
            let flip = if eligible && !first {
                let mb = (bright + 2.7) / 0.7;
                let ma = ((gap.unwrap() - 5.) / 1.5).max((level - previous - 2.5) / 0.7).max(if led || kind == BigStep { 9. } else { -9. });
                Some(if main { mb.min(ma) } else { (-mb).max(0.) + (-ma).max(0.) })
            } else {
                None
            };
            out.push(Found::new(a, b, main, self.doubt(a, kind, flip, gap)));
            end = Some(b);
            previous = level;
            led = kind == Pre && bright < -3.;
            first &= !main;
        }
        out
    }
    fn returned(&self, j: usize) -> bool {
        let low = (j - 90..j - 1).min_by(|&x, &y| self.breath[x].total_cmp(&self.breath[y])).unwrap();
        if self.breath[low] > -30. || self.test(j).four < -3. {
            return false;
        }
        let mut a = low;
        let mut b = low;
        while a > j - 360 && self.breath[a - 1] <= -12. {
            a -= 1;
        }
        while b < j - 1 && self.breath[b + 1] <= -12. {
            b += 1;
        }
        b + 1 - a >= 60
    }
    fn lifted(&self, j: usize) -> bool {
        if j + 240 > self.music.spec.len()
            || self.loud.db(j, j + 240) - self.loud.db(j - 240, j) < 1.3
            || self.bright(j, j + 240) - self.bright(j - 240, j) < 0.9
            || self.bass.db(j, j + 240) - self.bass.db(j - 240, j) > -0.7
        {
            return false;
        }
        let average = |start: usize| {
            let mut avg = [0.; BANDS];
            for row in &self.music.spec[start..start + 240] {
                for (a, &v) in avg.iter_mut().zip(row) {
                    *a += v as f64 / 240.;
                }
            }
            avg
        };
        let a = average(j - 240);
        let b = average(j);
        let dot = |x: &[f64], y: &[f64]| x.iter().zip(y).map(|(u, v)| u * v).sum::<f64>();
        1. - dot(&a, &b) / ((dot(&a, &a) * dot(&b, &b)).sqrt() + 1e-9) >= 0.008
    }
    fn split(&self, drops: Vec<Found>, lifts: bool) -> Vec<Found> {
        let mut starts: Vec<_> = drops.iter().map(|r| r.tick).collect();
        let mut out = vec![];
        for mut d in drops {
            let cut = if lifts {
                self.strong
                    .iter()
                    .map(|x| x.0)
                    .find(|&j| j >= d.tick + 360 && j + 240 <= d.end && self.on(j) && starts.iter().all(|s| j.abs_diff(*s) >= 420) && self.lifted(j))
            } else {
                self.between(d.tick + 480, d.end.saturating_sub(240)).find(|&j| self.returned(j))
            };
            if let Some(j) = cut {
                let reason = if lifts { "A lift inside a drop: soft or none" } else { "A return inside a drop: soft or none" };
                let end = d.end;
                d.end = j - 15;
                out.push(d);
                d = Found::new(j, end, false, Some(reason));
                starts.push(j);
            }
            out.push(d);
        }
        out
    }
}

impl Found {
    fn new(tick: usize, end: usize, main: bool, reason: Option<&str>) -> Self {
        Self {
            t: crate::analyze::tick_seconds(tick),
            tick,
            end,
            main,
            next: None,
            reason: reason.map(str::to_owned),
            confidence: if reason.is_some() { "check" } else { "strong" }.into(),
        }
    }
}

pub(crate) fn detect(music: &Music, drums: &[[f32; 4]]) -> Vec<Found> {
    let n = music.spec.len();
    if n < 480 {
        return vec![];
    }
    let finder = Finder::new(music, drums);
    let mut sections = finder.sections();
    finder.scan(&mut sections);
    finder.soft_returns(&mut sections);
    finder.choruses(&mut sections);
    sections.sort();
    let returns = finder.split(finder.classify(&sections), false);
    let mut out = finder.split(returns, true);
    out.retain(|d| d.tick + 120 < n);
    let mut next = None;
    for d in out.iter_mut().rev() {
        d.end = d.end.min(n);
        d.next = next;
        next = Some(d.tick);
    }
    out
}

/// What a drop in a list by ear is: `"113.00 soft"`, `64.05`, or `"80.01 climax"`, a main drop that is the song's climax.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Mark {
    Soft,
    Main,
    Climax,
}

/// An entry of a list by ear: its time in milliseconds, and its kind.
pub(crate) fn entry(value: &serde_json::Value) -> Option<(i64, Mark)> {
    let text = value.as_str().map_or_else(|| value.to_string(), str::to_lowercase);
    let (time, kind) = [("climax", Mark::Climax), ("soft", Mark::Soft)]
        .into_iter()
        .find(|(word, _)| text.contains(word))
        .map_or_else(|| (text.clone(), Mark::Main), |(word, kind)| (text.replace(word, ""), kind));
    crate::api::ms_of_str(&time).map(|ms| (ms, kind))
}

/// Place a complete list from the editor. A retained start stays on its source
/// tick. Its end belongs to the pair of adjacent drops and can only be reused
/// when the following start is still the one the finder saw.
pub(crate) fn placed(music: &Music, pins: &[serde_json::Value], kept: &crate::api::KeptTicks) -> Result<Vec<crate::projection::ExactEvent>, String> {
    use crate::projection::{ExactEvent, frame_at};
    let n = music.loud.len();
    let mut marks = Vec::with_capacity(pins.len());
    for value in pins {
        let (ms, kind) = entry(value).ok_or_else(|| format!("invalid drop: {value}"))?;
        if ms < 0 {
            continue;
        }
        let saved = kept.get(&ms).copied();
        let tick = saved.map_or_else(|| frame_at(ms as usize, 1000, 60), |s| s.0 as usize);
        marks.push((ms, kind, tick, saved));
    }
    marks.sort_unstable();
    if marks.is_empty() {
        return Ok(vec![]);
    }
    let finder = Finder::new(music, &[]);
    let mut events = Vec::with_capacity(marks.len());
    for (i, &(ms, kind, a, saved)) in marks.iter().enumerate() {
        if a + 120 >= music.spec.len() {
            continue;
        }
        let after = marks.get(i + 1);
        let next = after.map_or(n, |m| m.2);
        let same_following = saved.filter(|s| match after {
            None => s.2.is_none(),
            Some(m) => m.3.is_some() && s.2 == Some(m.2 as i64),
        });
        let end = if let Some((_, end, _)) = same_following {
            end as usize
        } else {
            let section = music.sections.iter().find(|&&(x, y)| x <= a + 240 && a < y);
            let limit = section.map_or(a + 3600, |s| s.1).min(next.saturating_sub(60)).min(n);
            finder.breakdown(a, limit).unwrap_or(limit).max(a + 240).min(next.saturating_sub(15).max(a + 60))
        }
        .min(music.spec.len());
        let start = if saved.is_some() { a * 50 } else { ms as usize * 3 };
        events.push(ExactEvent { start, end: end * 50, main: kind != Mark::Soft, climax: kind == Mark::Climax });
    }
    Ok(events)
}

#[cfg(test)]
mod tests {
    use super::*;

    // A sustained plateau without an energy edge tests the independent search.
    fn plateau() -> Music {
        let mut curve = vec![-40.; 3000];
        curve[1201..].fill(0.);
        Music { loud: curve.clone(), bass: curve.clone(), sub: curve.clone(), air: curve, spec: vec![[0.; BANDS]; 3000], ..Music::default() }
    }

    #[test]
    fn scan_keeps_the_original_tick_even_without_a_grid() {
        let m = plateau();
        let drops = detect(&m, &[[1201., 1., 1., 1.]]);
        assert_eq!(drops.len(), 1);
        let d = &drops[0];
        assert_eq!((d.tick, d.t, d.main, d.next), (1201, 20.017, true, None));
        assert_eq!(d.reason.as_deref(), Some("No clear beat"));
    }

    #[test]
    fn a_plateau_with_no_hit_does_not_invent_a_drop() {
        assert!(detect(&plateau(), &[]).is_empty());
    }

    #[test]
    fn a_flat_spectrum_does_not_match_a_chorus() {
        let mut m = plateau();
        assert!(!Finder::new(&m, &[]).repeats(1201, &[2101]));
        for i in 0..480 {
            let v = (i % 40) as f32 / 40.;
            m.spec[1203 + i][60] = v;
            m.spec[2101 + i][60] = v;
        }
        assert!(Finder::new(&m, &[]).repeats(1201, &[2101]));
    }
}
