//! One song's video: drawn, encoded, checked for flashing and saved with its look (port of `stviz/pipeline.py`).

use std::fs;
use std::io::{self, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::{Duration, Instant, UNIX_EPOCH};

use serde_json::{Map, Value, json};
use sha1::{Digest, Sha1};

use crate::config;
use crate::cover;
use crate::drums;
use crate::encode::{self, GpuEncoder};
use crate::flash::{self, CELLS};
use crate::footage;
use crate::logo::{self, Signs};
use crate::looks::Look;
use crate::lyrics;
use crate::overlay::{title_alpha, title_card};
use crate::pieces::{Blocks, Unfinished};
use crate::stage::{Act, Song, Stage};

/// What to make: `song` with `look`, into `out` (an .mp4) and its .look.json. `cfg` is the merged settings.
pub struct Film<'a> {
    pub root: &'a Path,
    pub cfg: &'a Value,
    /// A key of the settings' `quality` table.
    pub quality: &'a str,
    pub song: &'a Song,
    pub look: &'a Look,
    pub out: &'a Path,
    /// What the job asked for. It is kept with an unfinished video, so that the next job that asks for it goes on with it.
    pub asked: &'a Value,
}

pub struct Made {
    pub seconds: f64,
    /// The most flashes in any second.
    pub flash: f64,
    /// For how many seconds there were more than `flash::LIMIT`.
    pub flash_over: f64,
    /// What encoded it, in words.
    pub encoder: String,
    /// Why the video was made twice, or what is wrong with the seconds that were made again.
    pub note: Option<String>,
}

enum Trouble {
    /// The graphics card's encoder stopped, or its video does not show what was drawn. The CPU can make it instead.
    Card(String),
    /// ffmpeg stopped, most likely because the disk is full.
    Encoder(String),
    Other(String),
}

impl From<String> for Trouble {
    fn from(message: String) -> Self {
        Self::Other(message)
    }
}

impl From<Trouble> for String {
    fn from(trouble: Trouble) -> Self {
        let (Trouble::Card(message) | Trouble::Encoder(message) | Trouble::Other(message)) = trouble;
        message
    }
}

/// ffmpeg at work. Dropping it stops it.
struct Helper(Child);

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// What encodes the picture, and how well.
struct Coder<'a> {
    gpu: Option<&'static GpuEncoder>,
    crf: i64,
    qp: i64,
    preset: &'a str,
}

impl Coder<'_> {
    fn words(&self) -> String {
        encode::describe(self.gpu, self.crf, self.qp)
    }

    /// Begin to write frames to `out`.
    fn open(&self, out: &Path, reel: &Reel) -> Result<Helper, String> {
        let ffmpeg = encode::open_video(out, reel.size, reel.fps, self.crf, self.preset, self.gpu, self.qp).map_err(|e| format!("ffmpeg: {e}"))?;
        Ok(Helper(ffmpeg))
    }

    fn write(&self, ffmpeg: &mut Helper, frame: &[u8], i: usize) -> Result<(), Trouble> {
        let sent = ffmpeg.0.stdin.as_mut().is_some_and(|pipe| pipe.write_all(frame).is_ok());
        match self.gpu {
            _ if sent => Ok(()),
            Some(g) => Err(Trouble::Card(format!("the {} encoder stopped at frame {i}", g.maker))),
            None => Err(Trouble::Encoder("ffmpeg stopped while encoding (disk full? see its message above)".into())),
        }
    }

    /// Every frame is written.
    fn close(&self, mut ffmpeg: Helper) -> Result<(), Trouble> {
        drop(ffmpeg.0.stdin.take());
        let status = ffmpeg.0.wait().map_err(|e| e.to_string())?;
        let code = status.code().unwrap_or(-1);
        match self.gpu {
            _ if status.success() => Ok(()),
            Some(g) => Err(Trouble::Card(format!("the {} encoder failed (exit code {:#x})", g.maker, code as u32))),
            None => Err(Trouble::Encoder(format!("ffmpeg failed with exit code {code}"))),
        }
    }
}

/// The video's sound, written beside its picture while that is drawn.
struct Sound {
    /// `None` once it is whole.
    ffmpeg: Option<Helper>,
    whole: PathBuf,
    part: PathBuf,
}

impl Sound {
    fn begin(work: &Unfinished, song: &Path, duration: f64, lead: f64) -> Result<Self, String> {
        let [whole, part] = work.sound();
        let ffmpeg = if whole.exists() { None } else { Some(encode::open_sound(&part, song, duration, lead).map_err(|e| format!("ffmpeg: {e}"))?) };
        Ok(Self { ffmpeg: ffmpeg.map(Helper), whole, part })
    }

    /// See whether it is whole, or `wait` until it is.
    fn check(&mut self, wait: bool) -> Result<(), Trouble> {
        let Some(Helper(ffmpeg)) = &mut self.ffmpeg else { return Ok(()) };
        let status = if wait { ffmpeg.wait().map(Some) } else { ffmpeg.try_wait() };
        match status.map_err(|e| e.to_string())? {
            None => Ok(()),
            Some(status) if status.success() => {
                self.ffmpeg = None;
                Ok(config::replace_retry(&self.part, &self.whole, 20).map_err(|e| format!("the song's sound: {e}"))?)
            }
            Some(status) => Err(Trouble::Encoder(format!("ffmpeg could not write the song's sound (exit code {})", status.code().unwrap_or(-1)))),
        }
    }
}

/// A video ready to be drawn, frame by frame.
struct Reel<'a> {
    stage: Stage,
    act: Act<'a>,
    curtain: Curtain,
    /// The song's own colors, framing and reactions.
    own: Option<Value>,
    size: (u32, u32),
    fps: u32,
    /// Frames before the song: the video may begin before its music.
    opening: usize,
    /// Frames in all.
    frames: usize,
}

impl Reel<'_> {
    fn draw(&mut self, i: usize) -> Result<Vec<u8>, String> {
        let Some(i) = i.checked_sub(self.opening) else { return self.stage.opening(&self.act, self.opening - i) };
        let t = i as f64 / f64::from(self.fps);
        let (fade, overlay) = self.curtain.at(t, self.stage.draw.lyrics_presence(t));
        self.stage.frame(&self.act, i, fade, overlay)
    }

    /// The frames that are drawn to make those of `at` again: `RUN_UP` before them, and a second after them for the flashes.
    fn drawn_for(&self, at: &Range<usize>) -> Range<usize> {
        let second = self.fps as usize;
        at.start.saturating_sub(RUN_UP * second)..(at.end + second).min(self.frames)
    }

    /// Get ready to draw frame `i` without those before it.
    fn run_up(&mut self, i: usize) -> Result<(), String> {
        self.stage.run_up(&self.act, i.saturating_sub(self.opening))
    }

    fn light(&self, frame: &[u8]) -> [f32; CELLS] {
        flash::luminance(frame, self.size.0 as usize, self.size.1 as usize)
    }

    /// How long the music is and how long the video goes on before it, in seconds.
    fn lengths(&self) -> (f64, f64) {
        (self.act.show.at(0).duration, self.opening as f64 / f64::from(self.fps))
    }
}

/// A song whose first line comes sooner than this, in seconds, leaves its title no time at the start.
const SOON: f64 = 5.;
/// Such a song shows it at the end, when this long is left between the last line and the fade.
const LEFT: f64 = 2.5;

/// What lies over a video's picture: the dark it comes from and goes into, and the song's title at its start.
pub struct Curtain {
    fade_in: f64,
    fade_out: f64,
    duration: f64,
    /// "intro", "always" or "off".
    title: String,
    /// When the title comes instead, in a song that is sung from its first seconds.
    late: Option<f64>,
    /// Where the owner's logo is in the video.
    signs: Signs,
}

impl Curtain {
    /// `sung` is when the first of the lyrics shown comes and when the last has gone, `signs` is `Act::signs`.
    pub fn new(cfg: &Value, duration: f64, sung: Option<(f64, f64)>, signs: Signs) -> Self {
        let [fade_in, fade_out] = ["fade_in", "fade_out"].map(|k| cfg["timing"][k].as_f64().unwrap_or(0.));
        let late = sung.filter(|(first, last)| *first < SOON && duration - fade_out - last >= LEFT).map(|(_, last)| last);
        Self { fade_in, fade_out, duration, title: cfg["title"]["show"].as_str().unwrap_or("intro").to_string(), late, signs }
    }

    /// Give the stage the title it shows, or none where the settings leave titles out: at the start and under the logo.
    pub fn hang(&self, stage: &mut Stage, cfg: &Value, title: &str) -> Result<(), String> {
        if self.title == "off" {
            return stage.draw.set_overlay(None);
        }
        let words = |key: &str| cfg["title"][key].as_str().unwrap_or("");
        let (w, h) = stage.size;
        // The logo has just said who made it. At the end the title is under the logo.
        let artist = if self.signs.opening { "" } else { words("artist") };
        stage.draw.set_overlay(Some(&title_card(w, h, title, artist, words("font"), self.signs.credits)?))
    }

    /// `t` seconds into the video: how much light is let through, and how much of the title shows. The title gives way to
    /// `lyrics`, which is how much of a sung line shows.
    pub fn at(&self, t: f64, lyrics: f64) -> (f64, f64) {
        let title = match self.late {
            Some(_) if self.title == "off" || self.signs.credits => 0.,
            Some(from) => ramp(1.2, t - from),
            None => title_alpha(t, &self.title) * (1. - lyrics),
        };
        (ramp(self.fade_in, t) * ramp(self.fade_out, self.duration - t), title)
    }
}

/// 0 to 1 over the first `length` seconds, eased. No length means no fade.
fn ramp(length: f64, t: f64) -> f64 {
    if length <= 0. {
        return 1.;
    }
    let x = (t / length).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

impl Film<'_> {
    /// Make the video. `progress` hears the frames made so far and their number after each one.
    ///
    /// With `[video] encoder = "gpu"` the graphics card encodes. If its encoder stops, or the video does not show the
    /// frames that were drawn, the song is made again on the CPU and `Made::note` says why.
    pub fn make(&self, progress: &mut dyn FnMut(usize, usize)) -> Result<Made, String> {
        let asked = self.cfg["video"]["encoder"] == "gpu";
        let gpu = if asked { encode::gpu_encoder() } else { None };
        if asked && gpu.is_none() {
            eprintln!("warning: no graphics card encoder works on this computer: the CPU encodes");
        }
        self.make_with(gpu, progress)
    }

    fn make_with(&self, gpu: Option<&'static GpuEncoder>, progress: &mut dyn FnMut(usize, usize)) -> Result<Made, String> {
        match self.encode(gpu, progress) {
            Err(Trouble::Card(why)) => {
                eprintln!("warning: {}: {why}; made again on the CPU", self.song.title);
                let made = self.encode(None, progress)?;
                Ok(Made { note: Some(format!("The graphics card's video was not right ({why}): made again on the CPU.")), ..made })
            }
            made => Ok(made?),
        }
    }

    fn reel(&self) -> Result<Reel<'_>, String> {
        let Self { cfg, song, look, .. } = *self;
        let quality = &cfg["quality"][self.quality];
        let number = |k: &str| quality[k].as_f64().map(|x| x as u32).ok_or_else(|| format!("the settings give no {k}"));
        let (size, fps, samples) = ((number("width")?, number("height")?), number("fps")?, number("samples")?);
        let mut stage = Stage::new(self.root, size.0, size.1, samples as usize)?;
        eprintln!("gpu: {} | {}x{} x{samples}", stage.draw.card(), size.0, size.1);
        let own = match &look.appearance {
            Some(asked) => cover::tuning(self.root, Some(asked))?,
            None => cover::song_tuning(self.root, cfg, &song.title),
        };
        let act = stage.prepare(cfg, song, look, own.as_ref(), fps as usize)?;
        let opening = act.opening();
        let curtain = Curtain::new(cfg, act.show.at(0).duration, stage.draw.sung(), act.signs());
        curtain.hang(&mut stage, cfg, &song.title)?;
        Ok(Reel { size, fps, opening, frames: opening + act.show.frames.n, stage, act, curtain, own })
    }

    fn coder(&self, gpu: Option<&'static GpuEncoder>) -> Coder<'_> {
        let (video, quality) = (&self.cfg["video"], &self.cfg["quality"][self.quality]);
        Coder {
            gpu,
            crf: video["crf"].as_i64().unwrap_or(16),
            qp: quality["gpu_qp"].as_i64().unwrap_or(16),
            preset: video["preset"].as_str().unwrap_or("medium"),
        }
    }

    fn encode(&self, gpu: Option<&'static GpuEncoder>, progress: &mut dyn FnMut(usize, usize)) -> Result<Made, Trouble> {
        let started = Instant::now();
        let (mut reel, coder) = (self.reel()?, self.coder(gpu));
        if let Some(why) = &reel.act.unfilmed {
            return Err(why.clone().into());
        }
        let mut work = Unfinished::open(self.out, &self.made_of(&reel, &coder), reel.fps)?;
        let (video, light) = match self.draw(&mut reel, &coder, &mut work, progress) {
            Ok(made) => made,
            // Nobody goes on with these, and they take room.
            Err(trouble @ (Trouble::Card(_) | Trouble::Encoder(_))) => {
                work.discard()?;
                return Err(trouble);
            }
            Err(other) => return Err(other),
        };
        let flashes = flash::rate(&light, reel.fps as usize, flash::CEILING);
        let made = made(started, &flashes, reel.fps, &coder, None);
        self.publish(&video, work)?;
        let beside = self.out.with_extension("look.json");
        let old: Map<String, Value> = fs::read_to_string(&beside).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        // The mood measures an older one holds stay.
        let mut note: Map<String, Value> = old.into_iter().filter(|(key, _)| key == "measures").collect();
        // Its picture is these files, where that look is on screen.
        if reel.act.films() {
            note.insert("footage".into(), reel.stage.draw.filmed_with());
        }
        self.record(note, &made, &flashes, &reel);
        Ok(made)
    }

    /// Draw the frames that are not there yet and put the video together. With it comes the light of all its frames.
    fn draw(
        &self,
        reel: &mut Reel,
        coder: &Coder,
        work: &mut Unfinished,
        progress: &mut dyn FnMut(usize, usize),
    ) -> Result<(PathBuf, Vec<[f32; CELLS]>), Trouble> {
        let (duration, lead) = reel.lengths();
        let mut light = work.light()?;
        if work.begun > 0 {
            eprintln!("{}: goes on from frame {} of {}", self.song.title, work.begun, reel.frames);
            reel.run_up(work.begun)?;
        }
        let mut sound = Sound::begin(work, &self.song.path, duration, lead)?;
        let mut ffmpeg = coder.open(&work.next(), reel)?;
        for i in work.begun..reel.frames {
            let frame = reel.draw(i)?;
            light.push(reel.light(&frame));
            work.keep(&light[i])?;
            coder.write(&mut ffmpeg, &frame, i)?;
            sound.check(false)?;
            progress(i + 1, reel.frames);
        }
        coder.close(ffmpeg)?;
        sound.check(true)?;
        let video = work.whole(reel.frames).map_err(Trouble::Encoder)?;
        if coder.gpu.is_some() {
            shows(&video, &light, reel.fps, reel.size).map_err(Trouble::Card)?;
        }
        Ok((video, light))
    }

    /// Make some seconds of the video `old` of this song again, from `span[0]` to `span[1]` of the song, and leave the rest
    /// as it is. They grow to where blocks begin (`Blocks`), half a second at most at each end. `look` and `quality` have
    /// to be those of `old`.
    pub fn mend(&self, old: &Path, span: [f64; 2], progress: &mut dyn FnMut(usize, usize)) -> Result<Made, String> {
        let started = Instant::now();
        let again = "Make the whole video again";
        let note: Map<String, Value> =
            fs::read_to_string(old.with_extension("look.json")).ok().and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
        let by_card = note.get("encoder").and_then(Value::as_str).is_some_and(|words| !words.starts_with("CPU"));
        let coder = self.coder(if by_card { encode::gpu_encoder() } else { None });
        let mut reel = self.reel()?;
        let (fps, opening, frames) = (reel.fps, reel.opening, reel.frames);
        let blocks = Blocks::read(old, fps)?;
        if !blocks.complete || blocks.frames != frames {
            return Err(format!(
                "The video has {} frames and would have {frames} now: the song, its opening or the video's speed changed. {again}.",
                blocks.frames
            ));
        }
        let frame_at = |t: f64| (opening as f64 + t * f64::from(fps)).clamp(0., frames as f64);
        let at = blocks.before(frame_at(span[0]).floor() as usize)..blocks.after(frame_at(span[1]).ceil() as usize);
        if span[0] >= span[1] || at.is_empty() {
            return Err("The part to make again ends before it begins, or the song is over by then.".into());
        }
        // Footage has to be there for the frames that are drawn. The others are the video's own, whatever became of their files.
        let drawn = reel.drawn_for(&at);
        let first = reel.stage.runs_up_from(&reel.act, drawn.start.saturating_sub(opening));
        let films = reel.act.films_in(first..drawn.end.saturating_sub(opening).max(first + 1));
        if let Some(why) = reel.stage.draw.unfilmed(&films) {
            return Err(why);
        }

        let work = Unfinished::open(self.out, &json!({ "title": self.song.title }), fps)?;
        let replaced = self.replace(&mut reel, &coder, &work, (old, &blocks, at.clone()), progress);
        let (video, light, seams) = match replaced {
            Ok(made) => made,
            Err(trouble) => {
                work.discard()?;
                return Err(trouble.into());
            }
        };
        // Each frame's flashes are those of the second after it, so a second before the new frames changed as well.
        let second = fps as usize;
        let first = at.start.saturating_sub(second);
        let new = flash::rate(&light, second, flash::CEILING);
        let new = &new[first - drawn.start..at.end - drawn.start];
        let flashes = match note.get("flashes").and_then(|runs| unrolled(runs, frames)) {
            Some(mut all) => {
                all[first..at.end].copy_from_slice(new);
                all
            }
            // An older video does not say where it flashes. What it says of itself as a whole stays true.
            None => vec![],
        };
        let told = |key: &str| note.get(key).and_then(Value::as_f64).unwrap_or(0.);
        let mut made = made(started, if flashes.is_empty() { new } else { &flashes }, fps, &coder, seams);
        if flashes.is_empty() {
            (made.flash, made.flash_over) = (made.flash.max(told("flash")), made.flash_over + told("flash_over_s"));
        }
        self.publish(&video, work)?;
        let mut note = note;
        let seconds = |frame: usize| ((frame as f64 - opening as f64) / f64::from(fps) * 1000.).round() / 1000.;
        let (from, to) = (seconds(at.start), seconds(at.end));
        // Everywhere else the video still shows the files that it was made with, whatever the song has now.
        let filmed = match reel.act.films() {
            true => Some(reel.stage.draw.filmed_with()),
            false => ["footage", "footage_redone"].iter().any(|key| note.contains_key(*key)).then(|| json!([])),
        };
        let filmed = filmed.map(|files| ("footage_redone", json!({ "from": from, "to": to, "footage": files })));
        for (key, one) in [Some(("redone", json!([from, to]))), filmed].into_iter().flatten() {
            match note.get_mut(key).and_then(Value::as_array_mut) {
                Some(before) => before.push(one),
                None => drop(note.insert(key.into(), json!([one]))),
            }
        }
        self.record(note, &made, &flashes, &reel);
        Ok(made)
    }

    /// Draw the frames `at` of `old` again and set them in. With the video come the light of the frames that were drawn,
    /// `RUN_UP` before them and a second after them included, and what is to be said about the seams.
    fn replace(
        &self,
        reel: &mut Reel,
        coder: &Coder,
        work: &Unfinished,
        (old, blocks, at): (&Path, &Blocks, Range<usize>),
        progress: &mut dyn FnMut(usize, usize),
    ) -> Result<Replaced, Trouble> {
        // Another encoder's frames cannot stand between these. Better known before they are drawn.
        let size = reel.size.0 as usize * reel.size.1 as usize * 3;
        let mut trial = coder.open(&work.next(), reel)?;
        for i in 0..3 {
            coder.write(&mut trial, &vec![0; size], i)?;
        }
        coder.close(trial)?;
        if encode::format_of(old)? != encode::format_of(&work.next())? {
            let why = "The video was made with another size, encoder or ffmpeg than WaveForm would use now, so new seconds do not fit into it. Make the whole video again.";
            return Err(Trouble::Other(why.into()));
        }

        let drawn = reel.drawn_for(&at);
        reel.run_up(drawn.start)?;
        let (mut light, mut ffmpeg) = (Vec::with_capacity(drawn.len()), Some(coder.open(&work.next(), reel)?));
        for i in drawn.clone() {
            if i == at.end {
                coder.close(ffmpeg.take().expect("open until here"))?;
            }
            let frame = reel.draw(i)?;
            light.push(reel.light(&frame));
            if at.contains(&i) {
                coder.write(ffmpeg.as_mut().expect("open until the last"), &frame, i)?;
            }
            progress(light.len(), drawn.len());
        }
        if let Some(ffmpeg) = ffmpeg {
            coder.close(ffmpeg)?;
        }

        // The frames next to the new ones, as they are in the video and as they would be now.
        let mut seams = vec![];
        for (frame, is_seam) in [(at.start.saturating_sub(1), at.start > 0), (at.end, at.end < reel.frames)] {
            if is_seam {
                let near = &light[frame.saturating_sub(drawn.start + 1)..(frame + 2 - drawn.start).min(light.len())];
                let (mean, most) = gap(&decoded(old, frame, reel.fps, reel.size)?, near);
                eprintln!("the seam at frame {frame}: {mean:.2} cd/m2 on average, {most:.1} at most");
                if mean > SEAM.0 || most > SEAM.1 {
                    seams.push(clock((frame as f64 - reel.opening as f64) / f64::from(reel.fps)));
                }
            }
        }
        let note = format!("The picture jumps at {}: what changed goes on beyond the part that was made again.", seams.join(" and at "));
        let video = work.inserted(old, blocks, at).map_err(Trouble::Encoder)?;
        Ok((video, light, (!seams.is_empty()).then_some(note)))
    }

    /// The video gets its name, and what it was made in goes.
    fn publish(&self, video: &Path, work: Unfinished) -> Result<(), String> {
        config::replace_retry(video, self.out, 20).map_err(|e| match e.kind() {
            io::ErrorKind::PermissionDenied => format!("could not overwrite \"{}\": is it open in a video player?", name(self.out)),
            _ => format!("{}: {e}", name(self.out)),
        })?;
        if let Err(e) = work.discard() {
            eprintln!("warning: {e}");
        }
        Ok(())
    }

    /// Write the .look.json beside the video, over what `note` holds of an older one.
    fn record(&self, mut note: Map<String, Value>, made: &Made, flashes: &[f64], reel: &Reel) {
        let (look, (duration, lead)) = (self.look, reel.lengths());
        let new = json!({
            "main": look.main, "drop": look.drop, "circle": look.circle.as_deref().unwrap_or("circle_none"),
            "palette": look.palette, "colors": reel.act.colors, "own_colors": reel.own, "seed": look.seed, "mood": look.mood,
            "drops": self.song.drops(), "duration": duration, "quality": self.quality, "encoder": made.encoder,
            "flash": made.flash, "flash_over_s": made.flash_over,
        });
        if let Value::Object(new) = new {
            note.extend(new);
        }
        if !flashes.is_empty() {
            note.insert("flashes".into(), json!(runs(flashes)));
        }
        // The song's times are not the video's then.
        if lead > 0. {
            note.insert("music_starts".into(), json!(lead));
        }
        note.extend(look.asked());
        let beside = self.out.with_extension("look.json");
        // The video is made, so a look that cannot be written beside it is only a warning.
        if let Err(e) = config::write_atomic(&beside, Value::Object(note).to_string().as_bytes()) {
            eprintln!("warning: {} was not written ({e}); looks.json still keeps the look", name(&beside));
        }
    }

    /// All that the video's frames depend on. An unfinished one is gone on with only if it is made of the same: two halves
    /// of two versions are no video.
    fn made_of(&self, reel: &Reel, coder: &Coder) -> Value {
        let (title, mut cfg) = (&self.song.title, self.cfg.clone());
        if let Some(cfg) = cfg.as_object_mut() {
            cfg.retain(|key, _| !["songs_dir", "output_dir", "added_songs"].contains(&key.as_str()));
            // What was chosen for other songs may change meanwhile.
            for table in ["drops", "colors", "lyrics_styles", "footage"] {
                if let Some(songs) = cfg.get_mut(table).and_then(Value::as_object_mut) {
                    songs.retain(|song, _| song == title);
                }
            }
            if let Some(songs) = cfg.get_mut("lyrics_off").and_then(Value::as_array_mut) {
                songs.retain(|song| song == title);
            }
        }
        let mut files = vec![self.song.path.clone(), lyrics::path_for(self.root, title), self.root.join("palettes.json")];
        files.extend(std::env::current_exe());
        files.extend(logo::wanted(self.root, self.cfg));
        files.extend((self.cfg["timing"]["real_drums"] == true).then(drums::model));
        files.extend(footage::of(self.cfg, title).into_iter().map(|piece| piece.file));
        let mut folders = vec![self.root.join("shaders")];
        while let Some(folder) = folders.pop() {
            for path in fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()) {
                if path.is_dir() { folders.push(path) } else { files.push(path) }
            }
        }
        files.sort();
        let stamp = |file: &PathBuf| {
            let about = fs::metadata(file).ok()?;
            Some((file.to_string_lossy().into_owned(), about.len(), about.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos() as u64))
        };
        let all = json!({
            "cfg": cfg, "quality": self.quality, "encoder": coder.words(), "preset": coder.preset, "look": self.look, "frames": reel.frames,
            "drops": format!("{:?}", self.song.events), "files": files.iter().filter_map(stamp).collect::<Vec<_>>(),
            "cover": hex(&Sha1::digest(self.song.art.as_raw())),
        });
        json!({ "title": title, "asked": self.asked, "look": self.look, "frames": reel.frames, "key": hex(&Sha1::digest(all.to_string())) })
    }
}

/// A video with new frames in it, the light of the frames that were drawn, and what is to be said about the seams.
type Replaced = (PathBuf, Vec<[f32; CELLS]>, Option<String>);

/// Seconds drawn before those that are made again. Whether the light rises or falls there is part of a flash.
const RUN_UP: usize = 2;
/// How far the light of a frame next to new ones may be from what it would be now, in cd/m2: on average, and in any cell.
/// Encoding alone moves it by 0.1 on average and 0.5 in a cell; a camera and flashes set lower, by 0.2 and 3.5.
const SEAM: (f32, f32) = (0.3, 2.);

fn name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A time in the song, for a message.
pub(crate) fn clock(t: f64) -> String {
    let tenths = (t.max(0.) * 10.).round() as u64;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

fn made(started: Instant, flashes: &[f64], fps: u32, coder: &Coder, note: Option<String>) -> Made {
    let (flash, flash_over) = worst(flashes, fps);
    Made { seconds: started.elapsed().as_secs_f64(), flash, flash_over, encoder: coder.words(), note }
}

/// The most flashes in a second, and for how many seconds there are more than `flash::LIMIT`.
fn worst(flashes: &[f64], fps: u32) -> (f64, f64) {
    (flashes.iter().copied().fold(0., f64::max), flashes.iter().filter(|&&f| f > flash::LIMIT).count() as f64 / f64::from(fps))
}

/// Each frame's number of flashes, short: the frames where it changes, and to what.
fn runs(flashes: &[f64]) -> Vec<(usize, f64)> {
    let mut runs: Vec<(usize, f64)> = vec![];
    for (i, &f) in flashes.iter().enumerate() {
        if runs.last().is_none_or(|(_, last)| *last != f) {
            runs.push((i, f));
        }
    }
    runs
}

/// The other way round, for a video of so many frames.
fn unrolled(runs: &Value, frames: usize) -> Option<Vec<f64>> {
    let runs: Vec<(usize, f64)> = serde_json::from_value(runs.clone()).ok()?;
    if runs.first()?.0 != 0 || runs.last()?.0 >= frames || runs.windows(2).any(|w| w[0].0 >= w[1].0) {
        return None;
    }
    let ends = runs.iter().skip(1).map(|(from, _)| *from).chain([frames]);
    Some(runs.iter().zip(ends).flat_map(|(&(from, f), to)| std::iter::repeat_n(f, to - from)).collect())
}

/// The light of frame `i` of a video, or of the one beside it: seeking may land there.
fn decoded(video: &Path, i: usize, fps: u32, (w, h): (u32, u32)) -> Result<[f32; CELLS], String> {
    let mut cmd = encode::quiet_command("ffmpeg");
    cmd.args(["-v", "error", "-ss", &format!("{:.4}", i as f64 / f64::from(fps)), "-i"]).arg(video).args([
        "-frames:v",
        "1",
        "-vf",
        "scale=in_color_matrix=bt709:in_range=tv:flags=accurate_rnd+full_chroma_int,format=rgb24",
        "-f",
        "rawvideo",
        "-",
    ]);
    let out = encode::run_with_timeout(cmd, Duration::from_secs(120)).map_err(|e| format!("its frame {i} could not be read ({e})"))?;
    let bytes = w as usize * h as usize * 3;
    if !out.status.success() || out.stdout.len() < bytes {
        return Err(format!("its frame {i} could not be decoded"));
    }
    Ok(flash::luminance(&out.stdout[..bytes], w as usize, h as usize))
}

/// How far a frame's light is from the closest of `near`: on average, and in the cell where it is farthest.
fn gap(cells: &[f32; CELLS], near: &[[f32; CELLS]]) -> (f32, f32) {
    let away = |other: &[f32; CELLS]| {
        let each = cells.iter().zip(other).map(|(a, b)| (a - b).abs());
        (each.clone().sum::<f32>() / CELLS as f32, each.fold(0., f32::max))
    };
    near.iter().map(away).min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((f32::INFINITY, f32::INFINITY))
}

/// Whether a video shows what was drawn: 12 frames spread over it, away from the fades, against the light measured from
/// the frames that were sent. Encoding moves a cell by a cd/m2 or two, a green or garbled picture by tens.
fn shows(video: &Path, light: &[[f32; CELLS]], fps: u32, size: (u32, u32)) -> Result<(), String> {
    let mut worst = 0_f32;
    for k in 0..12 {
        let i = (light.len() as f64 * (0.1 + 0.8 * f64::from(k) / 11.)) as usize;
        let near = &light[i.saturating_sub(1)..(i + 2).min(light.len())];
        worst = worst.max(gap(&decoded(video, i, fps, size)?, near).0);
    }
    eprintln!("video check: the decoded frames are within {worst:.1} cd/m2 of the rendered ones");
    if worst < 12. { Ok(()) } else { Err(format!("its picture differs from the rendered one by {worst:.0} cd/m2")) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projection::{EXACT, ExactEvent, Track};
    use crate::story::{Part, Role};
    use image::{Rgb, RgbImage, Rgba, RgbaImage};

    #[test]
    fn fades_ease_and_no_length_means_none() {
        assert_eq!([0., 0.5, 1., 3.].map(|t| ramp(1., t)), [0., 0.5, 1., 1.]);
        assert_eq!(ramp(0., 0.), 1.);
        assert_eq!(ramp(1., -0.2), 0.);
    }

    #[test]
    fn a_song_sung_from_its_first_seconds_has_its_title_at_the_end() {
        let signed = |signs: Signs, show: &str, sung: Option<(f64, f64)>, at: [f64; 5]| {
            let cfg = json!({ "timing": { "fade_in": 1.5, "fade_out": 3.0 }, "title": { "show": show } });
            let curtain = Curtain::new(&cfg, 200., sung, signs);
            let lyrics = |t: f64| if sung.is_some_and(|(first, _)| t > first) { 1. } else { 0. };
            at.map(|t| (curtain.at(t, lyrics(t)).1 * 1e6).round() / 1e6)
        };
        let title = |show: &str, sung: Option<(f64, f64)>, at: [f64; 5]| signed(Signs::default(), show, sung, at);
        let times = [0.5, 3., 100., 190.6, 194.];
        assert_eq!(title("intro", None, times), [0., 1., 0., 0., 0.]);
        assert_eq!(title("intro", Some((20., 190.)), times), [0., 1., 0., 0., 0.]);
        assert_eq!(title("intro", Some((1.5, 190.)), times), [0., 0., 0., 0.5, 1.]);
        assert_eq!(title("always", Some((1.5, 190.)), times), [0., 0., 0., 0.5, 1.]);
        assert_eq!(title("off", Some((1.5, 190.)), times), [0.; 5]);
        // Sung to its end: no title, as before.
        assert_eq!(title("intro", Some((1.5, 195.)), times), [0.; 5]);
        // Under the owner's logo at the end instead, which has a place for it of its own.
        let credits = Signs { opening: true, circle: true, credits: true };
        assert_eq!(signed(credits, "intro", Some((1.5, 190.)), times), [0.; 5]);
        assert_eq!(signed(credits, "intro", Some((20., 190.)), times), [0., 1., 0., 0., 0.]);
    }

    fn ffmpeg(args: &[&str], out: &Path) -> Vec<u8> {
        let mut cmd = encode::quiet_command("ffmpeg");
        cmd.args(["-v", "error", "-y"]).args(args).arg(out);
        let done = encode::run_with_timeout(cmd, Duration::from_secs(60)).unwrap();
        assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
        done.stdout
    }

    #[test]
    #[ignore = "needs ffmpeg and OpenGL 3.3"]
    fn a_wrong_video_from_a_graphics_card_is_noticed_and_made_again() {
        let dir = std::env::temp_dir().join(format!("waveform-video-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (w, h) = (640, 360);

        let [clip, negative, short] = ["clip.mp4", "negative.mp4", "short.mp4"].map(|name| dir.join(name));
        let (clip_name, stdout) = (clip.to_str().unwrap(), Path::new("-"));
        ffmpeg(&["-f", "lavfi", "-i", "testsrc2=s=640x360:r=30:d=4", "-pix_fmt", "yuv420p", "-colorspace", "bt709", "-color_range", "tv"], &clip);
        ffmpeg(&["-i", clip_name, "-vf", "negate"], &negative);
        ffmpeg(&["-i", clip_name, "-t", "2"], &short);
        let scale = "scale=in_color_matrix=bt709:in_range=tv:flags=accurate_rnd+full_chroma_int,format=rgb24";
        let raw = ffmpeg(&["-i", clip_name, "-vf", scale, "-f", "rawvideo"], stdout);
        let light: Vec<_> = raw.chunks_exact(w * h * 3).map(|f| flash::luminance(f, w, h)).collect();
        assert_eq!(light.len(), 120);
        let size = (w as u32, h as u32);
        assert_eq!(shows(&clip, &light, 30, size), Ok(()));
        assert!(shows(&negative, &light, 30, size).unwrap_err().contains("differs from the rendered one"));
        assert!(shows(&short, &light, 30, size).unwrap_err().contains("could not be decoded"));

        let sound = dir.join("Tone.wav");
        ffmpeg(&["-f", "lavfi", "-i", "aevalsrc=0.5*sin(400*t)*exp(-12*mod(t\\,0.5))|0.4*sin(400*t):s=48000:d=9"], &sound);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut cfg = config::load(None, root, false).unwrap();
        cfg["quality"]["test"] = json!({ "width": 320, "height": 180, "fps": 30, "samples": 1 });
        let track = Track::decode(&sound, true).unwrap();
        let song = Song::new(&sound, track, vec![], RgbImage::from_fn(64, 64, |x, y| Rgb([x as u8 * 3, y as u8 * 3, 90])));
        let look = Look { main: "ocean".into(), palette: "cover".into(), seed: 0.5, ..Look::default() };
        let film = Film { root, cfg: &cfg, quality: "test", song: &song, look: &look, out: &dir.join("Tone.mp4"), asked: &Value::Null };
        static MISSING: GpuEncoder = GpuEncoder { maker: "Test", codec: "h264_missing", args: &[] };
        let made = film.make_with(Some(&MISSING), &mut |_, _| {}).unwrap();
        assert!(made.note.unwrap().ends_with("made again on the CPU.") && made.encoder.starts_with("CPU"));
        let mut left: Vec<_> = fs::read_dir(&dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).filter(|n| n.starts_with("Tone")).collect();
        left.sort();
        assert_eq!(left, ["Tone.look.json", "Tone.mp4", "Tone.wav"]);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The video is longer by its opening, the sound comes as much later, and between them there is a moment of dark.
    #[test]
    #[ignore = "needs ffmpeg and OpenGL 3.3"]
    fn the_music_starts_after_the_opening() {
        let dir = std::env::temp_dir().join(format!("waveform-opening-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (sound, sign, out) = (dir.join("Tone.wav"), dir.join("sign.png"), dir.join("Tone.mp4"));
        ffmpeg(&["-f", "lavfi", "-i", "aevalsrc=0.5*sin(400*t)*exp(-12*mod(t\\,0.5)):s=48000:d=9"], &sound);
        let bars = |x: u32, y: u32| if x % 50 < 40 && (10..50).contains(&y) { Rgba([240, 245, 255, 255]) } else { Rgba([0; 4]) };
        RgbaImage::from_fn(240, 60, bars).save(&sign).unwrap();

        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut cfg = config::load(None, root, false).unwrap();
        cfg["quality"]["test"] = json!({ "width": 320, "height": 180, "fps": 30, "samples": 1 });
        cfg["logo"]["picture"] = json!(sign);
        let song = Song::new(&sound, Track::decode(&sound, true).unwrap(), vec![], RgbImage::from_pixel(64, 64, Rgb([90, 40, 160])));
        // A look with no circle that the logo would stay in.
        let look = Look { main: "aurora".into(), palette: "cover".into(), seed: 0.5, ..Look::default() };
        Film { root, cfg: &cfg, quality: "test", song: &song, look: &look, out: &out, asked: &Value::Null }.make_with(None, &mut |_, _| {}).unwrap();

        let beside: Value = serde_json::from_str(&fs::read_to_string(dir.join("Tone.look.json")).unwrap()).unwrap();
        let (lead, video, stdout) = (beside["music_starts"].as_f64().unwrap(), out.to_str().unwrap(), Path::new("-"));
        assert!((2.7..4.5).contains(&lead), "{lead}");
        let heard = ffmpeg(&["-i", video, "-f", "s16le", "-ac", "1", "-ar", "48000"], stdout);
        let first = heard.chunks_exact(2).position(|s| i16::from_le_bytes([s[0], s[1]]).unsigned_abs() > 1000).unwrap() as f64 / 48000.;
        assert!((first - lead).abs() < 0.01, "heard from {first}, not from {lead}");
        let seen: Vec<u8> =
            ffmpeg(&["-i", video, "-f", "rawvideo", "-pix_fmt", "gray"], stdout).chunks_exact(320 * 180).map(|f| *f.iter().max().unwrap()).collect();
        let at = |t: f64| seen[(t * 30.).round() as usize];
        assert_eq!(seen.len(), ((lead + beside["duration"].as_f64().unwrap_or(9.)) * 30.).round() as usize);
        assert!(at(0.) < 24 && at(lead - 1.) > 150 && at(lead + 0.04) < 40 && at(lead + 4.) > 60, "{seen:?}");
        fs::remove_dir_all(&dir).unwrap();
    }

    /// Footage is shown as it is, a frame for each of the video's, also in a part that is made again.
    #[test]
    #[ignore = "needs ffmpeg and OpenGL 3.3"]
    fn a_song_shows_its_own_footage() {
        let dir = std::env::temp_dir().join(format!("waveform-film-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let (sound, clip, short, out) = (dir.join("Tone.wav"), dir.join("clip.mkv"), dir.join("short.mkv"), dir.join("Tone.mp4"));
        ffmpeg(&["-f", "lavfi", "-i", "aevalsrc=0.5*sin(400*t)*exp(-12*mod(t\\,0.5)):s=48000:d=9"], &sound);
        ffmpeg(&["-f", "lavfi", "-i", "testsrc2=s=320x180:r=30:d=9", "-pix_fmt", "gbrp", "-c:v", "libx264rgb", "-crf", "0"], &clip);
        ffmpeg(&["-i", clip.to_str().unwrap(), "-t", "5", "-c", "copy"], &short);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut cfg = config::load(None, root, false).unwrap();
        cfg["quality"]["test"] = json!({ "width": 320, "height": 180, "fps": 30, "samples": 2 });
        cfg["title"]["show"] = json!("off");
        cfg["video"]["crf"] = json!(4);
        (cfg["timing"]["fade_in"], cfg["timing"]["fade_out"]) = (json!(0.), json!(0.));
        let song = Song::new(&sound, Track::decode(&sound, false).unwrap(), vec![], RgbImage::from_pixel(64, 64, Rgb([90, 40, 160])));
        let look = Look { main: "footage".into(), palette: "cover".into(), seed: 0.5, ..Look::default() };
        let made = |cfg: &Value, out: &Path| {
            Film { root, cfg, quality: "test", song: &song, look: &look, out, asked: &Value::Null }.make(&mut |_, _| {}).map(|_| ()).map_err(|e| e.to_string())
        };
        assert!(made(&cfg, &out).unwrap_err().contains("has none yet") && !out.exists());
        cfg["footage"]["Tone"] = json!(short);
        assert!(made(&cfg, &out).unwrap_err().contains("no video from 0:05.0 to 0:09.0 (\"short.mkv\" ends at 0:05.0)"));
        cfg["footage"]["Tone"] = json!(clip);
        made(&cfg, &out).unwrap();
        let note: Value = serde_json::from_str(&fs::read_to_string(dir.join("Tone.look.json")).unwrap()).unwrap();
        let written = fs::metadata(&clip).unwrap();
        assert_eq!((note["footage"][0]["file"].as_str(), &note["footage"][0]["at"]), (clip.to_str(), &json!(0.)));
        assert_eq!((note["footage"].as_array().unwrap().len(), &note["footage"][0]["bytes"]), (1, &json!(written.len())));

        let film = Film { root, cfg: &cfg, quality: "test", song: &song, look: &look, out: &out, asked: &Value::Null };
        let pictures = |video: &Path| ffmpeg(&["-i", video.to_str().unwrap(), "-f", "rawvideo", "-pix_fmt", "rgb24"], Path::new("-"));
        let own = pictures(&clip);
        // What the engine draws is the footage, to the last bit but its dither.
        let mut reel = film.reel().unwrap();
        for i in [0, 1, 2, 100, 40, 269] {
            let (drawn, at) = (reel.draw(i).unwrap(), i * 320 * 180 * 3);
            let off: Vec<u8> = drawn.iter().zip(&own[at..]).map(|(a, b)| a.abs_diff(*b)).collect();
            let (most, some) = (off.iter().max().unwrap(), off.iter().filter(|&&d| d > 2).count());
            assert!(*most <= 8 && some * 200 < off.len(), "frame {i} is {most} off, {some} times more than 2");
        }
        drop(reel);
        let mended = dir.join("Mended.mp4");
        Film { out: &mended, ..film }.mend(&out, [3.2, 4.1], &mut |_, _| {}).unwrap();
        // The same frames are in the same places.
        let (before, after) = (pictures(&out), pictures(&mended));
        assert_eq!((before.len(), after.len()), (own.len(), own.len()));
        let frames =
            |video: &[u8]| video.chunks_exact(320 * 180 * 3).map(|f| f.iter().map(|&v| u64::from(v)).sum::<u64>() as f64 / f.len() as f64).collect::<Vec<_>>();
        assert!(frames(&before).iter().zip(frames(&after)).all(|(a, b)| (a - b).abs() < 0.2));
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A story has the look Footage in some of its parts and a look of WaveForm's in the others. The footage comes in pieces, and
    /// each frame is the right one of the right piece, on both sides of every join, also in a part that is made again and in a
    /// video that goes on after a stop.
    #[test]
    #[ignore = "needs ffmpeg and OpenGL 3.3"]
    fn a_story_shows_pieces_of_footage_in_some_of_its_parts() {
        let dir = std::env::temp_dir().join(format!("waveform-story-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let sound = dir.join("Tone.wav");
        ffmpeg(&["-f", "lavfi", "-i", "aevalsrc=0.5*sin(400*t)*exp(-12*mod(t\\,0.5)):s=48000:d=23"], &sound);
        let clip = |name: &str, seconds: usize, change: &str| {
            let (file, source) = (dir.join(name), format!("testsrc2=s=320x180:r=30:d={seconds}{change}"));
            ffmpeg(&["-f", "lavfi", "-i", &source, "-pix_fmt", "gbrp", "-c:v", "libx264rgb", "-crf", "0"], &file);
            file
        };
        let clips = [clip("one.mkv", 3, ""), clip("two.mkv", 3, ",negate"), clip("three.mkv", 6, ",hflip"), clip("whole.mkv", 23, "")];
        let pictures = |video: &Path| ffmpeg(&["-i", video.to_str().unwrap(), "-f", "rawvideo", "-pix_fmt", "rgb24"], Path::new("-"));
        let films = clips.each_ref().map(|file| pictures(file));
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut cfg = config::load(None, root, false).unwrap();
        cfg["quality"]["test"] = json!({ "width": 320, "height": 180, "fps": 30, "samples": 1 });
        cfg["title"]["show"] = json!("off");
        cfg["video"]["crf"] = json!(4);
        (cfg["timing"]["fade_in"], cfg["timing"]["fade_out"]) = (json!(0.), json!(0.));
        // Drops from 5 to 9 s and from 15 to 19 s: the parts are Open, Drop, Break, Last and End.
        let event = |from: usize, to: usize| ExactEvent { start: from * EXACT, end: to * EXACT, main: true, climax: false };
        let song = Song::new(&sound, Track::decode(&sound, false).unwrap(), vec![event(5, 9), event(15, 19)], RgbImage::from_pixel(64, 64, Rgb([90, 40, 160])));
        let filmed = || Role { look: "footage".into(), circle: "circle_none".into() };
        let parts = [(Part::Drop, filmed()), (Part::Last, filmed())].into();
        let look = Look { main: "aurora".into(), palette: "cover".into(), seed: 0.5, parts, ..Look::default() };
        let out = dir.join("Tone.mp4");
        fn story<'a>(cfg: &'a Value, (song, look): (&'a Song, &'a Look), out: &'a Path) -> Film<'a> {
            Film { root: Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap(), cfg, quality: "test", song, look, out, asked: &Value::Null }
        }
        let of = (&song, &look);
        let refused = |cfg: &Value| story(cfg, of, &out).reel().unwrap().act.unfilmed.unwrap();
        // The share of a frame's points that are those of frame `n` of a film.
        let like = |drawn: &[u8], film: usize, n: usize| {
            drawn.iter().zip(&films[film][n * 320 * 180 * 3..]).filter(|(a, b)| a.abs_diff(**b) <= 8).count() as f64 / drawn.len() as f64
        };
        let is = |drawn: &[u8], film: usize, n: usize| like(drawn, film, n) > 0.99 && like(drawn, film, if n == 0 { 1 } else { n - 1 }) < 0.995;
        // While another look comes in from the edges its light and grain are on all of the picture. The frame in its middle is the one
        // that it is nearest to.
        let nearest = |drawn: &[u8], film: usize, n: usize| {
            let middle = |i: &usize| (100..220).contains(&(i / 3 % 320)) && (50..130).contains(&(i / 960));
            let at = |n: usize| &films[film][n * 320 * 180 * 3..];
            let off = |n: usize| (0..drawn.len()).filter(middle).map(|i| u64::from(drawn[i].abs_diff(at(n)[i]))).sum::<u64>();
            (n - 3..=n + 3).min_by_key(|n| off(*n)).unwrap()
        };
        let own = [0, 149, 330, 449, 640];

        // One film as long as the song.
        assert!(refused(&cfg).contains("has none yet. It is on screen from 0:05.0 to 0:10.8 and from 0:15.0 to 0:20.8."), "{}", refused(&cfg));
        cfg["footage"]["Tone"] = json!(clips[3]);
        let film = story(&cfg, of, &out);
        let mut reel = film.reel().unwrap();
        for i in [152, 200, 269, 452, 569] {
            assert!(is(&reel.draw(i).unwrap(), 3, i), "frame {i}");
        }
        for i in own {
            assert!(like(&reel.draw(i).unwrap(), 3, i) < 0.5, "frame {i} is the look's own, not the film's");
        }
        drop(reel);

        // Two for the first part, one after the other, and one for the second. The breaks in between have none.
        let pieces = |second: &Path| json!([{ "file": clips[0], "at": 5. }, { "file": second, "at": 8. }, { "file": clips[2], "at": 15. }]);
        cfg["footage"]["Tone"] = pieces(&clip("short.mkv", 2, ",negate"));
        assert!(refused(&cfg).contains("has no video from 0:10.0 to 0:10.8 (\"short.mkv\" ends at 0:10.0)."), "{}", refused(&cfg));
        cfg["footage"]["Tone"] = pieces(&clips[1]);
        let film = story(&cfg, of, &out);
        let mut reel = film.reel().unwrap();
        // (frame, film, its frame): the first and the last with nothing else, and the join at 240.
        let wanted = [(151, 0, 1), (239, 0, 89), (240, 1, 0), (241, 1, 1), (269, 1, 29), (451, 2, 1), (569, 2, 119)];
        for k in (0..wanted.len()).chain([4, 1, 6, 2, 0, 5]) {
            let (i, film, n) = wanted[k];
            assert!(is(&reel.draw(i).unwrap(), film, n), "frame {i} is not frame {n} of film {film}");
        }
        for (i, film, n) in [(280, 1, 40), (290, 1, 50), (580, 2, 130)] {
            assert_eq!(nearest(&reel.draw(i).unwrap(), film, n), n, "frame {i}, while the other look comes in");
        }
        for i in own {
            let drawn = reel.draw(i).unwrap();
            assert!((0..3).all(|film| like(&drawn, film, 0) < 0.5), "frame {i} is the look's own");
        }

        // What an unfinished video is made of names every piece: another start or another file is another video.
        let key = |cfg: &Value, reel: &Reel| story(cfg, of, &out).made_of(reel, &story(cfg, of, &out).coder(None))["key"].clone();
        let mut later = cfg.clone();
        later["footage"]["Tone"][2]["at"] = json!(14.9);
        assert_eq!(key(&cfg, &reel), key(&cfg, &reel));
        assert_ne!(key(&cfg, &reel), key(&later, &reel));
        let before = key(&cfg, &reel);
        drop(reel);
        fs::File::options().append(true).open(&clips[2]).unwrap().set_modified(std::time::SystemTime::now() + Duration::from_secs(9)).unwrap();
        assert_ne!(before, key(&cfg, &film.reel().unwrap()));

        // The whole video, one that was stopped in the second piece, and one with the join between the first two made again.
        film.make(&mut |_, _| {}).unwrap();
        let note: Value = serde_json::from_str(&fs::read_to_string(dir.join("Tone.look.json")).unwrap()).unwrap();
        assert_eq!(footage::pieces(&note["footage"]), footage::pieces(&cfg["footage"]["Tone"]));
        let (stopped, mended) = (dir.join("Stopped.mp4"), dir.join("Mended.mp4"));
        let stop = std::panic::AssertUnwindSafe(|| story(&cfg, of, &stopped).make(&mut |i, _| assert!(i < 262, "stopped here")));
        assert!(std::panic::catch_unwind(stop).is_err() && !stopped.exists());
        let mut first = 0;
        story(&cfg, of, &stopped).make(&mut |i, _| first = if first == 0 { i } else { first }).unwrap();
        assert!((61..=262).contains(&first), "it went on from {first}");
        // (The note about its seams is not looked at: the test picture's bare colors lose more in any video than a seam may differ.)
        story(&cfg, of, &mended).mend(&out, [7.6, 8.4], &mut |_, _| {}).unwrap();
        let whole = pictures(&out);
        let frame = |video: &[u8], i: usize| video[i * 320 * 180 * 3..(i + 1) * 320 * 180 * 3].to_vec();
        for (name, video) in [("whole", whole.clone()), ("stopped", pictures(&stopped)), ("mended", pictures(&mended))] {
            assert_eq!(video.len(), 690 * 320 * 180 * 3);
            let off = (0..690).map(|i| frame(&video, i).iter().zip(frame(&whole, i)).map(|(a, b)| f64::from(a.abs_diff(b))).sum::<f64>() / (320. * 180. * 3.));
            assert!(off.fold(0., f64::max) < 1., "{name}");
            // Encoded, a frame is still nearer to its own than to the next one.
            for (i, film, n) in [(239, 0, 88), (240, 1, 0), (241, 1, 1)] {
                let off = |n: usize| frame(&video, i).iter().zip(&films[film][n * 320 * 180 * 3..]).map(|(a, b)| u64::from(a.abs_diff(*b))).sum::<u64>();
                let near = if i == 239 { off(89) < off(88) } else { off(n) < off(n + 1) };
                assert!(near, "{name}: frame {i}");
            }
        }

        // The song gets other films for its first two pieces, and only the part of the first one is made again. The note says what is
        // to be seen where: the old second one is still there, and the first note stays as it was.
        let beside = |video: &Path| serde_json::from_str::<Value>(&fs::read_to_string(video.with_extension("look.json")).unwrap()).unwrap();
        let [again, twice] = ["Again.mp4", "Twice.mp4"].map(|name| dir.join(name));
        let mut other = cfg.clone();
        other["footage"]["Tone"] = json!([{ "file": clips[1], "at": 5. }, { "file": clips[0], "at": 8. }, { "file": clips[2], "at": 15. }]);
        story(&other, of, &again).mend(&out, [5.5, 6.4], &mut |_, _| {}).unwrap();
        let (first, now) = (beside(&out), beside(&again));
        assert_eq!((&now["footage"], now["footage_redone"].as_array().unwrap().len()), (&first["footage"], 1));
        let part = &now["footage_redone"][0];
        assert_eq!(json!([[part["from"], part["to"]]]), now["redone"], "the frames that were made again, not the seconds asked for");
        assert_eq!(footage::pieces(&part["footage"]), footage::pieces(&other["footage"]["Tone"]));
        let (video, [from, to]) = (pictures(&again), [&part["from"], &part["to"]].map(|t| (t.as_f64().unwrap() * 30.).round() as usize));
        assert!((151..=165).contains(&from) && (192..240).contains(&to), "{from} to {to}");
        let nearer = |i: usize, (this, n): (usize, usize), other: usize| {
            let off = |film: usize| frame(&video, i).iter().zip(&films[film][n * 320 * 180 * 3..]).map(|(a, b)| u64::from(a.abs_diff(*b))).sum::<u64>();
            assert!(off(this) * 2 < off(other), "frame {i} is not of film {this}");
        };
        nearer(from, (1, from - 150), 0);
        nearer(to - 1, (1, to - 151), 0);
        nearer(to, (0, to - 150), 1);
        nearer(250, (1, 10), 0);
        // A part of that once more, with the films that it was first made with. A file of the same name that is another one is told apart.
        fs::File::options().append(true).open(&clips[0]).unwrap().set_modified(std::time::SystemTime::now() + Duration::from_secs(9)).unwrap();
        story(&cfg, of, &twice).mend(&again, [5.5, 5.9], &mut |_, _| {}).unwrap();
        let last = beside(&twice);
        let redone = last["footage_redone"].as_array().unwrap();
        assert_eq!((&last["footage"], redone.len(), &redone[0]), (&first["footage"], 2, part));
        assert_eq!(footage::pieces(&redone[1]["footage"]), footage::pieces(&cfg["footage"]["Tone"]));
        assert_ne!(redone[1]["footage"][0]["written"], first["footage"][0]["written"]);
        // Parts that lie over one another, the last without any footage: each has its own list, and the one that comes last goes for its
        // frames. A note from before there were pieces names one file.
        let mut older = beside(&out);
        older["footage"] = json!(clips[3]);
        fs::write(out.with_extension("look.json"), older.to_string()).unwrap();
        let [first_part, over, none] = ["Part.mp4", "Over.mp4", "None.mp4"].map(|name| dir.join(name));
        let mut bare = cfg.clone();
        bare["footage"].as_object_mut().unwrap().remove("Tone");
        story(&other, of, &first_part).mend(&out, [5.5, 6.4], &mut |_, _| {}).unwrap();
        story(&cfg, of, &over).mend(&first_part, [6., 7.], &mut |_, _| {}).unwrap();
        story(&bare, of, &none).mend(&over, [1., 1.4], &mut |_, _| {}).unwrap();
        let note = beside(&none);
        let redone = note["footage_redone"].as_array().unwrap();
        assert_eq!((footage::pieces(&note["footage"]), redone.len()), (footage::pieces(&json!(clips[3])), 3));
        assert_eq!((&redone[2]["footage"], footage::pieces(&redone[2]["footage"])), (&json!([]), vec![]));
        assert!(redone[1]["from"].as_f64() < redone[0]["to"].as_f64() && redone[1]["to"].as_f64() > redone[0]["to"].as_f64(), "{redone:?}");
        let at = |t: f64| redone.iter().rfind(|part| part["from"].as_f64().unwrap() <= t && t < part["to"].as_f64().unwrap());
        assert_eq!(footage::pieces(&at(6.3).unwrap()["footage"]), footage::pieces(&cfg["footage"]["Tone"]));

        // A part needs the footage that it is drawn with, and none of the rest: the last film is gone, and has another start.
        let away = dir.join("away.mkv");
        fs::rename(&clips[2], &away).unwrap();
        cfg["footage"]["Tone"][2]["at"] = json!(15.004);
        let nearby = dir.join("Nearby.mp4");
        assert!(refused(&cfg).contains("\"three.mkv\" is not there any more"));
        let mend = |out: &Path, span: [f64; 2]| story(&cfg, of, out).mend(&over, span, &mut |_, _| {}).map(|_| ()).map_err(|e| e.to_string());
        mend(&nearby, [5.5, 6.4]).unwrap();
        let no = dir.join("No.mp4");
        // Two seconds are drawn before it, and one after it.
        for span in [[15.5, 16.], [13.8, 14.6], [21.9, 22.4]] {
            let why = mend(&no, span).unwrap_err();
            assert!(why.contains("\"three.mkv\" is not there any more") && !no.exists() && !dir.join("No.part").exists(), "{span:?}: {why}");
        }
        assert!(story(&cfg, of, &no).make(&mut |_, _| panic!("drawn")).err().unwrap().to_string().contains("not there any more"));
        fs::rename(&away, &clips[2]).unwrap();

        // Made as a whole it is one film again.
        story(&other, of, &twice).make(&mut |_, _| {}).unwrap();
        assert!(beside(&twice).get("footage_redone").is_none() && beside(&twice).get("redone").is_none());
        fs::remove_dir_all(&dir).unwrap();
    }

    /// A clip whose frames are not evenly apart, each with its number on it: every frame of the video shows the one that its moment has,
    /// in a video made in one go, in one that went on after a stop, and in one where the join of two clips was made again.
    #[test]
    #[ignore = "needs ffmpeg and OpenGL 3.3"]
    fn an_uneven_clip_keeps_its_frames_however_the_video_is_made() {
        let dir = std::env::temp_dir().join(format!("waveform-numbers-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let sound = dir.join("Tone.wav");
        ffmpeg(&["-f", "lavfi", "-i", "aevalsrc=0.5*sin(400*t)*exp(-12*mod(t\\,0.5)):s=48000:d=9"], &sound);
        // Every third frame is late, and one stands for half a second. The number is written in eight bars, black for 0 and white for 1,
        // with grain over it: so little of a plain picture is written that a stopped video would begin again.
        let comes = |n: usize| n as f64 / 30. + if n % 3 == 1 { 0.012 } else { 0. } + if n >= 50 { 0.5 } else { 0. };
        let clip = |name: &str, first: usize| {
            let bars = format!("geq=lum='16+219*mod(floor((N+{first})/pow(2,floor(X/40))),2)':cb=128:cr=128");
            let when = "settb=1/90000,setpts='(N/30+if(eq(mod(N,3),1),0.012)+if(gte(N,50),0.5))/TB'";
            let source = format!("color=black:s=320x180:r=30:d=4,{bars},noise=alls=30:allf=t,{when}");
            let as_it_is = ["-fps_mode", "passthrough", "-enc_time_base", "1/90000", "-pix_fmt", "yuv420p", "-crf", "8"];
            ffmpeg(&[&["-f", "lavfi", "-i", &source][..], &as_it_is].concat(), &dir.join(name));
            dir.join(name)
        };
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut cfg = config::load(None, root, false).unwrap();
        cfg["quality"]["test"] = json!({ "width": 320, "height": 180, "fps": 60, "samples": 1 });
        cfg["title"]["show"] = json!("off");
        cfg["video"]["crf"] = json!(10);
        (cfg["timing"]["fade_in"], cfg["timing"]["fade_out"]) = (json!(0.), json!(0.));
        cfg["footage"]["Tone"] = json!([{ "file": clip("one.mp4", 0), "at": 0. }, { "file": clip("two.mp4", 128), "at": 4.5 }]);
        let song = Song::new(&sound, Track::decode(&sound, false).unwrap(), vec![], RgbImage::from_pixel(64, 64, Rgb([90, 40, 160])));
        let look = Look { main: "footage".into(), palette: "cover".into(), seed: 0.5, ..Look::default() };
        let [out, stopped, mended] = ["Tone.mp4", "Stopped.mp4", "Mended.mp4"].map(|name| dir.join(name));
        let film = |out| Film { root, cfg: &cfg, quality: "test", song: &song, look: &look, out, asked: &Value::Null };
        film(&out).make(&mut |_, _| {}).unwrap();
        // Stopped in the second clip, a second and a half after the join.
        let stop = std::panic::AssertUnwindSafe(|| film(&stopped).make(&mut |i, _| assert!(i < 360, "stopped here")));
        assert!(std::panic::catch_unwind(stop).is_err() && !stopped.exists());
        let mut first = 0;
        film(&stopped).make(&mut |i, _| first = if first == 0 { i } else { first }).unwrap();
        assert!((61..=360).contains(&first), "it went on from {first}");
        film(&mended).mend(&out, [4.2, 4.9], &mut |_, _| {}).unwrap();
        let wanted: Vec<usize> = (0..540)
            .map(|i| {
                let (from, t) = if i < 270 { (0, i as f64 / 60.) } else { (128, i as f64 / 60. - 4.5) };
                from + (0..120).rposition(|n| comes(n) <= t + 0.0005).unwrap()
            })
            .collect();
        for video in [&out, &stopped, &mended] {
            let raw = ffmpeg(&["-i", video.to_str().unwrap(), "-f", "rawvideo", "-pix_fmt", "gray"], Path::new("-"));
            let number = |frame: &[u8]| (0..8).map(|bar| usize::from(frame[90 * 320 + 40 * bar + 20] > 128) << bar).sum::<usize>();
            let shown: Vec<usize> = raw.chunks_exact(320 * 180).map(number).collect();
            let wrong: Vec<_> = (0..540).filter(|&i| shown.get(i) != Some(&wanted[i])).map(|i| (i, shown.get(i), wanted[i])).collect();
            assert!(shown.len() == 540 && wrong.is_empty(), "{}, made on from {first}: {wrong:?}", video.display());
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    /// The song's first frame has no past, also when a later one was drawn just before on the same stage.
    #[test]
    #[ignore = "needs OpenGL 3.3"]
    fn the_first_frame_of_a_look_that_reads_its_past_has_none() {
        let dir = std::env::temp_dir().join(format!("waveform-past-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let sound = dir.join("Tone.wav");
        ffmpeg(&["-f", "lavfi", "-i", "aevalsrc=0.5*sin(400*t)*exp(-12*mod(t\\,0.5)):s=48000:d=9"], &sound);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut cfg = config::load(None, root, false).unwrap();
        cfg["quality"]["test"] = json!({ "width": 160, "height": 90, "fps": 30, "samples": 1 });
        cfg["title"]["show"] = json!("off");
        let song = Song::new(&sound, Track::decode(&sound, false).unwrap(), vec![], RgbImage::from_pixel(64, 64, Rgb([90, 40, 160])));
        let look = Look { main: "_smoke".into(), palette: "cover".into(), seed: 0.5, ..Look::default() };
        let out = dir.join("Tone.mp4");
        let film = Film { root, cfg: &cfg, quality: "test", song: &song, look: &look, out: &out, asked: &Value::Null };
        let still = |reel: &mut Reel, i: usize| reel.stage.still(&reel.act, i).unwrap();
        let mut reel = film.reel().unwrap();
        let first = still(&mut reel, 0);
        let later = still(&mut reel, 200);
        assert_ne!(first, later);
        assert!(still(&mut reel, 0) == first, "what was drawn before shows in the first frame");
        assert!(still(&mut reel, 200) == later);
        fs::remove_dir_all(&dir).unwrap();
    }

    /// What the app says of a song's footage at a quality is what a video of that quality says, to the word, also where the two
    /// rates count another number of frames.
    #[test]
    #[ignore = "needs ffmpeg and OpenGL 3.3"]
    fn the_app_and_the_video_agree_on_footage() {
        let dir = std::env::temp_dir().join(format!("waveform-agree-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // 601 frames at 60 a second, and 301 at 30: that is a sixtieth of a second more.
        let sound = dir.join("Tone.wav");
        ffmpeg(&["-f", "lavfi", "-i", "aevalsrc=0.5*sin(400*t)*exp(-12*mod(t\\,0.5)):s=48000", "-af", "atrim=end_sample=480800"], &sound);
        let clip = |name: &str, rate: &str, frames: u32| {
            let (file, source) = (dir.join(name), format!("testsrc2=s=64x36:r={rate}"));
            ffmpeg(&["-f", "lavfi", "-i", &source, "-frames:v", &frames.to_string()], &file);
            file
        };
        // 9.02 s: with the second that may be missing at the end that is enough for one of them only.
        let (nearly, short, long) = (clip("nearly.mp4", "50", 451), clip("short.mp4", "60", 90), clip("long.mp4", "30", 330));
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut cfg = config::load(None, root, false).unwrap();
        cfg["drops"]["Tone"] = json!([3.0]);
        let song = Song::open(root, &sound, &cfg).unwrap();
        let whole = Look { main: "footage".into(), palette: "cover".into(), seed: 0.5, ..Look::default() };
        let filmed = Role { look: "footage".into(), circle: "circle_none".into() };
        let story = Look { main: "aurora".into(), parts: [(Part::Drop, filmed)].into(), ..whole.clone() };
        let pieces = [
            json!(nearly),
            json!(short),
            json!(long),
            json!([{ "file": short, "at": 3. }, { "file": long, "at": 4.5 }]),
            json!([{ "file": short, "at": 3.017 }, { "file": long, "at": 4.517 }]),
            json!([{ "file": long, "at": 3. }, { "file": short, "at": 3.012 }, { "file": long, "at": 4.4 }]),
        ];
        // What it says is why no video is made (`Film::encode`).
        let mut stage = Stage::new(root, 64, 36, 1).unwrap();
        let mut said = vec![];
        for fps in [24, 25, 30, 50, 60] {
            for (k, one) in pieces.iter().enumerate() {
                cfg["footage"]["Tone"] = one.clone();
                for look in [&whole, &story] {
                    let (film, on) = crate::api::footage_in(root, &cfg, (&sound, &song.track), Some(look), fps, &footage::pieces(one)).unwrap();
                    let video = stage.prepare(&cfg, &song, look, None, fps).unwrap().unfilmed;
                    assert_eq!(film.problem(&on), video, "pieces {k} at {fps}");
                    said.push((fps, k, look.parts.is_empty(), video));
                }
            }
        }
        let says = |fps: usize, k: usize, whole: bool| said.iter().find(|one| (one.0, one.1, one.2) == (fps, k, whole)).unwrap().3.clone();
        assert_eq!((says(60, 0, true), says(60, 2, true)), (None, None));
        assert!(says(30, 0, true).unwrap().contains("(\"nearly.mp4\" ends at 0:09.0)"));
        assert!(says(60, 1, true).is_some() && says(60, 3, true).is_some() && says(60, 3, false).is_none() && says(30, 4, false).is_none());
        assert!(says(30, 5, false).unwrap().contains("same frame") && says(60, 5, false).is_none());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn flashes_are_kept_short_and_read_back() {
        let flashes = [0., 0., 0.5, 0.5, 1.5, 0.];
        assert_eq!(runs(&flashes), [(0, 0.), (2, 0.5), (4, 1.5), (5, 0.)]);
        assert_eq!(unrolled(&json!(runs(&flashes)), 6).unwrap(), flashes);
        assert_eq!([json!([]), json!([[1, 0.]]), json!([[0, 0.], [6, 1.]]), json!("no")].map(|runs| unrolled(&runs, 6)), [const { None }; 4]);
        assert_eq!([0., 59.96, 70.04, -1.].map(clock), ["0:00.0", "1:00.0", "1:10.0", "0:00.0"]);
    }

    /// A render that was stopped goes on where it was, and some seconds of a video can be made again. Both give the video
    /// that a render without a break gives.
    #[test]
    #[ignore = "needs ffmpeg and OpenGL 3.3"]
    fn a_stopped_video_goes_on_and_a_part_is_made_again() {
        let dir = std::env::temp_dir().join(format!("waveform-mend-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let (sound, sign, whole) = (dir.join("Tone.wav"), dir.join("sign.png"), dir.join("Whole.mp4"));
        ffmpeg(&["-f", "lavfi", "-i", "aevalsrc=0.5*sin(400*t)*exp(-12*mod(t\\,0.5)):s=48000:d=9"], &sound);
        let bars = |x: u32, y: u32| if x % 50 < 40 && (10..50).contains(&y) { Rgba([240, 245, 255, 255]) } else { Rgba([0; 4]) };
        RgbaImage::from_fn(240, 60, bars).save(&sign).unwrap();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut cfg = config::load(None, root, false).unwrap();
        cfg["quality"]["test"] = json!({ "width": 320, "height": 180, "fps": 30, "samples": 1 });
        cfg["logo"]["picture"] = json!(sign);
        let song = Song::new(&sound, Track::decode(&sound, true).unwrap(), vec![], RgbImage::from_fn(64, 64, |x, y| Rgb([x as u8 * 3, y as u8 * 3, 90])));
        let look = Look { main: "aurora".into(), palette: "cover".into(), seed: 0.5, ..Look::default() };
        type Of<'a> = (&'a Path, &'a Song, &'a Look);
        fn film<'a>(cfg: &'a Value, (root, song, look): Of<'a>, out: &'a Path) -> Film<'a> {
            Film { root, cfg, quality: "test", song, look, out, asked: &Value::Null }
        }
        let of: Of = (root, &song, &look);
        let note = |video: &Path| serde_json::from_str::<Value>(&fs::read_to_string(video.with_extension("look.json")).unwrap()).unwrap();
        let light = |video: &Path| -> Vec<[f32; CELLS]> {
            let raw = ffmpeg(&["-i", video.to_str().unwrap(), "-f", "rawvideo", "-pix_fmt", "rgb24"], Path::new("-"));
            raw.chunks_exact(320 * 180 * 3).map(|f| flash::luminance(f, 320, 180)).collect()
        };
        let heard = |video: &Path| ffmpeg(&["-i", video.to_str().unwrap(), "-map", "0:a", "-c", "copy", "-f", "framemd5"], Path::new("-"));
        let farthest = |a: &[[f32; CELLS]], b: &[[f32; CELLS]]| a.iter().zip(b).map(|(a, b)| gap(a, &[*b]).0).fold(0., f32::max);

        film(&cfg, of, &whole).make(&mut |_, _| {}).unwrap();
        let (shown, frames) = (light(&whole), light(&whole).len());

        // Stopped at frame 260, as the app does it: at once.
        let out = dir.join("Tone.mp4");
        let stop = |cfg: &Value| {
            let stopped = std::panic::AssertUnwindSafe(|| film(cfg, of, &out).make(&mut |i, _| assert!(i < 260, "stopped here")));
            assert!(std::panic::catch_unwind(stopped).is_err());
            assert!(!out.exists() && Unfinished::place(&out).is_dir());
        };
        let first_made = |cfg: &Value| {
            let mut first = 0;
            film(cfg, of, &out).make(&mut |i, _| first = if first == 0 { i } else { first }).unwrap();
            first
        };
        stop(&cfg);
        let first = first_made(&cfg);
        assert!((61..=260).contains(&first), "it went on from {first}");
        assert!(!Unfinished::place(&out).exists());
        assert_eq!(light(&out).len(), frames);
        assert!(farthest(&light(&out), &shown) < 1., "{}", farthest(&light(&out), &shown));
        assert_eq!((heard(&out), &note(&out)["flashes"]), (heard(&whole), &note(&whole)["flashes"]));

        // Something else would be drawn now: it begins again.
        fs::remove_file(&out).unwrap();
        stop(&cfg);
        let mut bluer = cfg.clone();
        bluer["colors"]["Tone"] = json!({ "stops": ["#000010", "#002060", "#0050ff", "#60a0ff", "#ffffff"] });
        assert_eq!(first_made(&bluer), 1);

        // A part again, with nothing changed: the same picture, the same sound, and the rest is a copy.
        let mended = dir.join("Mended.mp4");
        let mut told = vec![];
        let made = film(&cfg, of, &mended).mend(&whole, [3.2, 4.1], &mut |i, n| told.push((i, n))).unwrap();
        assert_eq!(made.note, None);
        let [from, to] = serde_json::from_value::<[[f64; 2]; 1]>(note(&mended)["redone"].clone()).unwrap()[0];
        assert!((2.7..=3.2).contains(&from) && (4.1..=4.6).contains(&to), "{from} to {to}");
        assert_eq!(told.last().unwrap(), &(told.len(), told.len()));
        assert_eq!(told.len(), ((to - from) * 30.).round() as usize + 90);
        let now = light(&mended);
        let lead = note(&whole)["music_starts"].as_f64().unwrap();
        let at = ((from + lead) * 30.).round() as usize..((to + lead) * 30.).round() as usize;
        assert_eq!(now.len(), frames);
        assert_eq!((&now[..at.start], &now[at.end..]), (&shown[..at.start], &shown[at.end..]));
        assert!(farthest(&now, &shown) < 1.);
        assert_eq!((heard(&mended), &note(&mended)["flashes"]), (heard(&whole), &note(&whole)["flashes"]));

        // To the very end, with other colors: the video says where they begin, and there is no other seam.
        let made = film(&bluer, of, &out).mend(&mended, [7., 99.], &mut |_, _| {}).unwrap();
        assert!(made.note.as_ref().is_some_and(|n| n.contains("jumps at 0:0") && !n.contains(" and at ")), "{:?}", made.note);
        assert_eq!((light(&out).len(), note(&out)["redone"].as_array().unwrap().len()), (frames, 2));

        // What cannot fit is refused before anything is drawn, and leaves nothing behind.
        let refused = |cfg: &Value, span| film(cfg, of, &dir.join("No.mp4")).mend(&whole, span, &mut |_, _| panic!("drawn")).err().unwrap();
        assert!(refused(&cfg, [5., 4.]).contains("ends before it begins"));
        let mut wider = cfg.clone();
        wider["quality"]["test"]["width"] = json!(336);
        assert!(refused(&wider, [3., 4.]).contains("another size"));
        let mut faster = cfg.clone();
        faster["quality"]["test"]["fps"] = json!(60);
        assert!(refused(&faster, [3., 4.]).contains("frames"));
        assert!(!dir.join("No.mp4").exists() && !dir.join("No.part").exists());
        fs::remove_dir_all(&dir).unwrap();
    }
}
