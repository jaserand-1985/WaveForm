//! The engine of the live preview: `WaveForm.exe --engine play` (`engine/src/live.rs`) draws a look to its song a little
//! ahead of the sound, and its pictures wait here until the sound gets to them. `views/live.rs` is what the window shows.

use std::collections::{BTreeMap, VecDeque};
use std::io::{BufRead, BufReader, Write};
use std::process::Command;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eframe::egui::{self, ColorImage};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::engine::{STDERR_KEPT, log, read_tail};
use crate::win::Job;

/// Pictures that wait here at most. The engine draws about six ahead of the sound.
const KEPT: usize = 12;
/// A look that takes another's place comes in once its pictures are this many seconds ahead of the song, so that it does
/// not begin with a stutter. A card that never gets there has `PATIENCE` for it.
const IN_TIME_S: f64 = 0.03;
const PATIENCE: Duration = Duration::from_secs(1);

pub struct Picture {
    /// Its moment, in seconds of the song.
    pub t: f64,
    pub image: Arc<ColorImage>,
}

/// What the engine says of a song and a look once they are set up.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Ready {
    /// The request it answers.
    turn: u64,
    /// Where the song starts to play, or where it is.
    pub at: f64,
    /// How long its video is, from the song's start, and how long the opening before that.
    pub seconds: f64,
    pub opening: f64,
    /// Each drop's start and end, and whether it is a main one.
    pub drops: Vec<(f64, f64, bool)>,
    /// What a look that saves something for the song's climax waits for.
    pub climax: Option<f64>,
    /// Where to play from for each picture there is of the song, by the picture's word (`Moment::word`).
    pub moments: BTreeMap<String, f64>,
}

/// What came from the engine and waits.
#[derive(Default)]
struct Come {
    /// Counts looks, jumps, play and pause. Pictures from before turn `good` are let go.
    turn: u64,
    good: u64,
    /// The song stands still.
    standing: bool,
    /// The turn of the look asked for last.
    look: u64,
    /// No picture of this turn was taken yet, and when the first one came.
    fresh: bool,
    first: Option<Instant>,
    pictures: VecDeque<Picture>,
    ready: Option<Ready>,
    trouble: Option<String>,
}

impl Come {
    fn next_turn(&mut self, standing: bool) -> u64 {
        self.turn += 1;
        // While the time bar is dragged there is another place before the picture of the last one has come. Each shows.
        if !(standing && self.standing) {
            (self.good, self.fresh, self.first) = (self.turn, true, None);
            self.pictures.clear();
        }
        self.standing = standing;
        self.turn
    }

    /// The newest picture whose moment has come at `at`. The first one after a jump is shown at once.
    fn due(&mut self, at: f64) -> Option<Picture> {
        let come = self.pictures.iter().take_while(|p| p.t <= at).count();
        let picture = self.pictures.drain(..come.max(usize::from(self.fresh)).min(self.pictures.len())).next_back()?;
        self.fresh = false;
        Some(picture)
    }

    /// The same for a look that takes another's place while the song plays.
    fn due_in_time(&mut self, at: f64) -> Option<Picture> {
        let ahead = self.pictures.back().is_some_and(|p| p.t >= at + IN_TIME_S);
        let waited = self.first.is_some_and(|first| first.elapsed() > PATIENCE);
        if ahead || waited { self.due(at) } else { None }
    }

    fn wait(&mut self, picture: Picture) {
        self.first.get_or_insert_with(Instant::now);
        if self.pictures.len() == KEPT {
            self.pictures.pop_front();
        }
        self.pictures.push_back(picture);
    }
}

fn lock(come: &Mutex<Come>) -> MutexGuard<'_, Come> {
    come.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One engine that draws. In its own Job Object, which ends it when this is dropped.
pub struct Show {
    _job: Option<Job>,
    /// Lines for its standard input.
    tell: Sender<Value>,
    come: Arc<Mutex<Come>>,
}

impl Show {
    /// `saved` waits until the settings changed so far are written: the engine reads them with each look.
    pub fn start(mut command: Command, ctx: egui::Context, saved: impl Fn() + Send + 'static) -> Result<Show, String> {
        let job = Job::new().ok_or("Windows refused to make a job object for the engine.")?;
        let mut child = command.spawn().map_err(|e| format!("The engine could not start: {e}"))?;
        job.assign(&child);
        let (Some(mut stdin), Some(stdout), Some(mut stderr)) = (child.stdin.take(), child.stdout.take(), child.stderr.take()) else {
            job.kill();
            let _ = child.wait();
            return Err("the engine's pipes could not be opened".into());
        };
        let (tell, lines) = channel::<Value>();
        // On a thread of its own: an engine that sets a look up reads late, and the window must not wait for it.
        std::thread::spawn(move || {
            for line in lines {
                if line.get("song").is_some() {
                    saved();
                }
                if stdin.write_all(format!("{line}\n").as_bytes()).is_err() {
                    return;
                }
            }
        });
        let said = std::thread::spawn(move || read_tail(&mut stderr, STDERR_KEPT));
        let come = Arc::new(Mutex::new(Come::default()));
        let waiting = come.clone();
        std::thread::spawn(move || {
            receive(BufReader::with_capacity(1 << 18, stdout), &waiting, &ctx);
            let _ = child.wait();
            let said = said.join().unwrap_or_default();
            if !said.trim().is_empty() {
                log(&format!("engine play stderr:\n{said}"));
            }
            lock(&waiting).trouble.get_or_insert("The engine that draws the preview stopped.".into());
            ctx.request_repaint();
        });
        Ok(Show { _job: Some(job), tell, come })
    }

    /// Asks for a look: `request` has the song, the item of the look, the size, and where the song is or starts.
    pub fn look(&self, mut request: Value) {
        let mut come = lock(&self.come);
        let turn = come.next_turn(false);
        (come.look, come.ready, come.trouble) = (turn, None, None);
        request["turn"] = json!(turn);
        request["when"] = json!(time_of_day());
        let _ = self.tell.send(request);
    }

    /// The song plays from `at`, or stands there.
    pub fn jump(&self, at: f64, playing: bool) {
        let turn = lock(&self.come).next_turn(!playing);
        self.say(turn, at, playing);
    }

    /// The song plays on and is at `at` now.
    pub fn beat(&self, at: f64) {
        let turn = lock(&self.come).turn;
        self.say(turn, at, true);
    }

    fn say(&self, turn: u64, at: f64, playing: bool) {
        let _ = self.tell.send(json!({"turn": turn, "at": at, "when": time_of_day(), "playing": playing}));
    }

    /// No more pictures for now. It keeps the song and the looks it has set up.
    pub fn stop(&self) {
        lock(&self.come).next_turn(false);
        let _ = self.tell.send(json!({"stop": true}));
    }

    /// The newest picture for `at` in the song, if there is one that was not taken before.
    pub fn take(&self, at: f64) -> Option<Picture> {
        lock(&self.come).due(at)
    }

    /// The same for a look that takes another's place while the song plays: nothing until its pictures are in time.
    pub fn take_in_time(&self, at: f64) -> Option<Picture> {
        lock(&self.come).due_in_time(at)
    }

    /// The look asked for last is set up.
    pub fn ready(&self) -> Option<Ready> {
        lock(&self.come).ready.clone()
    }

    /// Why it draws nothing.
    pub fn trouble(&self) -> Option<String> {
        lock(&self.come).trouble.clone()
    }

    /// One without an engine: the lines it is told come out of the receiver, and `pretend` is what the engine says.
    #[cfg(test)]
    pub fn for_test() -> (Show, std::sync::mpsc::Receiver<Value>) {
        let (tell, told) = channel();
        (Show { _job: None, tell, come: Arc::default() }, told)
    }

    /// The engine says this, and a picture of one grey follows when it is a frame.
    #[cfg(test)]
    pub fn pretend(&self, said: Value) {
        let mut bytes = format!("{said}\n").into_bytes();
        if said["event"] == "frame" {
            bytes.extend(vec![99; 3 * (said["width"].as_u64().unwrap() * said["height"].as_u64().unwrap()) as usize]);
        }
        receive(bytes.as_slice(), &self.come, &egui::Context::default());
    }
}

/// Takes in what the engine says until it ends: lines of JSON, and after each "frame" the picture's bytes.
fn receive(mut from: impl BufRead, come: &Mutex<Come>, ctx: &egui::Context) {
    let (mut line, mut rgb) = (Vec::new(), Vec::new());
    loop {
        line.clear();
        if !from.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
            return;
        }
        let Ok(said) = serde_json::from_slice::<Value>(&line) else {
            log(&format!("engine play: not JSON: {}", String::from_utf8_lossy(&line[..line.len().min(200)])));
            continue;
        };
        let turn = said["turn"].as_u64();
        match said["event"].as_str() {
            Some("frame") => {
                let [w, h] = ["width", "height"].map(|k| said[k].as_u64().unwrap_or(0) as usize);
                if !(1..=8192).contains(&w) || !(1..=8192).contains(&h) {
                    log(&format!("engine play: a picture of {w} x {h}"));
                    return;
                }
                rgb.resize(w * h * 3, 0);
                if from.read_exact(&mut rgb).is_err() {
                    return;
                }
                let good = || turn.is_some_and(|turn| turn >= lock(come).good);
                if !good() {
                    continue; // from before a jump
                }
                let picture = Picture { t: said["t"].as_f64().unwrap_or(0.0), image: Arc::new(ColorImage::from_rgb([w, h], &rgb)) };
                if good() {
                    lock(come).wait(picture);
                }
            }
            Some("ready") => {
                let mut come = lock(come);
                come.ready = Ready::deserialize(&said).ok().filter(|ready| ready.turn >= come.look).or(come.ready.take());
            }
            Some("error") => {
                let mut come = lock(come);
                if turn.is_none_or(|turn| turn >= come.look) {
                    come.trouble = Some(said["message"].as_str().unwrap_or("The engine refused the preview.").to_string());
                }
            }
            _ => {}
        }
        ctx.request_repaint();
    }
}

/// Seconds, by the clock the engine reads too.
fn time_of_day() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

/// The song's time, moving evenly. A sound device counts what it has played in steps of a hundredth of a second or so,
/// and pictures chosen by that count would come a little early and a little late in turn.
pub struct Steady {
    at: f64,
    since: Instant,
    /// The device has begun to count.
    moving: bool,
}

impl Steady {
    pub fn from(at: f64) -> Steady {
        Steady { at, since: Instant::now(), moving: false }
    }

    /// The song's time now, when the device has counted to `counted`.
    pub fn read(&mut self, counted: f64) -> f64 {
        self.read_at(counted, Instant::now())
    }

    fn read_at(&mut self, counted: f64, now: Instant) -> f64 {
        let on = self.at + now.saturating_duration_since(self.since).as_secs_f64();
        let off = counted - on;
        self.since = now;
        if !self.moving && counted <= self.at {
            return self.at;
        }
        // It follows the count slowly, and at once where that is elsewhere: at the start, and after a stall.
        self.at = if self.moving && off.abs() < 0.1 { on + off * 0.05 } else { counted };
        self.moving = true;
        self.at
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(turn: u64, k: u64) -> Value {
        json!({"event": "frame", "turn": turn, "t": k as f64 / 60.0, "width": 4, "height": 2})
    }

    #[test]
    fn each_picture_waits_for_its_moment_and_old_ones_are_let_go() {
        let (show, told) = Show::for_test();
        show.look(json!({"song": "a.wav", "item": {"look": "ocean"}, "from": "drop"}));
        let asked = told.try_recv().unwrap();
        assert_eq!((asked["turn"].as_u64(), asked["song"].as_str()), (Some(1), Some("a.wav")));
        show.pretend(
            json!({"event": "ready", "turn": 1, "at": 12.5, "seconds": 30.0, "drops": [[18.5, 25.0, true]], "climax": null, "moments": {"drop": 12.5}}),
        );
        let ready = show.ready().unwrap();
        assert_eq!((ready.at, ready.drops[0], ready.climax, ready.moments["drop"]), (12.5, (18.5, 25.0, true), None, 12.5));

        for k in 60..66 {
            show.pretend(frame(1, k));
        }
        assert_eq!(show.take(0.0).unwrap().t, 1.0, "the first one is shown at once");
        assert!(show.take(1.0).is_none(), "the next one's moment has not come");
        assert_eq!(show.take(1.04).unwrap().t, 62.0 / 60.0, "one that is late already is left out");
        assert_eq!(show.take(f64::INFINITY).unwrap().image.resolution(), [4, 2]);

        show.pretend(frame(1, 70));
        show.jump(20.0, true);
        assert!(show.take(f64::INFINITY).is_none(), "a picture from before the jump");
        show.pretend(frame(1, 71));
        assert!(show.take(f64::INFINITY).is_none(), "one that was on its way at the jump");
        show.pretend(frame(2, 1200));
        assert_eq!(show.take(20.0).unwrap().t, 20.0);
        let jump = told.try_recv().unwrap();
        assert_eq!((jump["turn"].as_u64(), jump["at"].as_f64(), jump["playing"].as_bool()), (Some(2), Some(20.0), Some(true)));
        show.beat(20.5);
        assert_eq!(told.try_recv().unwrap()["turn"], 2, "a beat is no jump");

        // The time bar is taken hold of and dragged.
        show.jump(21.0, false);
        show.jump(22.0, false);
        show.pretend(frame(2, 1230));
        assert!(show.take(f64::INFINITY).is_none(), "the song played there before it was held");
        show.pretend(frame(3, 1260));
        assert_eq!(show.take(f64::INFINITY).unwrap().t, 21.0, "on its way to the next place");
        show.jump(22.0, true);
        show.pretend(frame(4, 1320));
        assert!(show.take(f64::INFINITY).is_none());
    }

    #[test]
    fn another_look_waits_until_its_pictures_are_in_time() {
        let (show, _told) = Show::for_test();
        show.look(json!({"song": "a.wav"}));
        for k in [54, 58, 60] {
            show.pretend(frame(1, k));
            assert!(show.take_in_time(1.0).is_none(), "it runs after the song");
        }
        show.pretend(frame(1, 62));
        assert_eq!(show.take_in_time(1.0).unwrap().t, 1.0);

        show.look(json!({"song": "a.wav"}));
        show.pretend(frame(2, 120));
        assert!(show.take_in_time(3.0).is_none());
        lock(&show.come).first = Instant::now().checked_sub(2 * PATIENCE);
        assert_eq!(show.take_in_time(3.0).unwrap().t, 2.0, "a slow card is not waited for any longer");
    }

    #[test]
    fn what_is_said_of_an_older_look_is_not_heard() {
        let (show, _told) = Show::for_test();
        show.look(json!({"song": "a.wav"}));
        show.jump(3.0, true);
        show.look(json!({"song": "a.wav"}));
        show.pretend(json!({"event": "ready", "turn": 1, "at": 1.0}));
        show.pretend(json!({"event": "error", "turn": 1, "message": "old"}));
        assert!(show.ready().is_none() && show.trouble().is_none());
        show.pretend(json!({"event": "ready", "turn": 3, "at": 2.0}));
        assert_eq!(show.ready().unwrap().at, 2.0);
        show.pretend(json!({"event": "error", "turn": 3, "message": "no such look"}));
        assert_eq!(show.trouble().as_deref(), Some("no such look"));
        show.look(json!({"song": "a.wav"}));
        assert!(show.trouble().is_none(), "another look, another try");
    }

    #[test]
    fn a_window_that_takes_no_pictures_keeps_the_newest() {
        let (show, _told) = Show::for_test();
        show.look(json!({"song": "a.wav"}));
        for k in 0..100 {
            show.pretend(frame(1, k));
        }
        assert_eq!(lock(&show.come).pictures.len(), KEPT);
        assert_eq!(show.take(f64::INFINITY).unwrap().t, 99.0 / 60.0);
    }

    /// A device that counts in steps of 10 ms and begins 40 ms late: the time read moves by what a screen's refresh takes,
    /// and stays with what is heard.
    #[test]
    fn the_time_moves_evenly_over_a_count_in_steps() {
        let start = Instant::now();
        let mut steady = Steady { at: 5.0, since: start, moving: false };
        // What is read each time, and what is heard then.
        let read: Vec<(f64, f64)> = (1..=600)
            .map(|k| {
                let now = f64::from(k) / 60.0;
                let heard = 5.0 + (now - 0.04).max(0.0);
                (steady.read_at((heard * 100.0).floor() / 100.0, start + Duration::from_secs_f64(now)), heard)
            })
            .collect();
        assert_eq!(read[0].0, 5.0, "it stands until the device begins");
        assert!(read.windows(2).all(|w| w[1].0 >= w[0].0), "never back");
        for w in read[60..].windows(2) {
            assert!((w[1].0 - w[0].0 - 1.0 / 60.0).abs() < 0.001, "a step of {} s", w[1].0 - w[0].0);
            assert!((w[1].0 - w[1].1).abs() < 0.01, "{} read where {} is heard", w[1].0, w[1].1);
        }
        assert_eq!(steady.read_at(40.0, start + Duration::from_secs(11)), 40.0, "a jump of the count is followed at once");
    }
}
