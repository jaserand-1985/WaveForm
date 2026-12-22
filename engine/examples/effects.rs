//! Print native badge, mood and Voltage data for parity_effects.py.
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::{self, BufRead},
    path::PathBuf,
};
use waveform_engine::{
    projection::Track,
    rings::{Row, Style},
};

#[derive(Deserialize)]
struct Case {
    fps: usize,
    #[serde(default)]
    config: Value,
    #[serde(default)]
    rows: Option<Vec<Row>>,
    #[serde(default)]
    voltage: bool,
}

fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let song = PathBuf::from(args.next().ok_or("expected song path")?);
    let art = image::open(args.next().ok_or("expected cover path")?).map_err(|e| e.to_string())?.to_rgb8();
    let track = Track::decode(&song, true)?;
    for line in io::stdin().lock().lines() {
        let case: Case = serde_json::from_str(&line.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let exact = track.analysis.events(&song, &case.config)?;
        let measures = track.mood(&exact, &art)?;
        let mood = measures.place();
        let style = Style::from_mood(Some(mood));
        let frames = track.analysis.project(&exact, case.fps)?;
        let table = frames.hit_table(style);
        let badge = track.badge(&frames, &exact, case.rows.as_deref().unwrap_or(&table.rows))?;
        let radius: Vec<_> = (0..frames.n).map(|i| badge.radius(&frames, &table, style, i, 1., 1.)).collect();
        let voltage = if case.voltage { track.voltage(&frames, &badge)? } else { Default::default() };
        let data = json!({"measures":measures,"mood":mood,"song":style.song,"soft":style.soft,
            "badge":badge,"radius":radius,"voltage":voltage.as_flattened()});
        println!("{data}");
    }
    Ok(())
}
