//! Run multiple rates and pin lists against a single analysis for parity testing.
//! Input is a JSON object per line with fps, config and optional style + sample frames.
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{self, BufRead},
    path::PathBuf,
};
use waveform_engine::{analyze::decode_mono, projection::Analysis, rings::Style};

#[derive(Deserialize)]
struct Case {
    fps: usize,
    #[serde(default)]
    config: Value,
    #[serde(default)]
    style: Style,
    #[serde(default)]
    samples: Vec<usize>,
}

fn main() -> Result<(), String> {
    let song = PathBuf::from(std::env::args_os().nth(1).ok_or("expected song path")?);
    let h = Analysis::listen(&decode_mono(&song)?, true)?;
    for line in io::stdin().lock().lines() {
        let case: Case = serde_json::from_str(&line.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let exact = h.events(&song, &case.config)?;
        let frames = h.project(&exact, case.fps)?;
        let table = frames.hit_table(case.style);
        let samples: Vec<_> = case.samples.iter().map(|&i| table.at(i)).collect();
        let scene: Vec<_> = (0..frames.n).map(|i| frames.scene_at(i, case.style)).collect();
        println!(
            "{}",
            json!({"exact":exact,"frames":frames,"mix":frames.mix(0.35),"whole":frames.whole_drops(),"table":table.rows,"push":table.push,"samples":samples,"scene":scene})
        );
    }
    Ok(())
}
