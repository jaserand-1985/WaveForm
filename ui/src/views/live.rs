//! The live preview: Play on the Look column's large picture. The whole song plays from memory (player.rs), an engine
//! draws the look to it (live.rs), and the sound is the clock: each time the window is drawn it shows the picture that
//! belongs to what is heard. Another look chosen meanwhile is set up by a second engine while the first one goes on.

use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align2, Color32, CursorIcon, ImageData, Key, Mesh, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, pos2,
    vec2,
};
use serde_json::{Value, json};

use crate::engine::{Engine, log};
use crate::live::{Picture, Ready, Show, Steady};
use crate::player::Whole;
use crate::theme::{self, CYAN, ERROR, R_PANEL, TEXT, VIOLET};
use crate::{App, Moment, pressed_once};

/// The widths pictures are drawn at: the first one that has enough for the picture in the window.
const WIDTHS: [u32; 3] = [640, 960, 1280];
/// A picture chosen now is on the screen about two of its refreshes later.
const SEEN_LATER_S: f64 = 0.03;
/// The still picture turns into the playing one, and one look into another, in this time.
const BLEND_S: f32 = 0.35;
/// The engine is told where the song is this often. Between two times it goes by its own clock.
const TELL_EVERY: Duration = Duration::from_millis(500);
/// Nothing played for this long: the engines and the song in memory go.
const IDLE: Duration = Duration::from_secs(90);
/// The window is being sized: another width is asked for only when it has stayed the same for this long.
const SIZED: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, Default, PartialEq)]
pub enum State {
    /// The still picture, with Play on it.
    #[default]
    Off,
    /// Play was pressed: the engine listens to the song and sets the look up, and the song is read.
    Starting,
    Playing,
    /// The song stands still. With no engine (one let go for a render) its last picture stays, and Play starts another.
    Paused,
    /// Why it does not play. Play tries again.
    Failed(String),
}

/// A look as it is drawn here: the file of its still picture, whose name changes with everything it shows, and the
/// width of the pictures.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub key: PathBuf,
    pub width: u32,
}

/// The width of the pictures for a place in the window this many pixels wide.
pub fn width_for(pixels: f32) -> u32 {
    WIDTHS.into_iter().find(|&w| w as f32 >= pixels * 1.1).unwrap_or(WIDTHS[2])
}

/// What the large picture shows, for playing it.
pub struct Wanted {
    pub title: String,
    pub file: String,
    /// The look as a still picture of it is asked for (`StillItem::asked`), and in words.
    pub item: Value,
    pub name: String,
    pub look: Look,
}

/// Where a look comes in.
enum Start {
    /// Where the song is best played from for the picture of this moment (`Moment::word`).
    For(&'static str),
    /// At this second, with the song playing or not.
    At(f64, bool),
}

impl Wanted {
    /// As `Live` knows a song.
    fn song(&self) -> (String, (u64, u64)) {
        (self.title.clone(), crate::cache::stamp(self.file.as_ref()))
    }

    fn request(&self, start: Start) -> Value {
        let mut request = json!({"song": self.file, "item": self.item, "width": self.look.width, "height": self.look.width * 9 / 16});
        match start {
            Start::For(word) => request["from"] = json!(word),
            Start::At(at, playing) => (request["at"], request["playing"]) = (json!(at), json!(playing)),
        }
        request
    }
}

/// A look on its way in.
struct Next {
    show: Show,
    look: Look,
    name: String,
    since: Instant,
}

/// How evenly it played, for engine.log.
struct Tally {
    since: Instant,
    pictures: usize,
    /// Times the window was drawn with a picture more than three frames old, and the oldest, in seconds.
    behind: usize,
    oldest: f64,
}

pub struct Live {
    pub state: State,
    /// The song's title, and which file it is: one replaced is read again.
    song: (String, (u64, u64)),
    sound: Whole,
    /// Its loudness, in columns.
    level: Vec<f32>,
    look: Look,
    name: String,
    /// The engine whose pictures show, the one setting another look up, and one put by with the song heard.
    on: Option<Show>,
    next: Option<Next>,
    spare: Option<Show>,
    ready: Ready,
    /// Where the song is, below zero in the opening, and where it last began to play.
    at: f64,
    from: f64,
    steady: Steady,
    /// The song goes by unheard, by the wall clock: in the opening, and where there is no sound device.
    unheard: Option<Instant>,
    /// The time bar is held: whether the song played when it was taken hold of.
    held: Option<bool>,
    /// The width asked for last, and since when.
    sized: (u32, Instant),
    told: Instant,
    /// Since when it is in this state.
    since: Instant,
    front: Option<TextureHandle>,
    /// The last picture of the look before, while it gives way, and since when.
    back: Option<TextureHandle>,
    blend: Instant,
    shown: f64,
    tally: Tally,
}

impl Default for Live {
    fn default() -> Live {
        let now = Instant::now();
        Live {
            state: State::Off,
            song: Default::default(),
            sound: Whole::None,
            level: Vec::new(),
            look: Look::default(),
            name: String::new(),
            on: None,
            next: None,
            spare: None,
            ready: Ready::default(),
            at: 0.0,
            from: 0.0,
            steady: Steady::from(0.0),
            unheard: None,
            held: None,
            sized: (0, now),
            told: now,
            since: now,
            front: None,
            back: None,
            blend: now,
            shown: 0.0,
            tally: Tally { since: now, pictures: 0, behind: 0, oldest: 0.0 },
        }
    }
}

impl Live {
    /// The song is in the large picture: playing, paused or about to play.
    pub fn on(&self) -> bool {
        self.on.is_some()
    }

    fn turn(&mut self, state: State) {
        if self.state == State::Playing && self.tally.pictures > 60 {
            let Tally { since, pictures, behind, oldest } = self.tally;
            let seconds = since.elapsed().as_secs_f64();
            let width = self.front.as_ref().map_or(0, |t| t.resolution()[0]);
            let rate = pictures as f64 / seconds;
            log(&format!(
                "live: {}, {width} wide: {rate:.1} pictures a second for {seconds:.1} s; {behind} times behind, at most {:.0} ms",
                self.name,
                oldest * 1000.0
            ));
        }
        (self.state, self.since) = (state, Instant::now());
        self.tally = Tally { since: self.since, pictures: 0, behind: 0, oldest: 0.0 };
    }

    /// An engine to set a look up: the one put by, else a new one.
    fn hire(&mut self, engine: Option<&Engine>) -> Result<Show, String> {
        match self.spare.take().filter(|show| show.trouble().is_none()) {
            Some(show) => Ok(show),
            None => engine.ok_or("the engine is not running")?.live(),
        }
    }

    /// This engine is not wanted now. The song it has heard makes it quick to start again.
    fn put_by(&mut self, show: Option<Show>) {
        if let Some(show) = show {
            show.stop();
            self.spare = Some(show);
        }
    }

    /// Play: once the look is set up and the song is read, both begin.
    fn begin(&mut self, engine: Option<&Engine>, wanted: &Wanted, start: Start) {
        let next = self.next.take().map(|next| next.show);
        self.put_by(next);
        (self.look, self.name) = (wanted.look.clone(), wanted.name.clone());
        if self.song != wanted.song() {
            (self.song, self.sound, self.front, self.back) = (wanted.song(), Whole::None, None, None);
        }
        if let (Whole::None | Whole::Failed(_), Some(engine)) = (&self.sound, engine) {
            self.level.clear();
            self.sound = Whole::ask(engine, &wanted.title);
        }
        let show = match self.on.take().filter(|show| show.trouble().is_none()) {
            Some(show) => Ok(show),
            None => self.hire(engine),
        };
        match show {
            Ok(show) => {
                show.look(wanted.request(start));
                self.on = Some(show);
                self.turn(State::Starting);
            }
            Err(why) => self.fail(why),
        }
    }

    /// The window shows `wanted` now. Another song ends the preview; another look comes in when it is ready.
    fn follow(&mut self, engine: Option<&Engine>, wanted: &Wanted, moment: Moment, settled: bool) {
        if self.sized.0 != wanted.look.width {
            self.sized = (wanted.look.width, Instant::now());
        }
        let asked = self.next.as_ref().map_or(&self.look, |next| &next.look);
        let same = asked.key == wanted.look.key;
        if self.on.is_none() {
            // The last picture, or why there is none, stays until something else is chosen.
            return if !same {
                self.off()
            };
        }
        if self.song != wanted.song() {
            return self.off();
        }
        // Not while a change of the settings is on its way to the file the engine reads them from.
        if !settled || *asked == wanted.look || same && self.sized.1.elapsed() < SIZED {
            return;
        }
        match self.state {
            State::Starting => self.begin(engine, wanted, Start::For(moment.word())),
            _ if self.look == wanted.look => {
                let next = self.next.take().map(|next| next.show);
                self.put_by(next); // back to the look that shows
            }
            _ => {
                let show = match self.next.take().map(|next| next.show).filter(|show| show.trouble().is_none()) {
                    Some(show) => Ok(show),
                    None => self.hire(engine),
                };
                match show {
                    Ok(show) => {
                        show.look(wanted.request(Start::At(self.at, self.state == State::Playing)));
                        self.next = Some(Next { show, look: wanted.look.clone(), name: wanted.name.clone(), since: Instant::now() });
                    }
                    Err(why) => self.fail(why),
                }
            }
        }
    }

    /// The song plays from `t`, from its start when that is its end. Its start is the opening, in which nothing is heard.
    fn run(&mut self, t: f64) {
        let t = if t == 0.0 || t >= self.ready.seconds - 0.05 { 0.0 - self.ready.opening } else { t };
        self.unheard = if t < 0.0 { Some(Instant::now()) } else { self.sound_on(t) };
        (self.at, self.from, self.steady, self.told, self.shown) = (t, t, Steady::from(t), Instant::now(), t);
        self.turn(State::Playing);
        self.say(true);
    }

    /// The sound plays from `t`, or, where it cannot, the song goes by unheard since now.
    fn sound_on(&mut self, t: f64) -> Option<Instant> {
        let Whole::Ready(player) = &mut self.sound else { return None };
        player.play_from(t).err().map(|why| {
            log(&format!("live: {why}: the preview plays without sound"));
            Instant::now()
        })
    }

    /// The song stands at `at`, or plays from there.
    fn say(&self, playing: bool) {
        for show in self.on.iter().chain(self.next.as_ref().map(|next| &next.show)) {
            show.jump(self.at, playing);
        }
    }

    fn silence(&mut self) {
        if let Whole::Ready(player) = &mut self.sound {
            player.pause();
        }
        self.unheard = None;
    }

    /// Also when a sheet opens over the picture, and when the window is minimized.
    pub fn pause(&mut self) {
        match self.state {
            State::Playing => {
                self.silence();
                self.turn(State::Paused);
                self.say(false);
            }
            State::Starting => self.off(),
            _ => {}
        }
    }

    /// The still picture shows again.
    pub fn off(&mut self) {
        if self.state == State::Off {
            return;
        }
        self.silence();
        self.turn(State::Off);
        (self.held, self.front, self.back) = (None, None, None);
        let (on, next) = (self.on.take(), self.next.take().map(|next| next.show));
        self.put_by(on.or(next));
    }

    fn fail(&mut self, why: String) {
        if let Some(next) = &self.next {
            (self.look, self.name) = (next.look.clone(), next.name.clone());
        }
        log(&format!("live: {}: {why}", self.name));
        self.off();
        self.state = State::Failed(why);
    }

    /// The graphics card is for something else now, or nothing has played for a while: the engines end. A song that was
    /// paused can go on from there.
    pub fn let_go(&mut self) {
        self.pause();
        (self.on, self.next, self.spare, self.held) = (None, None, None, None);
    }

    /// All of it ends (another engine, the app closes).
    pub fn close(&mut self) {
        self.off();
        self.let_go();
        (self.sound, self.song) = (Whole::None, Default::default());
    }

    /// Jumps to where the song is played from for the picture of a moment.
    pub fn go_to(&mut self, moment: Moment) {
        let place = self.ready.moments.get(moment.word()).copied();
        match (&self.state, place) {
            _ if self.on.is_none() => self.off(),
            (State::Playing, Some(t)) => self.run(t),
            (State::Paused, Some(t)) => {
                self.at = t;
                self.say(false);
            }
            (State::Starting, _) => self.look = Look::default(), // asked for again, from there
            _ => {}
        }
    }

    /// The engine has cut a song to a file. False: it is none this waits for.
    pub fn sound_arrived(&mut self, asked: &Path, result: &Result<(PathBuf, f64), String>, ctx: &egui::Context) -> bool {
        self.sound.arrived(asked, result, ctx)
    }

    /// The time bar is held at `t`: its picture shows, and the song waits.
    fn hold(&mut self, t: f64) {
        if self.held.is_none() {
            let playing = self.state == State::Playing;
            self.pause();
            self.held = Some(playing);
        }
        if (t - self.at).abs() > 0.008 {
            self.at = t;
            self.say(false);
        }
    }

    /// The time bar is let go: the song goes on from there if it played.
    fn drop_bar(&mut self) {
        if self.held.take() == Some(true) && self.state == State::Paused {
            self.run(self.at);
        }
    }

    /// What time brings. Before each time the window is drawn, and while it is minimized.
    fn tick(&mut self, ctx: &egui::Context) {
        if let Some(level) = self.sound.tick(ctx) {
            self.level = level;
            if let Whole::Ready(player) = &mut self.sound
                && (cfg!(test) || std::env::var_os("WAVEFORM_SILENT").is_some())
            {
                player.mute(); // a development aid: tests and screenshots make no sound
            }
        }
        if self.on() {
            let trouble = [self.on.as_ref(), self.next.as_ref().map(|next| &next.show)].into_iter().flatten().find_map(Show::trouble);
            let sound = if let Whole::Failed(why) = &self.sound { Some(format!("The song could not be played: {why}")) } else { None };
            if let Some(why) = trouble.or(sound) {
                self.fail(why);
            }
        }
        match self.state {
            State::Starting => {
                self.take(ctx, f64::INFINITY);
                let ready = self.on.as_ref().and_then(Show::ready).filter(|_| self.tally.pictures > 0);
                if let (Some(ready), Whole::Ready(_)) = (ready, &self.sound) {
                    log(&format!("live: {} plays {:.1} s after it was asked for", self.name, self.since.elapsed().as_secs_f64()));
                    self.ready = ready;
                    self.run(self.ready.at);
                }
            }
            State::Playing => {
                if self.from < 0.0 && self.unheard.is_some_and(|since| self.from + since.elapsed().as_secs_f64() >= 0.0) {
                    // The opening is over, and the music begins.
                    (self.at, self.from, self.steady) = (0.0, 0.0, Steady::from(0.0));
                    self.unheard = self.sound_on(0.0);
                }
                let counted = match (&self.sound, self.unheard) {
                    (Whole::Ready(player), None) => player.position(),
                    (_, Some(since)) => self.from + since.elapsed().as_secs_f64(),
                    _ => self.at,
                };
                self.at = self.steady.read(counted);
                // A song's last moments can be missing from its sound.
                let silent = self.unheard.is_none() && matches!(&self.sound, Whole::Ready(player) if !player.playing());
                if silent || self.at >= self.ready.seconds - 0.01 {
                    self.pause();
                    self.at = self.ready.seconds;
                    return;
                }
                if self.told.elapsed() >= TELL_EVERY {
                    self.told = Instant::now();
                    for show in self.on.iter().chain(self.next.as_ref().map(|next| &next.show)) {
                        show.beat(self.at);
                    }
                }
                let now = self.at + SEEN_LATER_S;
                self.take(ctx, now);
                let old = now - self.shown;
                if self.tally.pictures > 5 && old > 3.0 / 60.0 {
                    self.tally.behind += 1;
                    self.tally.oldest = self.tally.oldest.max(old);
                }
                ctx.request_repaint();
            }
            State::Paused => self.take(ctx, f64::INFINITY),
            State::Off | State::Failed(_) => {}
        }
        if self.state != State::Playing && (self.on.is_some() || self.spare.is_some() || !matches!(self.sound, Whole::None)) {
            match IDLE.checked_sub(self.since.elapsed()) {
                Some(left) => ctx.request_repaint_after(left),
                None => {
                    self.let_go();
                    self.sound = Whole::None;
                }
            }
        }
    }

    /// Puts the newest picture for `now` on the screen, and with the first one of another look that look.
    fn take(&mut self, ctx: &egui::Context, now: f64) {
        let playing = self.state == State::Playing;
        let first = self.next.as_ref().and_then(|next| if playing { next.show.take_in_time(now) } else { next.show.take(now) });
        let picture = match (first, self.next.take()) {
            (Some(picture), Some(next)) => {
                self.ready = next.show.ready().unwrap_or(std::mem::take(&mut self.ready));
                (self.look, self.name) = (next.look, next.name);
                let before = self.on.replace(next.show);
                self.put_by(before);
                (self.back, self.blend) = (self.front.take(), Instant::now());
                Some(picture)
            }
            (_, next) => {
                self.next = next;
                self.on.as_ref().and_then(|on| on.take(now))
            }
        };
        let Some(Picture { t, image }) = picture else { return };
        self.tally.pictures += 1;
        self.shown = t;
        match &mut self.front {
            Some(front) if front.resolution() == image.resolution() => front.set_partial([0, 0], ImageData::Color(image), TextureOptions::LINEAR),
            front => {
                if front.is_none() {
                    self.blend = Instant::now();
                }
                *front = Some(ctx.load_texture("live", ImageData::Color(image), TextureOptions::LINEAR));
            }
        }
    }

    fn paint(&self, ui: &Ui, pic: Rect) {
        let blended = (self.blend.elapsed().as_secs_f32() / BLEND_S).min(1.0);
        let put = |texture: &TextureHandle, share: f32| {
            egui::Image::new((texture.id(), pic.size())).corner_radius(R_PANEL).tint(Color32::WHITE.gamma_multiply(share)).paint_at(ui, pic);
        };
        if let Some(back) = self.back.as_ref().filter(|_| blended < 1.0) {
            put(back, 1.0);
        }
        if let Some(front) = &self.front {
            put(front, blended * blended * (3.0 - 2.0 * blended));
        }
        if blended < 1.0 {
            ui.ctx().request_repaint();
        }
    }
}

impl App {
    /// The live preview's time: called before each drawing of the window, and while it is minimized.
    pub fn live_tick(&mut self, ctx: &egui::Context) {
        let unseen = self.sheet_open() || self.info_error.is_some() || ctx.input(|i| i.viewport().minimized == Some(true));
        if self.rendering() {
            self.live.let_go(); // the graphics card is the video's
        } else if unseen || self.live.state == State::Playing && aid(1).is_some_and(|until| self.live.at >= until) {
            self.live.pause();
        }
        self.live.tick(ctx);
    }

    /// Over the large picture `pic`, once its still is drawn: the song playing there, Play, and the time bar.
    pub fn live_view(&mut self, ui: &mut Ui, pic: Rect, wanted: &Wanted, moment: Moment) {
        let (rendering, settled) = (self.rendering(), self.settings_settled());
        let covered = self.sheet_open();
        let (live, engine) = (&mut self.live, self.engine.as_ref());
        if !covered {
            live.follow(engine, wanted, moment, settled);
        }

        let whole = ui.interact(pic, ui.scope_id().with("live"), if rendering { Sense::hover() } else { Sense::click() });
        let name = match live.state {
            State::Playing => "Pause the preview",
            State::Starting => "Stop the preview",
            _ => "Play the preview",
        };
        whole.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !rendering, name));
        super::focus_ring(ui, &whole, R_PANEL);
        // Space, unless a text box or a control chosen with Tab has the keyboard.
        let free = ui.is_enabled() && ui.memory(|m| m.focused().is_none() && m.top_modal_layer().is_none()) && !egui::Popup::is_any_open(ui.ctx());
        let space = free && ui.input_mut(|i| pressed_once(i, Key::Space));
        if (whole.clicked() || space) && !rendering {
            match live.state {
                State::Playing => live.pause(),
                State::Starting => live.off(),
                State::Paused if live.on() => live.run(live.at),
                State::Paused => live.begin(engine, wanted, Start::At(live.at, false)),
                State::Off | State::Failed(_) => live.begin(engine, wanted, Start::For(moment.word())),
            }
        }
        static AID: Once = Once::new();
        if let Some(from) = aid(0) {
            AID.call_once(|| live.begin(engine, wanted, Start::At(from, false)));
        }

        live.paint(ui, pic);
        let hovered = ui.is_enabled() && ui.rect_contains_pointer(pic);
        let bar = live.on() && live.state != State::Starting;
        let moving = ui.input(|i| i.pointer.time_since_last_movement()) < 2.5;
        let wanted_bar = bar && (live.state == State::Paused || live.held.is_some() || hovered && moving);
        let bar_seen = ui.ctx().animate_bool_with_time(ui.scope_id().with("live-bar"), wanted_bar, 0.2);
        if bar {
            live.time_bar(ui, pic, bar_seen, wanted_bar);
            if close_button(ui, pic, bar_seen, wanted_bar) {
                live.off();
            }
        }

        // Play in the middle, unless the song plays: then a click anywhere pauses it.
        let round = ui.ctx().animate_bool_with_time(ui.scope_id().with("live-round"), live.state != State::Playing && live.held.is_none(), 0.2);
        let r = (pic.height() * 0.11).clamp(20.0, 40.0);
        let strong = if rendering { 0.35 } else { round * (0.75 + 0.25 * f32::from(u8::from(hovered))) };
        let painter = ui.painter().with_clip_rect(pic.intersect(ui.clip_rect()));
        if strong > 0.0 {
            painter.circle(pic.center(), r, Color32::from_black_alpha((150.0 * strong) as u8), Stroke::new(1.5, TEXT.gamma_multiply(0.8 * strong)));
            if live.state == State::Starting {
                egui::Spinner::new().color(TEXT).paint_at(ui, Rect::from_center_size(pic.center(), vec2(r, r)));
            } else {
                play_mark(&painter, pic.center(), r * 0.5, TEXT.gamma_multiply(strong));
            }
        }
        let below = pos2(pic.center().x, pic.center().y + r + 10.0);
        match &live.state {
            State::Starting if live.since.elapsed() > Duration::from_millis(500) => {
                let long = live.since.elapsed() > Duration::from_secs(5);
                tag(&painter, below, Align2::CENTER_TOP, if long { "Getting ready. The first time takes the longest" } else { "Getting ready…" }, TEXT);
            }
            State::Failed(why) => {
                let galley = painter.layout(why.clone(), theme::small(), ERROR, pic.width() - 40.0);
                let place = Align2::CENTER_TOP.anchor_size(below, galley.size());
                painter.rect_filled(place.expand2(vec2(8.0, 5.0)), 6, Color32::from_black_alpha(190));
                painter.galley(place.min, galley, ERROR);
            }
            _ => {}
        }
        if let Some(next) = live.next.as_ref().filter(|next| next.since.elapsed() > Duration::from_millis(400)) {
            tag(&painter, pic.min + vec2(12.0, 12.0), Align2::LEFT_TOP, &format!("Getting {} ready…", next.name), TEXT);
        }

        let tip = match &live.state {
            _ if rendering => "The preview waits while a video is made: both need the graphics card",
            State::Off | State::Failed(_) => "Play the song with this look (Space)",
            _ => return,
        };
        whole.on_hover_cursor(if rendering { CursorIcon::Default } else { CursorIcon::PointingHand }).on_hover_text(tip);
    }
}

/// A development aid for screenshots (WAVEFORM_PLAY="65" or "65 66.5"): the song plays from the first second as soon as
/// a look shows, and stands still from the other one ("0 -1": a second before the music, in the opening).
fn aid(k: usize) -> Option<f64> {
    std::env::var("WAVEFORM_PLAY").ok()?.split(' ').nth(k)?.parse().ok()
}

impl Live {
    /// The song's loudness as a bar of its time, with its drops marked. A click or a drag goes there. `seen` is how much of
    /// it shows; `alive`, it takes the pointer.
    fn time_bar(&mut self, ui: &mut Ui, pic: Rect, seen: f32, alive: bool) {
        let end = self.ready.seconds.max(0.1);
        let middle = pic.bottom() - 25.0;
        let wave = Rect::from_min_max(pos2(pic.left() + 88.0, middle - 12.0), pos2(pic.right() - 54.0, middle + 12.0));
        // Its first moments, which are dark, are its very start.
        let place = |x: f32| Some(f64::from(((x - wave.left()) / wave.width()).clamp(0.0, 1.0)) * end).filter(|t| *t > 0.5).unwrap_or(0.0);
        let bar = ui.interact(wave.expand2(vec2(4.0, 12.0)), ui.scope_id().with("live-time"), if alive { Sense::click_and_drag() } else { Sense::hover() });
        if alive {
            let at = self.at.max(0.0);
            bar.widget_info(|| egui::WidgetInfo::slider(true, at, "Place in the song"));
        }
        match bar.interact_pointer_pos() {
            Some(p) if bar.is_pointer_button_down_on() => self.hold(place(p.x)),
            // Also a click that came and went between two drawings of the window.
            Some(p) if bar.clicked() => {
                self.hold(place(p.x));
                self.drop_bar();
            }
            _ => self.drop_bar(),
        }
        if seen <= 0.0 {
            return;
        }

        let painter = ui.painter().with_clip_rect(pic.intersect(ui.clip_rect()));
        shade(&painter, pic, 78.0, seen);
        let ink = |color: Color32, share: f32| color.gamma_multiply(share * seen);
        let button = pos2(pic.left() + 24.0, middle);
        if self.state == State::Playing || self.held == Some(true) {
            for x in [-3.5, 3.5] {
                painter.rect_filled(Rect::from_center_size(button + vec2(x, 0.0), vec2(4.0, 14.0)), 1, ink(TEXT, 1.0));
            }
        } else {
            play_mark(&painter, button, 9.0, ink(TEXT, 1.0));
        }
        painter.text(pos2(wave.left() - 10.0, middle), Align2::RIGHT_CENTER, clock(self.at), theme::small(), ink(TEXT, 1.0));
        painter.text(pos2(wave.right() + 10.0, middle), Align2::LEFT_CENTER, clock(end), theme::small(), ink(TEXT, 0.75));

        let x_of = |t: f64| wave.left() + wave.width() * (t / end).clamp(0.0, 1.0) as f32;
        let heard = if let Whole::Ready(player) = &self.sound { player.seconds() } else { end };
        let columns = (wave.width() / 3.0).max(1.0) as usize;
        for k in 0..columns {
            let edge = |k: usize| (end * k as f64 / columns as f64 / heard * self.level.len() as f64) as usize;
            let loud = self.level.get(edge(k)..edge(k + 1).clamp(edge(k) + 1, self.level.len().max(edge(k) + 1)));
            let loud = loud.map_or(0.0, |v| v.iter().copied().fold(0.0, f32::max));
            let x = wave.left() + (k as f32 + 0.5) * wave.width() / columns as f32;
            let color = if x <= x_of(self.at) { ink(theme::accent_at((x - wave.left()) / wave.width()), 1.0) } else { ink(Color32::WHITE, 0.4) };
            painter.rect_filled(Rect::from_center_size(pos2(x, middle), vec2(2.0, 2.0 + loud * (wave.height() - 2.0))), 1, color);
        }
        for &(start, _, main) in &self.ready.drops {
            diamond(&painter, pos2(x_of(start), wave.top() - 6.0), 3.5, ink(CYAN, if main { 1.0 } else { 0.5 }));
        }
        if let Some(climax) = self.ready.climax {
            diamond(&painter, pos2(x_of(climax), wave.top() - 6.0), 5.0, ink(VIOLET, 1.0));
        }
        painter.vline(x_of(self.at), wave.expand(3.0).y_range(), Stroke::new(1.5, ink(Color32::WHITE, 1.0)));

        if let Some(p) = bar.hover_pos().or(bar.interact_pointer_pos()).filter(|_| alive) {
            let t = place(p.x);
            let near = |mark: f64| (x_of(mark) - p.x).abs() < 5.0;
            let what = if self.ready.climax.is_some_and(near) {
                ", the climax"
            } else if self.ready.drops.iter().any(|d| near(d.0)) {
                ", a drop"
            } else {
                ""
            };
            painter.vline(x_of(t), wave.y_range(), Stroke::new(1.0, ink(Color32::WHITE, 0.6)));
            let above = pos2(p.x.clamp(pic.left() + 60.0, pic.right() - 60.0), wave.top() - 16.0);
            tag(&painter, above, Align2::CENTER_BOTTOM, &format!("{}{what}", clock(t)), TEXT.gamma_multiply(seen));
            bar.on_hover_cursor(CursorIcon::PointingHand);
        }
    }
}

/// At the corner of the picture, back to the still one.
fn close_button(ui: &Ui, pic: Rect, seen: f32, alive: bool) -> bool {
    let place = Rect::from_center_size(pic.right_top() + vec2(-22.0, 22.0), vec2(26.0, 26.0));
    let button = ui.interact(place, ui.scope_id().with("live-close"), if alive { Sense::click() } else { Sense::hover() });
    if alive {
        button.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Close the preview"));
    }
    let color = TEXT.gamma_multiply(if button.hovered() { seen } else { 0.8 * seen });
    ui.painter().circle_filled(place.center(), 13.0, Color32::from_black_alpha((if button.hovered() { 210.0 } else { 150.0 } * seen) as u8));
    for side in [-1.0, 1.0] {
        ui.painter().line_segment([place.center() - vec2(4.0, 4.0 * side), place.center() + vec2(4.0, 4.0 * side)], Stroke::new(1.5, color));
    }
    let clicked = button.clicked();
    if alive {
        super::focus_ring(ui, &button, 13);
        button.on_hover_cursor(CursorIcon::PointingHand).on_hover_text("Back to the picture (Esc)");
    }
    clicked
}

/// "1:05": minutes and seconds.
fn clock(t: f64) -> String {
    let seconds = t.max(0.0) as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The triangle of Play, `r` from its middle to its corners.
fn play_mark(painter: &Painter, middle: Pos2, r: f32, color: Color32) {
    let corners = [vec2(-0.5, -0.87), vec2(1.0, 0.0), vec2(-0.5, 0.87)].map(|c| middle + c * r);
    painter.add(Shape::convex_polygon(corners.to_vec(), color, Stroke::NONE));
}

fn diamond(painter: &Painter, middle: Pos2, r: f32, color: Color32) {
    let corners = [vec2(0.0, -r), vec2(r, 0.0), vec2(0.0, r), vec2(-r, 0.0)].map(|c| middle + c);
    painter.add(Shape::convex_polygon(corners.to_vec(), color, Stroke::NONE));
}

/// A few words on a dark ground, so that they are read over any picture.
fn tag(painter: &Painter, at: Pos2, align: Align2, words: &str, color: Color32) {
    let galley = painter.layout_no_wrap(words.to_string(), theme::small(), color);
    let place = align.anchor_size(at, galley.size() + vec2(14.0, 8.0));
    let dark = Color32::from_black_alpha((f32::from(color.a()) * 0.7) as u8);
    painter.rect(place, 6, dark, Stroke::NONE, StrokeKind::Inside);
    painter.galley(place.min + vec2(7.0, 4.0), galley, color);
}

/// The picture's lower edge goes dark for what is written on it, within its round corners.
fn shade(painter: &Painter, pic: Rect, height: f32, seen: f32) {
    let r = f32::from(R_PANEL);
    let mut mesh = Mesh::default();
    // Rows from the top of the shade down, closer together where the corners turn.
    let straight = (0..=6).map(|k| height - (height - r) * k as f32 / 6.0);
    let turned = (1..=6).map(|k| r * (1.0 - (k as f32 / 6.0 * std::f32::consts::FRAC_PI_2).sin()));
    for (k, up) in straight.chain(turned).enumerate() {
        let inset = if up < r { r - (r * r - (r - up) * (r - up)).max(0.0).sqrt() } else { 0.0 };
        let depth = 1.0 - up / height;
        let color = Color32::from_black_alpha((200.0 * depth * depth.sqrt() * seen) as u8);
        for x in [pic.left() + inset, pic.right() - inset] {
            mesh.colored_vertex(pos2(x, pic.bottom() - up), color);
        }
        if k > 0 {
            let i = 2 * k as u32;
            mesh.add_triangle(i - 2, i - 1, i);
            mesh.add_triangle(i - 1, i, i + 1);
        }
    }
    painter.add(Shape::mesh(mesh));
}

#[cfg(test)]
impl Live {
    /// One that has read its song, `seconds` of silence, with an engine put by that is none: what the window tells it
    /// comes out of the receiver.
    pub fn for_test(title: &str, seconds: f64) -> (Live, std::sync::mpsc::Receiver<Value>) {
        let (show, told) = Show::for_test();
        let sound = crate::player::Sound { samples: vec![0; (8000.0 * seconds) as usize], rate: 8000, channels: 1 };
        (Live { song: (title.into(), (0, 0)), sound: Whole::Ready(crate::player::Player::new(sound)), spare: Some(show), ..Live::default() }, told)
    }

    /// Puts another engine by that is none, for the next look. What it is told comes out of the receiver.
    pub fn spare_for_test(&mut self) -> std::sync::mpsc::Receiver<Value> {
        let (show, told) = Show::for_test();
        self.spare = Some(show);
        told
    }

    /// One that has the song in memory, without its sound: the engine cuts only songs of its own list.
    pub fn with_song(title: &str, file: &str) -> Live {
        let mut player = crate::player::Player::new(crate::player::Sound::read_wav(Path::new(file)).unwrap());
        player.mute();
        Live { song: (title.into(), crate::cache::stamp(file.as_ref())), sound: Whole::Ready(player), ..Live::default() }
    }

    /// The engine of the look asked for last says that it is ready at `at`, with the picture of that moment.
    pub fn pretend_ready(&self, turn: u64, at: f64) {
        let show = self.next.as_ref().map(|next| &next.show).or(self.on.as_ref()).expect("an engine");
        let moments = json!({"calm": 2.0, "groove": 4.0, "drop": 10.0, "break": 20.0});
        show.pretend(json!({"event": "ready", "turn": turn, "at": at, "seconds": 30.0, "drops": [[16.0, 22.0, true]], "climax": 16.0, "moments": moments}));
        show.pretend(json!({"event": "frame", "turn": turn, "t": at, "width": 32, "height": 18}));
    }

    pub fn place(&self) -> f64 {
        self.at
    }

    /// The look that shows, how many pictures of the song were shown since it last began, and how old the one shown is.
    pub fn shown(&self) -> (&str, usize, f64) {
        (&self.name, self.tally.pictures, self.at + SEEN_LATER_S - self.shown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::Receiver;

    fn wanted(look: &str) -> Wanted {
        let look_key = Look { key: look.into(), width: 960 };
        Wanted { title: "A Song".into(), file: "A Song.wav".into(), item: json!({"look": look}), name: look.into(), look: look_key }
    }

    /// What the engine was told last.
    fn last(told: &Receiver<Value>) -> Value {
        told.try_iter().last().unwrap_or_default()
    }

    /// Ocean on a song of 30 s that plays from 10 s.
    fn playing() -> (Live, Receiver<Value>, egui::Context) {
        let ctx = egui::Context::default();
        let (mut live, told) = Live::for_test("A Song", 30.0);
        live.begin(None, &wanted("ocean"), Start::For("drop"));
        live.pretend_ready(1, 10.0);
        live.tick(&ctx);
        assert_eq!((&live.state, live.at), (&State::Playing, 10.0));
        (live, told, ctx)
    }

    /// Time goes by until this is so: a sound device can take a while to begin.
    fn until(live: &mut Live, ctx: &egui::Context, so: impl Fn(&Live) -> bool) {
        let since = Instant::now();
        while !so(live) {
            assert!(since.elapsed() < Duration::from_secs(5), "{:?} at {}", live.state, live.at);
            std::thread::sleep(Duration::from_millis(5));
            live.tick(ctx);
        }
    }

    #[test]
    fn it_plays_once_the_look_and_the_song_are_there() {
        let ctx = egui::Context::default();
        let (mut live, told) = Live::for_test("A Song", 30.0);
        let sound = std::mem::replace(&mut live.sound, Whole::Asked("a.wav".into(), Instant::now()));
        live.begin(None, &wanted("ocean"), Start::For("drop"));
        let asked = last(&told);
        assert_eq!((&asked["song"], &asked["item"]["look"], &asked["from"]), (&json!("A Song.wav"), &json!("ocean"), &json!("drop")));
        assert_eq!((&asked["width"], &asked["height"]), (&json!(960), &json!(540)));
        live.pretend_ready(1, 10.0);
        live.tick(&ctx);
        assert_eq!((&live.state, live.front.is_some()), (&State::Starting, true), "the picture is there, the song is still being read");
        live.sound = sound;
        live.tick(&ctx);
        assert_eq!(live.state, State::Playing);
        let run = last(&told);
        assert_eq!((&run["turn"], &run["at"], &run["playing"]), (&json!(2), &json!(10.0), &json!(true)));
        until(&mut live, &ctx, |live| live.at > 10.6);
        let beat = last(&told);
        assert_eq!((&beat["turn"], &beat["playing"]), (&json!(2), &json!(true)), "the engine hears where the song is");
    }

    #[test]
    fn a_song_is_paused_and_jumped_about_in() {
        let (mut live, told, ctx) = playing();
        live.go_to(Moment::Groove);
        assert_eq!((&live.state, last(&told)["at"].as_f64()), (&State::Playing, Some(4.0)));
        live.pause();
        assert_eq!((&live.state, last(&told)["playing"].as_bool()), (&State::Paused, Some(false)));
        live.go_to(Moment::Calm);
        let jump = last(&told);
        assert_eq!((&live.state, &jump["at"], &jump["playing"]), (&State::Paused, &json!(2.0), &json!(false)), "it still stands");

        // The time bar: the song waits while it is held, and plays on only if it played.
        live.run(live.at);
        live.hold(20.0);
        live.hold(25.0);
        assert_eq!((&live.state, last(&told)["at"].as_f64()), (&State::Paused, Some(25.0)));
        live.drop_bar();
        assert_eq!((&live.state, live.at), (&State::Playing, 25.0));
        live.pause();
        live.hold(12.0);
        live.drop_bar();
        assert_eq!((&live.state, live.at), (&State::Paused, 12.0));

        // Its end, and Play from there.
        live.run(29.8);
        until(&mut live, &ctx, |live| live.state == State::Paused);
        assert_eq!(live.at, 30.0);
        live.run(live.at);
        assert_eq!((&live.state, live.at), (&State::Playing, 0.0));
    }

    /// From its start the song comes after the opening, which nothing is heard in.
    #[test]
    fn a_song_begins_with_the_opening_of_its_video() {
        let (mut live, told, ctx) = playing();
        live.ready.opening = 2.5;
        live.hold(0.0);
        live.drop_bar();
        assert_eq!((&live.state, live.at, last(&told)["at"].as_f64()), (&State::Playing, -2.5, Some(-2.5)));
        assert!(matches!(&live.sound, Whole::Ready(player) if !player.playing()));
        until(&mut live, &ctx, |live| live.at > -2.4);
        live.pause();
        let stood = live.at;
        assert_eq!((&live.state, last(&told)["at"].as_f64()), (&State::Paused, Some(stood)));
        live.run(live.at);
        assert_eq!(live.at, stood, "it goes on from there");
        // The rest of it at once.
        live.from = -0.02;
        until(&mut live, &ctx, |live| live.from == 0.0);
        assert!(live.at < 0.1, "the music begins at its start");
        until(&mut live, &ctx, |live| live.at > 0.2);
        assert_eq!(live.state, State::Playing);
        // Elsewhere there is none.
        live.run(4.0);
        assert_eq!(live.at, 4.0);
    }

    #[test]
    fn another_look_takes_over_while_the_song_goes_on() {
        let (mut live, told, ctx) = playing();
        let told_other = live.spare_for_test();
        live.follow(None, &wanted("saturn"), Moment::Drop, false);
        assert_eq!(last(&told_other), Value::Null, "not while a changed setting is on its way to its file");
        live.follow(None, &wanted("saturn"), Moment::Drop, true);
        let asked = last(&told_other);
        assert_eq!((&asked["item"]["look"], &asked["playing"], asked.get("from")), (&json!("saturn"), &json!(true), None));
        assert!((asked["at"].as_f64().unwrap() - live.at).abs() < 0.001);
        live.tick(&ctx);
        assert_eq!((live.name.as_str(), &live.state), ("ocean", &State::Playing), "the first look goes on meanwhile");
        live.go_to(Moment::Groove);
        assert_eq!((last(&told)["at"].as_f64(), last(&told_other)["at"].as_f64()), (Some(4.0), Some(4.0)), "both hear of a jump");

        live.pretend_ready(2, 4.0);
        live.tick(&ctx);
        assert_eq!(live.name, "ocean", "its pictures are not ahead of the song yet");
        live.next.as_ref().unwrap().show.pretend(json!({"event": "frame", "turn": 2, "t": 4.5, "width": 32, "height": 18}));
        live.tick(&ctx);
        assert_eq!((live.name.as_str(), &live.state, live.next.is_none()), ("saturn", &State::Playing, true));
        assert!(live.back.is_some(), "one picture turns into the other");
        assert_eq!(last(&told), json!({"stop": true}));
        live.follow(None, &wanted("saturn"), Moment::Drop, true);
        assert_eq!((last(&told), last(&told_other)), (Value::Null, Value::Null));

        // Another one, and back to the one shown before it came.
        live.follow(None, &wanted("ocean"), Moment::Drop, true);
        assert_eq!(last(&told)["item"]["look"], "ocean", "by the engine that knows it");
        live.follow(None, &wanted("saturn"), Moment::Drop, true);
        assert_eq!((last(&told), live.next.is_none(), live.name.as_str()), (json!({"stop": true}), true, "saturn"));
    }

    #[test]
    fn a_new_size_is_asked_for_when_the_window_keeps_it() {
        let (mut live, _told, _ctx) = playing();
        let told_other = live.spare_for_test();
        let mut wide = wanted("ocean");
        wide.look.width = 1280;
        live.follow(None, &wide, Moment::Drop, true);
        assert_eq!(last(&told_other), Value::Null, "the window is still being sized");
        live.sized.1 -= SIZED;
        live.follow(None, &wide, Moment::Drop, true);
        assert_eq!(last(&told_other)["width"], 1280);
        assert_eq!([500.0, 590.0, 1000.0, 2000.0].map(width_for), [640, 960, 1280, 1280]);
    }

    #[test]
    fn what_ends_it() {
        // Another song.
        let (mut live, told, ctx) = playing();
        live.follow(None, &Wanted { title: "Other".into(), ..wanted("ocean") }, Moment::Drop, true);
        assert_eq!((&live.state, live.on(), live.front.is_none(), last(&told)), (&State::Off, false, true, json!({"stop": true})));

        // A look that cannot be drawn: it says why, until another one is chosen.
        let (mut live, _told, ctx2) = playing();
        let _told_other = live.spare_for_test();
        live.follow(None, &wanted("broken"), Moment::Drop, true);
        live.next.as_ref().unwrap().show.pretend(json!({"event": "error", "turn": 1, "message": "no such look"}));
        live.tick(&ctx2);
        live.follow(None, &wanted("broken"), Moment::Drop, true);
        assert_eq!(live.state, State::Failed("no such look".into()));
        live.follow(None, &wanted("ocean"), Moment::Drop, true);
        assert_eq!(live.state, State::Off);

        // A render: its place and its picture stay, and Play starts another engine.
        let (mut live, _told, _) = playing();
        live.let_go();
        live.follow(None, &wanted("ocean"), Moment::Drop, true);
        assert_eq!((&live.state, live.on(), live.front.is_some()), (&State::Paused, false, true));
        live.go_to(Moment::Groove);
        assert_eq!((&live.state, live.front.is_none()), (&State::Off, true), "a still picture of that moment");

        // Nothing played for a while: the engine and the song go.
        let (mut live, _told, _) = playing();
        live.pause();
        live.since -= IDLE;
        live.tick(&ctx);
        assert!(!live.on() && live.spare.is_none() && matches!(live.sound, Whole::None) && live.front.is_some());
    }
}
