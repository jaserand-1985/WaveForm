//! A logo of the owner's in glass (`[logo]` in the settings). A video opens with it in the dark, before the first sound: its
//! arm counts the song in, and as the music starts it is gone. Only a look with a circle in its middle keeps it: it goes
//! there from the opening and stays. In a video's last seconds it is large again, and a comet of light writes it.
//!
//! The picture is a PNG with a clear background. A .json of the same name beside it may tell of an arm that swings to the
//! song's beat, as a metronome's does (`Parts`). Without a picture nothing is drawn.

use std::fs;
use std::path::{Path, PathBuf};

use image::{Rgba, RgbaImage, imageops};
use serde::Deserialize;
use serde_json::Value;

use crate::config;

/// Clear room round the picture for its glow and its comet, as a share of its height.
const ROOM: f64 = 0.45;
/// How long the credit at a video's end takes, in seconds.
pub const CREDIT: f64 = 7.;
/// The beats from this many seconds before the song on are needed for the opening.
pub const AHEAD: f64 = 6.;
/// When in it the comet comes, and how long it flies.
const COMET: (f64, f64) = (0.9, 3.3);
/// The comet's way: a point every tenth of a second, across and down the picture as shares of its width and height. Round
/// what stands at the picture's left, over it, through the letters and round their end.
const WAY: [[f64; 2]; 34] = [
    [0.368, 0.541],
    [0.361, 0.600],
    [0.341, 0.695],
    [0.305, 0.777],
    [0.253, 0.843],
    [0.212, 0.850],
    [0.169, 0.828],
    [0.134, 0.784],
    [0.100, 0.703],
    [0.076, 0.614],
    [0.060, 0.511],
    [0.060, 0.386],
    [0.078, 0.275],
    [0.107, 0.187],
    [0.159, 0.091],
    [0.218, 0.039],
    [0.295, 0.032],
    [0.370, 0.076],
    [0.445, 0.179],
    [0.529, 0.319],
    [0.606, 0.415],
    [0.687, 0.408],
    [0.758, 0.238],
    [0.816, 0.084],
    [0.875, 0.002],
    [0.939, 0.010],
    [0.993, 0.113],
    [1.021, 0.290],
    [1.023, 0.504],
    [1.000, 0.688],
    [0.953, 0.799],
    [0.896, 0.836],
    [0.835, 0.821],
    [0.774, 0.784],
];
/// How finely the shader has that way.
pub const POINTS: usize = 100;

/// What the .json beside the picture may say. Places are in the picture's pixels.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Parts {
    /// How wide the bevel of the glass is.
    bevel: Option<f64>,
    arm: Option<ArmPart>,
    /// Streaks of light that flash where the arm turns back: centre, radius, and from which angle to which, in degrees
    /// from straight down, left of it below zero.
    arcs: Vec<[f64; 5]>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArmPart {
    /// The upright arm: a PNG in the same folder.
    picture: String,
    /// Where it turns, in the logo's picture and in its own.
    pivot: [f64; 2],
    hold: [f64; 2],
    /// Its pixels to one of the logo's.
    finer: f64,
    /// How far it swings to each side, in degrees.
    swing: f64,
}

/// A logo ready for the graphics card. Every picture holds what it holds for `width` x `height` with `room` round it.
pub struct Logo {
    /// The logo's own light, times how much of the pixel it covers, and that.
    pub plate: RgbaImage,
    /// Half as fine: which way the glass slopes (128 is flat), then the streaks at the arm's left and its right.
    pub slopes: RgbaImage,
    pub arm: Option<Arm>,
    /// The size of the letters' picture without its room, and that room, in pixels.
    pub size: [f64; 2],
    pub room: f64,
}

pub struct Arm {
    pub picture: RgbaImage,
    /// Where it turns: in `Logo::plate` and in its own picture.
    pub pivot: [f64; 2],
    pub hold: [f64; 2],
    pub finer: f64,
    pub swing: f64,
}

/// Where a picture named in the settings is: a relative path starts at WaveForm's folder.
pub fn place(root: &Path, named: &str) -> PathBuf {
    root.join(config::expand_tilde(named))
}

/// The picture the settings name, unless every place it is shown in is off.
pub fn wanted(root: &Path, cfg: &Value) -> Option<PathBuf> {
    let named = cfg["logo"]["picture"].as_str().filter(|p| !p.is_empty())?;
    (Signs::of(cfg) != Signs::default()).then(|| place(root, named))
}

/// Where in a video the logo is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Signs {
    /// Alone in the dark before the music.
    pub opening: bool,
    /// In the circle of the looks that have one, all song long.
    pub circle: bool,
    /// Large at the end.
    pub credits: bool,
}

impl Signs {
    fn of(cfg: &Value) -> Self {
        let on = |place: &str| cfg["logo"][place] != false;
        Self { opening: on("opening"), circle: on("circle"), credits: on("credits") }
    }
}

fn open(path: &Path) -> Result<RgbaImage, String> {
    let img = image::open(path).map_err(|e| format!("{}: {e}", path.file_name().unwrap_or_default().to_string_lossy()))?;
    let (w, h) = (img.width(), img.height());
    if w < 8 || h < 8 || w > 8192 || h > 8192 {
        return Err(format!("a logo of {w} x {h} pixels: 8 to 8192 each way"));
    }
    Ok(img.to_rgba8())
}

/// Light and cover multiplied, as the shader and its smaller copies need them.
fn premultiply(img: &mut RgbaImage) {
    for p in img.pixels_mut() {
        let a = u32::from(p[3]);
        for k in 0..3 {
            p[k] = ((u32::from(p[k]) * a + 127) / 255) as u8;
        }
    }
}

/// The logo's letters, light and cover multiplied, and what the file beside them says of its parts.
fn read(path: &Path) -> Result<(RgbaImage, Parts), String> {
    let mut picture = open(path)?;
    if picture.pixels().all(|p| p[3] > 250) {
        return Err("its picture has no clear background (a PNG with one is needed)".into());
    }
    let beside = path.with_extension("json");
    let parts = match fs::read_to_string(&beside) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| format!("{}: {e}", beside.file_name().unwrap_or_default().to_string_lossy()))?,
        Err(_) => Parts::default(),
    };
    premultiply(&mut picture);
    Ok((picture, parts))
}

/// The logo for a picture of it `wide` pixels wide, its arm upright, light and cover multiplied. Or why there can be none.
pub fn portrait(path: &Path, wide: u32) -> Result<RgbaImage, String> {
    let (picture, parts) = read(path)?;
    let sized = |img: &RgbaImage, k: f64| {
        let [w, h] = [img.width(), img.height()].map(|v| ((f64::from(v) * k).round() as u32).max(1));
        imageops::resize(img, w, h, imageops::FilterType::Triangle)
    };
    let k = f64::from(wide) / f64::from(picture.width());
    let mut whole = sized(&picture, k);
    if let Some(part) = parts.arm {
        let mut arm = open(&path.with_file_name(&part.picture))?;
        premultiply(&mut arm);
        let arm = sized(&arm, k / part.finer);
        let [left, top] = [0, 1].map(|c| (part.pivot[c] * k - part.hold[c] * k / part.finer).round() as i64);
        for (x, y, over) in arm.enumerate_pixels() {
            let Some(p) =
                u32::try_from(left + i64::from(x)).ok().zip(u32::try_from(top + i64::from(y)).ok()).and_then(|(x, y)| whole.get_pixel_mut_checked(x, y))
            else {
                continue;
            };
            let through = 255 - u32::from(over[3]);
            for c in 0..4 {
                p[c] = (u32::from(over[c]) + (u32::from(p[c]) * through + 127) / 255).min(255) as u8;
            }
        }
    }
    Ok(whole)
}

impl Logo {
    pub fn open(path: &Path) -> Result<Self, String> {
        let (picture, parts) = read(path)?;
        let (w, h) = picture.dimensions();
        // An even room, so the half as fine picture has whole pixels of it.
        let room = (f64::from(h) * ROOM / 2.).round() as u32 * 2;
        let mut plate = RgbaImage::new(w + 2 * room, h + 2 * room);
        imageops::replace(&mut plate, &picture, i64::from(room), i64::from(room));
        let slopes = slopes(&plate, parts.bevel.unwrap_or(0.024 * f64::from(h)), &parts.arcs, f64::from(room));
        let arm = match parts.arm {
            Some(part) => {
                let mut picture = open(&path.with_file_name(&part.picture))?;
                premultiply(&mut picture);
                let pivot = part.pivot.map(|v| v + f64::from(room));
                Some(Arm { picture, pivot, hold: part.hold, finer: part.finer, swing: part.swing.to_radians() })
            }
            None => None,
        };
        Ok(Self { plate, slopes, arm, size: [f64::from(w), f64::from(h)], room: f64::from(room) })
    }
}

/// Distance to the nearest pixel that is not covered, squared (Felzenszwalb and Huttenlocher), along one line.
fn nearest(line: &mut [f32], v: &mut Vec<usize>, z: &mut Vec<f32>) {
    let f = line.to_vec();
    v.clear();
    z.clear();
    for (q, &fq) in f.iter().enumerate() {
        if fq.is_infinite() {
            continue;
        }
        let meets = |p: usize| ((fq + (q * q) as f32) - (f[p] + (p * p) as f32)) / (2 * (q - p)) as f32;
        while let Some(&p) = v.last() {
            if meets(p) > z[v.len() - 1] {
                break;
            }
            v.pop();
            z.pop();
        }
        z.push(v.last().map_or(f32::NEG_INFINITY, |&p| meets(p)));
        v.push(q);
    }
    if v.is_empty() {
        return;
    }
    let mut k = 0;
    for (q, out) in line.iter_mut().enumerate() {
        while k + 1 < v.len() && z[k + 1] < q as f32 {
            k += 1;
        }
        let d = q as f32 - v[k] as f32;
        *out = d * d + f[v[k]];
    }
}

/// How the glass slopes, at half the size: down to its edges over `bevel` pixels, flat between them, as a cut letter does.
fn slopes(plate: &RgbaImage, bevel: f64, arcs: &[[f64; 5]], room: f64) -> RgbaImage {
    let (w, h) = (plate.width() as usize, plate.height() as usize);
    let mut deep: Vec<f32> = plate.pixels().map(|p| if p[3] > 127 { f32::INFINITY } else { 0. }).collect();
    let (mut v, mut z) = (Vec::new(), Vec::new());
    for row in deep.chunks_exact_mut(w) {
        nearest(row, &mut v, &mut z);
    }
    let mut column = vec![0.; h];
    for x in 0..w {
        for y in 0..h {
            column[y] = deep[y * w + x];
        }
        nearest(&mut column, &mut v, &mut z);
        for y in 0..h {
            deep[y * w + x] = column[y];
        }
    }
    let bevel = bevel.max(1.) as f32;
    // The height of the glass, whose fall is 1 on the bevel and 0 past it, turning over a third of its width.
    let height = |d2: f32| {
        let (d, turn) = (d2.sqrt() / bevel, 0.35);
        let past = ((d - (1. - turn)) / (2. * turn)).clamp(0., 1.);
        bevel * (d.min(1. - turn) + 2. * turn * (past - 0.5 * past * past))
    };
    let tall: Vec<f32> = deep.into_iter().map(height).collect();
    let at = |x: usize, y: usize| tall[y.min(h - 1) * w + x.min(w - 1)];
    RgbaImage::from_fn(w as u32 / 2, h as u32 / 2, |i, j| {
        let (x, y) = (2 * i as usize, 2 * j as usize);
        // Over three pixels each way: a cut has no steps.
        let fall = |a: [usize; 2], b: [usize; 2], along: [usize; 2]| {
            (0..4).map(|k| at(b[0] + k * along[0], b[1] + k * along[1]) - at(a[0] + k * along[0], a[1] + k * along[1])).sum::<f32>() / 12.
        };
        let (left, up) = (x.saturating_sub(1), y.saturating_sub(1));
        let across = fall([left, up], [left + 3, up], [0, 1]);
        let down = fall([left, up], [left, up + 3], [1, 0]);
        let byte = |v: f32| (v.clamp(-1., 1.) * 127. + 128.) as u8;
        let mut streaks = [0_f64; 2];
        for &[cx, cy, r, from, to] in arcs {
            let (dx, dy) = (x as f64 + 1. - room - cx, y as f64 + 1. - room - cy);
            let (off, angle) = (dx.hypot(dy) - r, dx.atan2(dy).to_degrees());
            let k = ((angle - from) / (to - from)).clamp(0., 1.);
            // Brightest in its middle, thin and fading at its ends.
            let strong = (std::f64::consts::PI * k).sin().powf(0.8);
            let light = strong * ((-(off / 2.2).powi(2)).exp() + 0.28 * (-(off / 9.).powi(2)).exp());
            let side = usize::from(from + to > 0.);
            streaks[side] = streaks[side].max(light);
        }
        let [l, r] = streaks.map(|v| (v.clamp(0., 1.) * 255. + 0.5) as u8);
        Rgba([byte(across), byte(down), l, r])
    })
}

/// What the video shows of the logo in one frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Now {
    /// 0: large, in the middle of the picture. 1: in the look's circle. Between them: on its way.
    pub home: f64,
    /// 0 to 1, over all else here.
    pub shows: f64,
    /// How much of its own light the glass gives: clear, and where it is lit.
    pub light: [f64; 2],
    /// Lit from the left as far as here, 0 to 1, and how wide the border is.
    pub fill: [f64; 2],
    /// How much of what is behind it the glass holds back, and its glow.
    pub holds: f64,
    pub glow: f64,
    /// Where the arm is, in radians right of upright, and the light where it turns back, left and right.
    pub angle: f64,
    pub turns: [f64; 2],
    /// The comet's head on its way (points of `way`), its light, and the seconds since the credit began (below zero: none).
    pub comet: [f64; 2],
    pub credit: f64,
    /// How dark and how soft the picture behind the credit is, and how much of the song's title shows under the logo.
    pub dims: f64,
    pub soft: f64,
    pub title: f64,
}

impl Now {
    /// Where the middle of the logo's picture is and how many of the video's pixels one of its own takes, for a logo of this
    /// `size`, in a frame of `wide` x `high` whose circle has its middle at x, y and this radius. All in pixels.
    pub fn place(&self, size: [f64; 2], [wide, high]: [f64; 2], [x, y, r]: [f64; 3]) -> ([f64; 2], f64) {
        let (large, small) = (LARGE * wide / size[0], (IN_CIRCLE * 2. * r / size[0]).max(1e-3));
        let k = self.home;
        ([mix(0.5 * wide, x, k), mix(MIDDLE * high, y, k)], (mix(large.ln(), small.ln(), k)).exp())
    }
}

fn smooth(from: f64, to: f64, x: f64) -> f64 {
    let t = ((x - from) / (to - from)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn mix(a: f64, b: f64, k: f64) -> f64 {
    a + (b - a) * k
}

/// What the logo's cyan, its violet and its green become in a look of these five colors (linear light, dark to bright): the
/// color of its lights, the one under it and the one of its dark. Each as light as white, as far as a screen can show it.
pub fn hues(palette: &[[f32; 3]; 5]) -> [[f64; 3]; 3] {
    let [_, dark, second, accent, hot] = palette.map(|c| c.map(|v| f64::from(v.clamp(0., 1.)).powf(1. / 2.2)));
    let between = |a: [f64; 3], b: [f64; 3], k: f64| -> [f64; 3] { std::array::from_fn(|c| mix(a[c], b[c], k)) };
    let top = |c: [f64; 3]| c.into_iter().fold(0., f64::max);
    let deep = |c: [f64; 3]| 1. - c.into_iter().fold(1., f64::min) / top(c).max(1e-6);
    // Lights that are nearly white take some of the color under them.
    let light = (0..=5).map(|k| between(between(accent, hot, 0.15), second, f64::from(k) * 0.2)).find(|c| deep(*c) > 0.5).unwrap_or(accent);
    [light, second, dark].map(|c| {
        let bright = (0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]).max(top(c) / 1.9);
        if bright > 0.02 { c.map(|v| v / bright) } else { [1.; 3] }
    })
}

/// The comet's way on a picture of `size`, `POINTS` places from its start to its end, evenly in time.
pub fn way(size: [f64; 2]) -> [[f32; 2]; POINTS] {
    std::array::from_fn(|i| {
        let at = i as f64 / (POINTS - 1) as f64 * (WAY.len() - 1) as f64;
        let k = (at as usize).min(WAY.len() - 2);
        let t = at - k as f64;
        let point = |j: isize| WAY[(k as isize + j).clamp(0, WAY.len() as isize - 1) as usize];
        // Catmull and Rom's curve through the points.
        std::array::from_fn(|c| {
            let [a, b, d, e] = [-1, 0, 1, 2].map(|j| point(j)[c]);
            let v = b + 0.5 * t * (d - a + t * (2. * a - 5. * b + 4. * d - e + t * (3. * (b - d) + e - a)));
            (v * size[c]) as f32
        })
    })
}

/// The logo's width: large, as a share of the picture's, and as a share of the circle it is in. And where its middle is when it
/// is large, as a share of the picture's height.
const LARGE: f64 = 0.52;
const IN_CIRCLE: f64 = 0.86;
const MIDDLE: f64 = 0.455;
/// The video begins at least this long before the music, a little before a beat of the arm.
const BEFORE: f64 = 2.7;
/// Seconds before the music in which the last letters are lit, in which it begins to go, and how long the way to a circle is.
const LIT: f64 = 0.95;
const GOES: f64 = 0.75;
const WAY_HOME: f64 = 1.9;

/// One song with a logo: what it does all video long.
pub struct Show {
    duration: f64,
    swing: f64,
    beats: Vec<f64>,
    /// Seconds of the video before the music.
    pub lead: f64,
    pub signs: Signs,
}

impl Show {
    /// `beats`: `BeatMap::swings`, from `AHEAD` seconds before the song.
    pub fn new(cfg: &Value, logo: &Logo, duration: f64, beats: Vec<f64>) -> Self {
        let signs = Signs::of(cfg);
        // A little before the last beat that is early enough.
        let first = beats.iter().rposition(|&b| b <= -BEFORE);
        let lead = first.filter(|_| signs.opening).map_or(0., |k| 0.35 * (beats[k + 1] - beats[k]) - beats[k]);
        Self { duration, swing: logo.arm.as_ref().map_or(0., |arm| arm.swing), beats, lead, signs }
    }

    /// Where the arm is: at one side on a beat, at the other on the next. And how fresh the light is where it last turned.
    fn arm(&self, t: f64) -> (f64, [f64; 2]) {
        let next = self.beats.partition_point(|&b| b <= t);
        let (Some(k), Some(&to)) = (next.checked_sub(1), self.beats.get(next)) else { return (0., [0.; 2]) };
        let from = self.beats[k];
        let along = (t - from) / (to - from).max(1e-3);
        let side = if k % 2 == 0 { 1. } else { -1. };
        let fresh = (-(t - from) / 0.16).exp();
        let turns = if k % 2 == 0 { [0., fresh] } else { [fresh, 0.] };
        (self.swing * side * (std::f64::consts::PI * along).cos(), turns)
    }

    /// At `t` seconds into the song, below zero before it. `circle`: how much of a look with a circle is on screen, 0 to 1.
    pub fn at(&self, t: f64, circle: f64) -> Option<Now> {
        let circle = if self.signs.circle { circle } else { 0. };
        let (angle, turns) = self.arm(t);
        // A short song's credit is shorter, and takes no more than a third of it.
        let long = CREDIT.min(self.duration / 3.);
        let into = t - (self.duration - long);
        if self.signs.credits && into > 0. {
            return Some(self.credit(into * CREDIT / long, circle, angle, turns));
        }
        let opens = self.lead > 0. && t < WAY_HOME - GOES;
        if !opens {
            // Without an opening it comes with the picture.
            let shows = circle * if self.lead > 0. { 1. } else { smooth(0.2, 1.6, t) };
            return (shows > 0.).then(|| Now { home: 1., shows, angle, turns: turns.map(|v| 0.5 * v), ..Self::IN_CIRCLE });
        }
        // Every beat of the count lights some more of the letters.
        let count: Vec<f64> = self.beats.iter().copied().filter(|b| *b > -self.lead && *b < -LIT).collect();
        let lit = count.iter().map(|&b| smooth(b, b + 0.34, t)).sum::<f64>() / count.len().max(1) as f64;
        let home = if circle > 0. { smooth(-GOES, WAY_HOME - GOES, t) } else { 0. };
        // Where there is no circle to go to, it is gone when the music starts.
        let goes = 1. - smooth(-GOES, 0.05, t);
        let shows = smooth(-self.lead, 0.9 - self.lead, t) * mix(goes, 1., circle);
        let still = Self::IN_CIRCLE;
        (shows > 0.).then(|| Now {
            home,
            shows,
            light: [mix(0.30, still.light[0], home), mix(1., still.light[1], home)],
            fill: [mix(-0.12, 1.12, lit), 0.05],
            holds: mix(0.5, still.holds, home),
            glow: mix(0.45, still.glow, home),
            angle,
            turns: turns.map(|v| v * mix(1., 0.5, home)),
            credit: -1.,
            ..Now::default()
        })
    }

    /// As it stands in a circle.
    const IN_CIRCLE: Now = Now {
        home: 1.,
        shows: 1.,
        light: [0.80, 0.80],
        fill: [1.12, 0.05],
        holds: 0.35,
        glow: 0.28,
        angle: 0.,
        turns: [0.; 2],
        comet: [0.; 2],
        credit: -1.,
        dims: 0.,
        soft: 0.,
        title: 0.,
    };

    /// `t` seconds into the credit.
    fn credit(&self, t: f64, circle: f64, angle: f64, turns: [f64; 2]) -> Now {
        let along = (t - COMET.0) / COMET.1;
        let points = (POINTS - 1) as f64;
        // The light stays where the comet has been: from its turn round the first letters on it goes to the right.
        let turned = 11. / (WAY.len() - 1) as f64;
        let head = along.clamp(turned, 1.) * (WAY.len() - 1) as f64;
        let k = (head as usize).min(WAY.len() - 2);
        let across = mix(WAY[k][0], WAY[k + 1][0], head - k as f64);
        let far = WAY[..=k].iter().map(|p| p[0]).skip(11).fold(across, f64::max);
        let fill = if along <= turned { -0.2 + 0.2 * smooth(turned - 0.18, turned, along) } else { far + 0.02 };
        let leaves = smooth(CREDIT - 0.05, CREDIT - 0.8, t);
        // It comes out of the circle it was in, its letters going clear on the way, or out of nothing.
        let home = if circle > 0. { 1. - smooth(0., 1.5, t) } else { 0. };
        let still = Self::IN_CIRCLE;
        Now {
            home,
            shows: mix(smooth(0.1, 1.3, t), 1., circle) * leaves,
            light: [mix(0.34, still.light[0], home), 1.],
            fill: [fill + 0.2 * smooth(0.98, 1.1, along), 0.09],
            holds: mix(0.5, still.holds, home),
            glow: mix(0.5, still.glow, home),
            angle,
            turns: turns.map(|v| v * mix(smooth(0.9, 1.6, t), 0.5, home)),
            comet: [along * points, smooth(0., 0.07, along) * (1. - smooth(0.84, 1., along))],
            credit: t,
            dims: 0.66 * smooth(0., 1.6, t),
            soft: smooth(0., 1.8, t),
            title: smooth(3.0, 4.2, t) * leaves,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Two bars with a clear gap between them.
    fn picture() -> RgbaImage {
        RgbaImage::from_fn(400, 100, |x, y| {
            if (20..80).contains(&y) && (20..380).contains(&x) && !(180..220).contains(&x) { Rgba([200, 220, 240, 255]) } else { Rgba([0; 4]) }
        })
    }

    /// A logo's files, in a folder of the test's own.
    fn files(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("waveform-logo-{}-{:?}-{name}", std::process::id(), std::thread::current().id()));
        fs::create_dir_all(&dir).unwrap();
        picture().save(dir.join("mark.png")).unwrap();
        RgbaImage::from_pixel(8, 40, Rgba([255; 4])).save(dir.join("arm.png")).unwrap();
        let parts = json!({ "arm": { "picture": "arm.png", "pivot": [50, 70], "hold": [4, 38], "finer": 2, "swing": 24 }, "arcs": [[50, 20, 40, -70, -5]] });
        fs::write(dir.join("mark.json"), parts.to_string()).unwrap();
        dir
    }

    fn logo() -> Logo {
        let dir = files("logo");
        let logo = Logo::open(&dir.join("mark.png")).unwrap();
        fs::remove_dir_all(&dir).unwrap();
        logo
    }

    /// 200 s of 120 beats a minute.
    fn show(set: Value) -> Show {
        Show::new(&json!({ "logo": set }), &logo(), 200., (-12..420).map(|k| f64::from(k) * 0.5).collect())
    }

    #[test]
    fn a_picture_is_read_with_its_parts() {
        let logo = logo();
        assert_eq!((logo.size, logo.room), ([400., 100.], 46.));
        assert_eq!((logo.plate.dimensions(), logo.slopes.dimensions()), ((492, 192), (246, 96)));
        assert_eq!(logo.arm.as_ref().unwrap().pivot, [96., 116.]);
        let (across, down) = ((46 + 100) / 2, (46 + 50) / 2);
        let slope = |x: u32, y: u32| logo.slopes.get_pixel(x, y).0;
        // Flat in the middle of a bar and outside it, up from the left and top edges, down to the others.
        assert_eq!([slope(across, down)[0], slope(across, down)[1], slope(2, 2)[0]], [128; 3]);
        let edges = [slope(33, down)[0], slope(112, down)[0], slope(across, 33)[1], slope(across, 62)[1]];
        assert!(edges[0] > 200 && edges[1] < 60 && edges[2] > 200 && edges[3] < 60, "{edges:?}");
        // The streak is on the left, 40 pixels from its middle.
        assert!((0..96).flat_map(|y| (0..246).map(move |x| (x, y))).any(|(x, y)| slope(x, y)[2] > 150));
        assert!((0..96).flat_map(|y| (0..246).map(move |x| (x, y))).all(|(x, y)| slope(x, y)[3] == 0));
    }

    #[test]
    fn its_portrait_has_the_arm_upright() {
        let dir = files("portrait");
        let shown = portrait(&dir.join("mark.png"), 200).unwrap();
        assert_eq!(shown.dimensions(), (200, 50));
        // Half as large as the picture: the bars from 10 to 90 and from 110 to 190, the arm (8 x 40, twice as fine) up from 25, 35.
        assert_eq!([shown.get_pixel(60, 25).0, shown.get_pixel(100, 25).0], [[200, 220, 240, 255], [0; 4]]);
        assert!(shown.get_pixel(25, 30).0 == [255; 4] && shown.get_pixel(25, 38).0 != [255; 4]);
        RgbaImage::from_pixel(40, 40, Rgba([9, 9, 9, 255])).save(dir.join("full.png")).unwrap();
        assert!(portrait(&dir.join("full.png"), 200).unwrap_err().contains("clear background"));
        assert!(portrait(&dir.join("none.png"), 200).unwrap_err().contains("none.png"));
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn it_opens_the_video_and_is_gone_when_the_music_starts() {
        let show = show(json!({}));
        // It begins a little before a beat.
        assert!((show.lead - 3.175).abs() < 1e-9, "{}", show.lead);
        let at = |t: f64| show.at(t, 0.);
        assert!(at(-show.lead).is_none() && at(-2.).unwrap().shows == 1. && at(0.06).is_none() && at(100.).is_none());
        // Each beat lights more of it, and all of it is lit before it goes.
        let lit: Vec<f64> = (0..30).map(|k| at(-show.lead + 0.01 + 0.1 * f64::from(k)).unwrap().fill[0]).collect();
        assert!(lit.windows(2).all(|w| w[1] >= w[0]) && lit[0] < 0. && at(-GOES).unwrap().fill[0] > 1.05, "{lit:?}");
        // Left out, the music starts with the video.
        assert_eq!(super::tests::show(json!({ "opening": false })).lead, 0.);
    }

    #[test]
    fn a_circle_keeps_it_from_the_opening_to_the_credit() {
        let show = show(json!({}));
        let frame = [2560., 1440.];
        let circle = [1280., 600., 260.];
        let place = |t: f64| show.at(t, 1.).unwrap().place([400., 100.], frame, circle);
        // Large in the middle, then in the circle for the whole song, and large again.
        assert_eq!(place(-1.).0, [1280., 0.455 * 1440.]);
        for t in [1.2, 60., 193.] {
            let ([x, y], scale) = place(t);
            assert!((x - 1280.).abs() < 1e-6 && (y - 600.).abs() < 1e-6 && (scale * 400. - 0.86 * 520.).abs() < 1e-6);
            assert_eq!(show.at(t, 1.).unwrap().shows, 1.);
        }
        assert!((place(196.).1 * 400. - 0.52 * 2560.).abs() < 1e-6);
        // On its way it never jumps.
        for from in [-1., 192.9] {
            let scales: Vec<f64> = (0..200).map(|k| place(from + f64::from(k) / 60.).1).collect();
            assert!(scales.windows(2).all(|w| (w[1] / w[0]).ln().abs() < 0.03));
        }
        // Half of such a look on screen is half of the logo. Left out of circles it is nowhere then.
        assert_eq!(show.at(60., 0.5).unwrap().shows, 0.5);
        assert!(super::tests::show(json!({ "circle": false })).at(60., 1.).is_none());
    }

    #[test]
    fn the_comet_writes_it_at_the_end() {
        let show = show(json!({}));
        let credit = |t: f64| show.at(193. + t, 0.).unwrap();
        assert!(credit(0.05).shows == 0. && credit(2.).shows == 1. && credit(6.97).shows < 0.02);
        assert!(credit(1.).fill[0] < 0. && credit(3.).fill[0] < credit(3.4).fill[0] && credit(5.).fill[0] > 1.);
        assert!(credit(2.).comet[1] == 1. && credit(5.).comet[1] == 0. && credit(5.).title == 1.);
        let mut filled = -1.;
        for i in 1..700 {
            let now = credit(f64::from(i) / 100.);
            assert!(now.fill[0] >= filled, "the light runs back at {i}");
            filled = now.fill[0];
        }
        assert!(super::tests::show(json!({ "credits": false })).at(199., 0.).is_none());
    }

    #[test]
    fn with_every_place_left_out_no_picture_is_read() {
        let root = Path::new("/somewhere");
        assert_eq!(wanted(root, &json!({ "logo": { "picture": "" } })), None);
        assert_eq!(wanted(root, &json!({ "logo": { "picture": "a.png", "opening": false, "circle": false, "credits": false } })), None);
        assert_eq!(wanted(root, &json!({ "logo": { "picture": "private/a.png", "circle": false } })), Some(root.join("private/a.png")));
    }

    #[test]
    fn the_arm_is_at_a_side_on_every_beat() {
        let show = show(json!({}));
        let swing = 24_f64.to_radians();
        for (t, side) in [(50., 1.), (50.5, -1.), (51., 1.), (-2., 1.)] {
            let (angle, turns) = show.arm(t);
            assert!((angle - side * swing).abs() < 1e-9, "{t}: {angle}");
            assert_eq!(turns, if side > 0. { [0., 1.] } else { [1., 0.] });
        }
        assert!(show.arm(50.25).0.abs() < 1e-9);
    }

    #[test]
    fn the_comet_goes_round_and_through() {
        let points = way([1., 1.]);
        assert_eq!(points[0], WAY[0].map(|v| v as f32));
        assert_eq!(points[POINTS - 1], WAY[WAY.len() - 1].map(|v| v as f32));
        let far = points.windows(2).map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1])).fold(0., f32::max);
        assert!(far < 0.09, "it jumps {far}");
    }

    #[test]
    fn it_takes_a_looks_colors_as_light_as_white() {
        let linear = |c: [f32; 3]| c.map(|v| v.powf(2.2));
        let fire = [[0.04, 0.07, 0.09], [0.17, 0.26, 0.34], [1., 0.35, 0.10], [1., 0.69, 0.18], [1., 0.94, 0.77]].map(linear);
        let light = |c: [f64; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
        let [gold, ember, slate] = hues(&fire);
        assert!((light(gold) - 1.).abs() < 1e-6 && gold[0] > gold[1] && gold[1] > gold[2]);
        assert!(ember[0] > 1.8 && ember[0] < 1.91 && ember[2] < 0.3 && slate[2] > slate[0]);
        // A look of greys has none, and one of nearly white lights takes the color under them.
        assert!(hues(&[[0.2; 3]; 5]).iter().flatten().all(|v| (v - 1.).abs() < 1e-6));
        let [pale, ..] = hues(&[[0.; 3], [0.1; 3], linear([1., 0.2, 0.1]), linear([1., 0.9, 0.88]), [1.; 3]]);
        assert!(1. - pale[2] / pale[0] > 0.5);
    }

    #[test]
    fn a_picture_without_a_clear_background_is_refused() {
        let file = std::env::temp_dir().join(format!("waveform-solid-{}.png", std::process::id()));
        RgbaImage::from_pixel(40, 20, Rgba([9, 9, 9, 255])).save(&file).unwrap();
        let why = Logo::open(&file).err().unwrap();
        fs::remove_file(&file).unwrap();
        assert!(why.contains("no clear background"), "{why}");
    }
}
