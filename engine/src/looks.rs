//! Look selection, aliases, and `looks.json` persistence (port of `stviz/looks.py` + helpers from `__main__.py`).

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rand::Rng;
use regex::Regex;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::config;
use crate::scenes;
use crate::story::{Part, Role, Roles};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Look {
    pub main: String,
    pub drop: Option<String>,
    pub palette: String,
    pub seed: f64,
    #[serde(default)]
    pub circle: Option<String>,
    #[serde(default)]
    pub mood: Option<[f64; 2]>,
    /// The ring round the drop's scene, when that scene was asked for: it then has the whole of every drop.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drop_circle: Option<String>,
    /// Colors, framing and reactions asked for with the look (`cover::tuning`), in place of the song's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<Value>,
    /// A story: the looks of the song's other parts. `main` plays the verses and `drop` the drops.
    #[serde(default, skip_serializing_if = "Roles::is_empty")]
    pub parts: Roles,
}

impl Look {
    /// The parts only a look that was asked for has, for its records.
    pub fn asked(&self) -> Map<String, Value> {
        let circle = self.drop_circle.clone().map(Value::String);
        let parts = Some(&self.parts).filter(|p| !p.is_empty()).map(|p| serde_json::to_value(p).expect("looks by part"));
        let all = [("drop_circle", circle), ("appearance", self.appearance.clone()), ("parts", parts)];
        all.into_iter().filter_map(|(key, value)| Some((key.to_string(), value?))).collect()
    }
}

/// What a job asks for, in place of what suits each song.
#[derive(Clone, Default)]
pub struct Want {
    pub look: Option<String>,
    /// The look every drop switches to.
    pub drop: Option<String>,
    pub appearance: Option<Value>,
    /// The looks of the other parts of the song (`story::spans`).
    pub parts: BTreeMap<Part, String>,
}

/// Short names accepted for scenes (`looks.ALIAS`).
pub fn resolve_alias(name: &str) -> &str {
    match name {
        "d2" | "v2" | "default2" => "default_v2",
        "d3" | "v3" | "default3" => "default_v3",
        "d4" | "v4" | "default4" | "default v4" | "glasswing" => "default_v4",
        "gargantua" => "periapsis",
        other => other,
    }
}

/// Visual IDs selectable by name (`main`, `pick`, `optin`, `legacy`).
pub fn visuals(man: &BTreeMap<String, Value>) -> Vec<String> {
    man.iter()
        .filter(|(_, m)| {
            m.get("roles")
                .and_then(Value::as_array)
                .map(|roles| roles.iter().any(|r| matches!(r.as_str(), Some("main" | "pick" | "optin" | "legacy"))))
                .unwrap_or(false)
        })
        .map(|(k, _)| k.clone())
        .collect()
}

/// Retired visuals kept for explicit selection (`legacy`).
pub fn legacy(man: &BTreeMap<String, Value>) -> Vec<String> {
    man.iter()
        .filter(|(_, m)| m.get("roles").and_then(Value::as_array).map(|roles| roles.iter().any(|r| r.as_str() == Some("legacy"))).unwrap_or(false))
        .map(|(k, _)| k.clone())
        .collect()
}

/// Ring IDs (`circle_*`) allowed for `main`; only `circle_none` when `[look] circle` is false.
pub fn ring_ids(root: &Path, main: &str, cfg: &Value, man: &BTreeMap<String, Value>) -> Vec<String> {
    let circle_on = cfg.get("look").and_then(|l| l.get("circle")).and_then(Value::as_bool).unwrap_or(true);
    if !circle_on {
        return vec!["circle_none".to_string()];
    }
    match man.get(main).and_then(|m| scenes::disc_spec(root, m).ok()) {
        Some((_, rings, _)) => rings.into_iter().map(|r| format!("circle_{r}")).collect(),
        None => vec!["circle_none".to_string()],
    }
}

/// Resolve a requested look name (`"random"`, `"default"`, alias, or scene id) (`looks.resolve`).
pub fn resolve(name: Option<&str>, cfg: &Value, man: &BTreeMap<String, Value>) -> Result<Option<String>, String> {
    let norm = name.unwrap_or("random").trim().to_lowercase();
    if matches!(norm.as_str(), "random" | "r" | "") {
        return Ok(None);
    }
    let ids = visuals(man);
    let sid = if matches!(norm.as_str(), "default" | "d" | "d1" | "v1" | "default_v1") {
        cfg.get("look").and_then(|l| l.get("default")).and_then(Value::as_str).unwrap_or("emblem")
    } else {
        resolve_alias(&norm)
    };
    if !ids.iter().any(|id| id == sid) {
        return Err(format!("no visual called \"{sid}\". Choose random, default or one of: {}", ids.join(", ")));
    }
    Ok(Some(sid.to_string()))
}

/// The look asked for in the drops of `main`. None when that is `main` itself.
pub fn resolve_drop(name: Option<&str>, main: &str, cfg: &Value, man: &BTreeMap<String, Value>) -> Result<Option<String>, String> {
    Ok(resolve(name, cfg, man)?.filter(|id| id != main))
}

/// The looks asked for in a song's other parts, by the part's word.
pub fn resolve_parts(asked: Option<&Value>, cfg: &Value, man: &BTreeMap<String, Value>) -> Result<BTreeMap<Part, String>, String> {
    let wrong = || format!("\"parts\" gives looks to a song's parts: {}", Part::ALL.map(Part::word).join(", "));
    let Some(asked) = asked else { return Ok(BTreeMap::new()) };
    let mut parts = BTreeMap::new();
    for (word, look) in asked.as_object().ok_or_else(wrong)? {
        let part = Part::named(word).ok_or_else(wrong)?;
        if let Some(id) = resolve(Some(look.as_str().ok_or_else(wrong)?), cfg, man)? {
            parts.insert(part, id);
        }
    }
    Ok(parts)
}

fn matches_affinity(meta: &Value, title: &str) -> bool {
    let t = title.to_lowercase();
    meta.get("affinity")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter().filter_map(Value::as_str).any(|w| {
                let pat = format!(r"\b{}", regex::escape(w));
                Regex::new(&pat).map(|re| re.is_match(&t)).unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

fn draw<R: Rng + ?Sized>(key: &str, candidates: &[String], state: &mut Value, rng: &mut R) -> Result<String, String> {
    if candidates.is_empty() {
        return Err(format!("nothing to choose from: check the [look] {key} list in config.toml"));
    }
    let existing: Vec<String> =
        state.get(key).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default();
    let mut bag: Vec<String> = existing.iter().filter(|k| candidates.contains(k)).cloned().collect();
    if bag.is_empty() {
        bag = candidates.to_vec();
    }
    let idx = rng.gen_range(0..bag.len());
    let pick = bag.remove(idx);
    let mut next: Vec<Value> = existing.into_iter().filter(|k| !candidates.contains(k)).map(Value::String).collect();
    next.extend(bag.into_iter().map(Value::String));
    if let Some(obj) = state.as_object_mut() {
        obj.insert(key.to_string(), Value::Array(next));
    }
    Ok(pick)
}

fn fresh(k: &str, recent: &[String]) -> f64 {
    match recent.iter().rev().position(|x| x == k) {
        None => 1.0,
        Some(pos) if pos < 3 => 0.3,
        Some(_) => 0.6,
    }
}

fn string_vec(val: Option<&Value>) -> Vec<String> {
    val.and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect()).unwrap_or_default()
}

fn fit_scene<R: Rng + ?Sized>(ids: &[String], man: &BTreeMap<String, Value>, mood: [f64; 2], state: &Value, rng: &mut R) -> String {
    let [e, b] = mood;
    let recent = string_vec(state.get("recent"));
    best(ids, |k| {
        let (se, sb) = man
            .get(k)
            .and_then(|m| m.get("mood"))
            .and_then(Value::as_array)
            .filter(|arr| arr.len() == 2)
            .map(|arr| (arr[0].as_f64().unwrap_or(0.5), arr[1].as_f64().unwrap_or(0.5)))
            .unwrap_or((0.5, 0.5));
        let fit = (-0.5 * (((se - e) / 0.22).powi(2) + ((sb - b) / 0.35).powi(2))).exp();
        fit * fresh(k, &recent) * rng.gen_range(0.85..1.15)
    })
}

/// The first of the highest scores. Each is worked out once, because luck is part of it.
fn best(ids: &[String], mut score: impl FnMut(&str) -> f64) -> String {
    let mut top: Option<(&String, f64)> = None;
    for id in ids {
        let s = score(id);
        if top.is_none_or(|(_, t)| s > t) {
            top = Some((id, s));
        }
    }
    top.map(|(id, _)| id.clone()).unwrap_or_default()
}

pub fn pick_circle<R: Rng + ?Sized>(
    root: &Path,
    cfg: &Value,
    man: &BTreeMap<String, Value>,
    state: &mut Value,
    rng: &mut R,
    mood: Option<[f64; 2]>,
    main: Option<&str>,
) -> Result<String, String> {
    let circle_on = cfg.get("look").and_then(|l| l.get("circle")).and_then(Value::as_bool).unwrap_or(true);
    let ids: Vec<String> = match main {
        Some(m) => ring_ids(root, m, cfg, man),
        None if circle_on => man
            .iter()
            .filter(|(_, m)| m.get("roles").and_then(Value::as_array).map(|r| r.iter().any(|x| x.as_str() == Some("circle"))).unwrap_or(false))
            .map(|(k, _)| k.clone())
            .collect(),
        None => vec!["circle_none".to_string()],
    };
    let own = main.and_then(|m| cfg.get("look")?.get("rings")?.get(m)?.as_str()).map(|r| format!("circle_{r}"));
    let pick = if ids.len() == 1 {
        ids[0].clone()
    } else if let Some(own_id) = own
        && ids.contains(&own_id)
    {
        own_id
    } else if let Some([me, _]) = mood {
        let recent = string_vec(state.get("recent_circles"));
        let tail = if recent.len() > 2 { &recent[recent.len() - 2..] } else { &recent[..] };
        best(&ids, |k| {
            let e = man.get(k).and_then(|m| m.get("energy")).and_then(Value::as_f64).unwrap_or(2.0);
            let fit = (-0.5 * ((((e - 1.0) / 2.0) - me) / 0.3).powi(2)).exp();
            let rec = if tail.iter().any(|x| x == k) { 0.3 } else { 1.0 };
            fit * rec * rng.gen_range(0.7..1.3)
        })
    } else {
        draw("circles", &ids, state, rng)?
    };
    let mut recent = string_vec(state.get("recent_circles"));
    recent.push(pick.clone());
    if recent.len() > 4 {
        let drop_n = recent.len() - 4;
        recent.drain(0..drop_n);
    }
    if let Some(obj) = state.as_object_mut() {
        obj.insert("recent_circles".to_string(), Value::Array(recent.into_iter().map(Value::String).collect()));
    }
    Ok(pick)
}

fn pick_palette<R: Rng + ?Sized>(
    root: &Path,
    main: &str,
    man: &BTreeMap<String, Value>,
    cfg: &Value,
    state: &mut Value,
    rng: &mut R,
    saved: Option<&str>,
) -> Result<String, String> {
    let is_emblem = man.get(main).and_then(|m| m.get("disc_art")).and_then(Value::as_str) == Some("emblem");
    if is_emblem {
        return Ok(match saved {
            Some("cover" | "emblem") => saved.unwrap().to_string(),
            _ => cfg.get("look").and_then(|l| l.get("emblem_colors")).and_then(Value::as_str).unwrap_or("cover").to_string(),
        });
    }
    if cfg.get("look").and_then(|l| l.get("palette_source")).and_then(Value::as_str) == Some("cover") {
        return Ok("cover".to_string());
    }
    let pals = scenes::palette_hex(root)?;
    if let Some(s) = saved
        && pals.contains_key(s)
    {
        return Ok(s.to_string());
    }
    let allow = string_vec(cfg.get("look").and_then(|l| l.get("palettes")));
    let candidates: Vec<String> = pals.keys().filter(|p| allow.is_empty() || allow.contains(p)).cloned().collect();
    draw("palettes", &candidates, state, rng)
}

fn pin_for(title: &str, cfg: &Value, man: &BTreeMap<String, Value>) -> Result<Option<String>, String> {
    let Some(pin) = cfg.get("look").and_then(|l| l.get("pin")).and_then(|p| p.get(title)).and_then(Value::as_str) else {
        return Ok(None);
    };
    if !man.contains_key(pin) {
        return Err(format!("config.toml [look.pin] pins \"{title}\" to \"{pin}\", which is not a scene"));
    }
    Ok(Some(pin.to_string()))
}

/// Song properties shared by fresh choices and saved-look re-renders.
#[derive(Clone, Copy)]
pub struct Song<'a> {
    pub title: &'a str,
    pub has_drops: bool,
    pub mood: Option<[f64; 2]>,
}

pub fn choose<R: Rng + ?Sized>(
    root: &Path,
    song: Song<'_>,
    cfg: &Value,
    man: &BTreeMap<String, Value>,
    state: &mut Value,
    rng: &mut R,
    want: &Want,
) -> Result<Look, String> {
    let Song { title, has_drops, mood } = song;
    let only = string_vec(cfg.get("look").and_then(|l| l.get("scenes")));
    let allowed = |k: &str| only.is_empty() || only.iter().any(|s| s == k);
    let mains: Vec<String> = man
        .iter()
        .filter(|(k, m)| m.get("roles").and_then(Value::as_array).map(|r| r.iter().any(|x| x.as_str() == Some("main"))).unwrap_or(false) && allowed(k))
        .map(|(k, _)| k.clone())
        .collect();
    if mains.is_empty() {
        return Err("nothing to choose from: check the [look] scenes list in config.toml".to_string());
    }
    let recent = string_vec(state.get("recent"));
    let recent3 = if recent.len() > 3 { &recent[recent.len() - 3..] } else { &recent[..] };
    let title_pairing = cfg.get("look").and_then(|l| l.get("title_pairing")).and_then(Value::as_bool).unwrap_or(false);
    let paired: Vec<String> =
        if title_pairing { mains.iter().filter(|k| matches_affinity(&man[*k], title) && fresh(k, recent3) == 1.0).cloned().collect() } else { Vec::new() };
    let requested = match want.look.as_deref() {
        Some(id) if man.contains_key(id) => Some(id.to_owned()),
        Some(id) => return Err(format!("no visual called \"{id}\"")),
        None => pin_for(title, cfg, man)?,
    };
    let main = match requested {
        Some(m) => m,
        None => match mood {
            None => {
                if !paired.is_empty() {
                    paired[rng.gen_range(0..paired.len())].clone()
                } else {
                    draw("scenes", &mains, state, rng)?
                }
            }
            Some(m) => fit_scene(if paired.is_empty() { &mains } else { &paired }, man, m, state, rng),
        },
    };
    if let Some(arr) = state.get_mut("scenes").and_then(Value::as_array_mut) {
        arr.retain(|v| v.as_str() != Some(main.as_str()));
    }
    let mut new_recent = recent;
    new_recent.push(main.clone());
    if new_recent.len() > 6 {
        let drop_n = new_recent.len() - 6;
        new_recent.drain(0..drop_n);
    }
    if let Some(obj) = state.as_object_mut() {
        obj.insert("recent".to_string(), Value::Array(new_recent.into_iter().map(Value::String).collect()));
    }
    let palette = pick_palette(root, &main, man, cfg, state, rng, None)?;
    let drop_chance = cfg.get("look").and_then(|l| l.get("drop_scene_chance")).and_then(Value::as_f64).unwrap_or(0.0);
    let mut drop_scene = None;
    if has_drops && rng.gen_range(0.0..1.0) < drop_chance {
        let m = &man[&main];
        let me = m.get("energy").and_then(Value::as_f64).unwrap_or(2.0);
        let mf = m.get("family").and_then(Value::as_str).unwrap_or("");
        let partners: Vec<String> = man
            .iter()
            .filter(|(k, d)| {
                k.as_str() != main
                    && allowed(k)
                    && d.get("roles").and_then(Value::as_array).map(|r| r.iter().any(|x| x.as_str() == Some("drop"))).unwrap_or(false)
                    && d.get("energy").and_then(Value::as_f64).unwrap_or(0.0) >= me
                    && d.get("family").and_then(Value::as_str).unwrap_or("") != mf
            })
            .map(|(k, _)| k.clone())
            .collect();
        if !partners.is_empty() {
            drop_scene = Some(partners[rng.gen_range(0..partners.len())].clone());
        }
    }
    let seed = (rng.gen_range(0.0..1.0_f64) * 10000.0).round_ties_even() / 10000.0;
    let circle = Some(pick_circle(root, cfg, man, state, rng, mood, Some(&main))?);
    let mut drop_circle = None;
    if let Some(asked) = want.drop.as_ref().filter(|d| **d != main) {
        drop_circle = Some(pick_circle(root, cfg, man, state, rng, mood, Some(asked))?);
        drop_scene = Some(asked.clone());
    }
    let mut parts = Roles::new();
    for (&part, look) in &want.parts {
        parts.insert(part, Role { look: look.clone(), circle: pick_circle(root, cfg, man, state, rng, mood, Some(look))? });
    }
    Ok(Look { main, drop: drop_scene, palette, seed, circle, mood, drop_circle, appearance: want.appearance.clone(), parts })
}

pub fn keep<R: Rng + ?Sized>(
    root: &Path,
    look: &Look,
    song: Song<'_>,
    cfg: &Value,
    man: &BTreeMap<String, Value>,
    state: &mut Value,
    rng: &mut R,
) -> Result<Look, String> {
    let pin = pin_for(song.title, cfg, man)?;
    if !visuals(man).contains(&look.main) || pin.as_deref().is_some_and(|p| p != look.main) {
        return choose(root, song, cfg, man, state, rng, &Want::default());
    }
    let drop_chance = cfg.get("look").and_then(|l| l.get("drop_scene_chance")).and_then(Value::as_f64).unwrap_or(0.0);
    let asked = look.drop_circle.is_some();
    let drop = look.drop.clone().filter(|d| (asked || drop_chance != 0.0) && man.contains_key(d));
    let palette = pick_palette(root, &look.main, man, cfg, state, rng, Some(&look.palette))?;
    let mut ring = |world: &str, kept: Option<&String>| match kept {
        Some(c) if ring_ids(root, world, cfg, man).contains(c) => Ok(c.clone()),
        _ => pick_circle(root, cfg, man, state, rng, song.mood, Some(world)),
    };
    let circle = Some(ring(&look.main, look.circle.as_ref())?);
    let drop_circle = drop.as_ref().filter(|_| asked).map(|d| ring(d, look.drop_circle.as_ref())).transpose()?;
    let mut parts = Roles::new();
    for (&part, role) in look.parts.iter().filter(|(_, role)| man.contains_key(&role.look)) {
        parts.insert(part, Role { look: role.look.clone(), circle: ring(&role.look, Some(&role.circle))? });
    }
    Ok(Look { drop, palette, circle, drop_circle, parts, ..look.clone() })
}

pub fn looks_path(root: &Path) -> PathBuf {
    root.join("looks.json")
}

/// Record a song's look in `looks.json`, refusing to overwrite a corrupt file (`looks.remember`).
pub fn remember(root: &Path, look: &Look, title: &str) -> Result<(), String> {
    let path = looks_path(root);
    let mut book: BTreeMap<String, Value> = BTreeMap::new();
    for attempt in 0..20 {
        match fs::read_to_string(&path) {
            Ok(text) => {
                let parsed: Value = serde_json::from_str(&text).map_err(|e| {
                    format!(
                        "{} could not be read ({e}); it holds every song's look, so it was left as it is. Fix it or close what holds it, then render again.",
                        path.display()
                    )
                })?;
                let obj = parsed.as_object().ok_or_else(|| format!("{} is not a table of looks; it was left as it is.", path.display()))?;
                for (k, v) in obj {
                    book.insert(k.clone(), v.clone());
                }
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => break,
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && attempt < 19 => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => {
                return Err(format!(
                    "{} could not be read ({e}); it holds every song's look, so it was left as it is. Fix it or close what holds it, then render again.",
                    path.display()
                ));
            }
        }
    }
    let val = serde_json::to_value(look).map_err(|e| e.to_string())?;
    book.insert(title.to_string(), val);
    let out_obj: Map<String, Value> = book.into_iter().collect();
    let json_text = format_indented(&Value::Object(out_obj), 1)?;
    config::write_atomic(&path, json_text.as_bytes()).map_err(|e| e.to_string())
}

/// Recall a song's look from `looks.json`.
pub fn recall(root: &Path, title: &str) -> Option<Look> {
    let text = fs::read_to_string(looks_path(root)).ok()?;
    let val: Value = serde_json::from_str(&text).ok()?;
    parse_look_value(val.get(title)?)
}

/// Read the saved look from `<out>.look.json`, falling back to `looks.json` (`__main__._saved_look`).
pub fn saved_look(root: &Path, out_mp4: &Path) -> Option<Look> {
    let sidecar = out_mp4.with_extension("look.json");
    if let Ok(text) = fs::read_to_string(&sidecar)
        && let Ok(val) = serde_json::from_str::<Value>(&text)
        && let Some(lk) = parse_look_value(&val)
    {
        return Some(lk);
    }
    let stem = config::stem_str(out_mp4);
    recall(root, &stem)
}

fn parse_look_value(d: &Value) -> Option<Look> {
    let obj = d.as_object()?;
    let main = obj.get("main")?.as_str()?.to_string();
    let drop = obj.get("drop").and_then(Value::as_str).map(str::to_string);
    let palette = obj.get("palette").and_then(Value::as_str).unwrap_or("cover").to_string();
    let seed = obj.get("seed")?.as_f64()?;
    let text = |key: &str| obj.get(key).and_then(Value::as_str).map(str::to_string);
    let (circle, drop_circle) = (text("circle"), text("drop_circle"));
    let appearance = obj.get("appearance").filter(|v| v.is_object()).cloned();
    let mood = obj.get("mood").and_then(Value::as_array).filter(|a| a.len() == 2).and_then(|a| Some([a[0].as_f64()?, a[1].as_f64()?]));
    let parts = obj.get("parts").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    Some(Look { main, drop, palette, seed, circle, mood, drop_circle, appearance, parts })
}

/// Choose a non-overwriting output path for a song video (`__main__._video_name`).
pub fn video_name(base: &Path, look: &Look, man: &BTreeMap<String, Value>) -> Result<PathBuf, String> {
    if !base.exists() {
        return Ok(base.to_path_buf());
    }
    let title = man.get(&look.main).and_then(|m| m.get("title")).and_then(Value::as_str).unwrap_or(&look.main);
    let cleaned: String = title.chars().filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')).collect();
    let cleaned = cleaned.trim();
    let name = if cleaned.is_empty() { "again" } else { cleaned };
    let name = if look.parts.is_empty() { name.to_string() } else { format!("{name} story") };
    let stem = config::stem_str(base);
    for n in 1..10000 {
        let suffix = if n == 1 { String::new() } else { format!(" {n}") };
        let out = base.with_file_name(format!("{stem} ({name}{suffix}).mp4"));
        if !out.exists() {
            return Ok(out);
        }
    }
    Err(format!("no free name for another video of {stem}"))
}

pub fn load_state(path: &Path) -> Value {
    fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).filter(Value::is_object).unwrap_or_else(|| Value::Object(Map::new()))
}

pub fn save_state(path: &Path, state: &Value) -> Result<(), String> {
    let text = serde_json::to_string(state).map_err(|e| e.to_string())?;
    config::write_atomic(path, text.as_bytes()).map_err(|e| e.to_string())
}

/// Format JSON with a custom number of spaces per indent level (matches Python `json.dumps(..., indent=1)`).
pub fn format_indented(value: &Value, spaces: usize) -> Result<String, String> {
    let indent = vec![b' '; spaces];
    let mut buf = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(&indent);
    let mut ser = serde_json::Serializer::with_formatter(&mut buf, formatter);
    value.serialize(&mut ser).map_err(|e| e.to_string())?;
    String::from_utf8(buf).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_look_is_scored_once_and_the_first_of_the_best_wins() {
        let ids = ["a", "b", "c", "d"].map(String::from);
        let mut asked = vec![];
        let top = best(&ids, |id| {
            asked.push(id.to_string());
            if id == "b" || id == "d" { 2. } else { 1. }
        });
        assert_eq!((top.as_str(), &asked[..]), ("b", &ids[..]));
    }

    fn repo_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
    }

    #[test]
    fn aliases_and_resolve_work() {
        let root = repo_root();
        let man = scenes::manifest(&root);
        let cfg = config::load(None, &root, false).unwrap();
        assert_eq!(resolve_alias("gargantua"), "periapsis");
        assert_eq!(resolve_alias("glasswing"), "default_v4");
        assert_eq!(resolve(Some("random"), &cfg, &man).unwrap(), None);
        assert_eq!(resolve(Some("default"), &cfg, &man).unwrap(), Some("emblem".to_string()));
        assert_eq!(resolve(Some("Gargantua"), &cfg, &man).unwrap(), Some("periapsis".to_string()));
        assert_eq!(resolve(Some("Glasswing"), &cfg, &man).unwrap(), Some("default_v4".to_string()));
        assert!(resolve(Some("nonexistent_scene"), &cfg, &man).is_err());
    }

    #[test]
    fn explicit_scene_overrides_a_retired_pin() {
        let root = repo_root();
        let man = scenes::manifest(&root);
        let mut cfg = config::load(None, &root, false).unwrap();
        cfg["look"]["pin"] = serde_json::json!({"Test": "retired_scene"});
        let song = Song { title: "Test", has_drops: false, mood: None };
        let mut state = serde_json::json!({});
        let mut rng = rand::thread_rng();
        assert!(choose(&root, song, &cfg, &man, &mut state, &mut rng, &Want::default()).is_err());
        let want = Want { look: Some("emblem".into()), ..Want::default() };
        let chosen = choose(&root, song, &cfg, &man, &mut state, &mut rng, &want).unwrap();
        assert_eq!((chosen.main.as_str(), chosen.drop, chosen.drop_circle), ("emblem", None, None));
    }

    #[test]
    fn a_drop_look_that_was_asked_for_stays_with_its_ring_and_appearance() {
        let root = repo_root();
        let man = scenes::manifest(&root);
        let mut cfg = config::load(None, &root, false).unwrap();
        cfg["look"]["rings"] = serde_json::json!({"clouds": "wave"});
        let song = Song { title: "Test", has_drops: true, mood: Some([0.5, 0.5]) };
        let (mut state, mut rng) = (serde_json::json!({}), rand::thread_rng());
        let appearance = Some(serde_json::json!({"hue": 40.0}));
        let want = Want { look: Some("ocean".into()), drop: Some("clouds".into()), appearance, ..Want::default() };
        let look = choose(&root, song, &cfg, &man, &mut state, &mut rng, &want).unwrap();
        assert_eq!((look.drop.as_deref(), look.circle.as_deref(), look.drop_circle.as_deref()), (Some("clouds"), Some("circle_spikes"), Some("circle_wave")));
        let saved = parse_look_value(&serde_json::to_value(&look).unwrap()).unwrap();
        assert_eq!(keep(&root, &saved, song, &cfg, &man, &mut state, &mut rng).unwrap(), look);
        // A drop scene that luck picked goes when luck is off, and a look in its own drops is no second look.
        let lucky = Look { drop_circle: None, ..look };
        assert_eq!(keep(&root, &lucky, song, &cfg, &man, &mut state, &mut rng).unwrap().drop, None);
        let same = Want { look: Some("ocean".into()), drop: Some("ocean".into()), ..Want::default() };
        assert_eq!(choose(&root, song, &cfg, &man, &mut state, &mut rng, &same).unwrap().drop, None);
    }

    #[test]
    fn a_story_keeps_the_look_of_each_part() {
        let root = repo_root();
        let man = scenes::manifest(&root);
        let mut cfg = config::load(None, &root, false).unwrap();
        cfg["look"]["rings"] = serde_json::json!({"clouds": "wave"});
        let song = Song { title: "Test", has_drops: true, mood: Some([0.5, 0.5]) };
        let (mut state, mut rng) = (serde_json::json!({}), rand::thread_rng());
        let asked = serde_json::json!({"open": "clouds", "last": "Gargantua"});
        let parts = resolve_parts(Some(&asked), &cfg, &man).unwrap();
        let want = Want { look: Some("ocean".into()), parts, ..Want::default() };
        let look = choose(&root, song, &cfg, &man, &mut state, &mut rng, &want).unwrap();
        assert_eq!(look.parts[&Part::Open], Role { look: "clouds".into(), circle: "circle_wave".into() });
        assert_eq!((look.parts.len(), look.parts[&Part::Last].look.as_str()), (2, "periapsis"));
        let mut saved = serde_json::to_value(&look).unwrap();
        assert_eq!(look.asked()["parts"], saved["parts"]);
        assert_eq!(keep(&root, &parse_look_value(&saved).unwrap(), song, &cfg, &man, &mut state, &mut rng).unwrap(), look);
        // A part whose look this version does not have plays as if it had none.
        saved["parts"]["open"]["look"] = "a look of a later version".into();
        let kept = keep(&root, &parse_look_value(&saved).unwrap(), song, &cfg, &man, &mut state, &mut rng).unwrap();
        assert_eq!(kept.parts.keys().collect::<Vec<_>>(), [&Part::Last]);
        for wrong in [serde_json::json!({"chorus": "ocean"}), serde_json::json!({"open": 3}), serde_json::json!(["ocean"]), serde_json::json!({"open": "none"})]
        {
            assert!(resolve_parts(Some(&wrong), &cfg, &man).is_err(), "{wrong}");
        }
    }

    #[test]
    fn remember_and_recall_roundtrip() {
        let dir = std::env::temp_dir().join(format!("wf-looks-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let lk = Look {
            main: "emblem".to_string(),
            palette: "cover".to_string(),
            seed: 0.1234,
            circle: Some("circle_bars".to_string()),
            mood: Some([0.5, 0.4]),
            ..Look::default()
        };
        remember(&dir, &lk, "Test Song").unwrap();
        assert_eq!(recall(&dir, "Test Song"), Some(lk));
        fs::write(looks_path(&dir), b"{broken").unwrap();
        assert!(
            remember(
                &dir,
                &recall(&dir, "Test Song").unwrap_or(Look { main: "emblem".into(), palette: "cover".into(), seed: 0.5, ..Look::default() }),
                "Another"
            )
            .is_err()
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
