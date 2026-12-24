//! Settings loader and atomic file helpers (port of `stviz/config.py`).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, SystemTime};

use regex::Regex;
use serde_json::{Map, Value, json};

/// Audio/video song extensions read from the songs folder and added songs.
pub const EXTS: [&str; 5] = [".flac", ".m4a", ".mp3", ".mp4", ".wav"];

/// Strip Windows extended-length verbatim prefix (`\\?\`) for display, comparisons, and cache keys.
pub fn strip_verbatim(path: &Path) -> PathBuf {
    let s = path.to_string_lossy();
    if let Some(rest) = s.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = s.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

/// Normalize path separators and resolve `.` and `..` lexically (like `os.path.normpath`).
pub fn norm_path(path: &Path) -> PathBuf {
    let mut prefix: Option<std::ffi::OsString> = None;
    let mut has_root = false;
    let mut parts: Vec<std::ffi::OsString> = Vec::new();
    for comp in strip_verbatim(path).components() {
        match comp {
            Component::Prefix(p) => prefix = Some(p.as_os_str().to_os_string()),
            Component::RootDir => {
                has_root = true;
                parts.clear();
            }
            Component::CurDir => {}
            Component::ParentDir => {
                if let Some(last) = parts.last() {
                    if last != ".." {
                        parts.pop();
                    } else if !has_root {
                        parts.push("..".into());
                    }
                } else if !has_root {
                    parts.push("..".into());
                }
            }
            Component::Normal(c) => parts.push(c.to_os_string()),
        }
    }
    let mut out = PathBuf::new();
    if let Some(p) = prefix {
        out.push(p);
    }
    if has_root {
        out.push(Path::new(std::path::MAIN_SEPARATOR_STR));
    }
    for part in parts {
        out.push(part);
    }
    if out.as_os_str().is_empty() { PathBuf::from(".") } else { out }
}

/// Expand leading `~` using `USERPROFILE` (or `HOME`), then normalize like Python's `os.path.normpath(os.path.expanduser(...))`.
pub fn expand_tilde(raw: &str) -> PathBuf {
    let expanded = if raw == "~" {
        home_dir().unwrap_or_else(|| PathBuf::from(raw))
    } else if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix(r"~\")) {
        match home_dir() {
            Some(home) => home.join(rest),
            None => PathBuf::from(raw),
        }
    } else {
        PathBuf::from(raw)
    };
    norm_path(&expanded)
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from)
}

/// Canonicalize existing path (or longest existing ancestor + remaining normalized segments), stripping `\\?\`.
pub fn real_path(path: &Path) -> PathBuf {
    let norm = norm_path(path);
    if let Ok(canon) = fs::canonicalize(&norm) {
        return strip_verbatim(&canon);
    }
    let mut cur = norm.as_path();
    let mut tail: Vec<&std::ffi::OsStr> = Vec::new();
    while let Some(parent) = cur.parent() {
        if let Some(name) = cur.file_name() {
            tail.push(name);
        }
        if parent.as_os_str().is_empty() {
            break;
        }
        if let Ok(canon) = fs::canonicalize(parent) {
            let mut out = strip_verbatim(&canon);
            for part in tail.into_iter().rev() {
                out.push(part);
            }
            return norm_path(&out);
        }
        cur = parent;
    }
    norm
}

/// Windows-style normalized case for path comparison (`os.path.normcase`).
pub fn norm_case(path: &Path) -> String {
    let s = strip_verbatim(path).to_string_lossy().replace('/', r"\");
    if cfg!(windows) { s.to_lowercase() } else { s }
}

/// True when `path` is `folder` or somewhere inside it (case and `..` ignored on Windows).
pub fn inside(path: &Path, folder: &Path) -> bool {
    let p = norm_case(&real_path(path));
    let f = norm_case(&real_path(folder));
    let f_trim = f.trim_end_matches(['\\', '/']);
    if p == f_trim {
        return true;
    }
    let prefix = format!("{f_trim}{}", std::path::MAIN_SEPARATOR);
    p.starts_with(&prefix)
}

/// True if path has a supported song extension (case-insensitive).
pub fn is_song_ext(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).map(|ext| EXTS.iter().any(|allowed| allowed[1..].eq_ignore_ascii_case(ext))).unwrap_or(false)
}

/// Return a file's stem as UTF-8 string.
pub fn stem_str(path: &Path) -> String {
    path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// File size and mtime in whole seconds + nanoseconds.
pub fn stat_key(path: &Path) -> io::Result<(u64, i64, i128)> {
    let meta = fs::metadata(path)?;
    let size = meta.len();
    let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
    let dur = mtime.duration_since(SystemTime::UNIX_EPOCH).unwrap_or(Duration::ZERO);
    Ok((size, dur.as_secs() as i64, dur.as_nanos() as i128))
}

/// Keys added after `config.toml` was first written, with values that change nothing (`config.DEFAULTS`).
pub fn defaults() -> Value {
    json!({
        "timing": { "drops": true },
        "video": { "encoder": "cpu" },
        "react": { "camera": 1.0, "kick_light": 1.0, "flash": 1.0 },
        "look": {
            "default": "emblem",
            "emblem_colors": "cover",
            "badge": "",
            "badge_recolor": true,
            "cover_recolor": false,
            "lyrics": true,
            "lyrics_style": "highlight",
            "lyrics_room": true
        },
        "logo": { "picture": "", "opening": true, "circle": true, "credits": true, "recolor": true },
        "added_songs": [],
        "lyrics_off": [],
        "lyrics_styles": {},
        "lyrics_no_parens": [],
        "colors": {},
        "footage": {},
        "found_drops": {}
    })
}

/// Overlay `over` onto `base` in place: objects merge key by key, everything else is replaced whole.
pub fn merge(base: &mut Value, over: &Value) -> Result<(), String> {
    let Some(over_obj) = over.as_object() else {
        return Err("settings must be a table".to_string());
    };
    let Some(base_obj) = base.as_object_mut() else {
        return Err("settings must be a table".to_string());
    };
    for (k, v) in over_obj {
        match base_obj.get_mut(k) {
            Some(existing) if existing.is_object() => {
                if !v.is_object() {
                    return Err(format!("\"{k}\" must be a table"));
                }
                merge(existing, v)?;
            }
            Some(_) if v.is_object() => {
                return Err(format!("\"{k}\" must not be a table"));
            }
            _ => {
                base_obj.insert(k.clone(), v.clone());
            }
        }
    }
    Ok(())
}

/// Convert a `toml::Value` into a `serde_json::Value`, preserving integer vs float types.
pub fn toml_to_json(val: toml::Value) -> Value {
    match val {
        toml::Value::String(s) => Value::String(s),
        toml::Value::Integer(i) => Value::Number(i.into()),
        toml::Value::Float(f) => serde_json::Number::from_f64(f).map(Value::Number).unwrap_or(Value::Null),
        toml::Value::Boolean(b) => Value::Bool(b),
        toml::Value::Datetime(dt) => Value::String(dt.to_string()),
        toml::Value::Array(arr) => Value::Array(arr.into_iter().map(toml_to_json).collect()),
        toml::Value::Table(tbl) => {
            let mut map = Map::new();
            for (k, v) in tbl {
                map.insert(k, toml_to_json(v));
            }
            Value::Object(map)
        }
    }
}

/// Replace `dst` with `src`, retrying briefly on Windows `PermissionDenied` while another process holds `dst`.
pub fn replace_retry(src: &Path, dst: &Path, tries: usize) -> io::Result<()> {
    let attempts = tries.max(1);
    for k in 0..attempts {
        match fs::rename(src, dst) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied && k + 1 < attempts => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

/// Write `data` to `path` atomically: temp file beside it, flushed and synced, then renamed over `path`.
pub fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)?;
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = path.with_file_name(format!("{name}.{}.tmp", std::process::id()));
    let write_res = (|| -> io::Result<()> {
        let mut f = fs::File::create(&tmp)?;
        io::Write::write_all(&mut f, data)?;
        f.sync_all()?;
        drop(f);
        replace_retry(&tmp, path, 20)
    })();
    if write_res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    write_res
}

/// Load settings from `config.toml`, optional `user.json`, and optional `overrides`.
pub fn load(overrides: Option<&Value>, root: &Path, include_user: bool) -> Result<Value, String> {
    let mut cfg = defaults();
    let toml_path = root.join("config.toml");
    let toml_text = fs::read_to_string(&toml_path).map_err(|e| format!("{}: {e}", toml_path.display()))?;
    let parsed_toml: toml::Value = toml::from_str(&toml_text).map_err(|e| format!("{}: {e}", toml_path.display()))?;
    merge(&mut cfg, &toml_to_json(parsed_toml))?;

    let user_path = root.join("user.json");
    if include_user && user_path.is_file() {
        let user_text = fs::read_to_string(&user_path).map_err(|e| format!("{}: {e}", user_path.display()))?;
        let parsed_user: Value = serde_json::from_str(user_text.strip_prefix('\u{feff}').unwrap_or(&user_text))
            .map_err(|e| format!("{} is damaged ({e}). Reset the settings, or fix or delete that file.", user_path.display()))?;
        merge(&mut cfg, &parsed_user).map_err(|e| format!("{} is damaged ({e}). Reset the settings, or fix or delete that file.", user_path.display()))?;
    }
    if let Some(over) = overrides {
        merge(&mut cfg, over)?;
    }
    if let Some(obj) = cfg.as_object_mut() {
        for key in ["songs_dir", "output_dir"] {
            if let Some(Value::String(s)) = obj.get(key)
                && !s.is_empty()
            {
                let norm = expand_tilde(s);
                obj.insert(key.to_string(), Value::String(norm.to_string_lossy().into_owned()));
            }
        }
    }
    Ok(cfg)
}

/// Every look's name as a video of it is named (`Song (Opal).mp4`), lowercased (`config._look_names`).
pub fn look_names(root: &Path) -> HashSet<String> {
    let re = Regex::new(r#""title"\s*:\s*"([^"]*)""#).expect("valid regex");
    let mut names = HashSet::new();
    let Ok(entries) = fs::read_dir(root.join("shaders").join("scenes")) else {
        return names;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("glsl")) != Some(true) {
            continue;
        }
        let stem = stem_str(&p);
        let Ok(content) = fs::read_to_string(&p) else {
            continue;
        };
        let head: String = content.chars().take(800).collect();
        let title = re.captures(&head).and_then(|c| c.get(1).map(|m| m.as_str())).filter(|t| !t.is_empty()).unwrap_or(&stem);
        let cleaned: String = title.chars().filter(|c| !matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')).collect();
        let cleaned = cleaned.trim();
        let label = if cleaned.is_empty() { "again" } else { cleaned };
        names.insert(label.to_lowercase());
        names.insert(stem.to_lowercase());
    }
    names
}

/// `{song: its video}` for songs that have one in `out_dir` (`config.made`).
pub fn made(root: &Path, out_dir: &Path, songs: &[PathBuf]) -> HashMap<PathBuf, PathBuf> {
    let Ok(entries) = fs::read_dir(out_dir) else {
        return HashMap::new();
    };
    let mut files: HashMap<String, PathBuf> = HashMap::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if p.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("mp4")) == Some(true)
            && let Some(name) = p.file_name()
        {
            files.insert(name.to_string_lossy().to_lowercase(), p);
        }
    }
    let suffix_num = Regex::new(r" \d+$").expect("valid regex");
    let mut names_cache: Option<HashSet<String>> = None;
    let mut out = HashMap::new();
    for song in songs {
        let stem = stem_str(song);
        let own_key = format!("{stem}.mp4").to_lowercase();
        if let Some(own) = files.get(&own_key) {
            out.insert(song.clone(), own.clone());
            continue;
        }
        let pre = format!("{stem} (").to_lowercase();
        let mut others: Vec<&PathBuf> = Vec::new();
        for (low, p) in &files {
            if low.starts_with(&pre) && low.ends_with(").mp4") && !low.ends_with(".part.mp4") {
                let names = names_cache.get_or_insert_with(|| look_names(root));
                let inner = &low[pre.len()..low.len() - ").mp4".len()];
                if names.contains(inner) || names.contains(suffix_num.replace(inner, "").as_ref()) {
                    others.push(p);
                }
            }
        }
        if let Some(newest) = others.into_iter().max_by_key(|p| fs::metadata(p).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH)) {
            out.insert(song.clone(), newest.clone());
        }
    }
    out
}

/// The newest video of a song in `out_dir`, by its own name or with a look's.
pub fn newest(root: &Path, out_dir: &Path, song: &Path) -> Option<PathBuf> {
    let stem = stem_str(song).to_lowercase();
    let suffix_num = Regex::new(r" \d+$").expect("valid regex");
    let names = look_names(root);
    let of_song = |video: &Path| {
        let name = stem_str(video).to_lowercase();
        let look = name.strip_prefix(&format!("{stem} (")).and_then(|rest| rest.strip_suffix(')'));
        name == stem || look.is_some_and(|look| names.contains(look) || names.contains(suffix_num.replace(look, "").as_ref()))
    };
    let videos = fs::read_dir(out_dir).ok()?.flatten().map(|entry| entry.path());
    let videos = videos.filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp4")) && of_song(p));
    videos.max_by_key(|p| fs::metadata(p).and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH))
}

/// Join `output_dir` relative to `root` (matching Python `config.ROOT / cfg["output_dir"]`).
pub fn resolve_output_dir(root: &Path, output_dir: &str) -> PathBuf {
    let p = Path::new(output_dir);
    if p.is_absolute() { p.to_path_buf() } else { root.join(p) }
}

/// Resolve the songs folder, videos folder, sorted song list, and `{song: video}` map (`api._world`).
pub fn world(root: &Path, cfg: &Value) -> (Option<PathBuf>, PathBuf, Vec<PathBuf>, HashMap<PathBuf, PathBuf>) {
    let songs_dir = cfg.get("songs_dir").and_then(Value::as_str).filter(|s| !s.is_empty()).map(PathBuf::from);
    let out_raw = cfg.get("output_dir").and_then(Value::as_str).unwrap_or("output");
    let out_dir = resolve_output_dir(root, out_raw);
    let mut songs = Vec::new();
    if let Some(dir) = &songs_dir
        && dir.is_dir()
        && let Ok(entries) = fs::read_dir(dir)
    {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() && is_song_ext(&p) {
                songs.push(p);
            }
        }
    }
    let mut have: HashSet<String> = songs.iter().map(|s| stem_str(s).to_lowercase()).collect();
    if let Some(added) = cfg.get("added_songs").and_then(Value::as_array) {
        for item in added {
            let Some(name) = item.as_str() else { continue };
            let p = expand_tilde(name);
            let stem_low = stem_str(&p).to_lowercase();
            if p.is_file() && is_song_ext(&p) && !have.contains(&stem_low) && !inside(&p, &out_dir) {
                have.insert(stem_low);
                songs.push(p);
            }
        }
    }
    songs.sort_by_key(|p| p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default());
    let done = made(root, &out_dir, &songs);
    (songs_dir, out_dir, songs, done)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_validates_table_shapes() {
        let mut base = defaults();
        assert!(merge(&mut base, &json!("nope")).is_err());
        assert!(merge(&mut base, &json!({ "video": "high" })).is_err());
        assert!(merge(&mut base, &json!({ "added_songs": {} })).is_err());
        merge(&mut base, &json!({ "video": { "encoder": "gpu" }, "added_songs": ["a.wav"] })).unwrap();
        assert_eq!(base["video"]["encoder"], "gpu");
        assert_eq!(base["timing"]["drops"], true);
        assert_eq!(base["added_songs"], json!(["a.wav"]));
    }

    #[test]
    fn write_atomic_replaces_existing_file() {
        let dir = std::env::temp_dir().join(format!("wf-cfg-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("sub").join("file.json");
        write_atomic(&path, b"first").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "first");
        write_atomic(&path, b"second").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "second");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn inside_handles_case_and_parents() {
        let dir = std::env::temp_dir().join(format!("wf-inside-test-{}", std::process::id()));
        let sub = dir.join("Songs");
        let _ = fs::create_dir_all(&sub);
        let child = sub.join("sub").join("..").join("track.flac");
        assert!(inside(&child, &sub));
        if cfg!(windows) {
            let upper = PathBuf::from(sub.to_string_lossy().to_uppercase());
            assert!(inside(&child, &upper));
        }
        assert!(!inside(&dir, &sub));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn made_distinguishes_remade_looks_from_editions() {
        let dir = std::env::temp_dir().join(format!("wf-made-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let scenes = dir.join("shaders").join("scenes");
        let out = dir.join("output");
        fs::create_dir_all(&scenes).unwrap();
        fs::create_dir_all(&out).unwrap();
        fs::write(scenes.join("opal.glsl"), r#"/* meta {"title": "Opal"} */"#).unwrap();
        let s1 = PathBuf::from("Song.flac");
        let s2 = PathBuf::from("Unseen.flac");
        fs::write(out.join("Song (Opal).mp4"), b"1").unwrap();
        std::thread::sleep(Duration::from_millis(20));
        fs::write(out.join("Song (Opal 2).mp4"), b"2").unwrap();
        fs::write(out.join("Unseen (Halloween Edition).mp4"), b"3").unwrap();
        let got = made(&dir, &out, &[s1.clone(), s2.clone()]);
        assert_eq!(got.get(&s1).and_then(|p| p.file_name()).and_then(|n| n.to_str()), Some("Song (Opal 2).mp4"));
        assert!(!got.contains_key(&s2));
        let _ = fs::remove_dir_all(&dir);
    }
}
