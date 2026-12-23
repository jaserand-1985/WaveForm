//! The `lyrics` command: a song's lyrics as they stand, and every change the app's Lyrics sheet makes to them (port of
//! `api.lyrics`, whose comment describes the request and the answer).

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::api::{find_song_path, read_user, say, write_user};
use crate::lyrics::{self, STYLES};
use crate::run::clear;
use crate::{config, speech, timing};

/// The files a song's lyrics are kept in.
struct Files {
    /// The timed lyrics the video shows.
    timed: PathBuf,
    /// Words given in the app.
    text: PathBuf,
    /// The timing that one set by hand replaced.
    before: PathBuf,
}

impl Files {
    /// Timed lyrics that the engine did not write by listening: the owner's, or a timing by hand.
    fn own(&self) -> bool {
        self.timed.is_file() && lyrics::read_text_any(&self.timed).is_ok_and(|text| !lyrics::is_auto(&text))
    }

    fn by_hand(&self) -> Result<bool, String> {
        Ok(self.timed.is_file() && lyrics::is_hand(&read(&self.timed)?))
    }

    /// The whole of the timing, kept beside.
    fn set_aside(&self) -> Result<(), String> {
        replace(&self.timed, &self.timed.with_extension("lrc.old"))
    }
}

fn read(file: &Path) -> Result<String, String> {
    lyrics::read_text_any(file).map_err(|e| format!("{}: {e}", file.display()))
}

fn write(file: &Path, text: &str) -> Result<(), String> {
    config::write_atomic(file, text.as_bytes()).map_err(|e| format!("{}: {e}", file.display()))
}

fn replace(from: &Path, to: &Path) -> Result<(), String> {
    config::replace_retry(from, to, 20).map_err(|e| format!("{}: {e}", to.display()))
}

/// Words given in the app. Those the timing already has leave it as it is. New ones take a timing by hand with them
/// only where they changed; any other timing goes (the owner's own is kept beside).
fn give(files: &Files, title: &str, text: &str, skip: bool) -> Result<(), String> {
    let text = text.replace("\r\n", "\n").trim().to_string();
    let timed = lyrics::is_lrc(&text);
    let mut carried = None;
    if files.timed.is_file() && !text.is_empty() && !timed {
        let body = read(&files.timed).unwrap_or_default();
        let (old, new) = (lyrics::editor_lines(&body), lyrics::written_lines(&text, skip));
        let same = |line: &str| line.split_whitespace().collect::<Vec<_>>().join(" ");
        if !old.is_empty() && old.iter().map(|l| same(&l.text)).eq(new.iter().map(|l| same(l))) {
            return write(&files.text, &(text + "\n"));
        }
        if lyrics::is_hand(&body) {
            let lines = timing::carry_times(&old, &new);
            carried = lines.iter().any(|l| l.t0.is_some()).then(|| (lines, lyrics::clears(&body)));
        }
    }
    if files.own() {
        files.set_aside()?;
    }
    clear(&files.timed)?;
    clear(&files.before)?; // a timing of the old words is no way back
    if timed {
        write(&files.timed, &(text + "\n"))?;
        return clear(&files.text);
    }
    if text.is_empty() {
        return clear(&files.text);
    }
    write(&files.text, &(text + "\n"))?;
    match carried {
        Some((lines, clears)) => write(&files.timed, &timing::hand_lrc(title, &json!(lines), &clears)?),
        None => Ok(()),
    }
}

/// A timing set by hand. The first one keeps the timing it replaces: a copy of its own bytes (a file in another code
/// page stays whole), and the song has timed lyrics at every moment.
fn set_by_hand(files: &Files, title: &str, given: &Value) -> Result<(), String> {
    let clears = if files.timed.is_file() { lyrics::clears(&read(&files.timed)?) } else { Vec::new() };
    let body = timing::hand_lrc(title, &given["lines"], &clears)?;
    if files.timed.is_file() && !files.by_hand()? {
        let old = fs::read(&files.timed).map_err(|e| e.to_string())?;
        config::write_atomic(&files.before, &old).map_err(|e| e.to_string())?;
    }
    write(&files.timed, &body)
}

fn forget_by_hand(files: &Files) -> Result<(), String> {
    if files.by_hand()? {
        files.set_aside()?;
    }
    if files.before.is_file() { replace(&files.before, &files.timed) } else { Ok(()) }
}

/// Changes one of the user's settings that hold something for each song. An empty one is not kept.
fn change(root: &Path, key: &str, edit: impl FnOnce(&mut Map<String, Value>)) -> Result<(), String> {
    let mut user = read_user(root)?;
    edit(&mut user);
    if user.get(key).is_some_and(|v| v.as_array().is_some_and(Vec::is_empty) || v.as_object().is_some_and(Map::is_empty)) {
        user.shift_remove(key);
    }
    write_user(root, &user)
}

/// Puts the song in one of the user's lists of songs, or takes it out.
fn list(root: &Path, key: &str, title: &str, listed: bool) -> Result<(), String> {
    change(root, key, |user| {
        let songs = user.entry(key).or_insert_with(|| json!([]));
        let mut kept = songs.as_array().cloned().unwrap_or_default();
        kept.retain(|t| t != title);
        kept.extend(listed.then(|| json!(title)));
        *songs = json!(kept);
    })
}

fn switch(req: &Value, key: &str) -> Result<Option<bool>, String> {
    req.get(key).map(|v| v.as_bool().ok_or_else(|| format!("\"{key}\" must be true or false"))).transpose()
}

/// Times the written lyrics now. The share of the words heard, when it listened and the timing was kept.
fn time(root: &Path, song: &Path, title: &str, files: &Files, skip: bool) -> Result<Option<f64>, String> {
    let (text, _) = lyrics::written(root, song);
    let text = text.ok_or_else(|| format!("{title} has no lyrics to time: give them in the app, or in the song file's tags"))?;
    if lyrics::is_lrc(&text) {
        write(&files.timed, &text)?;
        return Ok(None);
    }
    if !speech::ready() {
        return Err("The speech model is not downloaded yet (Settings, Lyrics).".into());
    }
    let seen = files.timed.is_file().then(|| read(&files.timed)).transpose()?;
    let mut tell = |x: f64| say(&json!({ "event": "progress", "frac": timing::rounded(x, 3) }));
    let (body, heard) = timing::time_lyrics(song, &text, 0., title, &mut tell, skip)?;
    // A timing by hand saved meanwhile is kept, not written over.
    Ok(timing::write_if_unchanged(&files.timed, &body, seen.as_deref())?.then_some(heard))
}

pub fn command(root: &Path, req: &Value) -> Result<i32, String> {
    let song = find_song_path(root, req.get("song").and_then(Value::as_str).ok_or("missing: 'song'")?)?;
    let title = config::stem_str(&song);
    let timed = lyrics::path_for(root, &title);
    let files = Files { text: lyrics::text_path(root, &title), before: timed.with_file_name(format!("{title}.before.lrc")), timed };
    let skip = |cfg: &Value| lyrics::skip_parens(cfg, &title);

    if let Some(text) = req.get("text") {
        give(&files, &title, text.as_str().unwrap_or_default(), skip(&config::load(None, root, true)?))?;
    }
    if let Some(given) = req.get("timing") {
        set_by_hand(&files, &title, given)?;
    }
    if req.get("forget_timing").and_then(Value::as_bool) == Some(true) {
        forget_by_hand(&files)?;
    }
    if let Some(style) = req.get("style") {
        if !style.is_null() && !style.as_str().is_some_and(|s| STYLES.contains(&s)) {
            return Err(format!("\"style\" must be one of: {}, or null", STYLES.join(", ")));
        }
        change(root, "lyrics_styles", |user| {
            let styles = user.entry("lyrics_styles").or_insert_with(|| json!({}));
            let mut kept = styles.as_object().cloned().unwrap_or_default();
            kept.shift_remove(&title);
            if !style.is_null() {
                kept.insert(title.clone(), style.clone());
            }
            *styles = json!(kept);
        })?;
    }
    if let Some(on) = switch(req, "skip_parens")? {
        list(root, "lyrics_no_parens", &title, on)?;
        if !files.own() {
            clear(&files.timed)?; // it was made with the other choice
        }
        clear(&files.before)?;
    }
    if let Some(on) = switch(req, "on")? {
        list(root, "lyrics_off", &title, !on)?;
    }
    let cfg = config::load(None, root, true)?;
    let heard = match req.get("time").and_then(Value::as_bool) {
        Some(true) => time(root, &song, &title, &files, skip(&cfg))?,
        _ => None,
    };

    let (text, from) = lyrics::written(root, &song);
    let plain = text.as_deref().filter(|t| !lyrics::is_lrc(t));
    let written = plain.map(|t| lyrics::written_lines(t, skip(&cfg))).unwrap_or_default();
    let (mut lines, mut editor, mut kind, mut marked) = (Vec::new(), Vec::new(), None, true);
    if files.timed.is_file() {
        let body = read(&files.timed)?;
        lines = lyrics::parse_lrc(&body, None).into_iter().map(|l| json!([timing::rounded(l.t0, 2), l.text])).collect();
        editor = lyrics::editor_lines(&body);
        let by = if lyrics::is_hand(&body) {
            "hand"
        } else if lyrics::is_auto(&body) {
            "auto"
        } else {
            "own"
        };
        kind = Some(by);
        marked = by != "auto" || lyrics::rules_of(&body).unwrap_or(0) >= 3;
        if by != "own" && !written.is_empty() && !timing::times_lines(&editor, &written) {
            // Lines of the words that the timing lacks: shown without a time, to be set and saved in the editor.
            editor = timing::carry_times(&editor, &written);
        }
    } else if plain.is_none() {
        // The song's own timed lyrics, not copied yet.
        editor = text.as_deref().map(lyrics::editor_lines).unwrap_or_default();
    }
    let off = cfg.get("lyrics_off").and_then(Value::as_array).is_some_and(|off| off.iter().any(|t| t == title.as_str()));
    let mut answer = json!({
        "song": title, "lines": lines, "timed": kind, "marked": marked, "before": files.before.is_file(), "written": text, "from": from,
        "on": !off, "model": speech::ready(), "style": cfg.get("lyrics_styles").and_then(|s| s.get(&title)),
        "default_style": cfg["look"].get("lyrics_style").cloned().unwrap_or_else(|| json!("highlight")), "skip_parens": skip(&cfg),
        "timed_lines": editor, "written_lines": written, "to_fetch": speech::to_fetch(),
    });
    if let Some(heard) = heard {
        answer["heard"] = json!(timing::rounded(heard, 3));
    }
    say(&answer);
    Ok(0)
}
