//! What lets a look draw its own light into the sky of a film (`shaders/scenes/footage_sky.glsl`): beside the film `<name>.mp4` lie
//! `<name>.sky.mp4`, white where nothing stands before the open sky, and `<name>.sky.json`, which says for every frame where the
//! camera looks, and when lightning strikes and where. The program that drew the film writes both (`docs/FOOTAGE.md`).

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::footage::Piece;

/// Strikes that can be seen at the same time.
pub const BOLTS: usize = 4;
/// A strike is over after this many seconds.
const OVER: f64 = 1.2;

/// What a `.sky.json` holds.
#[derive(Debug, Deserialize)]
struct Told {
    fps: f64,
    /// Per frame: the way the camera looks round the horizon and up from it, in degrees, half the picture's width at a distance of one,
    /// and how many of the stars are out (0 to 1).
    view: Vec<[f64; 4]>,
    /// The second of the film when it strikes, where round the horizon and how high it begins, in degrees, and how bright it is.
    #[serde(default)]
    bolts: Vec<[f64; 4]>,
}

/// The sky at a moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Now {
    /// As in the file, but in radians.
    pub view: [f64; 4],
    /// Seconds since it struck (below zero: none), round the horizon, how high, how bright.
    pub bolts: [[f32; 4]; BOLTS],
}

#[derive(Debug)]
pub struct Sky {
    /// The second of the song where its film begins.
    at: f64,
    told: Told,
}

/// The film of the sky that belongs to a film.
fn mask(film: &Path) -> PathBuf {
    film.with_extension("sky.mp4")
}

/// The skies of those films that have one, for `Footage::open`.
pub fn masks(films: &[Piece]) -> Vec<Piece> {
    let one = |film: &Piece| Some(Piece { file: mask(&film.file), at: film.at }).filter(|sky| sky.file.is_file() && film.file.with_extension("sky.json").is_file());
    films.iter().filter_map(one).collect()
}

impl Sky {
    /// What lies beside the films that have a sky, in the order in which they begin.
    pub fn open(films: &[Piece]) -> Result<Vec<Self>, String> {
        let one = |sky: Piece| {
            let file = sky.file.with_extension("json");
            let wrong = |why: String| format!("\"{}\" beside the footage cannot be read: {why}", file.file_name().unwrap_or_default().to_string_lossy());
            let text = std::fs::read(&file).map_err(|e| wrong(e.to_string()))?;
            let told: Told = serde_json::from_slice(&text).map_err(|e| wrong(e.to_string()))?;
            let sound = told.fps > 0. && !told.view.is_empty();
            if sound { Ok(Self { at: sky.at, told }) } else { Err(wrong("it needs its frames a second and a view for each".into())) }
        };
        masks(films).into_iter().map(one).collect()
    }

    /// The sky at a second of the song, that of the film that began last.
    pub fn at(skies: &[Self], t: f64) -> Option<Now> {
        let sky = skies.iter().rfind(|sky| sky.at <= t + 1e-6)?;
        let t = t - sky.at;
        // That of the film's own frame, which stays for two of the video's when the video has twice as many: a sky that goes on would slide
        // over its hills.
        let views = &sky.told.view;
        let [yaw, pitch, wide, stars] = views[((t * sky.told.fps + 0.01).max(0.) as usize).min(views.len() - 1)];
        let view = [yaw.to_radians(), pitch.to_radians(), wide, stars];
        let mut bolts = [[-1., 0., 0., 0.]; BOLTS];
        let on = sky.told.bolts.iter().filter(|bolt| (0. ..OVER).contains(&(t - bolt[0])));
        for (seen, bolt) in bolts.iter_mut().zip(on) {
            *seen = [t - bolt[0], bolt[1].to_radians(), bolt[2].to_radians(), bolt[3]].map(|x| x as f32);
        }
        Some(Now { view, bolts })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_has_its_sky_beside_it() {
        let dir = std::env::temp_dir().join(format!("wf-sky-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let film = |name: &str, at| Piece { file: dir.join(name), at };
        let films = [film("one.mp4", 0.), film("bare.mp4", 3.), film("two.mp4", 10.)];
        assert_eq!(masks(&films), []);
        let told = r#"{"fps": 2, "view": [[350, 0, 0.6, 0], [352, 2, 0.8, 1], [170, 0, 0.6, 1]], "bolts": [[0.25, 90, 20, 1], [9, 0, 0, 1]]}"#;
        for name in ["one", "two"] {
            std::fs::write(dir.join(format!("{name}.sky.mp4")), "").unwrap();
            std::fs::write(dir.join(format!("{name}.sky.json")), told).unwrap();
        }
        assert_eq!(masks(&films), [film("one.sky.mp4", 0.), film("two.sky.mp4", 10.)]);
        let skies = Sky::open(&films).unwrap();
        assert_eq!(Sky::at(&skies, -1.), None);
        // The film's own frame, for as long as it stays.
        let now = Sky::at(&skies, 0.25).unwrap();
        let near = |a: f64, b: f64| assert!((a - b).abs() < 1e-9, "{a} is not {b}");
        near(now.view[0], 350_f64.to_radians());
        near(now.view[1], 0.);
        near(now.view[2], 0.6);
        near(now.view[3], 0.);
        assert_eq!((now.bolts[0][0], now.bolts[1][0]), (0., -1.));
        assert_eq!(now.bolts[0][1], std::f32::consts::FRAC_PI_2);
        near(Sky::at(&skies, 0.5).unwrap().view[0], 352_f64.to_radians());
        near(Sky::at(&skies, 0.99).unwrap().view[0], 352_f64.to_radians());
        // The last frame stays, and the next film counts from where it begins.
        near(Sky::at(&skies, 7.).unwrap().view[0], 170_f64.to_radians());
        near(Sky::at(&skies, 10.25).unwrap().view[0], 350_f64.to_radians());
        std::fs::write(dir.join("two.sky.json"), r#"{"fps": 30, "view": []}"#).unwrap();
        assert!(Sky::open(&films).unwrap_err().contains("two.sky.json"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
