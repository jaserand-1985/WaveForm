//! CLI entry point for `waveform-engine`, matching `python -m stviz.api`.

use std::env;
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::ExitCode;

use serde_json::{Value, json};
use waveform_engine::api;

fn main() -> ExitCode {
    let mut args = env::args().skip(1).peekable();
    let mut root: Option<PathBuf> = None;
    let mut positional: Vec<String> = Vec::new();
    while let Some(arg) = args.next() {
        if arg == "--root" {
            match args.next() {
                Some(dir) => root = Some(PathBuf::from(dir)),
                None => {
                    api::say(&json!({ "event": "error", "message": "--root requires a directory path" }));
                    return ExitCode::from(2);
                }
            }
        } else if let Some(dir) = arg.strip_prefix("--root=") {
            root = Some(PathBuf::from(dir));
        } else {
            positional.push(arg);
        }
    }
    let root = root
        .or_else(|| env::var_os("WAVEFORM_ROOT").map(PathBuf::from))
        .unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let cmd = positional.first().map(String::as_str).unwrap_or("");
    let req: Value = if matches!(cmd, "info" | "checks" | "encoders" | "") {
        json!({})
    } else {
        let raw = if let Some(path) = positional.get(1) {
            match fs::read_to_string(path) {
                Ok(s) => s,
                Err(e) => {
                    api::say(&json!({ "event": "error", "message": e.to_string() }));
                    return ExitCode::from(2);
                }
            }
        } else {
            let mut bytes = Vec::new();
            if let Err(e) = io::stdin().read_to_end(&mut bytes) {
                api::say(&json!({ "event": "error", "message": e.to_string() }));
                return ExitCode::from(2);
            }
            String::from_utf8_lossy(&bytes).into_owned()
        };
        let trimmed = raw.strip_prefix('\u{feff}').unwrap_or(&raw);
        let parsed: Value = if trimmed.trim().is_empty() {
            json!({})
        } else {
            match serde_json::from_str(trimmed) {
                Ok(v) => v,
                Err(e) => {
                    api::say(&json!({ "event": "error", "message": format!("the request is not JSON: {e}") }));
                    return ExitCode::from(2);
                }
            }
        };
        if !parsed.is_object() {
            api::say(&json!({ "event": "error", "message": "the request must be a JSON object" }));
            return ExitCode::from(2);
        }
        parsed
    };
    let code = api::dispatch(&root, cmd, &req);
    ExitCode::from(code as u8)
}
