//! WaveForm.exe as the engine: started with `--engine` it answers and ends, and opens no window. The app starts itself
//! so for everything it asks of the engine (src/engine.rs), and the engine so to listen to a song: a window there would
//! make both wait for ever.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The exit code and the lines `WaveForm.exe --engine <args>` answers `request` with.
fn ask(args: &[&str], request: &str) -> (Option<i32>, String) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut command = Command::new(env!("CARGO_BIN_EXE_WaveForm"));
    // An empty folder for its data: no speech model there, whatever this PC has.
    command.arg("--engine").args(args).current_dir(root).env("LOCALAPPDATA", std::env::temp_dir().join("waveform-no-data"));
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(request.as_bytes()).unwrap();
    let started = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed() > Duration::from_secs(60) {
            child.kill().unwrap();
            panic!("{args:?} did not end");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let done = child.wait_with_output().unwrap();
    (done.status.code(), String::from_utf8(done.stdout).unwrap())
}

#[test]
fn it_answers_and_ends() {
    assert_eq!(ask(&["checks"], ""), (Some(0), "{\"ok\":true,\"problems\":[]}\n".to_string()));
    let (code, answer) = ask(&["speech"], "{}");
    assert!(code == Some(0) && answer.starts_with(r#"{"ready":false,"to_fetch":921"#), "{answer}");
}

#[test]
fn it_says_why_it_cannot() {
    for (args, request, why) in [
        (&["listen"][..], "{}", ""), // how the engine starts it to listen to a song: there is none here
        (&["render"], "[]", "must be a JSON object"),
        (&["no such command"], "{}", "say what to do"),
        (&[], "", "say what to do"),
    ] {
        let (code, answer) = ask(args, request);
        assert!(code == Some(2) && answer.starts_with(r#"{"event":"error""#) && answer.contains(why), "{args:?}: {code:?} {answer}");
    }
}
