//! Lyrics timed in a process of its own, on the graphics card. When a card gives up (its driver restarts, or has a
//! fault), the library that uses it may end the process. That must cost a second try on the processor, not a batch.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::Stdio;

use serde_json::{Value, json};

use crate::api::say as tell;
use crate::listen::Listener;
use crate::{cli, encode, speech, timing};

/// The engine's command for that process.
pub const COMMAND: &str = "listen";

/// `timing::time_lines` in that process. None: it failed or ended early, for whatever reason.
pub fn time_lines(song: &Path, text: &str, lines: &[String], duration: f64, title: &str, say: &mut dyn FnMut(f64)) -> Option<(String, f64)> {
    let engine = std::env::current_exe().ok()?;
    let mut child = encode::quiet_command(&engine.to_string_lossy()).args([cli::FLAG, COMMAND]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().ok()?;
    let job = json!({ "song": song.to_string_lossy(), "text": text, "lines": lines, "duration": duration, "title": title });
    let (mut stdin, stdout) = (child.stdin.take()?, child.stdout.take()?);
    let _ = stdin.write_all(job.to_string().as_bytes()); // a process that is gone gives no answer either
    drop(stdin);
    let mut answer = None;
    for line in BufReader::new(stdout).lines().map_while(Result::ok) {
        let line: Value = serde_json::from_str(&line).unwrap_or_default();
        if let Some(frac) = line["frac"].as_f64() {
            say(frac);
        } else if let (Some(lrc), Some(heard)) = (line["lrc"].as_str(), line["heard"].as_f64()) {
            answer = Some((lrc.to_string(), heard));
        } // anything else: a driver's own words, or why it failed
    }
    let _ = child.wait();
    answer
}

/// That process.
pub fn command(req: &Value) -> Result<i32, String> {
    let text = |key: &str| req[key].as_str().unwrap_or_default();
    let lines: Vec<String> = req["lines"].as_array().into_iter().flatten().filter_map(|l| Some(l.as_str()?.to_string())).collect();
    let mut ear = Listener::new(&speech::library(), Some(&speech::card()), &speech::model(), Path::new(text("song")), text("text"))?;
    let duration = req["duration"].as_f64().unwrap_or(0.);
    let (lrc, heard) = timing::time_lines(&mut ear, &lines, duration, text("title"), &mut |x| tell(&json!({ "event": "progress", "frac": x })))?;
    tell(&json!({ "lrc": lrc, "heard": heard, "card": ear.on_card() }));
    Ok(0)
}
