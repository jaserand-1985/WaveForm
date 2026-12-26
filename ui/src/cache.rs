//! Pictures on disk: song covers and look stills, in %LOCALAPPDATA%\WaveForm. A still's file name
//! is a hash of everything that changes the picture (song, its file's age and size, visual, moment,
//! the shader's age, WaveForm's own), so a changed shader or cover gets a new picture and nothing else is redone.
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

/// Which file it is now, as `forget_times` remembers it: when it was written, in billionths of a second since 1970, for two may be
/// written in one second, and its size in bytes. (0, 0) when it is not there.
pub fn stamp(path: &Path) -> (u64, u64) {
    match TIMES.lock() {
        Ok(mut times) => *times.get_or_insert_default().entry(path.to_path_buf()).or_insert_with(|| read_stamp(path)),
        Err(_) => read_stamp(path),
    }
}

fn read_stamp(path: &Path) -> (u64, u64) {
    std::fs::metadata(path).ok().map_or((0, 0), |m| {
        let written = m.modified().ok().and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok());
        (written.map_or(0, |since| u64::try_from(since.as_nanos()).unwrap_or(u64::MAX)), m.len())
    })
}

fn modified(path: &Path) -> u64 {
    stamp(path).0
}

/// FNV-1a: a stable 64-bit name for a key (std's hasher is not stable across builds).
pub fn fnv(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ byte as u64).wrapping_mul(0x0100_0000_01b3))
}

/// When this WaveForm was built. The engine is in it, and any change to it may change a picture (the drop finder, the
/// badge, how a cover is dressed): a still made by another build is not shown as today's.
fn engine_age() -> u64 {
    static PROGRAM: std::sync::LazyLock<PathBuf> = std::sync::LazyLock::new(|| std::env::current_exe().unwrap_or_default());
    modified(&PROGRAM)
}

/// The file a still of `visual` on `song` at `moment` is (or will be) kept in. `look` is what else
/// changes the picture: the colours and ring settings, and the song's drop list (the "drop" moment).
pub fn still_path(engine_root: &Path, song_title: &str, song_file: &str, visual: &str, moment: &str, look: &str) -> PathBuf {
    let shader = engine_root.join("shaders").join("scenes").join(format!("{visual}.glsl"));
    let (age, size) = stamp(Path::new(song_file));
    let key = format!("{song_title}|{age}:{size}|{visual}|{}|{}|{moment}|{look}", modified(&shader), engine_age());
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

/// What timed lyrics up to version 0.1.0.74, in the `speech` folder: Python's packages and their form of the model
/// (1.7 GB together). Nothing uses them now, and only a click on Delete in Settings takes them away.
fn old_speech(speech: &Path) -> Vec<PathBuf> {
    // wheels: the packages as downloaded, left there by a download that did not end.
    let old = |name: &str| {
        matches!(name, "large-v3-turbo" | "wheels") || name.strip_prefix("packages-cp").is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()))
    };
    let folders = std::fs::read_dir(speech).into_iter().flatten().flatten().filter(|f| f.file_type().is_ok_and(|t| t.is_dir()));
    folders.filter(|f| old(&f.file_name().to_string_lossy())).map(|f| f.path()).collect()
}

/// How much they take.
pub fn old_speech_bytes(speech: &Path) -> u64 {
    fn bytes(folder: &Path) -> u64 {
        let files = std::fs::read_dir(folder).into_iter().flatten().flatten();
        files.map(|f| f.metadata().map_or(0, |m| if m.is_dir() { bytes(&f.path()) } else { m.len() })).sum()
    }
    old_speech(speech).iter().map(|folder| bytes(folder)).sum()
}

pub fn delete_old_speech(speech: &Path) {
    for folder in old_speech(speech) {
        let _ = std::fs::remove_dir_all(folder); // what stays is still counted, and offered again
    }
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

    /// A file written over another one within the same second, or of the same time and another size, is another file.
    #[test]
    fn a_file_written_again_has_another_stamp() {
        let file = std::env::temp_dir().join(format!("waveform-stamp-{}.bin", std::process::id()));
        let at = SystemTime::UNIX_EPOCH + Duration::new(1_800_000_000, 100);
        let write = |bytes: &[u8], at: SystemTime| {
            std::fs::write(&file, bytes).unwrap();
            std::fs::File::options().append(true).open(&file).unwrap().set_modified(at).unwrap();
            read_stamp(&file)
        };
        let first = write(b"one", at);
        assert_eq!(first, (1_800_000_000_000_000_100, 3));
        assert_ne!(write(b"two", at + Duration::from_millis(400)), first);
        assert_ne!(write(b"three", at), first);
        assert_eq!(write(b"one", at), first);
        std::fs::remove_file(&file).unwrap();
        assert_eq!(read_stamp(&file), (0, 0));
    }

    #[test]
    fn only_the_old_speech_files_are_counted_and_deleted() {
        let speech = std::env::temp_dir().join(format!("waveform-old-speech-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&speech);
        let ours = ["whisper.cpp-b5907/whisper.dll", "packages-cp/a", "packages-cp314x/a", "ggml-large-v3-turbo-q8_0.bin"];
        for file in ["large-v3-turbo/model.bin", "packages-cp314/av/deep.pyd", "wheels/av.whl"].iter().chain(&ours) {
            let path = speech.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, [0; 100]).unwrap();
        }
        assert_eq!(old_speech_bytes(&speech), 300);
        delete_old_speech(&speech);
        assert_eq!(old_speech_bytes(&speech), 0);
        assert!(ours.iter().all(|file| speech.join(file).is_file()) && !speech.join("large-v3-turbo").exists() && !speech.join("packages-cp314").exists());
        std::fs::remove_dir_all(&speech).unwrap();
        assert_eq!(old_speech_bytes(&speech), 0, "no folder at all");
    }
}
