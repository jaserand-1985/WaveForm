//! CLI entry point for `waveform-engine`, matching `python -m stviz.api`.

use std::env;
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::ExitCode;

use serde_json::json;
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
    let root = root.or_else(|| env::var_os("WAVEFORM_ROOT").map(PathBuf::from)).unwrap_or_else(|| env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let cmd = positional.first().map(String::as_str).unwrap_or("");
    // `stills` reads its requests itself, as they come.
    let text = match positional.get(1) {
        _ if matches!(cmd, "info" | "checks" | "encoders" | "stills" | "") => Ok(String::new()),
        Some(path) => fs::read_to_string(path),
        None => {
            let mut bytes = Vec::new();
            io::stdin().read_to_end(&mut bytes).map(|_| String::from_utf8_lossy(&bytes).into_owned())
        }
    };
    let req = match text.map_err(|e| e.to_string()).and_then(|text| api::request(&text)) {
        Ok(req) => req,
        Err(message) => {
            api::say(&json!({ "event": "error", "message": message }));
            return ExitCode::from(2);
        }
    };
    let code = api::dispatch(&root, cmd, &req);
    ExitCode::from(code as u8)
}
