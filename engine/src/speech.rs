//! What times lyrics by listening: the speech model and the program that runs it, whisper.cpp. Downloaded once, on
//! request, to `%LOCALAPPDATA%\WaveForm\speech`: pinned files, each checked against its SHA-256 before it is used. They
//! are not in the installer: only songs with lyrics need them, and every update would carry them again.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::api::say;
#[cfg(windows)]
use crate::http;

#[cfg(not(windows))]
mod http {
    pub fn get(_: &str, _: &mut dyn FnMut(&[u8]) -> Result<(), String>) -> Result<(), String> {
        Err("lyrics are timed by listening on Windows only".into())
    }
}

struct Download {
    name: &'static str,
    url: &'static str,
    bytes: u64,
    sha256: &'static str,
    /// The libraries to unpack from it, by how their names start. Empty: it is no archive.
    libraries: &'static [&'static str],
}

/// whisper.cpp 1.9.6, its Windows build. After a change: `whisper.rs` holds the layouts of its structures.
const LIBRARY: Download = Download {
    name: "whisper.cpp-b5907",
    url: "https://github.com/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-x64.zip",
    bytes: 9_168_428,
    sha256: "ecca07b277d943e9b9f4712856a144b857271a6b333104e511e1988e80db582b",
    libraries: &["ggml", "whisper"],
};
/// What runs it on graphics cards of any make (Vulkan). whisper.cpp's own releases have none for Windows. This one is
/// llama.cpp's, whose ggml folder at this release is the same as whisper.cpp's above: they change together.
const CARD: Download = Download {
    name: "llama.cpp-b12359-vulkan",
    url: "https://github.com/ggml-org/llama.cpp/releases/download/b12359/llama-b12359-bin-win-vulkan-x64.zip",
    bytes: 38_090_643,
    sha256: "e8d18c6e4210cca87e7307c2ea78363ac8d158e4e1397358ec96ab70b53a0d5e",
    libraries: &["ggml-vulkan"],
};
/// Whisper large-v3 turbo with 8-bit weights.
const MODEL: Download = Download {
    name: "ggml-large-v3-turbo-q8_0.bin",
    url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo-q8_0.bin",
    bytes: 874_188_075,
    sha256: "317eb69c11673c9de1e1f0d459b253999804ec71ac4c23c17ecf5fbe24e259a1",
    libraries: &[],
};
const ALL: [Download; 3] = [LIBRARY, CARD, MODEL];

impl Download {
    /// Where it is kept: an archive's folder, or the file itself.
    fn path(&self) -> PathBuf {
        folder().join(self.name)
    }

    fn is_here(&self) -> bool {
        let path = self.path();
        if self.libraries.is_empty() { fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() == self.bytes) } else { path.join("complete").is_file() }
    }
}

/// Where WaveForm keeps what it downloads.
pub(crate) fn local() -> PathBuf {
    let base = ["LOCALAPPDATA", "USERPROFILE"].iter().find_map(|name| std::env::var_os(name).filter(|v| !v.is_empty()));
    PathBuf::from(base.unwrap_or_default()).join("WaveForm")
}

fn folder() -> PathBuf {
    local().join("speech")
}

/// The folder of the library that runs the model.
pub fn library() -> PathBuf {
    LIBRARY.path()
}

/// The part of the library that runs the model on the graphics card.
pub fn card() -> PathBuf {
    CARD.path().join("ggml-vulkan.dll")
}

pub fn model() -> PathBuf {
    MODEL.path()
}

/// Lyrics can be timed.
pub fn ready() -> bool {
    to_fetch() == 0
}

/// How many bytes `fetch` still has to download (0: ready).
pub fn to_fetch() -> u64 {
    ALL.iter().filter(|d| !d.is_here()).map(|d| d.bytes).sum()
}

/// `url` to `to`, checked against its SHA-256 before it takes that name. `got`: how many bytes came with each piece.
pub(crate) fn download(url: &str, to: &Path, sha256: &str, got: &mut dyn FnMut(u64)) -> Result<(), String> {
    let name = to.file_name().unwrap_or_default().to_string_lossy();
    let part = to.with_file_name(format!("{name}.part"));
    let mut file = fs::File::create(&part).map_err(|e| format!("{}: {e}", part.display()))?;
    let mut hash = Sha256::new();
    let came = http::get(url, &mut |piece| {
        hash.update(piece);
        got(piece.len() as u64);
        file.write_all(piece).map_err(|e| e.to_string())
    });
    drop(file);
    let checked = came.map_err(|e| format!("{name} did not download: {e}")).and_then(|()| {
        let right = format!("{:x}", hash.finalize()) == sha256;
        right.then_some(()).ok_or_else(|| format!("{name} did not download correctly (its checksum is wrong); try again"))
    });
    if checked.is_err() {
        let _ = fs::remove_file(&part);
    }
    checked.and_then(|()| fs::rename(&part, to).map_err(|e| format!("{}: {e}", to.display())))
}

/// Downloads what is missing; `say`: bytes done and bytes in all, as it goes. Nothing unchecked is ever used. What was
/// finished stays: a second try goes on from there.
pub fn fetch(say: &mut dyn FnMut(u64, u64)) -> Result<(), String> {
    let (total, mut done) = (to_fetch(), 0);
    let mut got = |bytes| {
        done += bytes;
        say(done, total);
    };
    let failed = |e: std::io::Error| format!("{}: {e}", folder().display());
    fs::create_dir_all(folder()).map_err(failed)?;
    for item in ALL.iter().filter(|d| !d.is_here()) {
        let path = item.path();
        if item.libraries.is_empty() {
            download(item.url, &path, item.sha256, &mut got)?;
            continue;
        }
        let archive = folder().join(format!("{}.zip", item.name));
        download(item.url, &archive, item.sha256, &mut got)?;
        fs::create_dir_all(&path).map_err(failed)?;
        for (name, bytes) in unzip(&fs::read(&archive).map_err(failed)?).ok_or("the speech program cannot be unpacked")? {
            // The archives also have programs and other libraries, which nothing here uses.
            let name = name.rsplit('/').next().unwrap_or_default();
            if name.ends_with(".dll") && item.libraries.iter().any(|start| name.starts_with(start)) {
                fs::write(path.join(name), bytes).map_err(failed)?;
            }
        }
        fs::write(path.join("complete"), item.sha256).map_err(failed)?;
        let _ = fs::remove_file(archive);
    }
    Ok(())
}

/// The files of a zip archive (of one whose checksum was right: plain or deflated files, no zip64).
fn unzip(zip: &[u8]) -> Option<Vec<(String, Vec<u8>)>> {
    let two = |at: usize| Some(u16::from_le_bytes(zip.get(at..at + 2)?.try_into().ok()?) as usize);
    let four = |at: usize| Some(u32::from_le_bytes(zip.get(at..at + 4)?.try_into().ok()?) as usize);
    let end = zip.windows(4).rposition(|w| w == b"PK\x05\x06")?;
    let mut at = four(end + 16)?;
    let mut files = Vec::new();
    for _ in 0..two(end + 10)? {
        let (method, packed, size) = (two(at + 10)?, four(at + 20)?, four(at + 24)?);
        let name_length = two(at + 28)?;
        let name = String::from_utf8_lossy(zip.get(at + 46..at + 46 + name_length)?).into_owned();
        let local = four(at + 42)?;
        let start = local + 30 + two(local + 26)? + two(local + 28)?;
        let data = zip.get(start..start + packed)?;
        let mut file = Vec::with_capacity(size);
        match method {
            0 => file.extend_from_slice(data),
            8 => drop(flate2::read::DeflateDecoder::new(data).read_to_end(&mut file).ok()?),
            _ => return None,
        }
        if file.len() != size {
            return None;
        }
        files.push((name, file));
        at += 46 + name_length + two(at + 30)? + two(at + 32)?;
    }
    Some(files)
}

/// Runs a download and says four times a second how far it is.
pub(crate) fn telling(fetch: impl FnOnce(&mut dyn FnMut(u64, u64)) -> Result<(), String>) -> Result<(), String> {
    let mut last: Option<Instant> = None;
    fetch(&mut |done, total| {
        if done >= total || last.is_none_or(|t| t.elapsed() >= Duration::from_millis(250)) {
            last = Some(Instant::now());
            say(&json!({ "event": "progress", "done": done, "total": total }));
        }
    })
}

/// The `speech` command: is what times lyrics here. `"fetch": true` downloads what is missing first.
pub fn command(req: &Value) -> Result<i32, String> {
    if req["fetch"] == true {
        telling(fetch)?;
    }
    say(&json!({ "ready": ready(), "to_fetch": to_fetch() }));
    Ok(0)
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;

    use super::*;

    /// Answers one request on this machine and gives the address to ask.
    fn serve(answer: Vec<u8>) -> String {
        let server = TcpListener::bind("127.0.0.1:0").expect("a free port");
        let address = server.local_addr().expect("an address");
        std::thread::spawn(move || {
            let (mut client, _) = server.accept().expect("a request");
            let mut asked = [0; 4096];
            let _ = client.read(&mut asked);
            let _ = client.write_all(&answer);
        });
        format!("http://{address}/file.bin")
    }

    #[test]
    fn a_download_is_kept_only_when_its_checksum_is_right() {
        let body = vec![7u8; 300_000];
        let answer = [b"HTTP/1.1 200 OK\r\nContent-Length: 300000\r\nConnection: close\r\n\r\n".to_vec(), body.clone()].concat();
        let right = format!("{:x}", Sha256::digest(&body));
        let dir = std::env::temp_dir().join(format!("wf-speech-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("a folder");
        let to = dir.join("file.bin");
        let nothing = || fs::read_dir(&dir).expect("the folder").count() == 0;

        let mut bytes = 0;
        let wrong = download(&serve(answer.clone()), &to, &right.replace(&right[..1], "x"), &mut |n| bytes += n);
        assert!(wrong.unwrap_err().contains("checksum is wrong") && bytes == 300_000 && nothing());
        // Cut short, and refused.
        assert!(download(&serve(answer[..200_000].to_vec()), &to, &right, &mut |_| ()).is_err() && nothing());
        let refused = download(&serve(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".to_vec()), &to, &right, &mut |_| ());
        assert!(refused.unwrap_err().contains("error 404") && nothing());

        download(&serve(answer), &to, &right, &mut |_| ()).expect("a good download");
        assert_eq!(fs::read(&to).expect("the file"), body);
        fs::remove_dir_all(dir).expect("removed");
    }

    #[test]
    fn unzips_plain_and_deflated_files() {
        // Two files as Python's zipfile writes them: "a.txt" stored, "d/b.txt" deflated.
        let mut packed = Vec::new();
        flate2::read::DeflateEncoder::new(&[b'b'; 500][..], flate2::Compression::default()).read_to_end(&mut packed).expect("packed");
        let (mut zip, mut directory) = (Vec::new(), Vec::new());
        for (name, method, data, size) in [("a.txt", 0u16, b"hello".to_vec(), 5u32), ("d/b.txt", 8, packed, 500)] {
            let at = zip.len() as u32;
            let sizes = [[0; 4], (data.len() as u32).to_le_bytes(), size.to_le_bytes()].concat();
            let common = [&method.to_le_bytes()[..], &[0; 4], &sizes, &(name.len() as u16).to_le_bytes(), &[0; 2]].concat();
            zip.extend([b"PK\x03\x04\x14\0\0\0", &common[..], name.as_bytes(), &data].concat());
            directory.extend([b"PK\x01\x02\x14\0\x14\0\0\0", &common[..], &[0; 10], &at.to_le_bytes(), name.as_bytes()].concat());
        }
        let start = zip.len() as u32;
        zip.extend(&directory);
        zip.extend([&b"PK\x05\x06\0\0\0\0\x02\0\x02\0"[..], &(directory.len() as u32).to_le_bytes(), &start.to_le_bytes(), &[0; 2]].concat());
        assert_eq!(unzip(&zip), Some(vec![("a.txt".into(), b"hello".to_vec()), ("d/b.txt".into(), vec![b'b'; 500])]));
        assert_eq!(unzip(b"not an archive"), None);
    }
}
