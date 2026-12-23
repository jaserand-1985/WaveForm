//! Every look and every ring compiles and draws on this machine's graphics card. A release runs this before it builds
//! (`release.ps1`), since CI has no graphics card.
use image::{Rgb, RgbImage};
use std::path::Path;
use waveform_engine::{
    config,
    looks::Look,
    projection::{EXACT, ExactEvent, Track},
    scenes,
    stage::{Song, Stage},
    video::Curtain,
};

const RATE: f64 = 48_000.;

/// 14 s: soft notes, then from 7 s a kick each half second under them.
fn song() -> Song {
    let tone = |t: f64, hz: f64| (std::f64::consts::TAU * hz * t).sin();
    let sound = |i: usize| {
        let (t, beat) = (i as f64 / RATE, (i as f64 / RATE) % 0.5);
        let note = 0.12 * tone(t, [330., 494., 554., 740.][(t * 2.) as usize % 4]) * (-beat / 0.25).exp();
        let kick = if (7. ..12.).contains(&t) { 0.7 * tone(beat, 52.) * (-beat / 0.09).exp() } else { 0. };
        [(note + kick) as f32, (0.8 * note + kick) as f32]
    };
    let track = Track::listen((0..14 * RATE as usize).map(sound).collect(), false).unwrap();
    let drop = ExactEvent { start: 7 * EXACT, end: 12 * EXACT, main: true, climax: false };
    let art = RgbImage::from_fn(256, 256, |x, y| Rgb([200, (x / 2) as u8, 60 + (y / 2) as u8]));
    Song::new(Path::new("a song.wav"), track, vec![drop], art)
}

#[test]
#[ignore = "needs a graphics card with OpenGL 3.3"]
fn every_look_and_ring_draws() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    assert_eq!(scenes::check_scenes(root), Vec::<String>::new());
    let (cfg, song, all) = (config::load(None, root, false).unwrap(), song(), scenes::manifest(root));
    let mut stage = Stage::new(root, 320, 180, 1).unwrap();
    let (rings, worlds): (Vec<&String>, Vec<&String>) = all.keys().partition(|id| id.starts_with("circle_"));
    let first = |id: &str| format!("circle_{}", scenes::disc_spec(root, &all[id]).unwrap().1[0]);
    let cases = worlds.iter().map(|id| (id.to_string(), first(id))).chain(rings.iter().map(|ring| ("clouds".to_string(), ring.to_string())));
    let mut wrong = vec![];
    for (main, ring) in cases {
        let look = Look { main: main.clone(), palette: "cover".into(), seed: 0.37, circle: Some(ring.clone()), ..Look::default() };
        let act = match stage.prepare(&cfg, &song, &look, None, 60) {
            Ok(act) => act,
            Err(e) => {
                wrong.push(format!("{main} with {ring}: {e}"));
                continue;
            }
        };
        for i in [4 * 60, 9 * 60 + 3] {
            let rgb = stage.still(&act, i).unwrap();
            let light = rgb.iter().map(|&v| f64::from(v)).sum::<f64>() / rgb.len() as f64;
            if !(1. ..170.).contains(&light) {
                wrong.push(format!("{main} with {ring}: frame {i} has a brightness of {light:.1}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

fn copied(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let (path, to) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            copied(&path, &to);
        } else {
            std::fs::copy(&path, &to).unwrap();
        }
    }
}

/// Every look shows how far the song is, from its first second to its last (docs/ART_DIRECTION.md, 4b). With a clock that is a
/// little ahead its picture is another one, at every moment but one: something may stand before the marker for a moment.
fn looks_show_how_far_the_song_is(third: usize) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let ahead = std::env::temp_dir().join(format!("waveform-clock-{}-{third}", std::process::id()));
    for folder in ["shaders", "assets"] {
        copied(&root.join(folder), &ahead.join(folder));
    }
    let common = ahead.join("shaders/lib/common.glsl");
    let (text, told) = (std::fs::read_to_string(&common).unwrap(), "return sat(u_time / max(u_dur, 1.0));");
    assert_eq!(text.matches(told).count(), 1, "progress() reads otherwise now: this test has to set it ahead");
    std::fs::write(&common, text.replace(told, "return sat(u_time / max(u_dur, 1.0) + 0.06);")).unwrap();

    let (cfg, song) = (config::load(None, root, false).unwrap(), song());
    let (mut right, mut wrong) = (Stage::new(root, 640, 360, 1).unwrap(), Stage::new(&ahead, 640, 360, 1).unwrap());
    let mut without = vec![];
    for id in scenes::manifest(root).keys().filter(|id| !id.starts_with("circle_")).skip(third).step_by(3) {
        let look = Look { main: id.clone(), palette: "cover".into(), seed: 0.37, ..Look::default() };
        let acts = (right.prepare(&cfg, &song, &look, None, 60).unwrap(), wrong.prepare(&cfg, &song, &look, None, 60).unwrap());
        let unseen: Vec<usize> = [2, 3, 4, 6, 8, 9, 11, 12]
            .into_iter()
            .filter(|s| {
                let (a, b) = (right.still(&acts.0, s * 60).unwrap(), wrong.still(&acts.1, s * 60).unwrap());
                let other = |(a, b): &(&[u8], &[u8])| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 16);
                a.chunks_exact(3).zip(b.chunks_exact(3)).filter(other).count() < 6
            })
            .collect();
        if unseen.len() > 1 {
            without.push(format!("{id}: none at {unseen:?} s of 14"));
        }
    }
    drop((right, wrong));
    std::fs::remove_dir_all(&ahead).unwrap();
    assert!(without.is_empty(), "{without:#?}");
}

// In three parts, which cargo runs side by side.
#[test]
#[ignore = "needs a graphics card with OpenGL 3.3"]
fn every_look_shows_how_far_the_song_is_1() {
    looks_show_how_far_the_song_is(0);
}

#[test]
#[ignore = "needs a graphics card with OpenGL 3.3"]
fn every_look_shows_how_far_the_song_is_2() {
    looks_show_how_far_the_song_is(1);
}

#[test]
#[ignore = "needs a graphics card with OpenGL 3.3"]
fn every_look_shows_how_far_the_song_is_3() {
    looks_show_how_far_the_song_is(2);
}

/// A ribbon stands before what is behind it at that moment, not before the light of the sub-frames drawn so far: a picture in
/// which nothing moves is the same with one sub-frame and with four.
#[test]
#[ignore = "needs a graphics card with OpenGL 3.3"]
fn each_sub_frame_has_its_own_ribbons() {
    const PANES: &str = r#"/* meta {"title": "Panes", "family": "test", "roles": ["pick"], "energy": 1, "demo_palette": "static", "ribbons": 12} */
vec4 scene(vec2 p, vec2 uv){ return vec4(0.5, 0.35, 0.2, 1.0); }
#ifdef WF_RIBBON
#ifdef WF_VERTEX
void ribbon(int id, vec2 at, out vec2 p){ p = vec2(2.4 * at.x - 1.2, 0.16 * float(id) - 0.8 + 0.3 * at.y); }
#else
void ribbon(out vec3 light, out vec3 through){ light = vec3(0.02, 0.05, 0.1); through = vec3(0.8, 0.7, 0.6); }
#endif
#endif
"#;
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let with = std::env::temp_dir().join(format!("waveform-ribbons-{}", std::process::id()));
    for folder in ["shaders", "assets"] {
        copied(&root.join(folder), &with.join(folder));
    }
    std::fs::copy(root.join("palettes.json"), with.join("palettes.json")).unwrap();
    std::fs::write(with.join("shaders/scenes/panes.glsl"), PANES).unwrap();
    let (cfg, song) = (config::load(None, root, false).unwrap(), song());
    let look = Look { main: "panes".into(), palette: "static".into(), seed: 0.37, ..Look::default() };
    let drawn = |samples: usize| {
        let mut stage = Stage::new(&with, 320, 180, samples).unwrap();
        let act = stage.prepare(&cfg, &song, &look, None, 60).unwrap();
        stage.still(&act, 4 * 60).unwrap()
    };
    let (one, four) = (drawn(1), drawn(4));
    std::fs::remove_dir_all(&with).unwrap();
    assert!(one.iter().max().unwrap() - one.iter().min().unwrap() > 40, "the panes do not show");
    // Four are smoother than one along the edges, and only there.
    let other = one.iter().zip(&four).filter(|(a, b)| a.abs_diff(**b) > 3).count();
    assert!(other < one.len() / 25, "{other} of {} values are others", one.len());
}

/// Switched off while a look plays, titles are gone from the next picture on: from the corner and from under the owner's logo.
#[test]
#[ignore = "needs a graphics card with OpenGL 3.3"]
fn a_title_that_is_switched_off_is_gone() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let (mut cfg, song) = (config::load(None, root, false).unwrap(), song());
    let look = Look { main: "bokeh".into(), palette: "static".into(), seed: 0.37, ..Look::default() };
    let mut stage = Stage::new(root, 320, 180, 1).unwrap();
    let act = stage.prepare(&cfg, &song, &look, None, 60).unwrap();
    let mut drawn = |show: &str| {
        cfg["title"]["show"] = show.into();
        Curtain::new(&cfg, 14., None, act.signs()).hang(&mut stage, &cfg, &song.title).unwrap();
        stage.frame(&act, 4 * 60, 1., 1.).unwrap()
    };
    let (none, title, off) = (drawn("off"), drawn("intro"), drawn("off"));
    assert!(none != title, "the title does not show");
    assert!(none == off, "the title stays");
}

/// The circle that the owner's logo sits in goes where the look's own round thing goes. Gargantua's hole is drawn by its `camera()`:
/// when that moves another way, its `"eye"` has to be measured again.
#[test]
fn an_eye_goes_with_what_it_is_in() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let scene = std::fs::read_to_string(root.join("shaders/scenes/periapsis.glsl")).unwrap();
    assert!(scene.contains(r#""eye":{"at":[-0.167,0.363,0.36],"sway":[0.082,0.019,0.015],"pace":[0.061,0.072,0.072]}"#));
    assert!(scene.contains("vec2(-0.167+0.082*cos(0.061*u_clock+phase),0.163+0.019*arc)") && scene.contains("float arc=sin(0.072*u_clock+phase);"));
    let scene = std::fs::read_to_string(root.join("shaders/scenes/blob.glsl")).unwrap();
    assert!(scene.contains(r#""disc": [0.0, 0.02,"#) && scene.contains(r#""eye": {"at": [0.0, 0.02, 0.27]}"#), "the ball stands where the disc is");
}

/// What a scene declares itself is as long as what the engine hands it.
#[test]
fn a_scene_takes_as_many_rows_as_it_is_handed() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    for id in ["phoenix", "leviathan", "volcano", "phoenix_rising"] {
        let scene = std::fs::read_to_string(root.join(format!("shaders/scenes/{id}.glsl"))).unwrap();
        assert!(scene.contains(&format!("uniform vec4 u_strokes[{}]", waveform_engine::wingbeat::ROWS)), "{id}");
    }
    let record = std::fs::read_to_string(root.join("shaders/scenes/revolution.glsl")).unwrap();
    assert!(record.contains(&format!("LROWS = {}.0, LCOLS = {}.0;", waveform_engine::record::ROWS, waveform_engine::record::COLS)));
    let common = std::fs::read_to_string(root.join("shaders/lib/common.glsl")).unwrap();
    assert!(common.contains(&format!("uniform vec4 u_discharge[{}]", waveform_engine::voltage::ROWS)));
}
