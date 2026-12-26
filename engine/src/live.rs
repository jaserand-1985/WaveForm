//! A look drawn to its song while the song plays (`play`), for the app's live preview.
//!
//! The app plays the sound, so the clock is the app's. On standard input it says what to show and where the song is, one
//! JSON object a line. The pictures go to standard output a little ahead of the sound, each as a line of JSON with its
//! bytes after it. A graphics card that cannot keep up gets rougher pictures, then smaller ones, then fewer: never late ones.

use std::collections::HashMap;
use std::io::{self, Write};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};

use crate::api::{self, say};
use crate::config;
use crate::scenes;
use crate::stage::{Act, Song};
use crate::still::{self, Asked, Lane, Lines, Next};
use crate::story::{self, Part};
use crate::video::Curtain;

const FPS: usize = 60;
/// How far ahead of the sound the pictures are, in seconds: a slow one between quick ones is still in time.
const AHEAD: f64 = 0.1;
/// Seconds of the song before a drop. It is seen to land.
const LEAD_IN: f64 = 6.;
/// The app says twice a second where the song is. After this many seconds without a word nothing more is drawn.
const SILENCE: f64 = 3.;
/// A song that stands still for this many seconds has its picture drawn once more, as smooth as a video's.
const REST: f64 = 0.25;
/// The sizes a card that is too slow goes down through.
const SIZES: [(u32, u32); 4] = [(1600, 900), (1280, 720), (960, 540), (640, 360)];
/// How a picture is drawn, the best first: its samples, and how many of the song's frames go by for each picture.
const EFFORTS: [(usize, usize); 6] = [(4, 1), (2, 1), (1, 1), (1, 2), (1, 3), (1, 4)];
/// The effort to start with, and the last one that shows every frame.
const EVERY_FRAME: usize = 2;

/// What ends a look.
enum Word {
    /// Another one is asked for.
    Look(Value),
    /// None is wanted for now. The song and the scenes stay ready for the next.
    Stop,
    /// Standard input ended, or nobody reads the pictures any more.
    End,
}

/// Draw what standard input asks for until it ends.
pub fn play(root: &Path) -> i32 {
    let (mut lane, mut lines) = (Lane::default(), Lines::of_stdin());
    // The size a look can be drawn at in time, where that is not the size asked for.
    let mut slow = HashMap::new();
    let mut word = Word::Stop;
    loop {
        word = match word {
            Word::End => return 0,
            Word::Look(req) => show(root, &mut lane, &mut lines, &mut slow, &req).unwrap_or_else(|message| {
                say(&json!({ "event": "error", "turn": req["turn"], "message": message }));
                Word::Stop
            }),
            // Where the song is matters once there is a look.
            Word::Stop => listen(&mut lines, &mut Clock::default(), true).unwrap_or(Word::Stop),
        };
    }
}

/// Take in all that the app has said by now, and with `wait` at least one line of it. Where the song is goes into `clock`.
/// A word that ends the look is returned at once.
fn listen(lines: &mut Lines, clock: &mut Clock, mut wait: bool) -> Option<Word> {
    loop {
        let line = match lines.next(wait) {
            Next::Line(line) => line,
            Next::Nothing => return None,
            Next::End => return Some(Word::End),
        };
        wait = false;
        match api::request(&String::from_utf8_lossy(&line)) {
            Ok(said) if said.get("song").is_some() => return Some(Word::Look(said)),
            Ok(said) if said["stop"] == true => return Some(Word::Stop),
            Ok(said) => clock.hear(&said, time_of_day()),
            Err(message) => say(&json!({ "event": "error", "message": message })),
        }
    }
}

/// Draw one look to its song until a word ends it.
fn show(root: &Path, lane: &mut Lane, lines: &mut Lines, slow: &mut HashMap<String, (u32, u32)>, req: &Value) -> Result<Word, String> {
    let mut clock = Clock::default();
    clock.hear(req, time_of_day());
    // Of several looks asked for in a row only the last is set up, which can take seconds.
    if let Some(word) = listen(lines, &mut clock, false) {
        return Ok(word);
    }
    let cfg = config::load(None, root, true)?;
    let man = scenes::manifest(root);
    let item = &req["item"];
    let name = format!("{} {} {}", item["look"], item["drop_look"], item["parts"]);
    let asked = still::size(req)?;
    let size = slow.get(&name).copied().filter(|s| s.0 < asked.0).unwrap_or(asked);

    let (song, stage) = lane.set_up(root, &cfg, req, size, 1)?;
    let (look, own) = Asked::new(root, &cfg, req, &man, song).dress(item, &mut item["look"].as_str().unwrap_or("default").to_string(), song)?;
    let act = stage.prepare(&cfg, song, &look, own.as_ref(), FPS)?;
    let (n, duration) = (act.show.frames.n, act.show.at(0).duration);
    let curtain = Curtain::new(&cfg, duration, stage.draw.sung(), act.signs());
    curtain.hang(stage, &cfg, &song.title)?;

    if let Some(at) = req.get("from").and_then(Value::as_str) {
        clock = Clock { at: start(&act, song, at)?, playing: false, ..clock };
    }
    let drops: Vec<_> = song.events.iter().zip(song.drops()).map(|(event, [start, end])| json!([start, end, event.main])).collect();
    let climax = act.climax.then(|| act.show.climax().at);
    // Where to play from for each picture the app has of the song.
    let words = ["calm", "groove"].into_iter().chain(Part::ALL.map(Part::word));
    let moments: Map<_, _> = words.filter_map(|word| Some((word.to_string(), json!(start(&act, song, word).ok()?)))).collect();
    let opening = act.opening() as f64 / FPS as f64;
    let ready = json!({ "event": "ready", "turn": req["turn"], "at": clock.at, "seconds": duration, "opening": opening, "drops": drops, "climax": climax, "moments": moments });
    say(&ready);

    let mut pace = Pace::default();
    // While the song stands still: how good its picture is so far, and since when nothing has changed.
    let mut rest = (0, Instant::now());
    let (mut turn, mut wait) = (clock.turn, false);
    loop {
        if let Some(word) = listen(lines, &mut clock, wait) {
            return Ok(word);
        }
        if clock.turn != turn {
            (turn, pace.last, rest) = (clock.turn, None, (0, Instant::now()));
        }

        let now = time_of_day();
        let (i, samples) = if clock.playing {
            let next = pace.next(clock.read(now));
            // The end of the song, or an app that has stopped saying where it is.
            wait = next.is_ok_and(|i| i >= n as i64) || now - clock.heard > SILENCE;
            match next {
                _ if wait => continue,
                Err(early) => {
                    thread::sleep(Duration::from_secs_f64(early.min(0.004)));
                    continue;
                }
                Ok(i) => (i, EFFORTS[pace.effort].0),
            }
        } else {
            wait = rest.0 == 2;
            match rest.0 {
                0 => (clock.stands(n), 1),
                1 if rest.1.elapsed().as_secs_f64() > REST => (clock.stands(n), EFFORTS[0].0),
                1 => {
                    thread::sleep(Duration::from_millis(4));
                    continue;
                }
                _ => continue,
            }
        };

        let (started, t) = (Instant::now(), i as f64 / FPS as f64);
        stage.draw.samples = samples;
        let rgb = if let Ok(i) = usize::try_from(i) {
            let (fade, overlay) = curtain.at(t, stage.draw.lyrics_presence(t));
            let rgb = stage.frame(&act, i, fade, overlay)?;
            stage.look_ahead(&act, i);
            rgb
        } else {
            stage.opening(&act, i.unsigned_abs() as usize)?
        };
        if hand_over(clock.turn, t, size, &rgb).is_err() {
            return Ok(Word::End);
        }
        if !clock.playing {
            rest.0 += 1;
            continue;
        }
        let smaller = SIZES.into_iter().find(|s| s.0 < size.0);
        if pace.drew(i, started.elapsed().as_secs_f64(), smaller.is_some())
            && let Some((w, h)) = smaller
        {
            eprintln!("live: {name}: {}x{} takes this card too long, {w}x{h} from here", size.0, size.1);
            slow.insert(name, (w, h));
            return Ok(Word::Look(clock.told(req)));
        }
    }
}

/// Where the song starts to play for a picture of it `at` a moment: before a drop or a part of the song, so that it is seen
/// to come, else at the picture.
fn start(act: &Act, song: &Song, at: &str) -> Result<f64, String> {
    let f = &act.show.frames;
    let seconds = |frame: usize| frame as f64 / f.fps as f64;
    let comes = match at {
        "drop" if act.climax => Some(act.show.climax().at),
        "drop" => song.drops().first().map(|d| d[0]),
        _ => Part::named(at).and_then(|part| story::spans(f).into_iter().find(|s| s.part == part)).map(|s| seconds(s.start)),
    };
    let still = || still::moment(act, song, at).map(seconds);
    Ok((comes.map_or_else(still, |t| Ok(t - LEAD_IN))?).max(0.))
}

fn hand_over(turn: u64, t: f64, (w, h): (u32, u32), rgb: &[u8]) -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out, "{}", json!({ "event": "frame", "turn": turn, "t": t, "width": w, "height": h }))?;
    out.write_all(rgb)?;
    out.flush()
}

/// Seconds, by the clock the app reads too.
fn time_of_day() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0., |d| d.as_secs_f64())
}

/// Where the song is, as the app last said.
#[derive(Clone, Copy, Default)]
struct Clock {
    /// Counts what the app does to the song: play, pause, a jump. A picture carries the count, so the app knows an old one.
    turn: u64,
    /// In seconds of the song, below zero in the video's opening.
    at: f64,
    /// The time of day it was there.
    when: f64,
    playing: bool,
    /// The time of day of the app's last word about it.
    heard: f64,
}

impl Clock {
    fn hear(&mut self, said: &Value, now: f64) {
        self.heard = now;
        self.turn = said["turn"].as_u64().unwrap_or(self.turn);
        self.at = said["at"].as_f64().unwrap_or(self.at);
        self.when = said["when"].as_f64().unwrap_or(self.when);
        self.playing = said["playing"].as_bool().unwrap_or(self.playing);
    }

    fn read(&self, now: f64) -> f64 {
        if self.playing { self.at + (now - self.when).max(0.) } else { self.at }
    }

    /// The frame of a song that stands still, of `n`.
    fn stands(&self, n: usize) -> i64 {
        ((self.at * FPS as f64).round() as i64).min(n as i64 - 1)
    }

    /// The same request for a look, with the song where it is now.
    fn told(&self, req: &Value) -> Value {
        let mut req = req.clone();
        if let Some(fields) = req.as_object_mut() {
            fields.remove("from");
            fields.extend([
                ("turn".to_string(), json!(self.turn)),
                ("at".to_string(), json!(self.at)),
                ("when".to_string(), json!(self.when)),
                ("playing".to_string(), json!(self.playing)),
            ]);
        }
        req
    }
}

/// Which picture comes next, and how much work goes into it.
struct Pace {
    /// A row of `EFFORTS`.
    effort: usize,
    /// Seconds a picture takes lately, from its first drawing call to the app having it.
    cost: Option<f64>,
    /// The frame drawn last. The opening's are below zero.
    last: Option<i64>,
    drawn: usize,
    /// Pictures in a row that took too much of their time, and that left enough for the next better effort.
    slow: usize,
    quick: usize,
    /// No better effort is tried before this many more pictures: the last try was too much.
    hold: usize,
}

impl Default for Pace {
    fn default() -> Self {
        Self { effort: EVERY_FRAME, cost: None, last: None, drawn: 0, slow: 0, quick: 0, hold: 0 }
    }
}

impl Pace {
    /// The frame to draw while the song is at `now`, or the seconds until there is one to draw.
    fn next(&self, now: f64) -> Result<i64, f64> {
        let fps = FPS as f64;
        // The first one that is not late by the time it is drawn.
        let soonest = ((now + self.cost.unwrap_or(0.)) * fps).ceil() as i64;
        let i = self.last.map_or(soonest, |last| soonest.max(last + 1));
        let i = i + (-i).rem_euclid(EFFORTS[self.effort].1 as i64);
        let early = i as f64 / fps - now - AHEAD;
        if early > 0. { Err(early) } else { Ok(i) }
    }

    /// Frame `i` took this many seconds. True: the pictures have to be smaller. With `smaller` false they cannot be.
    fn drew(&mut self, i: i64, took: f64, smaller: bool) -> bool {
        self.last = Some(i);
        self.drawn += 1;
        // The first ones also work out what the look needs of the whole song.
        if self.drawn < 3 {
            return false;
        }
        let cost = self.cost.map_or(took, |cost| cost + (took - cost) * 0.1);
        self.cost = Some(cost);
        // The share of a picture's time that drawing it takes.
        let (samples, _) = EFFORTS[self.effort];
        let share = |(s, step): (usize, usize)| cost * s as f64 / samples as f64 * FPS as f64 / step as f64;
        self.slow = if share(EFFORTS[self.effort]) > 0.85 { self.slow + 1 } else { 0 };
        self.hold = self.hold.saturating_sub(1);
        let better = self.effort.checked_sub(1).is_some_and(|e| share(EFFORTS[e]) < 0.7);
        self.quick = if better && self.hold == 0 { self.quick + 1 } else { 0 };

        // A card that was idle is slow for its first moments, so fewer or smaller pictures come only after a second of it.
        if self.slow >= if samples > 1 { 10 } else { 60 } {
            if self.effort == EVERY_FRAME && smaller {
                return true;
            }
            if self.effort + 1 < EFFORTS.len() {
                self.turn_to(self.effort + 1);
                self.hold = 600;
            }
        } else if self.quick >= 90 {
            self.turn_to(self.effort - 1);
        }
        false
    }

    fn turn_to(&mut self, effort: usize) {
        self.cost = self.cost.map(|cost| cost * EFFORTS[effort].0 as f64 / EFFORTS[self.effort].0 as f64);
        (self.effort, self.slow, self.quick) = (effort, 0, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Play `seconds` of a song on a card that takes `cost(samples)` for a picture. The frames drawn, each with how far
    /// ahead of the sound it was done.
    fn run(pace: &mut Pace, seconds: f64, smaller: bool, cost: impl Fn(usize) -> f64) -> (Vec<(i64, f64)>, bool) {
        let (mut now, mut drawn) = (0., vec![]);
        while now < seconds {
            match pace.next(now) {
                // Never by less than a sleep takes, or the clock would stand still.
                Err(early) => now += early.clamp(0.0005, 0.004),
                Ok(i) => {
                    let took = cost(EFFORTS[pace.effort].0);
                    now += took;
                    drawn.push((i, i as f64 / FPS as f64 - now));
                    if pace.drew(i, took, smaller) {
                        return (drawn, true);
                    }
                }
            }
        }
        (drawn, false)
    }

    #[test]
    fn a_quick_card_draws_every_frame_ahead_of_the_sound_and_smoother() {
        let mut pace = Pace::default();
        let (drawn, smaller) = run(&mut pace, 20., true, |samples| 0.001 + 0.001 * samples as f64);
        assert!(!smaller);
        assert!(drawn.windows(2).all(|w| w[1].0 == w[0].0 + 1), "a frame was left out");
        // The first ten get ahead of the sound.
        assert!(drawn[10..].iter().all(|&(_, ahead)| ahead > 0.05 && ahead <= AHEAD), "too late or too early");
        assert_eq!(EFFORTS[pace.effort], (4, 1));
    }

    #[test]
    fn a_slow_card_gets_smaller_pictures_then_fewer_and_none_is_late() {
        let slow = |samples: usize| 0.024 * samples as f64;
        let (drawn, smaller) = run(&mut Pace::default(), 20., true, slow);
        assert!(smaller && (60..70).contains(&drawn.len()), "{} pictures before they became smaller", drawn.len());
        let mut pace = Pace::default();
        let (drawn, smaller) = run(&mut pace, 20., false, slow);
        assert!(!smaller);
        assert_eq!(EFFORTS[pace.effort], (1, 2));
        let settled = &drawn[drawn.len() / 2..];
        assert!(settled.windows(2).all(|w| w[1].0 == w[0].0 + 2), "not every second frame");
        assert!(settled.iter().all(|&(_, ahead)| ahead > 0.), "late");
    }

    /// One picture in fifty takes three times as long, as when Windows does something else.
    #[test]
    fn a_hiccup_costs_no_frame() {
        let count = std::cell::Cell::new(0);
        let (drawn, _) = run(&mut Pace { effort: EVERY_FRAME, hold: 9999, ..Pace::default() }, 20., true, |_| {
            count.set(count.get() + 1);
            if count.get() % 50 == 0 { 0.03 } else { 0.01 }
        });
        assert!(drawn.windows(2).all(|w| w[1].0 == w[0].0 + 1));
        assert!(drawn[3..].iter().all(|&(_, ahead)| ahead > 0.));
    }

    #[test]
    fn after_a_jump_it_starts_where_the_song_is() {
        let mut pace = Pace { cost: Some(0.01), last: Some(600), ..Pace::default() };
        assert_eq!(pace.next(30.), Ok(1801), "forward: what went by is left out");
        assert!(pace.next(5.).is_err(), "back: only once `last` is let go");
        pace.last = None;
        assert_eq!(pace.next(5.), Ok(301));
        assert_eq!(Pace::default().next(0.), Ok(0));
        // The opening is before the song: its frames are below zero, and those that go by for each picture meet the song's.
        assert_eq!([-2.7, -0.05].map(|now| Pace::default().next(now)), [Ok(-162), Ok(-3)]);
        let fewer = Pace { effort: EFFORTS.len() - 1, ..Pace::default() };
        assert_eq!([-2.7, -0.05].map(|now| fewer.next(now)), [Ok(-160), Ok(0)]);
    }

    #[test]
    fn the_clock_runs_from_when_it_was_told() {
        let mut clock = Clock::default();
        clock.hear(&json!({ "turn": 3, "at": 12.5, "when": 1000., "playing": true }), 1000.1);
        assert_eq!([999., 1000., 1002.].map(|now| clock.read(now)), [12.5, 12.5, 14.5]);
        clock.hear(&json!({ "at": 20., "when": 1003., "playing": false }), 1003.2);
        assert_eq!((clock.turn, clock.read(1010.), clock.heard), (3, 20., 1003.2));
        assert_eq!([1200, 9999].map(|n| clock.stands(n)), [1199, 1200], "the last frame stands for all after it");
        assert_eq!(Clock { at: -1.5, ..clock }.stands(1200), -90, "in the opening");
        let again = clock.told(&json!({ "song": "a", "from": "drop", "width": 960, "at": 1. }));
        assert_eq!(again, json!({ "song": "a", "width": 960, "turn": 3, "at": 20., "when": 1003., "playing": false }));
    }
}
