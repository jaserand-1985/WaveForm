//! Emit the native analysis for comparison with stviz.analyze in parity_phase2.py.
use std::path::PathBuf;
use waveform_engine::analyze::{decode_mono, levels};

fn main() -> Result<(), String> {
    let path = std::env::args_os().nth(1).map(PathBuf::from).ok_or("expected media path")?;
    let samples = decode_mono(&path)?;
    let levels = levels(&samples, std::env::args().nth(2).as_deref() != Some("full"))?;
    let events = waveform_engine::onsets::detect(&samples)?;
    let grid = waveform_engine::beats::beat_grid(&events.drums, 60, None);
    println!(
        "{}",
        serde_json::json!({"last_ms":levels.last_ms(), "level":levels.curve,"bass":levels.bass,"mid":levels.mid,"high":levels.high,"events":events,"grid":grid})
    );
    Ok(())
}
