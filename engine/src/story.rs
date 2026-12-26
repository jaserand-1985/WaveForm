//! A song's story: the parts the music goes through, and the look on screen in each. The parts follow the song's drops,
//! so a drop moved in the app moves them too.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::hits::ease;
use crate::projection::Frames;

/// A part of a song, in the order a story tells them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Part {
    /// From the start until the music gets going.
    Open,
    /// The body of the song. A story's own look plays it, and every part without one but the next three.
    Verse,
    /// The seconds before a drop. Without a look of its own, the one on screen stays.
    Build,
    Drop,
    /// The quiet after a drop.
    Break,
    /// The last of two drops or more. Without a look of its own it is a drop like the others.
    Last,
    /// After the last drop, or where a song without drops calms down.
    End,
}

impl Part {
    pub const ALL: [Part; 7] = [Part::Open, Part::Verse, Part::Build, Part::Drop, Part::Break, Part::Last, Part::End];

    /// As a request and a look's records name it.
    pub fn word(self) -> &'static str {
        match self {
            Part::Open => "open",
            Part::Verse => "verse",
            Part::Build => "build",
            Part::Drop => "drop",
            Part::Break => "break",
            Part::Last => "last",
            Part::End => "end",
        }
    }

    pub fn named(word: &str) -> Option<Part> {
        Part::ALL.into_iter().find(|p| p.word() == word)
    }
}

/// The look of one part, and the ring round it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Role {
    pub look: String,
    pub circle: String,
}

pub type Roles = BTreeMap<Part, Role>;

/// One part of one song, in frames.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub part: Part,
    pub start: usize,
    pub end: usize,
    /// It comes in under a main drop's flash.
    pub main: bool,
}

/// Drops nearer than this are one part: a look needs time to be seen.
const APART: f64 = 6.;
/// The longest build, which is also how long the picture builds up before a drop (`projection::drop_curves`).
const BUILD: f64 = 8.;

/// What a frame's energy does over the four seconds on each side of it, for finding where the music changes.
struct Turns<'a> {
    fps: f64,
    sums: Vec<f64>,
    kick: &'a [f32],
}

impl<'a> Turns<'a> {
    fn new(f: &'a Frames) -> Self {
        let mut sums = vec![0.];
        sums.extend(f.scalars.energy.iter().scan(0., |sum, &v| {
            *sum += f64::from(v);
            Some(*sum)
        }));
        Self { fps: f.fps as f64, sums, kick: &f.scalars.kick }
    }

    fn mean(&self, a: usize, b: usize) -> f64 {
        (self.sums[b] - self.sums[a]) / (b - a).max(1) as f64
    }

    /// The largest rise (`way` 1) or fall (-1) from `lo` to `hi` seconds after frame `a`, on the strongest hit near it.
    fn largest(&self, way: f64, a: usize, lo: f64, hi: f64) -> usize {
        let n = self.kick.len();
        let at = |x: f64| (a + (x * self.fps) as usize).min(n - 1);
        let reach = (4. * self.fps) as usize;
        let turn = |i: usize| way * (self.mean(i, (i + reach).min(n)) - self.mean(i.saturating_sub(reach), i));
        let (first, last) = (at(lo), at(hi).max(at(lo)));
        let best = (first..=last).fold((first, f64::MIN), |best, i| if turn(i) > best.1 { (i, turn(i)) } else { best }).0;
        let near = (0.4 * self.fps) as usize;
        let from = best.saturating_sub(near).max(first);
        (from..=(best + near).min(last)).fold(best, |hit, k| if self.kick[k] > self.kick[hit] + 0.05 { k } else { hit })
    }
}

/// The parts of a song, one after the other from its first frame to its last.
pub fn spans(f: &Frames) -> Vec<Span> {
    let (n, turns) = (f.n, Turns::new(f));
    let seconds = |a: usize, b: usize| (b - a) as f64 / turns.fps;
    let frames = |x: f64| (x * turns.fps) as usize;
    let mut out: Vec<Span> = vec![];
    let mut add = |part, start: usize, end: usize, main| {
        if end > start {
            out.push(Span { part, start, end, main });
        }
    };

    let mut drops = f.events.clone();
    drops.dedup_by(|next, last| {
        let one = next.0 < last.1 + frames(APART);
        if one {
            last.1 = last.1.max(next.1);
        }
        one
    });
    if drops.is_empty() {
        let long = seconds(0, n);
        if long < 24. {
            add(Part::Verse, 0, n, false);
        } else {
            let (a, b) = (turns.largest(1., 0, 6., 0.4 * long), turns.largest(-1., 0, 0.6 * long, long - 6.));
            add(Part::Open, 0, a, false);
            add(Part::Verse, a, b, false);
            add(Part::End, b, n, false);
        }
        return out;
    }

    let mut from = 0;
    for (k, &(a, b, main)) in drops.iter().enumerate() {
        // What leads up to this drop: a build where there is room for one, and before it one part, or two when it is long.
        let gap = seconds(from, a);
        let built = if gap >= 2. * BUILD {
            frames(BUILD)
        } else if gap >= 10. {
            (a - from) / 2
        } else {
            0
        };
        let (rest, quiet) = (a - built, seconds(from, a - built));
        let (first, least) = if k == 0 { (Part::Open, 16.) } else { (Part::Break, 32.) };
        let turn = if quiet >= least { turns.largest(1., from, 6., quiet - 6.) } else { rest };
        add(first, from, turn, false);
        add(Part::Verse, turn, rest, false);
        add(Part::Build, rest, a, false);
        let last = k > 0 && k + 1 == drops.len();
        add(if last { Part::Last } else { Part::Drop }, a, b, main);
        from = b;
    }
    let tail = seconds(from, n);
    if tail < 4. {
        out.last_mut().expect("a drop").end = n;
    } else {
        let turn = if tail >= 32. { turns.largest(-1., from, 8., tail - 8.) } else { from };
        add(Part::Break, from, turn, false);
        add(Part::End, turn, n, false);
    }
    out
}

/// How one look gives way to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// Both dissolve into one another over the whole picture.
    Fade,
    /// The new one opens out of the cover.
    Open,
    /// The new one closes in from the edges.
    Close,
}

/// Of two looks the second is not drawn until more of it than this has come, and the first not from `GONE` on.
pub const UNSEEN: f64 = 0.001;
pub const GONE: f64 = 0.999;

/// What is on screen in one frame: look `from`, look `to`, and how far the second has come.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub from: usize,
    pub to: usize,
    pub mix: f32,
    pub way: Way,
}

impl Cue {
    pub fn only(look: usize) -> Self {
        Self { from: look, to: look, mix: 0., way: Way::Fade }
    }

    /// Whether this look is drawn, also while it comes or goes (`Renderer::frame`).
    pub fn shows(&self, look: usize) -> bool {
        let mix = f64::from(self.mix);
        look == self.from && mix < GONE || look == self.to && self.to != self.from && mix > UNSEEN
    }
}

/// Each frame's cue. `plays` says which look a part has: `None` keeps the one on screen.
pub fn cues(f: &Frames, spans: &[Span], plays: impl Fn(Part) -> Option<usize>) -> Vec<Cue> {
    let mut on = None;
    let mut out = Vec::with_capacity(f.n);
    for span in spans {
        let to = plays(span.part).or(on).unwrap_or(0);
        let from = on.replace(to).unwrap_or(to);
        if from == to {
            out.extend(std::iter::repeat_n(Cue::only(to), span.end - span.start));
            continue;
        }
        let (long, way): (f64, Way) = match span.part {
            Part::Drop | Part::Last if span.main => (0.05, Way::Fade),
            Part::Drop | Part::Last => (0.8, Way::Open),
            Part::Break | Part::End => (1.8, Way::Close),
            Part::Build => (2., Way::Open),
            Part::Open | Part::Verse => (1.4, Way::Open),
        };
        let long = long.min((span.end - span.start) as f64 / f.fps as f64);
        out.extend((1..=span.end - span.start).map(|i| {
            let mix = ease(i as f64 / f.fps as f64 / long) as f32;
            if mix >= 1. { Cue::only(to) } else { Cue { from, to, mix, way } }
        }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projection::Track;

    /// A song in seconds of energy: quiet notes, with the full beat where `loud` says. `drops` are its events.
    fn frames(long: usize, loud: &[(f64, f64)], drops: &[(usize, usize, bool)]) -> Frames {
        let track = Track::listen(vec![[0.; 2]; 48_000 * long], false).unwrap();
        let mut f = track.analysis.project(&[], 30).unwrap();
        let is_loud = |t: f64| loud.iter().any(|&(a, b)| (a..b).contains(&t));
        for i in 0..f.n {
            let t = i as f64 / 30.;
            f.scalars.energy[i] = if is_loud(t) { 0.8 } else { 0.2 };
            f.scalars.kick[i] = if is_loud(t) && i % 15 == 0 { 1. } else { 0. };
        }
        f.events = drops.iter().map(|&(a, b, main)| (a * 30, b * 30, main)).collect();
        f
    }

    fn told(f: &Frames) -> Vec<(Part, usize, usize)> {
        let spans = spans(f);
        assert_eq!((spans[0].start, spans.last().unwrap().end), (0, f.n));
        assert!(spans.windows(2).all(|w| w[0].end == w[1].start), "{spans:?}");
        spans.iter().map(|s| (s.part, s.start / 30, s.end / 30)).collect()
    }

    #[test]
    fn a_song_with_two_drops_has_every_part() {
        use Part::*;
        let f = frames(200, &[(20., 40.), (50., 80.), (100., 122.), (130., 160.)], &[(50, 80, true), (130, 160, true)]);
        let want = [(Open, 0, 20), (Verse, 20, 42), (Build, 42, 50), (Drop, 50, 80), (Break, 80, 100), (Verse, 100, 122), (Build, 122, 130), (Last, 130, 160)];
        let got = told(&f);
        assert_eq!(got[..8], want, "{got:?}");
        assert_eq!(got.last().unwrap(), &(End, got.last().unwrap().1, f.n / 30));
    }

    #[test]
    fn short_songs_and_songs_without_drops_have_what_fits() {
        use Part::*;
        assert_eq!(told(&frames(20, &[], &[])), [(Verse, 0, 20)]);
        assert_eq!(told(&frames(100, &[(20., 80.)], &[])), [(Open, 0, 20), (Verse, 20, 80), (End, 80, 100)]);
        // Two drops 3 s apart are one, a short lead has no build, and a drop near the end plays to it.
        assert_eq!(told(&frames(40, &[], &[(5, 15, true), (18, 38, true)])), [(Open, 0, 5), (Drop, 5, 40)]);
        // A drop on the first frame, and a break too short for a build.
        assert_eq!(told(&frames(60, &[], &[(0, 20, true), (28, 50, false)])), [(Drop, 0, 20), (Break, 20, 28), (Last, 28, 50), (End, 50, 60)]);
    }

    #[test]
    fn looks_change_where_the_parts_do() {
        let f = frames(100, &[], &[(30, 50, true), (70, 90, false)]);
        let spans = spans(&f);
        // 0 plays the body, 1 the drops, 2 the ending. The build keeps what is on screen.
        let plays = |part| match part {
            Part::Build => None,
            Part::Drop | Part::Last => Some(1),
            Part::End => Some(2),
            _ => Some(0),
        };
        let cues = cues(&f, &spans, plays);
        assert_eq!(cues.len(), f.n);
        assert_eq!((cues[0], cues[30 * 30 - 1]), (Cue::only(0), Cue::only(0)));
        // A main drop is there with its flash, the end of it closes in, and a soft drop opens.
        assert_eq!((cues[30 * 30 + 1], cues[50 * 30].way, cues[70 * 30].way), (Cue::only(1), Way::Close, Way::Open));
        assert_eq!((cues[50 * 30].from, cues[50 * 30].to), (1, 0));
        assert!(cues[50 * 30..52 * 30].windows(2).all(|w| w[1].mix >= w[0].mix || w[1] == Cue::only(0)));
        assert_eq!(cues[f.n - 1], Cue::only(2));
        assert!(cues.iter().all(|c| c.from != c.to || c.mix == 0.));
    }
}
