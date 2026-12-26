//! A song's own colours (user.json `colors`, the Colours sheet) and the arithmetic the engine does with them
//! (`stviz/cover.py`: `tuning`, `tune`, `_fit_hex`), step for step, so a swatch here is the colour the video gets
//! before the engine has drawn a picture with it.

use eframe::egui::Color32;
use serde_json::{Map, Value, json};

/// The Oklab lightness of the five stops the looks were tested with (`cover._LC`), background to hot accent.
pub const HOUSE_L: [f64; 5] = [0.09, 0.37, 0.70, 0.82, 0.95];
/// What the five stops are called in the sheet.
pub const STOP_NAMES: [&str; 5] = ["Background", "Shadows", "Main", "Second", "Highlight"];

/// How the picture reacts (Settings, and a song's own in its Colors sheet): the key in the settings and in
/// `stviz.cover.tuning`'s "react", its name, and what it does.
pub const REACTIONS: [(&str, &str, &str); 3] = [
    ("camera", "Camera movement", "The zoom on kicks and on a drop."),
    ("kick_light", "Kick brightness", "How much brighter a kick makes the picture."),
    ("flash", "Drop flash", "The flash, bloom and color fringe when a drop lands."),
];

/// A song's own colours, as `stviz.cover.tuning` keeps them. The default changes nothing (the look's own colours).
#[derive(Clone, Debug, PartialEq)]
pub struct Own {
    /// "cover", "emblem" or a palette's name: the colours to start from, in place of the look's.
    pub from: Option<String>,
    /// Degrees round the hue circle, -180..180.
    pub hue: f64,
    /// Chroma times this, 0..2.
    pub vivid: f64,
    /// Colours picked by hand ("#rrggbb"), each used as it is.
    pub stops: [Option<String>; 5],
    /// What the Default looks have in their middle for this song, in place of Settings' badge: "cover", "waveform" or a
    /// picture's path. None: Settings'.
    pub badge: Option<String>,
    /// The badge's printed equalizer plays this song's music in the Default looks (only a badge with the bars: the
    /// engine's cover.has_equalizer). Off unless turned on here: the layout is one badge's.
    pub equalizer: bool,
    /// How this song's picture reacts, in REACTIONS' order, 0..2 each, in place of Settings'. None: Settings'.
    pub react: [Option<f64>; 3],
    /// How much of the cover the looks that spread it behind them show, 0..1: 0 it fills the frame (its top and bottom
    /// cut, as the looks were made), 1 the whole cover, dark at its sides.
    pub fit: f64,
    /// The look's own vignette times this, 0..2.
    pub vignette: f64,
    /// The light of the cover in the looks that spread it behind them, times this, 0..2: 0 dark, 1 as the look has it.
    pub brightness: f64,
}

impl Default for Own {
    fn default() -> Own {
        Own {
            from: None,
            hue: 0.0,
            vivid: 1.0,
            stops: Default::default(),
            badge: None,
            equalizer: false,
            react: [None; 3],
            fit: 0.0,
            vignette: 1.0,
            brightness: 1.0,
        }
    }
}

impl Own {
    /// From the settings' JSON; anything it does not understand is left at "no change".
    pub fn from_value(value: Option<&Value>) -> Own {
        let mut own = Own::default();
        let Some(map) = value.and_then(Value::as_object) else { return own };
        own.from = map.get("from").and_then(Value::as_str).map(str::to_string);
        own.hue = map.get("hue").and_then(Value::as_f64).unwrap_or(0.0).clamp(-180.0, 180.0);
        own.vivid = map.get("vivid").and_then(Value::as_f64).unwrap_or(1.0).clamp(0.0, 2.0);
        own.badge = map.get("badge").and_then(Value::as_str).map(str::trim).filter(|b| !b.is_empty()).map(str::to_string);
        own.equalizer = map.get("equalizer").and_then(Value::as_bool).unwrap_or(false);
        own.fit = map.get("fit").and_then(Value::as_f64).unwrap_or(0.0).clamp(0.0, 1.0);
        own.vignette = map.get("vignette").and_then(Value::as_f64).unwrap_or(1.0).clamp(0.0, 2.0);
        own.brightness = map.get("brightness").and_then(Value::as_f64).unwrap_or(1.0).clamp(0.0, 2.0);
        if let Some(list) = map.get("stops").and_then(Value::as_array) {
            for (slot, v) in own.stops.iter_mut().zip(list) {
                *slot = v.as_str().filter(|s| parse_hex(s).is_some()).map(str::to_lowercase);
            }
        }
        if let Some(react) = map.get("react").and_then(Value::as_object) {
            for (slot, (key, ..)) in own.react.iter_mut().zip(REACTIONS) {
                *slot = react.get(key).and_then(Value::as_f64).map(|v| round2(v.clamp(0.0, 2.0)));
            }
        }
        own
    }

    /// The song has colours of its own (or its own badge): not only its own reactions, its badge's equalizer, or its
    /// cover's fit, vignette and brightness.
    pub fn recolors(&self) -> bool {
        Own { react: [None; 3], equalizer: false, fit: 0.0, vignette: 1.0, brightness: 1.0, ..self.clone() } != Own::default()
    }

    /// The song's cover fills the picture its own way or has its own brightness, or its vignette is its own.
    pub fn frames(&self) -> bool {
        round3(self.fit) != 0.0 || round3(self.vignette) != 1.0 || round3(self.brightness) != 1.0
    }

    /// As the engine keeps it (what `tuning` gives back): only what changes something, None when nothing does.
    pub fn to_value(&self) -> Option<Value> {
        let mut map = Map::new();
        if let Some(from) = &self.from {
            map.insert("from".into(), json!(from));
        }
        let hue = round3(self.hue);
        if hue != 0.0 {
            map.insert("hue".into(), json!(hue));
        }
        let vivid = round3(self.vivid);
        if vivid != 1.0 {
            map.insert("vivid".into(), json!(vivid));
        }
        if self.stops.iter().any(Option::is_some) {
            map.insert("stops".into(), json!(self.stops.iter().map(|s| s.as_ref().map(|s| s.to_lowercase())).collect::<Vec<_>>()));
        }
        if let Some(badge) = &self.badge {
            map.insert("badge".into(), json!(badge));
        }
        if self.equalizer {
            map.insert("equalizer".into(), json!(true));
        }
        let react: Map<String, Value> = REACTIONS.iter().zip(self.react).filter_map(|((key, ..), v)| Some((key.to_string(), json!(round2(v?))))).collect();
        if !react.is_empty() {
            map.insert("react".into(), Value::Object(react));
        }
        let fit = round3(self.fit);
        if fit != 0.0 {
            map.insert("fit".into(), json!(fit));
        }
        let vignette = round3(self.vignette);
        if vignette != 1.0 {
            map.insert("vignette".into(), json!(vignette));
        }
        let brightness = round3(self.brightness);
        if brightness != 1.0 {
            map.insert("brightness".into(), json!(brightness));
        }
        (!map.is_empty()).then_some(Value::Object(map))
    }

    /// These over a song's own (a set's, `sets::Set`): the colours it changes go as a whole, each other thing on its own.
    pub fn over(&self, song: &Own) -> Own {
        let base = Own::default();
        let colours = if (&self.from, self.hue, self.vivid, &self.stops) != (&base.from, base.hue, base.vivid, &base.stops) { self } else { song };
        let either = |mine: f64, theirs: f64, none: f64| if mine != none { mine } else { theirs };
        Own {
            from: colours.from.clone(),
            hue: colours.hue,
            vivid: colours.vivid,
            stops: colours.stops.clone(),
            badge: self.badge.clone().or_else(|| song.badge.clone()),
            equalizer: self.equalizer || song.equalizer,
            react: std::array::from_fn(|i| self.react[i].or(song.react[i])),
            fit: either(self.fit, song.fit, base.fit),
            vignette: either(self.vignette, song.vignette, base.vignette),
            brightness: either(self.brightness, song.brightness, base.brightness),
        }
    }

    /// The same colours always give the same words (a picture's key), however their JSON came.
    pub fn key(value: Option<&Value>) -> String {
        Own::from_value(value).to_value().map_or(String::new(), |v| v.to_string())
    }

    /// The five colours from `base` (the colours of `from`, or the look's own) after the turn, the vividness and the
    /// colours picked by hand: `stviz.cover.tune`.
    pub fn tune(&self, base: &[String]) -> Vec<String> {
        let turn = self.hue.to_radians();
        base.iter()
            .zip(self.stops.iter().chain(std::iter::repeat(&None)))
            .map(|(hex, mine)| match mine {
                Some(mine) => mine.to_lowercase(),
                None if turn == 0.0 && self.vivid == 1.0 => hex.to_lowercase(),
                None => {
                    let lab = hex_lab(hex);
                    fit_hex(lab[0], lab[1].hypot(lab[2]) * self.vivid, lab[2].atan2(lab[1]) + turn)
                }
            })
            .collect()
    }
}

fn round3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

/// As the engine keeps a reaction (`round(v, 2)`; the sliders move in steps of 5 %).
fn round2(x: f64) -> f64 {
    (x * 100.0).round() / 100.0
}

const M1: [[f64; 3]; 3] = [[0.4122214708, 0.5363325363, 0.0514459929], [0.2119034982, 0.6806995451, 0.1073969566], [0.0883024619, 0.2817188376, 0.6299787005]];
const M2: [[f64; 3]; 3] =
    [[0.2104542553, 0.7936177850, -0.0040720468], [1.9779984951, -2.4285922050, 0.4505937099], [0.0259040371, 0.7827717662, -0.8086757660]];

fn mul(m: &[[f64; 3]; 3], v: [f64; 3]) -> [f64; 3] {
    [0, 1, 2].map(|r| m[r][0] * v[0] + m[r][1] * v[1] + m[r][2] * v[2])
}

fn inverse(m: &[[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let c = |r: usize, k: usize| {
        let (r1, r2, k1, k2) = ((r + 1) % 3, (r + 2) % 3, (k + 1) % 3, (k + 2) % 3);
        m[r1][k1] * m[r2][k2] - m[r1][k2] * m[r2][k1]
    };
    let det = m[0][0] * c(0, 0) + m[0][1] * c(0, 1) + m[0][2] * c(0, 2);
    [0, 1, 2].map(|r| [0, 1, 2].map(|k| c(k, r) / det))
}

/// Linear rgb -> Oklab.
fn oklab(lin: [f64; 3]) -> [f64; 3] {
    mul(&M2, mul(&M1, lin).map(f64::cbrt))
}

/// Oklab -> linear rgb, not clipped.
fn linear(lab: [f64; 3]) -> [f64; 3] {
    mul(&inverse(&M1), mul(&inverse(&M2), lab).map(|x| x * x * x))
}

/// "#rrggbb" -> its three bytes.
pub fn parse_hex(hex: &str) -> Option<[u8; 3]> {
    let digits = hex.strip_prefix('#').filter(|d| d.len() == 6 && d.chars().all(|c| c.is_ascii_hexdigit()))?;
    let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// "#rrggbb" -> Oklab, read as the engine reads a palette (gamma 2.2).
fn hex_lab(hex: &str) -> [f64; 3] {
    let rgb = parse_hex(hex).unwrap_or_default();
    oklab(rgb.map(|v| (v as f64 / 255.0).powf(2.2)))
}

/// One colour from Oklab lightness, chroma and hue (radians), with 2 % less chroma at a time until it fits on screen
/// (within a hair: a colour at the screen's edge read back from "#rrggbb" is a rounding error past it).
fn fit_hex(light: f64, mut c: f64, hue: f64) -> String {
    let mut lin = [0.0; 3];
    for _ in 0..120 {
        lin = linear([light, c * hue.cos(), c * hue.sin()]);
        if lin.iter().all(|v| (-1e-4..=1.0 + 1e-4).contains(v)) {
            break;
        }
        c *= 0.98;
    }
    // Python's round(): halves to even.
    let bytes = lin.map(|v| (255.0 * v.clamp(0.0, 1.0).powf(1.0 / 2.2)).round_ties_even() as u8);
    format!("#{:02x}{:02x}{:02x}", bytes[0], bytes[1], bytes[2])
}

/// The Oklab lightness of a colour (0 black .. 1 white).
pub fn lightness(hex: &str) -> f64 {
    hex_lab(hex)[0]
}

pub fn color32(hex: &str) -> Color32 {
    let [r, g, b] = parse_hex(hex).unwrap_or_default();
    Color32::from_rgb(r, g, b)
}

pub fn hex_of(color: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", color.r(), color.g(), color.b())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The engine's own answer for this example (tests/api_test.py checks it there).
    #[test]
    fn the_swatches_are_the_colours_the_engine_makes() {
        let base: Vec<String> = ["#05061a", "#1b2f8f", "#19c8ff", "#8a4dff", "#ff4de1"].iter().map(|s| s.to_string()).collect();
        let own = Own { hue: 40.0, vivid: 1.5, stops: [None, None, None, Some("#123456".into()), None], ..Own::default() };
        assert_eq!(own.tune(&base), ["#0f0016", "#540b80", "#96b4fe", "#123456", "#ff6c7e"]);
        assert_eq!(Own::default().tune(&base), base, "no change keeps the colours as they are");
    }

    #[test]
    fn the_same_colours_have_the_same_key_however_they_came() {
        let engine = json!({"from": "ember", "hue": 30.0, "stops": [null, null, "#ff0000", null, null]});
        let here = Own { from: Some("ember".into()), hue: 30.0004, vivid: 1.0, stops: [None, None, Some("#FF0000".into()), None, None], ..Own::default() };
        assert_eq!(Own::key(Some(&engine)), Own::key(here.to_value().as_ref()));
        assert_eq!(Own::default().to_value(), None);
        assert_eq!(Own::key(Some(&json!({"hue": 0, "vivid": 1}))), "");
        assert_eq!(Own::from_value(Some(&json!({"badge": "cover"}))).to_value(), Some(json!({"badge": "cover"})), "the badge alone is kept");
    }

    /// A song's own reactions, as `stviz.cover.tuning` keeps them: each one set is kept (even at 100 %: Settings may
    /// say otherwise), one not set follows Settings, and they are no colours of its own.
    #[test]
    fn a_song_keeps_its_own_reactions_as_the_engine_does() {
        let engine = json!({"react": {"camera": 0.5, "flash": 0.0, "kick_light": 1.0}});
        let own = Own::from_value(Some(&engine));
        assert_eq!(own.react, [Some(0.5), Some(1.0), Some(0.0)]);
        assert_eq!(own.to_value(), Some(engine.clone()));
        assert!(!own.recolors(), "reactions alone are no colours of its own");
        let only_camera = Own { react: [Some(1.5000004), None, None], ..Own::default() };
        assert_eq!(only_camera.to_value(), Some(json!({"react": {"camera": 1.5}})));
        assert_eq!(Own::key(only_camera.to_value().as_ref()), Own::key(Some(&json!({"react": {"camera": 1.5}}))));
        assert_eq!(Own::from_value(Some(&json!({"react": {"camera": 9}}))).react[0], Some(2.0), "past the end: as far as it goes");
        assert!(Own { hue: 10.0, react: [Some(0.5), None, None], ..Own::default() }.recolors());
    }

    /// A song's own cover fit, vignette and cover brightness, as `stviz.cover.tuning` keeps them: only what changes
    /// something, and they are no colours of its own.
    #[test]
    fn a_song_keeps_its_own_fit_vignette_and_brightness_as_the_engine_does() {
        let engine = json!({"fit": 0.5, "vignette": 1.25, "brightness": 0.75});
        let own = Own::from_value(Some(&engine));
        assert_eq!((own.fit, own.vignette, own.brightness), (0.5, 1.25, 0.75));
        assert_eq!(own.to_value(), Some(engine));
        assert!(!own.recolors() && own.frames(), "the cover's fit alone is no colours of its own");
        let bright = Own::from_value(Some(&json!({"brightness": 1.5})));
        assert!(!bright.recolors() && bright.frames(), "nor is its brightness alone");
        assert_eq!(Own::key(Some(&json!({"fit": 0, "vignette": 1, "brightness": 1}))), "", "as the looks were made: nothing of its own");
        assert_eq!(
            Own::from_value(Some(&json!({"fit": 3, "vignette": -1, "brightness": 9}))).to_value(),
            Some(json!({"fit": 1.0, "vignette": 0.0, "brightness": 2.0}))
        );
    }
}
