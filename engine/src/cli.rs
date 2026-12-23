//! The engine's command line, matching `python -m stviz.api`. Two programs answer it: `waveform-engine.exe`, and
//! `WaveForm.exe`, which starts itself again with `FLAG` first for whatever it asks of the engine.

use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;

use serde_json::json;

use crate::api;

/// Tells `WaveForm.exe` to be the engine and open no window. The engine's own program takes it too, and does nothing with it.
pub const FLAG: &str = "--engine";

/// Answers `[--root <folder>] <command> [request file]`, what follows the program's name. Gives the exit code.
pub fn run(args: impl IntoIterator<Item = String>) -> i32 {
    crash_quietly();
    let refuse = |message: &str| {
        api::say(&json!({ "event": "error", "message": message }));
        2
    };
    let mut args = args.into_iter();
    let mut root: Option<PathBuf> = None;
    let mut positional: Vec<String> = Vec::new();
    while let Some(arg) = args.next() {
        if arg == "--root" {
            match args.next() {
                Some(dir) => root = Some(PathBuf::from(dir)),
                None => return refuse("--root requires a directory path"),
            }
        } else if let Some(dir) = arg.strip_prefix("--root=") {
            root = Some(PathBuf::from(dir));
        } else if arg != FLAG {
            positional.push(arg);
        }
    }
    let here = || std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let root = root.or_else(|| std::env::var_os("WAVEFORM_ROOT").map(PathBuf::from)).unwrap_or_else(here);
    let cmd = positional.first().map(String::as_str).unwrap_or("");
    // `stills` and `play` read their requests themselves, as they come.
    let text = match positional.get(1) {
        _ if matches!(cmd, "info" | "checks" | "encoders" | "stills" | "play" | "") => Ok(String::new()),
        Some(path) => fs::read_to_string(path),
        None => {
            let mut bytes = Vec::new();
            io::stdin().read_to_end(&mut bytes).map(|_| String::from_utf8_lossy(&bytes).into_owned())
        }
    };
    match text.map_err(|e| e.to_string()).and_then(|text| api::request(&text)) {
        Ok(req) => api::dispatch(&root, cmd, &req),
        Err(message) => refuse(&message),
    }
}

/// A crash (a graphics driver's, the speech library's) must end this process at once: a window of Windows about it would
/// wait for a click, and the app for this process. Windows still records the crash, for the app's report.
fn crash_quietly() {
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SEM_NOOPENFILEERRORBOX, SetErrorMode};
        use windows_sys::Win32::System::ErrorReporting::{WER_FAULT_REPORTING_NO_UI, WerSetFlags};
        // SAFETY: both only set flags of this process.
        unsafe {
            SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOOPENFILEERRORBOX);
            WerSetFlags(WER_FAULT_REPORTING_NO_UI);
        }
    }
}
