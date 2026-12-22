//! Measure flashes for parity testing. Each input line is a JSON object with an `fps` and a file: `light` holds f32
//! grids of 144 cells, or `frames` RGB pictures of `size`. Prints each frame's grid and its flashes in the second after it.
use serde::Deserialize;
use serde_json::json;
use std::{
    fs,
    io::{self, BufRead},
    path::PathBuf,
};
use waveform_engine::flash::{CEILING, CELLS, luminance, rate};

#[derive(Deserialize)]
struct Case {
    fps: usize,
    light: Option<PathBuf>,
    frames: Option<PathBuf>,
    #[serde(default)]
    size: (usize, usize),
}

fn main() -> Result<(), String> {
    for line in io::stdin().lock().lines() {
        let case: Case = serde_json::from_str(&line.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let read = |path: &PathBuf| fs::read(path).map_err(|e| e.to_string());
        let light: Vec<[f32; CELLS]> = if let Some(path) = &case.light {
            let numbers: Vec<f32> = read(path)?.as_chunks().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
            numbers.as_chunks().0.to_vec()
        } else {
            let (w, h) = case.size;
            read(case.frames.as_ref().ok_or("expected light or frames")?)?.chunks_exact(w * h * 3).map(|f| luminance(f, w, h)).collect()
        };
        println!("{}", json!({"light": light.iter().map(|c| c.to_vec()).collect::<Vec<_>>(), "rate": rate(&light, case.fps, CEILING)}));
    }
    Ok(())
}
