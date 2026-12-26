//! What the shaders are told about each frame of one song's video, read from its analysis (the CPU half of
//! `Engine.frame` in `stviz/gl.py`). Nothing here needs a graphics card.

use std::cell::{OnceCell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use serde_json::Value;

use crate::analyze::{RATE, SR, mono};
use crate::badge::Motion;
use crate::climax::{Climax, Heard};
use crate::flight::{self, Flight};
use crate::growth::Growth;
use crate::hits::ease;
use crate::muster::{self, Muster};
use crate::onsets::percentile;
use crate::projection::{EXACT, ExactEvent, Frames, Track, frame_at};
use crate::quill::Quill;
use crate::record::Record;
use crate::rings::{HitTable, Style};
use crate::story::{self, Part};
use crate::structure::BANDS;
use crate::tape::Tape;
use crate::voltage::Discharge;
use crate::wingbeat::Wingbeat;

/// Rows of spectrum history a shader can read, one each 1/60 s.
pub const HISTORY: usize = 256;
/// Bands in a row.
pub const SPECTRUM: usize = BANDS;
/// Points of waveform a frame.
pub const WAVE: usize = 1024;
/// Moments of a scene's own clock a shader can read: now, and every eighth row of the spectrum's history.
pub const CLOCKS: usize = 33;
/// The musical clock's pace in a calm passage.
const SLOWEST: f64 = 0.4;

/// A scene's own clock: `[a, b, c]` runs at `a + b` times the musical clock's pace, and at `c` inside a drop.
/// `None` is the musical clock itself.
pub type Pace = Option<[f64; 3]>;

type Clocks = RefCell<Vec<(Pace, Rc<[f64]>)>>;

pub struct Playback<'a> {
    track: &'a Track,
    pub frames: Frames,
    pub table: HitTable,
    pub badge: Motion,
    pub style: Style,
    /// How smooth the song itself is. A scene may ask for smoother hits than this (`style.soft`).
    pub soft: f32,
    voltage: OnceCell<Arc<Vec<Discharge>>>,
    growth: OnceCell<Growth>,
    record: OnceCell<Record>,
    climax: OnceCell<Climax>,
    /// The drops the owner calls the climax, in seconds.
    marked: Vec<f64>,
    wingbeat: OnceCell<Wingbeat>,
    quill: OnceCell<Quill>,
    muster: OnceCell<Muster>,
    flight: OnceCell<Flight>,
    tape: OnceCell<Tape>,
    clocks: Clocks,
}

/// One frame's values.
pub struct Moment {
    pub index: usize,
    /// Seconds since the song began, seconds a frame, seconds the video lasts.
    pub time: f64,
    pub step: f64,
    pub duration: f64,
    /// Uniforms every scene gets as they are, by name.
    pub plain: [(&'static str, f32); 12],
    pub kick: f32,
    /// The kick's weight for the camera.
    pub zoom: f32,
    pub impact: f32,
    /// Seconds since the last drop began.
    pub drop_age: f32,
    pub build: f32,
    /// How big the moment is, 0 to 1.
    pub big: f32,
    pub rings: [[f32; 4]; 8],
    pub push: f32,
    /// How smooth the song is, and how big.
    pub soft: f32,
    pub song: f32,
    /// The musical clock, and how far it moves in this frame.
    pub flow: (f64, f64),
}

/// A scene's own clock at one frame.
pub struct Clock {
    pub now: f64,
    /// How far it moves in this frame.
    pub step: f64,
    /// How far it stood behind at each of the `CLOCKS` moments.
    pub behind: [f64; CLOCKS],
}

impl Style {
    /// The song's style with what a scene asks of its hits and rings (`meta`, from `scenes::scene_meta`).
    pub fn for_scene(self, meta: &Value) -> Self {
        let ask = |key: &str| meta.get(key).and_then(Value::as_f64).unwrap_or(0.) as f32;
        Self { soft: self.soft.max(ask("hit_soft")), ring_soft: ask("ring_soft"), ring_hold: ask("ring_hold"), soft_rise: ask("soft_rise"), ..self }
    }

    /// The same with a second scene in the drops: how a drop lands is what that one asks.
    fn for_pair(self, main: &Value, drop: &Value) -> Self {
        let (a, b) = (self.for_scene(main), self.for_scene(drop));
        Self { soft: a.soft, ring_hold: a.ring_hold.max(b.ring_hold), ..b }
    }
}

impl<'a> Playback<'a> {
    /// `song` is the song's own style (`Style::from_mood`), `meta` the main scene's and `drop` the drop scene's.
    pub fn new(track: &'a Track, events: &[ExactEvent], fps: usize, song: Style, meta: &Value, drop: Option<&Value>) -> Result<Self, String> {
        let style = drop.map_or_else(|| song.for_scene(meta), |drop| song.for_pair(meta, drop));
        let frames = track.analysis.project(events, fps)?;
        let table = frames.hit_table(style);
        let badge = track.badge(&frames, events, &table.rows)?;
        let marked = events.iter().filter(|e| e.climax).map(|e| frame_at(e.start, EXACT, fps) as f64 / fps as f64).collect();
        Ok(Self {
            track,
            frames,
            table,
            badge,
            style,
            soft: song.soft,
            voltage: OnceCell::new(),
            growth: OnceCell::new(),
            record: OnceCell::new(),
            climax: OnceCell::new(),
            marked,
            wingbeat: OnceCell::new(),
            quill: OnceCell::new(),
            muster: OnceCell::new(),
            flight: OnceCell::new(),
            tape: OnceCell::new(),
            clocks: Clocks::default(),
        })
    }

    pub fn at(&self, i: usize) -> Moment {
        let (f, s) = (&self.frames, &self.frames.scalars);
        let hits = self.table.at(i);
        let [impact, drop, build, big] = f.scene_at(i, self.style);
        let flow = f64::from(s.flow[i]);
        Moment {
            index: i,
            time: i as f64 / f.fps as f64,
            step: 1. / f.fps as f64,
            duration: f.n as f64 / f.fps as f64,
            plain: [
                ("u_bass", s.bass[i]),
                ("u_mid", s.mid[i]),
                ("u_high", s.high[i]),
                ("u_level", s.level[i]),
                ("u_loud", s.loud[i]),
                ("u_energy", s.energy[i]),
                ("u_hit", s.hit[i]),
                ("u_kick_acc", s.kick_acc[i]),
                ("u_hit_acc", s.hit_acc[i]),
                ("u_drop", drop),
                ("u_build", build),
                ("u_impact", impact),
            ],
            kick: hits.kick,
            zoom: hits.zoom,
            impact,
            drop_age: f.drop_age(i),
            build,
            big,
            rings: hits.rings,
            push: self.table.push[i],
            soft: self.soft,
            song: self.style.song,
            flow: (flow, f64::from(s.flow[(i + 1).min(f.n - 1)]) - flow),
        }
    }

    /// The disc's radius for one frame. `rest` is its resting radius, `pulse` how much of the swell the scene shows.
    pub fn radius(&self, i: usize, rest: f64, pulse: f64) -> f64 {
        f64::from(self.badge.radius(&self.frames, &self.table, self.style, i, rest as f32, pulse as f32))
    }

    /// Voltage's table for one frame, worked out for the whole song on first use.
    pub fn discharge(&self, i: usize) -> Result<&Discharge, String> {
        if self.voltage.get().is_none() {
            let _ = self.voltage.set(self.track.voltage(&self.frames, &self.badge)?);
        }
        Ok(&self.voltage.get().expect("set above")[i])
    }

    /// Heartwood's memory of the whole song, worked out on first use.
    pub fn growth(&self) -> &Growth {
        self.growth.get_or_init(|| Growth::new(&self.track.analysis.music.spec))
    }

    /// The start and end of each drop in seconds, and whether it is a big one.
    fn drops(&self) -> Vec<(f64, f64, bool)> {
        let at = |frame: usize| frame as f64 / self.frames.fps as f64;
        self.frames.events.iter().map(|&(a, b, main)| (at(a), at(b), main)).collect()
    }

    /// Revolution's record of the whole song, cut on first use.
    pub fn record(&self) -> &Record {
        let music = &self.track.analysis.music;
        self.record.get_or_init(|| Record::new(&music.spec, &music.flow, &music.energy, &self.track.pcm, &self.drops()))
    }

    /// The climax Phoenix Rising waits for, found on first use.
    pub fn climax(&self) -> &Climax {
        let f = &self.frames;
        self.climax.get_or_init(|| {
            let kicks: Vec<_> = self.table.rows.iter().map(|row| (f64::from(row[0]) / f.fps as f64, f64::from(row[5]))).collect();
            let music = &self.track.analysis.music;
            Climax::new(&Heard {
                long: f.n as f64 / f.fps as f64,
                drops: &self.drops(),
                marked: &self.marked,
                energy: &music.energy,
                bass: &music.bass,
                kicks: &kicks,
            })
        })
    }

    /// The beats of Phoenix's wings, worked out on first use.
    pub fn wingbeat(&self) -> &Wingbeat {
        let f = &self.frames;
        self.wingbeat.get_or_init(|| Wingbeat::new(&self.table.rows, f.fps, f.n as f64 / f.fps as f64))
    }

    /// When Inscribed's letters are begun, and its weather, worked out on first use.
    pub fn quill(&self) -> &Quill {
        let (long, analysis) = (self.frames.n as f64 / self.frames.fps as f64, &self.track.analysis);
        self.quill.get_or_init(|| Quill::new(long, &analysis.swings(0., long), &self.drops(), &analysis.music.energy))
    }

    /// Which part of Shieldwall's story each part of the song is, worked out on first use.
    pub fn muster(&self) -> &Muster {
        let f = &self.frames;
        self.muster.get_or_init(|| {
            let (long, analysis) = (f.n as f64 / f.fps as f64, &self.track.analysis);
            let hits: Vec<_> = self.table.rows.iter().map(|row| (f64::from(row[0]) / f.fps as f64, f64::from(row[5]))).collect();
            let [bass, level] = [&analysis.levels.bass, &analysis.levels.curve].map(|c| c.iter().copied().map(f64::from).collect::<Vec<_>>());
            Muster::new(&muster::Heard { long, drops: &self.drops(), beats: &analysis.swings(0., long), hits: &hits, bass: &bass, level: &level })
        })
    }

    /// The flight through the rings for this song, worked out on first use.
    pub fn flight(&self) -> &Flight {
        let f = &self.frames;
        self.flight.get_or_init(|| {
            let (long, at) = (f.n as f64 / f.fps as f64, |frame: usize| frame as f64 / f.fps as f64);
            let body = story::spans(f).iter().find(|s| s.part == Part::Verse).map_or((0., long), |s| (at(s.start), at(s.end)));
            Flight::new(&flight::Heard { long, drops: &self.drops(), body, flow: &self.track.analysis.music.flow })
        })
    }

    /// The whole song for a look that shows what was, made on first use.
    pub fn tape(&self) -> &Tape {
        let f = &self.frames;
        self.tape.get_or_init(|| {
            let big: Vec<f32> = (0..f.n).map(|i| f.scene_at(i, self.style)[3]).collect();
            // Which hit was the last one, 0 to 63 and again from 0.
            let mut hits = vec![0_u32; f.n];
            for row in self.table.rows.iter().filter(|row| row[5] > 0.3) {
                hits[(row[0].max(0.) as usize).min(f.n - 1)] += 1;
            }
            let count: Vec<f32> = hits
                .iter()
                .scan(0, |sum, n| {
                    *sum += n;
                    Some((*sum % 64) as f32 * 4. / 255.)
                })
                .collect();
            // Where a song is loud all through, a drum stands out little: it counts as much as it does among those within a few seconds.
            let far = 12. * f.fps as f32;
            let strong: Vec<(f32, f32)> =
                self.table.rows.iter().map(|row| row[0].max(0.)).map(|at| (at, self.table.at((at as usize).min(f.n - 1)).kick)).collect();
            let around = |i: usize| {
                let first = strong.partition_point(|&(at, _)| at < i as f32 - far);
                let near = strong[first..].iter().take_while(|&&(at, _)| at < i as f32 + far);
                near.map(|&(at, kick)| kick * (1. - (at - i as f32).abs() / far)).fold(0.12, f32::max)
            };
            let drum = |i: usize| (self.table.at(i).kick / around(i)).min(1.).powf(0.8) * (0.25 + 0.75 * big[i]);
            Tape::new(f.n, f.fps, |i| [drum(i), f.scalars.bass[i], f.scalars.level[i], count[i]])
        })
    }

    /// `HISTORY` rows of `SPECTRUM` bytes, now first. Rows from before the song are silent.
    pub fn spectrum(&self, i: usize) -> Vec<u8> {
        let rows = &self.track.analysis.music.spec;
        let now = frame_at(i, self.frames.fps, RATE);
        let mut out = vec![0; HISTORY * SPECTRUM];
        for (age, row) in out.chunks_exact_mut(SPECTRUM).enumerate().take(now + 1) {
            for (v, x) in row.iter_mut().zip(&rows[(now - age).min(rows.len() - 1)]) {
                *v = (x * 255. + 0.5) as u8;
            }
        }
        out
    }

    /// 43 ms of left and right, centred on the rising zero crossing nearest the frame's moment so the line holds still.
    pub fn wave(&self, i: usize) -> [[f32; 2]; WAVE] {
        let pcm = &self.track.pcm;
        let at = |k: isize| usize::try_from(k).ok().and_then(|k| pcm.get(k)).copied().unwrap_or_default();
        // The trigger reads a 96-sample mean, so high notes do not move it. Outside the song it is zero.
        let inside = 0..pcm.len() as isize;
        let low = |k: isize| if inside.contains(&k) { (k - 48..k + 48).map(|j| f64::from(mono(at(j)))).sum::<f64>() } else { 0. };
        let mut centre = (i * (SR / self.frames.fps)) as isize;
        let nearest = (0..=600).flat_map(|d| [-d, d]).find(|&d| d < 599 && low(centre + d) < 0. && low(centre + d + 1) >= 0.);
        centre += nearest.unwrap_or(0);
        let peak = self.track.peak();
        std::array::from_fn(|k| {
            let j = centre + 2 * k as isize - WAVE as isize;
            let (a, b) = (at(j), at(j + 1));
            [0, 1].map(|c| (0.5 * (a[c] + b[c]) / peak).clamp(-1., 1.))
        })
    }

    pub fn clock(&self, i: usize, pace: Pace) -> Clock {
        let kept = self.clocks.borrow().iter().find(|c| c.0 == pace).map(|c| c.1.clone());
        let readings = kept.unwrap_or_else(|| {
            let made: Rc<[f64]> = clock(&self.frames.scalars.flow, &self.frames.scalars.drop, self.frames.fps, pace).into();
            self.clocks.borrow_mut().push((pace, made.clone()));
            made
        });
        let slowest = pace.map_or(SLOWEST, |[a, b, _]| a + b * SLOWEST);
        let (now, next) = (readings[i], readings[(i + 1).min(readings.len() - 1)]);
        Clock { now, step: next - now, behind: behind(&readings, i, self.frames.fps, slowest) }
    }
}

/// A clock's reading at every frame. The pace is summed, never multiplied into the time, so the clock cannot jump or run
/// backwards when the music changes.
fn clock(flow: &[f32], drop: &[f32], fps: usize, pace: Pace) -> Vec<f64> {
    let flow: Vec<_> = flow.iter().copied().map(f64::from).collect();
    let Some([a, b, c]) = pace else { return flow };
    let last = flow.len() - 1;
    let mut sum = 0.;
    (0..=last)
        .map(|i| {
            let (lo, hi) = (i.saturating_sub(1), (i + 1).min(last));
            let rate = if last == 0 { SLOWEST } else { (flow[hi] - flow[lo]) / (hi - lo) as f64 * fps as f64 };
            let k = ease(f64::from(drop[i]));
            sum += ((a + b * rate) * (1. - k) + c * k) / fps as f64;
            sum
        })
        .collect()
}

/// How far the clock stood behind frame `i`'s reading at each moment. Before the song it ran at its slowest.
fn behind(readings: &[f64], i: usize, fps: usize, slowest: f64) -> [f64; CLOCKS] {
    let last = readings.len() - 1;
    std::array::from_fn(|k| {
        let at = i as f64 - k as f64 * (HISTORY / (CLOCKS - 1)) as f64 * fps as f64 / RATE as f64;
        let inside = at.clamp(0., last as f64);
        let lo = inside as usize;
        let hi = (lo + 1).min(last);
        let then = readings[lo] + (readings[hi] - readings[lo]) * (inside - lo as f64) + slowest * at.min(0.) / fps as f64;
        readings[i] - then
    })
}

impl Track {
    /// The level the waveform is drawn against: a little over the song's loudest samples.
    fn peak(&self) -> f32 {
        *self.peak.get_or_init(|| {
            let loud: Vec<_> = self.pcm.as_flattened().iter().map(|x| x.abs()).collect();
            percentile(&loud, 0.999) as f32 * 1.1 + 1e-9
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reference values: `gl.clock` and `gl.clock_ago` on the same curves.
    #[test]
    fn clocks_match_python() {
        let mut sum = 0_f32;
        let flow: Vec<_> = [0.4_f32, 0.5, 0.9, 1.6, 1.2, 0.7].iter().map(|v| (sum += v / 30., sum).1).collect();
        let drop = [0., 0., 1., 1., 0.5, 0.1];
        let near = |got: &[f64], want: &[f64]| got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-7);
        assert!(near(&clock(&flow, &drop, 30, None), &flow.iter().map(|&x| f64::from(x)).collect::<Vec<_>>()));
        let own = clock(&flow, &drop, 30, Some([0.2, 0.5, 1.5]));
        assert!(near(&own, &[0.015, 0.033333334, 0.083333334, 0.133333334, 0.169583335, 0.188803339]), "{own:?}");
        let ago = behind(&own, 5, 30, 0.4);
        assert!(near(&[ago[0], ago[1], ago[2], ago[32]], &[0., 0.155470005, 0.213803338, 1.813803338]), "{ago:?}");
    }

    #[test]
    fn the_wave_waits_for_a_rising_crossing_and_silence_is_flat() {
        let tone = |i: usize| (std::f64::consts::TAU * 200. * (i as f64 + 0.5) / SR as f64).sin() as f32 * 0.5;
        let pcm = (0..2 * SR).map(|i| [tone(i), if i < SR { -tone(i) / 2. } else { tone(i) }]).collect();
        let track = Track::listen(pcm, false).unwrap();
        let show = Playback::new(&track, &[], 60, Style::default(), &Value::Null, None).unwrap();
        for i in [70, 71, 83] {
            let wave = show.wave(i);
            assert!(wave[WAVE / 2 - 1][0] < 0.02 && wave[WAVE / 2 + 2][0] > 0.02, "frame {i}: {:?}", &wave[WAVE / 2 - 2..WAVE / 2 + 3]);
        }
        let quiet = Track::listen(vec![[0.; 2]; SR], false).unwrap();
        let show = Playback::new(&quiet, &[], 60, Style::default(), &Value::Null, None).unwrap();
        assert_eq!(show.wave(30), [[0.; 2]; WAVE]);
        assert_eq!(show.spectrum(0)[SPECTRUM..], [0; (HISTORY - 1) * SPECTRUM]);
    }
}
