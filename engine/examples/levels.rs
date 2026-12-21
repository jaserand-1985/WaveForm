//! Emit the native analysis for comparison with stviz.analyze in parity_phase2.py.
use std::path::PathBuf;
use waveform_engine::analyze::{decode_mono, levels};
use waveform_engine::beats::beat_map;

fn main() -> Result<(), String> {
    let path = std::env::args_os().nth(1).map(PathBuf::from).ok_or("expected media path")?;
    if path == std::path::Path::new("--beats") {
        let rows: Vec<[f32; 4]> = serde_json::from_reader(std::io::stdin()).map_err(|e| e.to_string())?;
        let map = beat_map(&rows, 60);
        let offsets: Vec<_> = (0..=480).map(|i| map.offset(i as f64 / 4. + 0.013)).collect();
        println!("{}", serde_json::json!({"map":map,"offsets":offsets}));
        return Ok(());
    }
    let samples = decode_mono(&path)?;
    let levels = levels(&samples, std::env::args().nth(2).as_deref() != Some("full"))?;
    let events = waveform_engine::onsets::detect(&samples)?;
    let hits = waveform_engine::hits::detect(&samples)?;
    let map = beat_map(&events.drums, 60);
    println!(
        "{}",
        serde_json::json!({"last_ms":levels.last_ms(), "level":levels.curve,"bass":levels.bass,"mid":levels.mid,"high":levels.high,"events":events,"beats":map,"hits":hits})
    );
    Ok(())
}
