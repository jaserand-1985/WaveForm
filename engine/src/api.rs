//! JSON-lines engine API (port of Phase 1 commands from `stviz/api.py`).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rayon::prelude::*;
use serde_json::{Map, Value, json};

use crate::config;
use crate::cover;
use crate::drops::{self, Mark};
use crate::drums;
use crate::encode;
use crate::footage::{self, Footage, Piece};
use crate::gpu;
use crate::listener;
use crate::live;
use crate::looks::{self, Look};
use crate::lyric_sheet;
use crate::lyrics;
use crate::pillow;
use crate::projection::Track;
use crate::run;
use crate::scenes;
use crate::score;
use crate::speech;
use crate::stage::{self, Song};
use crate::still;
use crate::story::Role;
use crate::video::clock;

pub const API: i64 = 1;
pub const RATE: i64 = 60;
pub const MB_PER_S: f64 = 4.5;

const KEPT_USER_KEYS: [&str; 7] = ["drops", "found_drops", "lyrics_off", "lyrics_styles", "lyrics_no_parens", "colors", "footage"];

fn render_x(quality: &str) -> f64 {
    match quality {
        "draft" => 0.35,
        "standard" => 1.0,
        "high" => 1.9,
        "4k" => 3.8,
        _ => 1.0,
    }
}

/// A request as it came: a JSON object, or nothing for an empty one.
pub fn request(text: &str) -> Result<Value, String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if text.trim().is_empty() {
        return Ok(json!({}));
    }
    match serde_json::from_str(text) {
        Ok(req @ Value::Object(_)) => Ok(req),
        Ok(_) => Err("the request must be a JSON object".into()),
        Err(e) => Err(format!("the request is not JSON: {e}")),
    }
}

/// Emit one UTF-8 JSON line to stdout and flush immediately.
pub fn say(obj: &Value) {
    let mut stdout = io::stdout().lock();
    let line = serde_json::to_string(obj).unwrap_or_else(|_| r#"{"event":"error","message":"serialization failed"}"#.to_string());
    let _ = stdout.write_all(line.as_bytes());
    let _ = stdout.write_all(b"\n");
    let _ = stdout.flush();
}

#[derive(Clone, Copy)]
enum SettingRule {
    Str,
    StrEnum(&'static [&'static str]),
    Bool,
    FloatRange(f64, f64),
    StrList,
    StrMap,
}

const SETTINGS_RULES: &[(&[&str], SettingRule)] = &[
    (&["songs_dir"], SettingRule::Str),
    (&["output_dir"], SettingRule::Str),
    (&["added_songs"], SettingRule::StrList),
    (&["video", "quality"], SettingRule::Str),
    (&["video", "encoder"], SettingRule::StrEnum(&["cpu", "gpu"])),
    (&["timing", "drops"], SettingRule::Bool),
    (&["timing", "real_drums"], SettingRule::Bool),
    (&["timing", "fade_in"], SettingRule::FloatRange(0.0, 10.0)),
    (&["timing", "fade_out"], SettingRule::FloatRange(0.0, 10.0)),
    (&["timing", "trim_silence"], SettingRule::Bool),
    (&["react", "camera"], SettingRule::FloatRange(0.0, 2.0)),
    (&["react", "kick_light"], SettingRule::FloatRange(0.0, 2.0)),
    (&["react", "flash"], SettingRule::FloatRange(0.0, 2.0)),
    (&["look", "default"], SettingRule::Str),
    (&["look", "emblem_colors"], SettingRule::StrEnum(&["cover", "emblem"])),
    (&["look", "badge"], SettingRule::Str),
    (&["look", "badge_recolor"], SettingRule::Bool),
    (&["look", "cover_recolor"], SettingRule::Bool),
    (&["look", "circle"], SettingRule::Bool),
    (&["look", "rings"], SettingRule::StrMap),
    (&["look", "lyrics"], SettingRule::Bool),
    (&["look", "lyrics_style"], SettingRule::StrEnum(&["karaoke", "highlight", "rise", "cinema"])),
    (&["look", "lyrics_room"], SettingRule::Bool),
    (&["look", "title_pairing"], SettingRule::Bool),
    (&["title", "show"], SettingRule::StrEnum(&["intro", "always", "off"])),
    (&["title", "artist"], SettingRule::Str),
    (&["logo", "picture"], SettingRule::Str),
    (&["logo", "opening"], SettingRule::Bool),
    (&["logo", "circle"], SettingRule::Bool),
    (&["logo", "credits"], SettingRule::Bool),
    (&["logo", "recolor"], SettingRule::Bool),
];

fn lookup_rule(path: &[String]) -> Option<SettingRule> {
    SETTINGS_RULES.iter().find(|(p, _)| p.len() == path.len() && p.iter().zip(path.iter()).all(|(a, b)| *a == b.as_str())).map(|(_, r)| *r)
}

fn is_rule_prefix(path: &[String]) -> bool {
    SETTINGS_RULES.iter().any(|(p, _)| p.len() > path.len() && p[..path.len()].iter().zip(path.iter()).all(|(a, b)| *a == b.as_str()))
}

fn insert_nested(root: &mut Map<String, Value>, path: &[String], val: Value) {
    let mut cur = root;
    for part in &path[..path.len() - 1] {
        let entry = cur.entry(part.clone()).or_insert_with(|| Value::Object(Map::new()));
        cur = entry.as_object_mut().expect("nested table");
    }
    cur.insert(path[path.len() - 1].clone(), val);
}

/// Validate and filter user-supplied settings (`api.clean`).
pub fn clean(given: &Value) -> Result<Value, String> {
    let mut out = Map::new();
    let mut path = Vec::new();
    fn walk(d: &Value, path: &mut Vec<String>, out: &mut Map<String, Value>) -> Result<(), String> {
        let Some(obj) = d.as_object() else {
            return Err(format!("\"{}\" must be a table", path.join(".")));
        };
        for (k, v) in obj {
            path.push(k.clone());
            if let Some(rule) = lookup_rule(path) {
                let dotted = path.join(".");
                let checked = match rule {
                    SettingRule::Str => v.as_str().map(|s| Value::String(s.to_string())).ok_or_else(|| format!("\"{dotted}\" must be text"))?,
                    SettingRule::StrEnum(allowed) => {
                        let s = v.as_str().ok_or_else(|| format!("\"{dotted}\" must be text"))?;
                        if !allowed.contains(&s) {
                            return Err(format!("\"{dotted}\" must be one of: {}", allowed.join(", ")));
                        }
                        Value::String(s.to_string())
                    }
                    SettingRule::Bool => v.as_bool().map(Value::Bool).ok_or_else(|| format!("\"{dotted}\" must be true or false"))?,
                    SettingRule::FloatRange(lo, hi) => {
                        let num = v.as_f64().ok_or_else(|| format!("\"{dotted}\" must be a number"))?;
                        if !(lo..=hi).contains(&num) {
                            return Err(format!("\"{dotted}\" must be between {lo:?} and {hi:?}"));
                        }
                        json!(num)
                    }
                    SettingRule::StrList => {
                        let arr = v.as_array().ok_or_else(|| format!("\"{dotted}\" must be a list of file paths"))?;
                        if !arr.iter().all(Value::is_string) {
                            return Err(format!("\"{dotted}\" must be a list of file paths"));
                        }
                        v.clone()
                    }
                    SettingRule::StrMap => {
                        let m = v.as_object().ok_or_else(|| format!("\"{dotted}\" must be a table of look: ring style"))?;
                        if !m.values().all(Value::is_string) {
                            return Err(format!("\"{dotted}\" must be a table of look: ring style"));
                        }
                        v.clone()
                    }
                };
                insert_nested(out, path, checked);
            } else if v.is_object() && is_rule_prefix(path) {
                walk(v, path, out)?;
            } else {
                return Err(format!("\"{}\" is not a setting a front end may change", path.join(".")));
            }
            path.pop();
        }
        Ok(())
    }
    walk(given, &mut path, &mut out)?;
    Ok(Value::Object(out))
}

fn extract_settings(cfg: &Value) -> Value {
    let mut out = Map::new();
    for (path, _) in SETTINGS_RULES {
        let mut src = cfg;
        let mut found = true;
        for part in *path {
            if let Some(next) = src.get(*part) {
                src = next;
            } else {
                found = false;
                break;
            }
        }
        if found {
            let owned: Vec<String> = path.iter().map(|s| (*s).to_string()).collect();
            insert_nested(&mut out, &owned, src.clone());
        }
    }
    Value::Object(out)
}

fn same_setting(k: &str, v: &Value, b: Option<&Value>) -> bool {
    let Some(bv) = b else { return false };
    if matches!(k, "songs_dir" | "output_dir")
        && let (Some(vs), Some(bs)) = (v.as_str(), bv.as_str())
    {
        return config::norm_case(&config::expand_tilde(vs)) == config::norm_case(&config::norm_path(Path::new(bs)));
    }
    v == bv
}

fn changed_settings(new: &Value, base: &Value, kept: Option<&Value>) -> Map<String, Value> {
    let kept_obj = kept.and_then(Value::as_object);
    let mut out = Map::new();
    let Some(new_obj) = new.as_object() else { return out };
    for (k, v) in new_obj {
        let b = base.get(k);
        if v.is_object() {
            let base_sub = b.filter(|x| x.is_object()).cloned().unwrap_or_else(|| Value::Object(Map::new()));
            let sub = changed_settings(v, &base_sub, kept_obj.and_then(|m| m.get(k)));
            if !sub.is_empty() {
                out.insert(k.clone(), Value::Object(sub));
            }
        } else {
            let kept_same = kept_obj.and_then(|m| m.get(k)).map(|kv| kv == v).unwrap_or(false);
            if !same_setting(k, v, b) || kept_same {
                out.insert(k.clone(), v.clone());
            }
        }
    }
    out
}

fn utc_stamp_compact() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO).as_secs() as i64;
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    let hh = sod / 3600;
    let mm = (sod % 3600) / 60;
    let ss = sod % 60;
    format!("{y:04}{m:02}{d:02}-{hh:02}{mm:02}{ss:02}")
}

/// Read `user.json`, backing up a damaged file (`api._user`).
pub(crate) fn read_user(root: &Path) -> Result<Map<String, Value>, String> {
    let path = root.join("user.json");
    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Map::new()),
        Err(e) => return Err(e.to_string()),
    };
    // A failure reading config.toml says nothing about the user's settings.
    let mut base = config::load(None, root, false)?;
    let parsed: Result<Map<String, Value>, String> = (|| {
        let val: Value = serde_json::from_str(text.strip_prefix('\u{feff}').unwrap_or(&text)).map_err(|e| e.to_string())?;
        config::merge(&mut base, &val)?;
        match val {
            Value::Object(obj) => Ok(obj),
            _ => Err("user.json must be a table".to_string()),
        }
    })();
    match parsed {
        Ok(obj) => Ok(obj),
        Err(_) => {
            let backup = path.with_file_name(format!("user.damaged-{}.json", utc_stamp_compact()));
            fs::rename(&path, &backup).map_err(|e| format!("Could not back up {}: {e}", path.display()))?;
            Ok(Map::new())
        }
    }
}

pub(crate) fn write_user(root: &Path, data: &Map<String, Value>) -> Result<(), String> {
    let text = looks::format_indented(&Value::Object(data.clone()), 1)?;
    config::write_atomic(&root.join("user.json"), text.as_bytes()).map_err(|e| e.to_string())
}

pub(crate) fn has_added(songs: &[PathBuf], songs_dir: Option<&Path>) -> bool {
    match songs_dir {
        None => true,
        Some(dir) => songs.iter().any(|s| s.parent() != Some(dir)),
    }
}

pub(crate) fn preflight(root: &Path, cfg: &Value, songs_dir: Option<&Path>, quality: &str, songs_elsewhere: bool) -> Vec<String> {
    let mut bad = Vec::new();
    for tool in ["ffmpeg", "ffprobe"] {
        if !encode::which(tool) {
            bad.push(format!("{tool} was not found. Install ffmpeg (for example: winget install Gyan.FFmpeg), then open a new window."));
        }
    }
    match songs_dir {
        None => {
            if !songs_elsewhere {
                bad.push("No songs folder is set. Set songs_dir in config.toml, or add songs in the app.".to_string());
            }
        }
        Some(dir) if !dir.is_dir() => {
            if !songs_elsewhere {
                bad.push(format!("The songs folder does not exist: {}\n   Set songs_dir in config.toml.", dir.display()));
            }
        }
        Some(dir) => {
            let out_raw = cfg.get("output_dir").and_then(Value::as_str).unwrap_or("output");
            if config::inside(&config::resolve_output_dir(root, out_raw), dir) {
                bad.push(
                    "The videos folder is the songs folder or inside it, and the songs folder is only read. Choose another videos folder (output_dir)."
                        .to_string(),
                );
            }
        }
    }
    let looks_file = looks::looks_path(root);
    if looks_file.is_file() {
        let check = fs::read_to_string(&looks_file)
            .map_err(|e| e.to_string())
            .and_then(|t| serde_json::from_str::<Value>(&t).map_err(|e| e.to_string()))
            .and_then(|v| if v.is_object() { Ok(()) } else { Err("it is not a table of looks".to_string()) });
        if let Err(e) = check {
            bad.push(format!("{} could not be read ({e}). It holds every song's look: fix it, or close what holds it.", looks_file.display()));
        }
    }
    let qualities = cfg.get("quality").and_then(Value::as_object);
    if qualities.map(|q| !q.contains_key(quality)).unwrap_or(true) {
        let names: Vec<&str> = qualities.map(|q| q.keys().map(String::as_str).collect()).unwrap_or_default();
        bad.push(format!("Unknown quality \"{quality}\". Choose one of: {}.", names.join(", ")));
    }
    let man = scenes::manifest(root);
    let pals = scenes::palette_hex(root).unwrap_or_default();
    let mut unknown = Vec::new();
    if let Some(arr) = cfg.get("look").and_then(|l| l.get("scenes")).and_then(Value::as_array) {
        for s in arr.iter().filter_map(Value::as_str) {
            if !man.contains_key(s) {
                unknown.push(s.to_string());
            }
        }
    }
    if let Some(arr) = cfg.get("look").and_then(|l| l.get("palettes")).and_then(Value::as_array) {
        for p in arr.iter().filter_map(Value::as_str) {
            if !pals.contains_key(p) {
                unknown.push(p.to_string());
            }
        }
    }
    if let Some(pins) = cfg.get("look").and_then(|l| l.get("pin")).and_then(Value::as_object) {
        for s in pins.values().filter_map(Value::as_str) {
            if !man.contains_key(s) {
                unknown.push(s.to_string());
            }
        }
    }
    for meta in man.values() {
        if let Err(e) = scenes::disc_spec(root, meta) {
            bad.push(format!("Scene meta: {e}"));
        }
    }
    if !unknown.is_empty() {
        bad.push(format!("config.toml [look] names scenes or palettes that do not exist: {}", unknown.join(", ")));
    }
    let emblem_colors = cfg.get("look").and_then(|l| l.get("emblem_colors")).and_then(Value::as_str).unwrap_or("cover");
    if !matches!(emblem_colors, "cover" | "emblem") {
        bad.push(format!("config.toml [look] emblem_colors must be \"cover\" or \"emblem\", not \"{emblem_colors}\""));
    }
    let pal_src = cfg.get("look").and_then(|l| l.get("palette_source")).and_then(Value::as_str).unwrap_or("cover");
    if !matches!(pal_src, "cover" | "random") {
        bad.push(format!("config.toml [look] palette_source must be \"cover\" or \"random\", not \"{pal_src}\""));
    }
    if let Err(e) = gpu::probe(root) {
        bad.push(format!(
            "Could not start OpenGL 3.3 on the graphics card. This happens over Remote Desktop or with a missing graphics driver.\n   Details: {e}"
        ));
    }
    bad
}

fn per_song_cache<T, F>(root: &Path, name: &str, songs: &[PathBuf], probe: F) -> HashMap<PathBuf, T>
where
    T: Clone + PartialEq + Send + Sync + serde::Serialize + for<'de> serde::Deserialize<'de>,
    F: Fn(&Path) -> T + Send + Sync,
{
    let path = root.join(".cache").join(name);
    let old: HashMap<String, T> = fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    let keys: Vec<(PathBuf, String)> = songs
        .iter()
        .map(|s| {
            let (size, mtime_s, _) = config::stat_key(s).unwrap_or((0, 0, 0));
            (s.clone(), format!("{}|{size}|{mtime_s}", s.display()))
        })
        .collect();
    let todo: Vec<(PathBuf, String)> = keys.iter().filter(|(_, k)| !old.contains_key(k)).cloned().collect();
    let threads = std::thread::available_parallelism().map(|n| n.get().clamp(1, 6)).unwrap_or(4);
    let found: HashMap<String, T> = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map(|pool| pool.install(|| todo.par_iter().map(|(s, k)| (k.clone(), probe(s))).collect()))
        .unwrap_or_else(|_| todo.iter().map(|(s, k)| (k.clone(), probe(s))).collect());
    let mut new_cache: HashMap<String, T> = HashMap::with_capacity(keys.len());
    let mut out = HashMap::with_capacity(keys.len());
    for (s, k) in keys {
        let val = found.get(&k).cloned().or_else(|| old.get(&k).cloned()).unwrap_or_else(|| probe(&s));
        new_cache.insert(k, val.clone());
        out.insert(s, val);
    }
    if new_cache != old
        && let Ok(text) = serde_json::to_string(&new_cache)
    {
        let _ = config::write_atomic(&path, text.as_bytes());
    }
    out
}

pub(crate) fn ms_of_str(raw: &str) -> Option<i64> {
    let f: f64 = raw.trim().parse().ok()?;
    if !f.is_finite() {
        return None;
    }
    Some((f * 1000.0).round_ties_even() as i64)
}

fn file_id(song: &Path) -> Option<String> {
    let (size, _, mtime_ns) = config::stat_key(song).ok()?;
    Some(format!("{size}:{mtime_ns}"))
}

pub(crate) type KeptTicks = BTreeMap<i64, (i64, i64, Option<i64>)>;

pub(crate) fn kept_ticks(song: &Path, cfg: &Value) -> Option<KeptTicks> {
    let title = config::stem_str(song);
    let drops_at = cfg.get("drops").and_then(|d| d.get(&title)).and_then(Value::as_array)?;
    if drops_at.is_empty() {
        return None;
    }
    let snap = cfg.get("found_drops").and_then(|f| f.get(&title)).and_then(Value::as_object)?;
    if snap.get("rate").and_then(Value::as_i64) != Some(RATE) {
        return None;
    }
    if snap.get("file").and_then(Value::as_str) != file_id(song).as_deref() {
        return None;
    }
    let mut listed = HashSet::new();
    for x in drops_at {
        if let Some((q, _)) = drops::entry(x) {
            listed.insert(q);
        }
    }
    let mut kept: BTreeMap<i64, (i64, i64, Option<i64>)> = BTreeMap::new();
    for e in snap.get("drops").and_then(Value::as_array)? {
        let Some(eo) = e.as_object() else { continue };
        let q = match eo.get("t") {
            Some(Value::Number(n)) => n.as_f64().map(|f| (f * 1000.0).round_ties_even() as i64),
            Some(Value::String(s)) => ms_of_str(s),
            _ => None,
        };
        let (Some(q), Some(tick), Some(end)) = (q, eo.get("tick").and_then(Value::as_i64), eo.get("end").and_then(Value::as_i64)) else {
            continue;
        };
        let nxt = match eo.get("next") {
            None | Some(Value::Null) => None,
            Some(v) => match v.as_i64() {
                Some(n) => Some(n),
                None => continue,
            },
        };
        let rounded_ms = ((tick as f64 * 1000.0) / RATE as f64).round_ties_even() as i64;
        if listed.contains(&q) && tick >= 0 && tick < end && rounded_ms == q {
            kept.insert(q, (tick, end, nxt));
        }
    }
    (!kept.is_empty()).then_some(kept)
}

fn kept_list(song: &Path, cfg: &Value) -> Option<Vec<Value>> {
    let kept = kept_ticks(song, cfg)?;
    Some(kept.into_iter().map(|(q, (tick, end, nxt))| json!({ "t": q as f64 / 1000.0, "tick": tick, "end": end, "next": nxt })).collect())
}

#[cfg(windows)]
pub(crate) fn free_bytes(out_dir: &Path) -> u64 {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let mut cur = Some(out_dir);
    let drive = loop {
        match cur {
            Some(p) if p.is_dir() => break Some(p),
            Some(p) => cur = p.parent(),
            None => break None,
        }
    };
    let Some(dir) = drive else { return 0 };
    let mut wide: Vec<u16> = dir.as_os_str().encode_wide().collect();
    wide.push(0);
    let mut avail: u64 = 0;
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut avail, std::ptr::null_mut(), std::ptr::null_mut()) };
    if ok != 0 { avail } else { 0 }
}

#[cfg(not(windows))]
pub(crate) fn free_bytes(_out_dir: &Path) -> u64 {
    0
}

pub fn checks(root: &Path) -> Vec<String> {
    let mut bad = scenes::check_scenes(root);
    let cfg = match config::load(None, root, false) {
        Ok(c) => c,
        Err(e) => {
            bad.push(e);
            return bad;
        }
    };
    let qualities = cfg.get("quality").and_then(Value::as_object);
    let cur_q = cfg.get("video").and_then(|v| v.get("quality")).and_then(Value::as_str).unwrap_or("");
    if qualities.map(|q| !q.contains_key(cur_q)).unwrap_or(true) {
        let names: Vec<&str> = qualities.map(|q| q.keys().map(String::as_str).collect()).unwrap_or_default();
        bad.push(format!("config.toml: [video] quality \"{cur_q}\" is not one of [quality]: {}", names.join(", ")));
    }
    let man = scenes::manifest(root);
    let default_look = cfg.get("look").and_then(|l| l.get("default")).and_then(Value::as_str).unwrap_or("emblem");
    if !looks::visuals(&man).iter().any(|v| v == default_look) {
        bad.push(format!("config.toml: [look] default \"{default_look}\" is not a visual"));
    }
    if let Some(qmap) = qualities {
        for (name, q) in qmap {
            let qp_ok = q.get("gpu_qp").and_then(Value::as_i64).map(|v| (0..=51).contains(&v)).unwrap_or(false);
            let sz_ok = q.get("gpu_size").and_then(Value::as_f64).map(|v| v > 0.0).unwrap_or(false);
            if !qp_ok || !sz_ok {
                bad.push(format!("config.toml: [quality.{name}] needs gpu_qp (0..51) and gpu_size (its videos' size against x264's)"));
            }
        }
    }
    bad
}

pub fn cmd_checks(root: &Path) -> i32 {
    let problems = checks(root);
    let ok = problems.is_empty();
    say(&json!({ "ok": ok, "problems": problems }));
    if ok { 0 } else { 1 }
}

pub fn cmd_info(root: &Path) -> Result<i32, String> {
    let cfg = config::load(None, root, true)?;
    let (songs_dir, out_dir, songs, done) = config::world(root, &cfg);
    let have_ffprobe = encode::which("ffprobe");
    let secs: HashMap<PathBuf, f64> = if !songs.is_empty() && have_ffprobe {
        per_song_cache(root, "durations.json", &songs, |s| (encode::duration(s) * 100.0).round_ties_even() / 100.0)
    } else {
        HashMap::new()
    };
    let tagged: HashMap<PathBuf, bool> =
        if !songs.is_empty() && have_ffprobe { per_song_cache(root, "lyric_tags.json", &songs, |s| lyrics::tag_text(s).is_some()) } else { HashMap::new() };
    let quality = cfg.get("video").and_then(|v| v.get("quality")).and_then(Value::as_str).unwrap_or("high");
    let mut problems = preflight(root, &cfg, songs_dir.as_deref(), quality, has_added(&songs, songs_dir.as_deref()));
    if problems.is_empty()
        && songs.is_empty()
        && let Some(dir) = &songs_dir
    {
        problems.push(format!("No songs in {}", dir.display()));
    }
    let man = scenes::manifest(root);
    let default = cfg.get("look").and_then(|l| l.get("default")).and_then(Value::as_str).unwrap_or("emblem");
    let kind_rank = |k: &str| match k {
        "default" => 0,
        "channel" => 1,
        "world" => 2,
        "pick" => 3,
        "legacy" => 4,
        _ => 5,
    };
    let mut visuals: Vec<Value> = looks::visuals(&man)
        .into_iter()
        .filter_map(|vid| {
            let m = man.get(&vid)?;
            let roles: Vec<&str> = m.get("roles").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
            let kind = if vid == default {
                "default"
            } else if roles.contains(&"optin") {
                "channel"
            } else if roles.contains(&"legacy") {
                "legacy"
            } else if roles.contains(&"main") {
                "world"
            } else {
                "pick"
            };
            let rings = scenes::disc_spec(root, m).map(|(_, r, _)| r).unwrap_or_default();
            Some(json!({
                "id": vid,
                "title": m.get("title").and_then(Value::as_str).unwrap_or(&vid),
                "kind": kind,
                "family": m.get("family").and_then(Value::as_str).unwrap_or(""),
                "rings": rings,
                "energy": m.get("energy").cloned().unwrap_or(json!(2)),
                "emblem": m.get("disc_art").and_then(Value::as_str) == Some("emblem"),
                "backdrop": m.get("backdrop").and_then(Value::as_bool).unwrap_or(false),
            }))
        })
        .collect();
    visuals.sort_by(|a, b| {
        let ka = kind_rank(a["kind"].as_str().unwrap_or(""));
        let kb = kind_rank(b["kind"].as_str().unwrap_or(""));
        ka.cmp(&kb).then_with(|| a["id"].as_str().cmp(&b["id"].as_str()))
    });

    let lyrics_off: HashSet<&str> = cfg.get("lyrics_off").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let mut rows = Vec::with_capacity(songs.len());
    for s in &songs {
        let title = config::stem_str(s);
        let is_done = done.contains_key(s);
        let out = done.get(s).cloned().unwrap_or_else(|| out_dir.join(format!("{title}.mp4")));
        let lk = looks::saved_look(root, &out).map(|l| {
            json!({
                "main": l.main,
                "drop": l.drop,
                "circle": l.circle,
                "palette": l.palette,
                "seed": l.seed,
                "parts": l.parts,
            })
        });
        let lrc = lyrics::path_for(root, &title);
        let stamp: i128 = if lrc.is_file() { config::stat_key(&lrc).map(|(_, _, ns)| ns).unwrap_or(0) } else { 0 };
        let mut checks_count = 0usize;
        let mut unmarked = false;
        if stamp != 0
            && let Ok(body) = lyrics::read_text_any(&lrc)
        {
            let gone = lyrics::outs_of(&body);
            checks_count = lyrics::checks_of(&body).keys().filter(|k| !gone.contains(k)).count();
            unmarked = lyrics::is_auto(&body) && lyrics::rules_of(&body).unwrap_or(0) < 3;
        }
        let lyrics_state = if stamp != 0 {
            Value::String("timed".to_string())
        } else if tagged.get(s).copied().unwrap_or(false) || lyrics::text_path(root, &title).is_file() {
            Value::String("written".to_string())
        } else {
            Value::Null
        };
        let added = songs_dir.as_deref().map(|d| s.parent() != Some(d)).unwrap_or(true);
        rows.push(json!({
            "title": title,
            "file": s.to_string_lossy(),
            "added": added,
            "done": is_done,
            "video": if is_done { Value::String(out.to_string_lossy().into_owned()) } else { Value::Null },
            "look": lk,
            "drops": cfg.get("drops").and_then(|d| d.get(&title)).cloned().unwrap_or(Value::Null),
            "kept": kept_list(s, &cfg),
            "seconds": secs.get(s).copied().unwrap_or(180.0),
            "lyrics": lyrics_state,
            "lyrics_stamp": stamp as i64,
            "lyrics_checks": checks_count,
            "lyrics_unmarked": unmarked,
            "lyrics_on": !lyrics_off.contains(title.as_str()),
            "lyrics_style": cfg.get("lyrics_styles").and_then(|m| m.get(&title)).cloned().unwrap_or(Value::Null),
            "colors": cfg.get("colors").and_then(|m| m.get(&title)).cloned().unwrap_or(Value::Null),
            "footage": footage::kept(&footage::of(&cfg, &title)),
        }));
    }

    let gpu = cfg.get("video").and_then(|v| v.get("encoder")).and_then(Value::as_str) == Some("gpu");
    let mut estimate = Map::new();
    if let Some(qmap) = cfg.get("quality").and_then(Value::as_object) {
        for (name, q) in qmap {
            let w = q.get("width").and_then(Value::as_f64).unwrap_or(1280.0);
            let h = q.get("height").and_then(Value::as_f64).unwrap_or(720.0);
            let fps = q.get("fps").and_then(Value::as_f64).unwrap_or(30.0);
            let gpu_size = if gpu { q.get("gpu_size").and_then(Value::as_f64).unwrap_or(1.0) } else { 1.0 };
            let scale = ((w * h * fps) / (2560.0 * 1440.0 * 60.0)).powf(0.6) * gpu_size;
            let mb = (MB_PER_S * scale * 1000.0).round_ties_even() / 1000.0;
            estimate.insert(name.clone(), json!({ "mb_per_s": mb, "render_x": render_x(name) }));
        }
    }
    let badge_path = cfg.get("look").and_then(|l| l.get("badge")).and_then(Value::as_str).unwrap_or("");
    let root_str = config::strip_verbatim(root).to_string_lossy().into_owned();
    let songs_dir_str = songs_dir.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let out_dir_str = out_dir.to_string_lossy().into_owned();
    say(&json!({
        "api": API,
        "root": root_str,
        "songs_dir": songs_dir_str,
        "output_dir": out_dir_str,
        "songs": rows,
        "visuals": visuals,
        "default": default,
        "quality": quality,
        "qualities": cfg.get("quality").cloned().unwrap_or(json!({})),
        "estimate": estimate,
        "settings": extract_settings(&cfg),
        "problems": problems,
        "free_bytes": free_bytes(&out_dir),
        "badge_has_equalizer": cover::has_equalizer(root, Some(badge_path)),
    }));
    Ok(0)
}

pub fn cmd_settings(root: &Path, given: &Value) -> Result<i32, String> {
    let base = config::load(None, root, false)?;
    let old_map = read_user(root)?;
    let old_val = Value::Object(old_map.clone());
    let cleaned = clean(given)?;
    let mut new_map = changed_settings(&cleaned, &extract_settings(&base), Some(&old_val));

    let man = scenes::manifest(root);
    let known_visuals = looks::visuals(&man);
    if let Some(video) = new_map.get_mut("video").and_then(Value::as_object_mut)
        && let Some(q) = video.get("quality").and_then(Value::as_str)
        && base.get("quality").and_then(Value::as_object).map(|qm| !qm.contains_key(q)).unwrap_or(true)
    {
        video.remove("quality");
    }
    if new_map.get("video").and_then(Value::as_object).map(Map::is_empty).unwrap_or(false) {
        new_map.remove("video");
    }
    if let Some(look) = new_map.get_mut("look").and_then(Value::as_object_mut)
        && let Some(def) = look.get("default").and_then(Value::as_str)
        && !known_visuals.iter().any(|v| v == def)
    {
        look.remove("default");
    }
    if new_map.get("look").and_then(Value::as_object).map(Map::is_empty).unwrap_or(false) {
        new_map.remove("look");
    }

    let new_val = Value::Object(new_map.clone());
    let merged = config::load(Some(&new_val), root, false)?;
    let songs_dir = merged.get("songs_dir").and_then(Value::as_str).unwrap_or("");
    let out_dir = merged.get("output_dir").and_then(Value::as_str).unwrap_or("output");
    if !songs_dir.is_empty() && config::inside(&config::resolve_output_dir(root, out_dir), Path::new(songs_dir)) {
        return Err("The videos folder cannot be the songs folder or inside it: the songs folder is only read.".to_string());
    }
    for kept in KEPT_USER_KEYS {
        if let Some(v) = old_map.get(kept) {
            let empty = v.as_object().map(Map::is_empty).unwrap_or(false) || v.as_array().map(Vec::is_empty).unwrap_or(false);
            if !empty {
                new_map.insert(kept.to_string(), v.clone());
            }
        }
    }
    write_user(root, &new_map)?;
    let saved_path = config::strip_verbatim(&root.join("user.json")).to_string_lossy().into_owned();
    let in_force = extract_settings(&config::load(None, root, true)?);
    say(&json!({ "saved": saved_path, "settings": in_force }));
    Ok(0)
}

pub fn cmd_covers(root: &Path, req: &Value) -> Result<i32, String> {
    let out_dir_s = req.get("out_dir").and_then(Value::as_str).ok_or_else(|| "missing: 'out_dir'".to_string())?;
    let size = req.get("size").and_then(Value::as_u64).unwrap_or(160).clamp(1, 2048) as u32;
    let dst = PathBuf::from(out_dir_s);
    fs::create_dir_all(&dst).map_err(|e| e.to_string())?;

    let cfg = config::load(None, root, true)?;
    let (_, _, songs, _) = config::world(root, &cfg);
    let threads = std::thread::available_parallelism().map(|n| n.get().clamp(1, 6)).unwrap_or(4);
    let make_one = |s: &PathBuf| -> Option<String> {
        let stem = config::stem_str(s);
        let out = dst.join(format!("{stem}.jpg"));
        let key = dst.join(format!("{stem}.key"));
        let (fsize, _, mtime_ns) = config::stat_key(s).ok()?;
        let stamp = format!("{}|{fsize}|{mtime_ns}|{size}", config::real_path(s).display());
        let cached = out.exists() && fs::read_to_string(&key).map(|k| k == stamp).unwrap_or(false);
        if !cached {
            let loaded = cover::load(root, s).ok()?;
            let sq = cover::square(&loaded);
            let small = cover::resize_bicubic(&sq, size);
            config::write_atomic(&out, &pillow::jpeg(&small, size, size, 88).ok()?).ok()?;
            config::write_atomic(&key, stamp.as_bytes()).ok()?;
        }
        Some(out.to_string_lossy().into_owned())
    };
    let results: Vec<Option<String>> = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map(|pool| pool.install(|| songs.par_iter().map(make_one).collect()))
        .unwrap_or_else(|_| songs.iter().map(make_one).collect());
    let mut count = 0usize;
    for (s, path) in songs.iter().zip(results) {
        if path.is_some() {
            count += 1;
        }
        say(&json!({ "title": config::stem_str(s), "path": path }));
    }
    say(&json!({ "event": "end", "count": count }));
    Ok(0)
}

pub(crate) fn find_song_path(root: &Path, title: &str) -> Result<PathBuf, String> {
    let cfg = config::load(None, root, true)?;
    let (_, _, songs, _) = config::world(root, &cfg);
    let target = title.to_lowercase();
    songs.into_iter().find(|s| config::stem_str(s).to_lowercase() == target).ok_or_else(|| format!("no song called \"{title}\""))
}

pub fn cmd_audio(root: &Path, req: &Value) -> Result<i32, String> {
    let song_title = req.get("song").and_then(Value::as_str).ok_or_else(|| "missing: 'song'".to_string())?;
    let out_s = req.get("out").and_then(Value::as_str).ok_or_else(|| "missing: 'out'".to_string())?;
    let song = find_song_path(root, song_title)?;
    let out = PathBuf::from(out_s);
    let start = req.get("start").and_then(Value::as_f64).unwrap_or(0.0);
    let seconds = req.get("seconds").and_then(Value::as_f64).unwrap_or(10.0);
    let (actual_start, actual_dur) = encode::cut_audio_wav(&song, start, seconds, &out)?;
    say(&json!({ "path": out.to_string_lossy(), "start": actual_start, "seconds": actual_dur }));
    Ok(0)
}

pub fn cmd_colors(root: &Path, req: &Value) -> Result<i32, String> {
    let song_title = req.get("song").and_then(Value::as_str).ok_or_else(|| "missing: 'song'".to_string())?;
    let song = find_song_path(root, song_title)?;
    let title = config::stem_str(&song);
    if let Some(obj) = req.as_object()
        && let Some(set_val) = obj.get("set")
    {
        let own = cover::tuning(root, Some(set_val))?;
        let mut user = read_user(root)?;
        let table = user.entry("colors".to_string()).or_insert_with(|| Value::Object(Map::new()));
        if let Some(tmap) = table.as_object_mut() {
            if let Some(o) = &own {
                tmap.insert(title, o.clone());
            } else {
                tmap.remove(&title);
            }
            if tmap.is_empty() {
                user.remove("colors");
            }
        }
        write_user(root, &user)?;
        let saved_path = config::strip_verbatim(&root.join("user.json")).to_string_lossy().into_owned();
        say(&json!({ "saved": saved_path, "colors": own }));
        return Ok(0);
    }
    let cfg = config::load(None, root, true)?;
    let art = cover::cover_art_cached(root, &song)?;
    let pals = scenes::palette_hex(root)?;
    let lightness: Vec<f64> = cover::LC.iter().map(|(l, _)| *l).collect();
    say(&json!({
        "title": title,
        "cover": cover::palette(&art),
        "emblem": cover::emblem_palette(),
        "palettes": pals,
        "colors": cfg.get("colors").and_then(|c| c.get(&title)).cloned().unwrap_or(Value::Null),
        "lightness": lightness,
    }));
    Ok(0)
}

/// The videos that are a song's picture in the look "Footage", and where they would leave a look without one: which they are,
/// or with "set" which they shall be. To judge them takes seconds and to write them down none, so the app does it in two steps: with
/// "check" they are judged and nothing is written, and with "checked" they are written and nothing is judged.
pub fn cmd_footage(root: &Path, req: &Value) -> Result<i32, String> {
    let asked = req.get("song").and_then(Value::as_str).ok_or("missing: 'song'")?;
    let song = find_song_path(root, asked)?;
    let title = config::stem_str(&song);
    let cfg = config::load(None, root, true)?;
    let before = footage::of(&cfg, &title);
    let pieces = req.get("set").map_or_else(|| Ok(before.clone()), footage_set)?;
    if req.get("set").is_some() && req["checked"] == true {
        keep_footage(root, &title, &pieces)?;
        say(&json!({ "title": title, "footage": footage::kept(&pieces) }));
        return Ok(0);
    }

    // The video's frames are where it is judged, and a draft has half as many.
    let quality = req.get("quality").and_then(Value::as_str).or(cfg["video"]["quality"].as_str()).unwrap_or("high");
    let fps = cfg["quality"][quality]["fps"].as_u64().ok_or_else(|| format!("no quality called \"{quality}\""))? as usize;
    let look = req.get("look").and_then(Value::as_str).map(|look| footage_look(root, &cfg, look, req)).transpose()?;
    let mut track = Track::decode(&song, cfg["timing"]["trim_silence"].as_bool().unwrap_or(true))?;
    track.hear_drums(root, &song, &cfg)?;
    let (film, on_screen) = footage_in(root, &cfg, (&song, &track), look.as_ref(), fps, &pieces)?;
    let (told, seconds) = (film.told(), on_screen.len() as f64 / fps as f64);
    if req.get("set").is_some() {
        // One that cannot be read is not taken, nor one that begins after the song. Those that the song has stay until they are taken
        // away, one by one, whatever became of their files and of the song.
        let has = |piece: &Piece| before.iter().any(|have| config::norm_case(&have.file) == config::norm_case(&piece.file));
        if let Some(why) = pieces.iter().zip(&told).filter(|(piece, _)| !has(piece)).find_map(|(_, one)| one["problem"].as_str()) {
            return Err(why.into());
        }
        let late = |piece: &&Piece| piece.frame(fps) >= on_screen.len() && !before.iter().any(|have| have.is(piece));
        if let Some(late) = pieces.iter().find(late) {
            let name = late.file.file_name().unwrap_or_default().to_string_lossy();
            return Err(format!("\"{name}\" would begin at {}, and the song ends at {}.", clock(late.at), clock(seconds)));
        }
        if req["check"] != true {
            keep_footage(root, &title, &pieces)?;
        }
    }
    let to_ms = |t: f64| (t * 1000.).round() / 1000.;
    let missing: Vec<_> = film.gaps(&on_screen).iter().map(|gap| [to_ms(gap.from), to_ms(gap.to)]).collect();
    say(&json!({
        "title": title, "footage": footage::kept(&pieces), "about": told.first().map(|one| &one["about"]), "pieces": told, "missing": missing, "fps": fps,
        // A song without footage has no problem yet.
        "problem": film.problem(&on_screen).filter(|_| !pieces.is_empty()),
    }));
    Ok(0)
}

/// Write down which videos are a song's footage.
fn keep_footage(root: &Path, title: &str, pieces: &[Piece]) -> Result<(), String> {
    let mut user = read_user(root)?;
    let table = user.entry("footage").or_insert_with(|| json!({})).as_object_mut().ok_or("footage must be a table")?;
    match footage::kept(pieces) {
        Value::Null => drop(table.remove(title)),
        kept => drop(table.insert(title.to_string(), kept)),
    }
    if table.is_empty() {
        user.remove("footage");
    }
    write_user(root, &user)
}

/// A song's footage in a video of `fps` frames a second, and for each of these whether the look shows it. Without a look all do.
pub(crate) fn footage_in(
    root: &Path,
    cfg: &Value,
    (song, track): (&Path, &Track),
    look: Option<&Look>,
    fps: usize,
    pieces: &[Piece],
) -> Result<(Footage, Vec<bool>), String> {
    let frames = track.analysis.project(&track.analysis.events(song, cfg)?, fps)?;
    let on_screen = look.map_or_else(|| vec![true; frames.n], |look| stage::shows_footage(root, cfg, look, &frames));
    Ok((Footage::open(root, pieces, (16, 16), fps, frames.n as f64 / fps as f64), on_screen))
}

/// The pieces that a request sets: a file that starts with the song, or a list of files and where they begin, or none.
fn footage_set(set: &Value) -> Result<Vec<Piece>, String> {
    let wrong = "\"set\" must be a file, a list of {\"file\", \"at\"} with the second of the song where each begins, or null";
    let file = |named: &Value| named.as_str().filter(|path| !path.is_empty()).map(|path| config::norm_path(Path::new(path))).ok_or(wrong);
    let mut pieces = match set {
        Value::Null => vec![],
        Value::Array(list) => {
            let at = |one: &Value| one["at"].as_f64().filter(|at| *at >= 0.).map(|at| (at * 1000.).round() / 1000.).ok_or(wrong);
            list.iter().map(|one| Ok(Piece { file: file(&one["file"])?, at: at(one)? })).collect::<Result<Vec<_>, &str>>()?
        }
        one => vec![Piece { file: file(one)?, at: 0. }],
    };
    pieces.sort_by(|a, b| a.at.total_cmp(&b.at));
    match pieces.windows(2).find(|two| two[0].at == two[1].at) {
        Some(two) => Err(format!("Two pieces would begin at {}.", clock(two[0].at))),
        None => Ok(pieces),
    }
}

/// The look that a request names as `still` does ("look", "drop_look", "parts"), as far as it says what is on screen when.
fn footage_look(root: &Path, cfg: &Value, look: &str, req: &Value) -> Result<Look, String> {
    let man = scenes::manifest(root);
    let main = looks::resolve(Some(look), cfg, &man)?.ok_or("\"look\" must name a look")?;
    let drop = match req.get("drop_look").and_then(Value::as_str) {
        Some(asked) => looks::resolve_drop(Some(asked), &main, cfg, &man)?,
        None => None,
    };
    let no_ring = || "circle_none".to_string();
    let parts = looks::resolve_parts(req.get("parts"), cfg, &man)?.into_iter().map(|(part, look)| (part, Role { look, circle: no_ring() })).collect();
    Ok(Look { main, drop_circle: drop.as_ref().map(|_| no_ring()), drop, parts, ..Look::default() })
}

/// Write a song down for another program that makes footage for it (`score.rs`), into the file "out".
pub fn cmd_score(root: &Path, req: &Value) -> Result<i32, String> {
    let asked = req.get("song").and_then(Value::as_str).ok_or("missing: 'song'")?;
    let out = PathBuf::from(req.get("out").and_then(Value::as_str).ok_or("missing: 'out'")?);
    let fps = req.get("fps").and_then(Value::as_u64).unwrap_or(RATE as u64) as usize;
    let mut cfg = config::load(None, root, true)?;
    if let Some(real) = req.get("real_drums").and_then(Value::as_bool) {
        if real && !drums::ready() {
            return Err("the drum model is not downloaded (Settings, Real drums, or the command drums with \"fetch\": true)".into());
        }
        cfg["timing"]["real_drums"] = json!(real);
    }
    let real_drums = cfg["timing"]["real_drums"] == true && drums::ready();
    let path = if Path::new(asked).is_file() { PathBuf::from(asked) } else { find_song_path(root, asked)? };
    let song = Song::open(root, &path, &cfg)?;
    let mut score = score::write(&song.title, &song.track.analysis, &song.events, fps)?;
    score["real_drums"] = json!(real_drums);
    config::write_atomic(&out, score.to_string().as_bytes()).map_err(|e| format!("{}: {e}", out.display()))?;
    say(&json!({ "path": out.to_string_lossy(), "fps": fps, "frames": score["frames"], "seconds": score["seconds"], "real_drums": real_drums }));
    Ok(0)
}

fn drop_entry(value: &Value, seconds: f64, last_ms: i64) -> Result<(i64, Value), String> {
    let (ms, kind) = drops::entry(value).ok_or_else(|| format!("{value} is not a drop: a time in seconds, \"<seconds> soft\" or \"<seconds> climax\""))?;
    let t = ms as f64 / 1000.;
    if ms <= 0 || t >= seconds {
        return Err(format!("a drop at {t:.3} s is outside the song (0 to {seconds:.1} s)"));
    }
    if ms > last_ms {
        return Err(format!("a drop at {t:.3} s is after the music ends: the last place a drop can start is {:.3} s", last_ms as f64 / 1000.));
    }
    let digits = if ms % 10 == 0 { 2 } else { 3 };
    Ok((
        ms,
        match kind {
            Mark::Soft => json!(format!("{t:.digits$} soft")),
            Mark::Climax => json!(format!("{t:.digits$} climax")),
            Mark::Main => json!(t),
        },
    ))
}

fn cmd_timeline(root: &Path, req: &Value) -> Result<i32, String> {
    let song = find_song_path(root, req.get("song").and_then(Value::as_str).ok_or("missing: 'song'")?)?;
    let title = config::stem_str(&song);
    let cfg = config::load(None, root, true)?;
    let points = match req.get("points") {
        None => 1200,
        Some(Value::String(s)) => s.trim().parse::<i64>().map_err(|_| format!("invalid literal for int() with base 10: '{s}'"))?,
        Some(Value::Bool(b)) => i64::from(*b),
        Some(v) => v.as_f64().ok_or("points must be an integer")? as i64,
    }
    .clamp(100, 4000) as usize;
    let trim = cfg["timing"]["trim_silence"].as_bool().unwrap_or(true);
    let file = file_id(&song);
    let data = crate::timeline::Timeline::load(root, &song, trim)?;
    if file_id(&song) != file {
        return Err("song changed during analysis".into());
    }
    let user = read_user(root)?;
    let pinned = cfg["drops"].get(&title);
    let source = if user.get("drops").and_then(|v| v.get(&title)).is_some_and(|v| !v.is_null()) {
        Some("app")
    } else if pinned.is_some() {
        Some("config")
    } else {
        None
    };
    say(&json!({
        "title": title, "seconds": crate::analyze::tick_seconds(data.level.len()), "last": data.last_ms as f64 / 1000.,
        "level": data.peaks(points), "hits": data.hits, "found": data.found,
        "pinned": pinned, "kept": kept_list(&song, &cfg), "file": file, "source": source
    }));
    Ok(0)
}

fn cmd_drops(root: &Path, req: &Value) -> Result<i32, String> {
    let song = find_song_path(root, req.get("song").and_then(Value::as_str).ok_or("missing: 'song'")?)?;
    let title = config::stem_str(&song);
    let cfg = config::load(None, root, true)?;
    let want = req.get("drops").unwrap_or(&Value::Null);
    let mut saved = None;
    let mut snapshot = None;
    if !want.is_null() {
        let entries = want.as_array().ok_or("\"drops\" must be a list of drops ([] for none), or null")?;
        let mut times = Vec::new();
        if !entries.is_empty() {
            let seconds = encode::duration(&song);
            let trim = cfg["timing"]["trim_silence"].as_bool().unwrap_or(true);
            let last = crate::analyze::last_start_ms(root, &song, trim)?;
            for value in entries {
                times.push(drop_entry(value, seconds, last)?);
            }
            times.sort_by_key(|entry| entry.0);
        }
        let list: Vec<_> = times.into_iter().map(|entry| entry.1).collect();
        if let Some(id) = file_id(&song)
            && req.get("file").is_none_or(|v| v.is_null() || v.as_str() == Some(&id))
            && let Some(candidates) = req.get("kept").and_then(Value::as_array)
        {
            let proposed = json!({"drops": {&title: &list}, "found_drops": {&title: {"file": &id,"rate":RATE,"drops":candidates}}});
            if let Some(kept) = kept_list(&song, &proposed) {
                snapshot = Some(json!({"file":id, "rate":RATE, "drops":kept}));
            }
        }
        saved = Some(json!(list));
    }
    let mut user = read_user(root)?;
    for (key, value) in [("drops", saved), ("found_drops", snapshot)] {
        let table = user.entry(key).or_insert_with(|| json!({})).as_object_mut().ok_or_else(|| format!("{key} must be a table"))?;
        if let Some(v) = value {
            table.insert(title.clone(), v);
        } else {
            table.remove(&title);
        }
        if table.is_empty() {
            user.remove(key);
        }
    }
    // Validate the resulting configuration before changing the persisted overrides.
    let merged = config::load(Some(&Value::Object(user.clone())), root, false)?;
    write_user(root, &user)?;
    let source = if !want.is_null() {
        Some("app")
    } else if merged["drops"].get(&title).is_some() {
        Some("config")
    } else {
        None
    };
    say(&json!({"saved":root.join("user.json"),"pinned":merged["drops"].get(&title),"kept":kept_list(&song,&merged),"source":source}));
    Ok(0)
}

pub fn cmd_encoders() -> i32 {
    let gpu = encode::gpu_encoder().map(|g| json!({ "maker": g.maker, "codec": g.codec }));
    say(&json!({ "gpu": gpu }));
    0
}

/// Dispatch one CLI command using the JSON-lines API contract.
pub fn dispatch(root: &Path, cmd: &str, req: &Value) -> i32 {
    let res = match cmd {
        "info" => cmd_info(root),
        "settings" => cmd_settings(root, req),
        "covers" => cmd_covers(root, req),
        "audio" => cmd_audio(root, req),
        "colors" => cmd_colors(root, req),
        "footage" => cmd_footage(root, req),
        "score" => cmd_score(root, req),
        "encoders" => Ok(cmd_encoders()),
        "checks" => return cmd_checks(root),
        "drops" => cmd_drops(root, req),
        "timeline" => cmd_timeline(root, req),
        "still" => still::still(root, req),
        "stills" => return still::stills(root),
        "play" => return live::play(root),
        "render" => run::render(root, req),
        "lyrics" => lyric_sheet::command(root, req),
        "speech" => speech::command(req),
        "drums" => drums::command(req),
        listener::COMMAND => listener::command(req),
        _ => Err("say what to do: info, render, still, stills, play, covers, settings, timeline, drops, audio, lyrics, speech, drums, colors, footage, score, encoders or checks"
            .to_string()),
    };
    match res {
        Ok(code) => code,
        Err(msg) => {
            say(&json!({ "event": "error", "message": msg }));
            2
        }
    }
}
