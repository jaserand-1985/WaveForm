//! Pictures on disk: song covers and look stills, in %LOCALAPPDATA%\WaveForm. A still's file name
//! is a hash of everything that changes the picture (song, its file's age and size, visual, moment,
//! the shader's age), so a changed shader or cover gets a new picture and nothing else is redone.
//! The size is there because new art put in a song file by a tagger that keeps the file's date
//! changes nothing else.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("WaveForm")
}

pub fn covers_dir() -> PathBuf {
    data_dir().join("covers")
}

pub fn cover_path(title: &str) -> PathBuf {
    covers_dir().join(format!("{title}.jpg"))
}

fn stills_dir() -> PathBuf {
    data_dir().join("stills")
}

/// Files' modified times and sizes, remembered until `forget_times` (each new `info`): still_path runs for every
/// tile on every frame, and asking the disk each time stalls the window on a slow or sleeping drive.
static TIMES: std::sync::Mutex<Option<std::collections::HashMap<PathBuf, (u64, u64)>>> = std::sync::Mutex::new(None);

pub fn forget_times() {
    if let Ok(mut times) = TIMES.lock() {
        *times = None;
    }
}

/// (modified time in seconds, size in bytes); (0, 0) when the file is not there.
fn stamp(path: &Path) -> (u64, u64) {
    let read = || {
        std::fs::metadata(path).ok().map_or((0, 0), |m| {
            let secs = m.modified().ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
            (secs, m.len())
        })
    };
    match TIMES.lock() {
        Ok(mut times) => *times.get_or_insert_default().entry(path.to_path_buf()).or_insert_with(read),
        Err(_) => read(),
    }
}

fn modified(path: &Path) -> u64 {
    stamp(path).0
}

/// FNV-1a: a stable 64-bit name for a key (std's hasher is not stable across builds).
pub fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ byte as u64).wrapping_mul(0x0100_0000_01b3))
}

/// The engine's analysis version (`stviz/preview.py` `_CACHE_V`): a still made from an older analysis (another drop
/// moment, a ring on another frame) is not shown as today's. Bumped with it; a test checks the two agree.
const ANALYSIS_V: u32 = 19;

/// The file a still of `visual` on `song` at `moment` is (or will be) kept in. `look` is what else
/// changes the picture: the colours and ring settings, and the song's drop list (the "drop" moment).
pub fn still_path(engine_root: &Path, song_title: &str, song_file: &str, visual: &str, moment: &str, look: &str) -> PathBuf {
    let shader = engine_root.join("shaders").join("scenes").join(format!("{visual}.glsl"));
    let (age, size) = stamp(Path::new(song_file));
    // The badge is drawn by the engine in every look, including in cached gallery stills.
    let badge = modified(&engine_root.join("stviz").join("badge.py"));
    // cover.py dresses the middle and the backdrop of every look: a still made before it changed is not today's.
    let dress = modified(&engine_root.join("stviz").join("cover.py"));
    let key = format!("{song_title}|{age}:{size}|{visual}|{}|{badge}|{dress}|a{ANALYSIS_V}|{moment}|{look}", modified(&shader));
    stills_dir().join(format!("{:016x}.jpg", fnv(&key)))
}

/// Deletes stills nobody looked at for 60 days (a still's file is touched when it is made).
pub fn prune() {
    // Stills after 60 days unseen; Listen's clips (1.5 MB each, quick to cut again) after 7.
    for (dir, days) in [(stills_dir(), 60), (data_dir().join("audio"), 7)] {
        let Ok(entries) = std::fs::read_dir(dir) else { continue };
        let old = SystemTime::now() - Duration::from_secs(days * 24 * 3600);
        for entry in entries.flatten() {
            if entry.metadata().and_then(|m| m.modified()).is_ok_and(|t| t < old) {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
}

/// A file's modified time in seconds (remembered like the stills' keys).
pub fn file_age(path: &str) -> u64 {
    modified(Path::new(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn still_names_are_stable_and_differ_by_key() {
        assert_eq!(fnv("a"), 0xaf63_dc4c_8601_ec8c);
        let root = Path::new("C:\\no\\such\\folder");
        let a = still_path(root, "Song", "x.mp4", "ocean", "drop", "");
        assert_eq!(a, still_path(root, "Song", "x.mp4", "ocean", "drop", ""));
        assert_ne!(a, still_path(root, "Song", "x.mp4", "ocean", "calm", ""));
        assert_ne!(a, still_path(root, "Song", "x.mp4", "blob", "drop", ""));
        assert_ne!(a, still_path(root, "Song", "x.mp4", "ocean", "drop", "emblem|true|[50.0]"));
    }

    #[test]
    fn the_stills_know_the_engines_analysis_version() {
        let preview = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("stviz").join("preview.py")).unwrap();
        let line = preview.lines().find(|l| l.starts_with("_CACHE_V")).expect("_CACHE_V in preview.py");
        let v: u32 = line.split('=').nth(1).and_then(|r| r.split('#').next()).map(str::trim).and_then(|s| s.parse().ok()).unwrap();
        assert_eq!(v, ANALYSIS_V, "bump ANALYSIS_V with preview._CACHE_V");
    }
}
