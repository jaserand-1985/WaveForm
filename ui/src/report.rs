//! When something goes wrong on someone else's machine: one zip they can send, and what WaveForm keeps so that it has
//! something to put in it. The zip ("WaveForm report.zip", on the Desktop) holds a summary (this WaveForm, the PC: Windows,
//! CPU, memory, graphics cards and their drivers; the crashes of WaveForm Windows recorded, with the module they
//! happened in; graphics driver resets; every time WaveForm closed unexpectedly or its engine stopped, from crashes.txt;
//! the settings), the whole engine.log, and Windows' own crash reports for WaveForm (Report.wer, the small memory dumps
//! beside them, and the newest small dump in CrashDumps: one, under 50 MB). Nothing is sent anywhere.

use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
/// How many things that went wrong crashes.txt keeps.
const HISTORY: usize = 20;

/// Where a report being written leaves its answer: the file, or why there is none.
pub type Slot = std::sync::Arc<std::sync::Mutex<Option<Result<PathBuf, String>>>>;

/// Asks Windows about the PC and its logs. The first line is the Desktop folder.
const SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
"DESKTOP=" + [Environment]::GetFolderPath('Desktop')
"Made: " + (Get-Date -Format 'yyyy-MM-dd HH:mm')
$os = Get-CimInstance Win32_OperatingSystem
"Windows: $($os.Caption) $($os.Version), $([math]::Round($os.TotalVisibleMemorySize / 1MB, 1)) GB memory"
Get-CimInstance Win32_Processor | ForEach-Object { "CPU: $($_.Name.Trim())" }
Get-CimInstance Win32_VideoController | ForEach-Object { "Graphics: $($_.Name), driver $($_.DriverVersion)" }
""
"== Crashes of WaveForm that Windows recorded (14 days, newest first) =="
$found = @(Get-WinEvent -FilterHashtable @{LogName = 'Application'; ProviderName = 'Application Error', 'Application Hang'; StartTime = (Get-Date).AddDays(-14)} |
    Where-Object { $_.Message -match 'WaveForm' } | Select-Object -First 10)
if ($found.Count -eq 0) { "(none)" } else { $found | ForEach-Object { "--- $($_.TimeCreated)`n$($_.Message)" } }
""
"== Graphics driver stopped responding and was reset (14 days, newest first) =="
$found = @(Get-WinEvent -FilterHashtable @{LogName = 'System'; Id = 4101; StartTime = (Get-Date).AddDays(-14)} | Select-Object -First 10)
if ($found.Count -eq 0) { "(none: the graphics driver was not reset)" } else { $found | ForEach-Object { "--- $($_.TimeCreated)  $($_.Message)" } }
"#;

/// Adds Windows' crash reports of WaveForm (its window and its engine; another program's are left out) to the folder
/// $env:WF_STAGE, then zips that folder into $env:WF_ZIP.
const ZIP: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
$dest = Join-Path $env:WF_STAGE 'Windows crash reports'
New-Item -ItemType Directory $dest -Force | Out-Null
Get-ChildItem (Join-Path $env:LOCALAPPDATA 'Microsoft\Windows\WER') -Directory -Recurse -Depth 1 |
    Where-Object { $_.Name -match '^(AppCrash|AppHang|Critical)_' } |
    Where-Object { $w = Join-Path $_.FullName 'Report.wer'; (Test-Path $w) -and ((Get-Content $w -Raw) -match 'WaveForm') } |
    Sort-Object LastWriteTime -Descending | Select-Object -First 10 | ForEach-Object {
        $to = Join-Path $dest $_.Name
        New-Item -ItemType Directory $to -Force | Out-Null
        Get-ChildItem $_.FullName -File | Where-Object { $_.Length -lt 50MB } | Copy-Item -Destination $to
    }
Get-ChildItem (Join-Path $env:LOCALAPPDATA 'CrashDumps') -File -Filter 'WaveForm.exe*' | Where-Object { $_.Length -lt 50MB } |
    Sort-Object LastWriteTime -Descending | Select-Object -First 1 | Copy-Item -Destination $dest
Remove-Item $env:WF_ZIP -Force
Compress-Archive -Path (Join-Path $env:WF_STAGE '*') -DestinationPath $env:WF_ZIP -Force -ErrorAction Stop
"#;

fn marker() -> PathBuf {
    crate::cache::data_dir().join("running.txt")
}

fn history() -> PathBuf {
    crate::cache::data_dir().join("crashes.txt")
}

fn screenshot_run() -> bool {
    std::env::var_os("WAVEFORM_SCREENSHOT").is_some()
}

/// At start: what the last run was doing if it did not close properly (a crash, or Windows stopped); that goes into the
/// history too, at the time the marker was last written. Then a new marker. Not for screenshot runs, which run beside
/// an open WaveForm.
pub fn started() -> Option<String> {
    if screenshot_run() {
        return None;
    }
    let last = std::fs::read_to_string(marker()).ok().filter(|t| !t.trim().is_empty());
    if let Some(doing) = &last {
        let when = std::fs::metadata(marker()).and_then(|m| m.modified()).unwrap_or_else(|_| SystemTime::now());
        remember_at(when, &format!("closed unexpectedly. {doing}"));
    }
    note("open");
    last
}

/// What WaveForm is doing now, kept for the next start in case it ends here (a render: the song and how far).
pub fn note(doing: &str) {
    if screenshot_run() || cfg!(test) {
        return;
    }
    let _ = std::fs::create_dir_all(crate::cache::data_dir());
    let _ = std::fs::write(marker(), format!("WaveForm {}: {doing}", crate::VERSION));
}

/// A clean close: no marker.
pub fn closed() {
    if !screenshot_run() {
        let _ = std::fs::remove_file(marker());
    }
}

/// Something that went wrong, for the history every report carries (the engine stopping, say).
pub fn remember(what: &str) {
    remember_at(SystemTime::now(), what);
}

fn remember_at(when: SystemTime, what: &str) {
    if screenshot_run() {
        return;
    }
    let old = std::fs::read_to_string(history()).unwrap_or_default();
    let mut entries: Vec<String> = old.split("\n\n").map(str::trim).filter(|e| !e.is_empty()).map(str::to_string).collect();
    entries.push(format!("{} UTC  {what}", utc(when)));
    let keep = entries.split_off(entries.len().saturating_sub(HISTORY));
    let _ = std::fs::create_dir_all(crate::cache::data_dir());
    let _ = std::fs::write(history(), keep.join("\n\n") + "\n");
}

/// "2026-12-09 21:14", in UTC (no time zone needed to read it).
fn utc(when: SystemTime) -> String {
    let secs = when.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Days since 1970 to the calendar date (Howard Hinnant's civil_from_days).
    let z = days + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {:02}:{:02}", rest / 3600, rest % 3600 / 60)
}

/// Writes the report zip and returns where. Takes a few seconds (PowerShell asks Windows and zips): call it off the
/// UI thread.
pub fn write(last_run: Option<&str>, settings: &str) -> Result<PathBuf, String> {
    let powershell = |script: &str| {
        let mut command = Command::new("powershell");
        command.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]).creation_flags(CREATE_NO_WINDOW);
        command
    };
    let out =
        powershell(SCRIPT).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_else(|e| format!("(Windows could not be asked: {e})"));
    let (desktop, pc) = match out.split_once('\n') {
        Some((first, rest)) if first.starts_with("DESKTOP=") => (first.trim_start_matches("DESKTOP=").trim().to_string(), rest.to_string()),
        _ => (String::new(), out),
    };
    let data = crate::cache::data_dir();
    let history = std::fs::read_to_string(history()).unwrap_or_default();
    let summary = format!(
        "WaveForm {version} report\n\n{pc}\n\n== Everything that went wrong, oldest first (crashes.txt) ==\n{history}\n\n\
         == When WaveForm last closed unexpectedly, it was ==\n{last}\n\n== Settings ==\n{settings}\n\n\
         The whole engine.log and Windows' own crash reports are in this zip too.\n",
        version = crate::VERSION,
        pc = pc.trim_end(),
        history = if history.trim().is_empty() { "(nothing yet)" } else { history.trim_end() },
        last = last_run.unwrap_or("(it did not)"),
    );
    // A fresh folder with what goes in, then the zip of it.
    let stage = data.join("report");
    let _ = std::fs::remove_dir_all(&stage);
    std::fs::create_dir_all(&stage).map_err(|e| format!("The report could not be put together in {}: {e}", stage.display()))?;
    let crlf = |text: &str| text.replace("\r\n", "\n").replace('\n', "\r\n");
    std::fs::write(stage.join("WaveForm report.txt"), crlf(&summary)).map_err(|e| format!("The report could not be written: {e}"))?;
    let _ = std::fs::copy(data.join("engine.log"), stage.join("engine.log"));
    let _ = std::fs::copy(data.join("crashes.txt"), stage.join("crashes.txt"));
    let folder = Some(PathBuf::from(desktop)).filter(|p| p.is_dir()).unwrap_or_else(|| data.clone());
    let zip = folder.join("WaveForm report.zip");
    let zipped = powershell(ZIP).env("WF_STAGE", &stage).env("WF_ZIP", &zip).output();
    let _ = std::fs::remove_dir_all(&stage);
    match zipped {
        Ok(o) if zip.is_file() => {
            let _ = o;
            Ok(zip)
        }
        Ok(o) => Err(format!("The report could not be zipped: {}", String::from_utf8_lossy(&o.stderr).trim())),
        Err(e) => Err(format!("The report could not be zipped: {e}")),
    }
}

/// An engine's exit code in words (a Windows crash code says what kind of crash).
pub fn exit_words(code: Option<i32>) -> String {
    let Some(code) = code else { return "it was ended".into() };
    let words = match code as u32 {
        1 | 2 => "an error",
        0xC000_0005 => "a crash in the engine or the graphics driver: access violation",
        0xC000_0409 => "a crash: stack buffer overrun",
        0xC000_0374 => "a crash: heap corruption",
        0xC000_00FD => "a crash: stack overflow",
        0xC000_0017 | 0xC000_012D => "out of memory",
        0xE06D_7363 => "a crash in a native library",
        0xC000_0142 => "a library failed to load",
        0xC000_013A => "it was ended",
        _ => "an unexpected end",
    };
    format!("{words}, code {:#010X}", code as u32)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn exit_codes_are_named() {
        assert!(super::exit_words(Some(0xC000_0005_u32 as i32)).contains("access violation"));
        assert!(super::exit_words(Some(0xC000_0005_u32 as i32)).ends_with("0xC0000005"));
        assert_eq!(super::exit_words(None), "it was ended");
    }

    #[test]
    fn times_are_written_as_dates() {
        assert_eq!(super::utc(UNIX_EPOCH), "1970-01-01 00:00");
        assert_eq!(super::utc(UNIX_EPOCH + Duration::from_secs(1_700_000_000)), "2023-11-14 22:13");
        assert_eq!(super::utc(UNIX_EPOCH + Duration::from_secs(951_782_400)), "2000-02-29 00:00"); // a leap day
    }

    #[test]
    #[ignore] // asks Windows through PowerShell and writes a zip to the Desktop: cargo test -- --ignored report
    fn the_report_is_one_zip_with_the_summary_and_the_log() {
        let path = super::write(Some("rendering a test"), "{}").unwrap();
        let listing = std::process::Command::new("tar").args(["-tf"]).arg(&path).output().unwrap();
        let _ = std::fs::remove_file(&path);
        let names = String::from_utf8_lossy(&listing.stdout);
        assert!(names.contains("WaveForm report.txt") && names.contains("engine.log"), "{names}");
    }
}
