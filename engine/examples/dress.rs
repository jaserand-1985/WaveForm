//! Dress one cover for many looks, for parity testing. All share one closet, so a picture kept for the wrong look shows.
//! Arguments: the project folder and the cover's picture. Each input line is a JSON object; the backdrop's RGB and the
//! disc's RGBA are written to its `behind` and `disc` paths.
use image::RgbImage;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, BufRead},
    path::PathBuf,
    rc::Rc,
};
use waveform_engine::cover::{Closet, Dress, tuning};

#[derive(Deserialize)]
struct Case {
    meta: Value,
    px: u32,
    config: Value,
    #[serde(default)]
    tuning: Option<Value>,
    palette: String,
    #[serde(default)]
    colors: Option<Vec<String>>,
    behind: PathBuf,
    disc: PathBuf,
}

fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let (root, art) = args.next().zip(args.next()).ok_or("expected the project folder and a picture")?;
    let art: Rc<RgbImage> = Rc::new(image::open(&art).map_err(|e| e.to_string())?.to_rgb8());
    let mut closet = Closet::default();
    for line in io::stdin().lock().lines() {
        let case: Case = serde_json::from_str(&line.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let own = tuning(&root, case.tuning.as_ref())?;
        let look = Dress::new(&case.config, own.as_ref(), &case.palette, case.colors.as_deref());
        let (behind, disc) = look.pictures(&root, &art, &case.meta, case.px, &mut closet)?;
        fs::write(&case.behind, behind.as_raw()).map_err(|e| e.to_string())?;
        fs::write(&case.disc, disc.sprite.as_raw()).map_err(|e| e.to_string())?;
        println!("{}", json!({"size": [behind.width(), behind.height()], "badge_light": disc.badge_light, "meter_colors": disc.meter_colors}));
    }
    Ok(())
}
