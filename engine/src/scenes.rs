//! Scene metadata, manifest validation, and palette helpers (port of metadata parts of `stviz/gl.py`).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

use regex::Regex;
use serde_json::{Map, Value};

use crate::flight::FIELDS;
use crate::render::MAPS;

pub const ROLES: [&str; 7] = ["main", "drop", "pick", "test", "optin", "legacy", "circle"];
pub const DISC: [f64; 3] = [0.0, 0.0, 0.36];
pub const RINGS: [&str; 5] = ["bars", "wave", "dots", "scope", "spikes"];
pub const RING_FX_DEFAULTS: [(&str, f64); 7] = [("shade", 0.6), ("rays", 1.0), ("dust", 1.0), ("shock", 1.0), ("rim", 1.0), ("reach", 1.0), ("pulse", 1.0)];

/// Read `palettes.json` preserving stop order: `{name: ["#rrggbb" x 5]}`.
pub fn palette_hex(root: &Path) -> Result<Map<String, Value>, String> {
    let path = root.join("palettes.json");
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let val: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    val.as_object().cloned().ok_or_else(|| format!("{}: must be a JSON object", path.display()))
}

/// Convert five `#rrggbb` hex strings to linear RGB `[f32; 3]` (`gl.hex_to_linear`).
pub fn hex_to_linear(hexes: &[String]) -> Vec<[f32; 3]> {
    hexes
        .iter()
        .map(|h| {
            let d = h.strip_prefix('#').unwrap_or(h);
            let ch = |i: usize| u8::from_str_radix(&d[i..i + 2], 16).unwrap_or(0) as f32 / 255.0;
            [ch(0).powf(2.2), ch(2).powf(2.2), ch(4).powf(2.2)]
        })
        .collect()
}

/// Whether a scene shows the song's footage (`footage.rs`), for when it is not compiled.
pub fn reads_footage(root: &Path, scene_id: &str) -> bool {
    let path = root.join("shaders").join("scenes").join(format!("{scene_id}.glsl"));
    fs::read_to_string(path).is_ok_and(|source| source.contains("uniform sampler2D u_footage;"))
}

/// Parse a scene's leading `/* meta {...} */` JSON comment (`gl.scene_meta`).
pub fn scene_meta(root: &Path, scene_id: &str) -> Result<Value, String> {
    let path = root.join("shaders").join("scenes").join(format!("{scene_id}.glsl"));
    let src = fs::read_to_string(&path).map_err(|e| format!("{scene_id}: {e}"))?;
    let re = Regex::new(r"(?s)/\*\s*meta\s*(.*?)\*/").expect("valid regex");
    let mut map = Map::new();
    map.insert("id".to_string(), Value::String(scene_id.to_string()));
    if let Some(cap) = re.captures(&src)
        && let Some(m) = cap.get(1)
    {
        let parsed: Value = serde_json::from_str(m.as_str()).map_err(|e| format!("{scene_id}: its meta comment is not valid JSON ({e})"))?;
        let obj = parsed.as_object().ok_or_else(|| format!("{scene_id}: its meta comment must be a JSON object"))?;
        for (k, v) in obj {
            map.insert(k.clone(), v.clone());
        }
    }
    if !map.contains_key("backdrop") {
        let is_emblem = map.get("disc_art").and_then(Value::as_str) == Some("emblem");
        let backdrop = is_emblem || src.contains("cover_stage(") || src.contains("u_cover_fit");
        map.insert("backdrop".to_string(), Value::Bool(backdrop));
    }
    Ok(Value::Object(map))
}

pub type DiscSpec = ([f64; 3], Vec<String>, HashMap<String, f64>);

/// Validate and resolve `(disc, rings, fx)` for a scene meta (`gl.disc_spec`).
pub fn disc_spec(root: &Path, meta: &Value) -> Result<DiscSpec, String> {
    let sid = meta.get("id").and_then(Value::as_str).unwrap_or("?");
    let disc = match meta.get("disc") {
        None => DISC,
        Some(v) => {
            let arr = v.as_array().ok_or_else(|| format!("{sid}: meta 'disc' must be [x, y, radius] with radius > 0, not {v}"))?;
            if arr.len() != 3 {
                return Err(format!("{sid}: meta 'disc' must be [x, y, radius] with radius > 0, not {v}"));
            }
            let x = arr[0].as_f64().ok_or_else(|| format!("{sid}: meta 'disc' must be numeric"))?;
            let y = arr[1].as_f64().ok_or_else(|| format!("{sid}: meta 'disc' must be numeric"))?;
            let r = arr[2].as_f64().ok_or_else(|| format!("{sid}: meta 'disc' must be numeric"))?;
            if r <= 0.0 {
                return Err(format!("{sid}: meta 'disc' must be [x, y, radius] with radius > 0, not {v}"));
            }
            [x, y, r]
        }
    };
    let rings: Vec<String> = match meta.get("rings") {
        None => RINGS.iter().map(|s| (*s).to_string()).collect(),
        Some(v) => {
            let arr = v.as_array().ok_or_else(|| format!("{sid}: meta 'rings' must be a list"))?;
            arr.iter()
                .map(|item| item.as_str().map(str::to_string).ok_or_else(|| format!("{sid}: meta 'rings' entries must be text")))
                .collect::<Result<Vec<_>, _>>()?
        }
    };
    let scenes_dir = root.join("shaders").join("scenes");
    let missing: Vec<&str> = rings.iter().filter(|r| !scenes_dir.join(format!("circle_{r}.glsl")).is_file()).map(String::as_str).collect();
    if rings.is_empty() || !missing.is_empty() {
        let what = if missing.is_empty() { "empty list".to_string() } else { format!("{missing:?}") };
        return Err(format!("{sid}: meta 'rings' names ring styles that do not exist: {what}"));
    }
    let mut fx: HashMap<String, f64> = RING_FX_DEFAULTS.iter().map(|(k, v)| ((*k).to_string(), *v)).collect();
    if let Some(over) = meta.get("ring_fx") {
        let obj = over.as_object().ok_or_else(|| format!("{sid}: meta 'ring_fx' must be an object"))?;
        let mut extra: Vec<&str> = obj.keys().filter(|k| !fx.contains_key(k.as_str())).map(String::as_str).collect();
        if !extra.is_empty() {
            extra.sort_unstable();
            let known: Vec<&str> = RING_FX_DEFAULTS.iter().map(|(k, _)| *k).collect();
            return Err(format!("{sid}: unknown ring_fx keys {extra:?}; known: {}", known.join(", ")));
        }
        for (k, v) in obj {
            let num = v.as_f64().ok_or_else(|| format!("{sid}: ring_fx '{k}' must be a number"))?;
            fx.insert(k.clone(), num);
        }
    }
    Ok((disc, rings, fx))
}

/// Validate one scene's metadata (`gl._checked`).
pub fn checked_scene(root: &Path, stem: &str, pals: &Map<String, Value>) -> (Option<Value>, Vec<String>) {
    if stem != stem.to_lowercase() {
        return (None, vec![format!("{stem}: a scene's file name must be lower case")]);
    }
    let meta = match scene_meta(root, stem) {
        Ok(m) => m,
        Err(e) => {
            let msg = if e.starts_with(stem) { e } else { format!("{stem}: {e}") };
            return (None, vec![msg]);
        }
    };
    let obj = match meta.as_object() {
        Some(o) => o,
        None => return (None, vec![format!("{stem}: meta must be an object")]),
    };
    let missing: Vec<&str> = ["title", "family", "roles", "energy", "demo_palette"].into_iter().filter(|k| !obj.contains_key(*k)).collect();
    if !missing.is_empty() {
        return (Some(meta), vec![format!("{stem}: meta lacks {}", missing.join(", "))]);
    }
    let mut wrong: Vec<&str> = Vec::new();
    for k in ["title", "family", "demo_palette"] {
        if !matches!(obj.get(k), Some(Value::String(s)) if !s.is_empty()) {
            wrong.push(k);
        }
    }
    if !obj.get("energy").map(|v| v.is_number()).unwrap_or(false) {
        wrong.push("energy");
    }
    if !wrong.is_empty() {
        return (Some(meta), vec![format!("{stem}: meta {} must be text (energy: a number 1 to 3)", wrong.join(", "))]);
    }
    let mut bad = Vec::new();
    match obj.get("roles").and_then(Value::as_array) {
        Some(roles) if !roles.is_empty() && roles.iter().all(|r| r.as_str().map(|s| ROLES.contains(&s)).unwrap_or(false)) => {}
        _ => {
            let shown = obj.get("roles").map(Value::to_string).unwrap_or_default();
            let mut sorted_roles = ROLES;
            sorted_roles.sort_unstable();
            bad.push(format!("{stem}: roles {shown} must be some of {}", sorted_roles.join(", ")));
        }
    }
    let demo = obj.get("demo_palette").and_then(Value::as_str).unwrap_or_default();
    if !pals.contains_key(demo) {
        bad.push(format!("{stem}: demo_palette '{demo}' is not in palettes.json"));
    }
    for (key, most) in [("particles", 2_000_000), ("ribbons", 4_000)] {
        if obj.get(key).is_some_and(|v| !v.as_i64().is_some_and(|v| (0..=most).contains(&v))) {
            bad.push(format!("{stem}: {key} must be a whole number from 0 to {most}"));
        }
    }
    for key in ["hides", "veil"] {
        if obj.get(key).is_some_and(|v| !v.is_boolean()) {
            bad.push(format!("{stem}: {key} must be true or false"));
        }
    }
    if let Some(field) = obj.get("solids") {
        if !field.as_str().is_some_and(|name| FIELDS.contains(&name)) {
            bad.push(format!("{stem}: solids must be one of {}", FIELDS.join(", ")));
        }
        if obj.contains_key("ribbons") || obj.contains_key("feedback") {
            bad.push(format!("{stem}: a look with solids has no ribbons and no feedback"));
        }
    }
    let size = |v: &Value| v.as_array().is_some_and(|v| v.len() == 2 && v.iter().all(|n| n.as_u64().is_some_and(|n| (4..=8192).contains(&n))));
    if obj.get("maps").is_some_and(|v| !v.as_array().is_some_and(|v| v.len() <= MAPS && v.iter().all(size))) {
        bad.push(format!("{stem}: maps must be up to {MAPS} sizes, each [width, height] from 4 to 8192"));
    }
    if let Some(mood) = obj.get("mood") {
        let ok = mood.as_array().map(|a| a.len() == 2 && a.iter().all(|x| x.as_f64().map(|v| (0.0..=1.0).contains(&v)).unwrap_or(false))).unwrap_or(false);
        if !ok {
            bad.push(format!("{stem}: mood must be [energy, brightness], each 0..1, not {mood}"));
        }
    }
    if let Err(e) = disc_spec(root, &meta) {
        let msg = if e.starts_with(stem) { e } else { format!("{stem}: {e}") };
        return (None, vec![msg]);
    }
    (Some(meta), bad)
}

fn skipped_set() -> &'static Mutex<HashSet<String>> {
    static SKIPPED: OnceLock<Mutex<HashSet<String>>> = OnceLock::new();
    SKIPPED.get_or_init(|| Mutex::new(HashSet::new()))
}

fn scene_stems(root: &Path) -> Vec<String> {
    let mut stems = Vec::new();
    let Ok(entries) = fs::read_dir(root.join("shaders").join("scenes")) else {
        return stems;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("glsl")) == Some(true)
            && let Some(stem) = p.file_stem().map(|s| s.to_string_lossy().into_owned())
            && !stem.starts_with('_')
        {
            stems.push(stem);
        }
    }
    stems.sort();
    stems
}

/// `{id: meta}` for every valid pickable scene (`gl.manifest`).
pub fn manifest(root: &Path) -> BTreeMap<String, Value> {
    let pals = palette_hex(root).unwrap_or_default();
    let mut out = BTreeMap::new();
    for stem in scene_stems(root) {
        let (meta, problems) = checked_scene(root, &stem, &pals);
        if problems.is_empty()
            && let Some(m) = meta
        {
            out.insert(stem, m);
        } else if let Ok(mut skipped) = skipped_set().lock()
            && skipped.insert(stem.clone())
        {
            eprintln!("scene left out: {}", problems.join("; "));
        }
    }
    out
}

/// Validate every non-`_` scene's meta (`gl.check_scenes`).
pub fn check_scenes(root: &Path) -> Vec<String> {
    let pals = match palette_hex(root) {
        Ok(p) => p,
        Err(e) => return vec![e],
    };
    let mut bad = Vec::new();
    for stem in scene_stems(root) {
        bad.extend(checked_scene(root, &stem, &pals).1);
    }
    bad
}

pub fn hit_gain(energy: f64, drop: f64) -> f64 {
    let t = ((energy - 0.35) / 0.55).clamp(0.0, 1.0);
    0.04 + 0.22 * t * t * (3.0 - 2.0 * t) + 0.74 * drop
}

pub fn song_gain(mood: Option<[f64; 2]>) -> f64 {
    match mood {
        None => 1.0,
        Some([e, _]) => 0.35 + 0.65 * e,
    }
}

pub fn song_soft(mood: Option<[f64; 2]>) -> f64 {
    match mood {
        None => 0.0,
        Some([e, _]) => {
            let t = ((e - 0.12) / 0.43).clamp(0.0, 1.0);
            1.0 - t * t * (3.0 - 2.0 * t)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_root() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
    }

    #[test]
    fn real_repo_scenes_pass_validation() {
        let root = repo_root();
        let bad = check_scenes(&root);
        assert!(bad.is_empty(), "check_scenes failed: {bad:?}");
        let man = manifest(&root);
        for required in ["emblem", "periapsis", "aurora_ii", "eclipse_ii", "voltage"] {
            assert!(man.contains_key(required), "missing {required}");
        }
        assert!(man.keys().all(|k| !k.starts_with('_')));
    }

    #[test]
    fn palettes_json_loads_all_16() {
        let pals = palette_hex(&repo_root()).unwrap();
        assert_eq!(pals.len(), 16);
        assert!(pals.contains_key("static"));
        assert!(pals.contains_key("nebula"));
    }
}
