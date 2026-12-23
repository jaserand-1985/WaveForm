//! Put together and compile the shaders in `shaders/`, for parity testing. Argument: the project folder.
//! Prints one JSON object per program: its two texts and the uniforms the driver kept, with their array lengths.
use serde_json::{Map, Value, json};
use std::{fs, path::PathBuf};
use waveform_engine::{
    gpu::{Context, Program},
    scenes::scene_meta,
    shaders::Source,
};

fn show(name: &str, source: &Source, program: &Program) {
    let uniforms: Map<String, Value> = program.uniforms.iter().map(|(k, u)| (k.clone(), json!(u.len))).collect();
    println!("{}", json!({"name": name, "vertex": source.vertex, "fragment": source.fragment, "uniforms": uniforms}));
}

fn main() -> Result<(), String> {
    let root = PathBuf::from(std::env::args_os().nth(1).ok_or("expected the project folder")?);
    let context = Context::open()?;
    eprintln!("{} | {}", context.renderer, context.version);
    for name in ["down", "up", "composite", "add"] {
        let source = Source::post(&root, name)?;
        show(name, &source, &context.program(&source)?);
    }
    let files = fs::read_dir(root.join("shaders/scenes")).map_err(|e| e.to_string())?;
    let mut scenes: Vec<String> = files.flatten().filter_map(|f| f.file_name().to_str()?.strip_suffix(".glsl").map(str::to_string)).collect();
    scenes.sort();
    for id in scenes {
        let meta = scene_meta(&root, &id)?;
        let (scene, ribbons, hiding) = context.scene(&root, &meta)?;
        show(&id, &Source::scene(&root, &meta)?, &scene);
        if let (Some(source), Some(program)) = (Source::ribbons(&root, &meta)?, &ribbons) {
            show(&format!("{id}, its ribbons"), &source, program);
        }
        if let (Some(source), Some(program)) = (Source::hiding(&root, &meta)?, &hiding) {
            show(&format!("{id}, what they hide"), &source, program);
        }
    }
    Ok(())
}
