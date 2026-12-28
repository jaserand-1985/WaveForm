//! The tool looks are made with: pictures, whole-song numbers and timings, drawn by the app's own engine.
//!
//!     cargo run --example look -- sheet phoenix --song a.mp3 --at calm,groove,drop
//!     cargo run --example look -- sheet phoenix --song a.mp3 --at 47 --step 0.05 --n 12 --palette ember,ice --seed 0.2,0.8
//!     cargo run --example look -- qa phoenix,set:Firebird --song a.mp3
//!     cargo run --example look -- bench phoenix,nebula --song a.mp3
//!
//! A look is `id`, `id>id on the drops`, either with `:palette`, or `set:Name`. `sets` is every ready-made set, `stories` those
//! with a look for each part of the song, `looks` every look the app shows. `--at parts` is a moment in each part of the song,
//! `--at turns` the middle of each change of look, `--at climax-2,climax+0.5` seconds from the moment a look with "climax" in its
//! meta waits for. `parts <look> --song a.mp3` says when they are,
//! and `--parts open=ocean,end=ocean` gives looks to parts. `--drops "80.01 climax,113 soft"` puts the song's drops there.
//! `--footage "film.mp4@42.5"` is the song's own video for the looks that show it, from that second on.
//! `--palette all` is the 16 named ones, and `--stops "#0d0503,#7a1a0c,#ff5a1f,#ffb02e,#fff1c9"` the song's own five colors.
//! A scene whose file starts with `_` can be drawn too.
//!
//! sheet  one picture as it is, several side by side with their names. --size 960x540 --samples 2 --cols 3 --tile 640
//!        --out previews/look.png (.jpg writes a JPEG). --as film: with what lies over the picture in its video, the title and
//!        the dark at its ends. --at -2: the logo, 2 s before the song
//! qa     what stills cannot show, on every frame at 640 x 360, 30 a second:
//!        luma    brightness 0 to 255 while the song is heard: mean, 5th and 95th percentile
//!        dark%   of those frames, nearly black (under 6)
//!        fog%    more than a third of the picture over 200
//!        flash   the worst second, and the share of the song over 3 a second: no limit, but good to know
//!        red     the same count for saturated red
//!        jump    the largest change of the whole picture from one frame to the next, away from the drop's own flash. Look at over 15
//!        drop/x  brightness in the drops over brightness outside them: a drop has to be more
//! bench  milliseconds a frame at 2560 x 1440 with 4 samples, at one moment or at several: --at 12,60,drop
use image::{GrayImage, RgbImage, imageops};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Instant,
};
use waveform_engine::{
    config, cover, flash,
    font::{BAHNSCHRIFT, File, Font},
    looks::{self, Look},
    onsets::percentile,
    scenes,
    stage::{Act, Song, Stage},
    still,
    story::{self, Part, Role},
    video::Curtain,
};

const FPS: usize = 30;
const SMALL: (u32, u32) = (640, 360);
/// Frames a scene that reads its own past draws before the first one that counts.
const RUN_UP: usize = 150;

/// What `qa` keeps of a frame: brightness, the share that is washed out, then each cell's light and red.
const KEPT: usize = 2 + 2 * flash::CELLS;

struct Tool {
    root: PathBuf,
    cfg: Value,
    given: HashMap<String, String>,
}

/// A look as it was asked for.
#[derive(Clone)]
struct Asked {
    name: String,
    main: String,
    drop: Option<String>,
    rings: [Option<String>; 2],
    palette: String,
    colors: Option<Value>,
    parts: BTreeMap<Part, String>,
}

#[derive(Deserialize)]
struct Set {
    name: String,
    look: String,
    drop: Option<String>,
    ring: Option<String>,
    drop_ring: Option<String>,
    colors: Option<Value>,
    #[serde(default)]
    parts: BTreeMap<Part, String>,
}

impl Tool {
    fn get<'a>(&'a self, key: &str, default: &'a str) -> &'a str {
        self.given.get(key).map_or(default, String::as_str)
    }

    fn number(&self, key: &str, default: f64) -> Result<f64, String> {
        self.given.get(key).map_or(Ok(default), |v| v.parse().map_err(|_| format!("--{key} takes a number, not {v}")))
    }

    fn size(&self, default: &str) -> Result<(u32, u32), String> {
        let text = self.get("size", default);
        let (w, h) = text.split_once('x').ok_or("--size is WIDTHxHEIGHT")?;
        Ok((w.parse().map_err(|_| "--size's width")?, h.parse().map_err(|_| "--size's height")?))
    }

    fn song(&self) -> Result<Song, String> {
        let path = PathBuf::from(self.given.get("song").ok_or("--song names the file")?);
        let mut song = Song::open(&self.root, &path, &self.cfg)?;
        if let Some(file) = self.given.get("cover") {
            song.art = image::open(file).map_err(|e| format!("{file}: {e}"))?.to_rgb8().into();
        }
        Ok(song)
    }

    fn sets(&self) -> Result<Vec<Set>, String> {
        let text = std::fs::read_to_string(self.root.join("ui/src/sets.json")).map_err(|e| format!("sets.json: {e}"))?;
        serde_json::from_str(&text).map_err(|e| format!("sets.json: {e}"))
    }

    fn asked(&self, list: &str) -> Result<Vec<Asked>, String> {
        let of_set = |s: Set| Asked {
            name: s.name,
            main: s.look,
            drop: s.drop,
            rings: [s.ring, s.drop_ring],
            palette: "cover".into(),
            colors: s.colors,
            parts: s.parts,
        };
        let mut all = vec![];
        for item in list.split(',') {
            if item == "sets" || item == "stories" {
                all.extend(self.sets()?.into_iter().filter(|s| item == "sets" || !s.parts.is_empty()).map(of_set));
            } else if item == "looks" {
                for id in looks::visuals(&scenes::manifest(&self.root)) {
                    all.extend(self.asked(&id)?);
                }
            } else if let Some(name) = item.strip_prefix("set:") {
                all.push(self.sets()?.into_iter().find(|s| s.name.eq_ignore_ascii_case(name)).map(of_set).ok_or_else(|| format!("no set called {name}"))?);
            } else {
                let (pair, palette) = item.split_once(':').unwrap_or((item, ""));
                let (main, drop) = pair.split_once('>').map_or((pair, None), |(a, b)| (a, Some(b.to_string())));
                let named = if palette.is_empty() { self.get("palette", "cover") } else { palette };
                let every = if named == "all" {
                    scenes::palette_hex(&self.root)?.keys().cloned().collect()
                } else {
                    named.split(',').map(String::from).collect::<Vec<_>>()
                };
                let parts = self.own_parts()?;
                for palette in every {
                    let name = if palette == "cover" { pair.to_string() } else { format!("{pair} {palette}") };
                    all.push(Asked { name, main: main.to_string(), drop: drop.clone(), rings: [None, None], palette, colors: None, parts: parts.clone() });
                }
            }
        }
        Ok(all)
    }

    /// `--parts open=ocean,end=ocean`: looks for parts of the song.
    fn own_parts(&self) -> Result<BTreeMap<Part, String>, String> {
        let wrong = "--parts is part=look, with commas between";
        let pairs = self.given.get("parts").into_iter().flat_map(|p| p.split(','));
        pairs.map(|p| p.split_once('=').and_then(|(part, id)| Some((Part::named(part)?, id.to_string()))).ok_or(wrong.to_string())).collect()
    }

    fn prepare<'a>(&self, stage: &mut Stage, song: &'a Song, asked: &Asked, seed: f64, fps: usize) -> Result<Act<'a>, String> {
        let ring = |id: &str, own: &Option<String>| -> Result<String, String> {
            let (_, rings, _) = scenes::disc_spec(&self.root, &scenes::scene_meta(&self.root, id)?)?;
            Ok(format!("circle_{}", own.as_ref().or(self.given.get("ring")).unwrap_or(&rings[0])))
        };
        let look = Look {
            main: asked.main.clone(),
            drop: asked.drop.clone(),
            palette: asked.palette.clone(),
            seed,
            circle: Some(ring(&asked.main, &asked.rings[0])?),
            mood: song.mood().ok(),
            drop_circle: asked.drop.as_deref().map(|id| ring(id, &asked.rings[1])).transpose()?,
            appearance: None,
            parts: asked.parts.iter().map(|(&part, id)| Ok((part, Role { look: id.clone(), circle: ring(id, &None)? }))).collect::<Result<_, String>>()?,
        };
        let stops = self.given.get("stops").map(|s| json!({ "stops": s.split(',').collect::<Vec<_>>() }));
        let own = cover::tuning(&self.root, stops.as_ref().or(asked.colors.as_ref()))?;
        stage.prepare(&self.cfg, song, &look, own.as_ref(), fps)
    }

    fn sheet(&self, asked: &[Asked]) -> Result<(), String> {
        let (song, size) = (self.song()?, self.size("960x540")?);
        let mut stage = Stage::new(&self.root, size.0, size.1, self.number("samples", 2.)? as usize)?;
        let (step, many) = (self.number("step", 0.)?, self.number("n", 1.)? as usize);
        let mut shots = vec![];
        for look in asked {
            for seed in self.get("seed", "0.37").split(',') {
                let act = self.prepare(&mut stage, &song, look, seed.parse().map_err(|_| "--seed takes numbers")?, 60)?;
                let curtain = self.given.get("as").map(|_| Curtain::new(&self.cfg, act.show.at(0).duration, stage.draw.sung(), act.signs()));
                if let Some(curtain) = &curtain {
                    curtain.hang(&mut stage, &self.cfg, &song.title)?;
                }
                for (at, first) in self.moments(&act, &song)? {
                    // Below zero are a video's own seconds before the song.
                    let first = at.parse::<f64>().ok().filter(|t| *t < 0.).map_or(first as i64, |t| (t * 60.).round() as i64);
                    for k in 0..many {
                        let i = first + (k as f64 * step * 60.).round() as i64;
                        if i < 0 {
                            let rgb = stage.opening(&act, i.unsigned_abs() as usize)?;
                            shots.push((format!("{} {:.2} s", look.name, i as f64 / 60.), RgbImage::from_raw(size.0, size.1, rgb).ok_or("a frame's size")?));
                            continue;
                        }
                        let i = (i as usize).min(act.show.frames.n - 1);
                        let mut rgb = stage.still(&act, i)?;
                        if let Some(curtain) = &curtain {
                            let t = i as f64 / 60.;
                            let (fade, title) = curtain.at(t, stage.draw.lyrics_presence(t));
                            rgb = stage.frame(&act, i, fade, title)?;
                        }
                        let named = if at.parse::<f64>().is_ok() { String::new() } else { format!("{at} ") };
                        shots.push((
                            format!("{} {named}{:.2} s seed {seed}", look.name, i as f64 / 60.),
                            RgbImage::from_raw(size.0, size.1, rgb).ok_or("a frame's size")?,
                        ));
                    }
                }
            }
        }
        let picture = if shots.len() == 1 { shots.remove(0).1 } else { self.tiles(&shots)? };
        let out = self.root.join(self.get("out", "previews/look.png"));
        std::fs::create_dir_all(out.parent().ok_or("--out names a file")?).map_err(|e| e.to_string())?;
        still::save(&out, picture.as_raw(), picture.dimensions())?;
        println!("{}  {} x {}  drops {:?} s", out.display(), picture.width(), picture.height(), song.drops());
        Ok(())
    }

    /// The frames `--at` names, by name.
    fn moments(&self, act: &Act, song: &Song) -> Result<Vec<(String, usize)>, String> {
        let f = &act.show.frames;
        let mut all = vec![];
        for at in self.get("at", "drop").split(',') {
            match at {
                "parts" => all.extend(story::spans(f).iter().map(|s| (s.part.word().to_string(), (s.start + s.end) / 2))),
                "turns" => {
                    let turns = act.cues.windows(2).enumerate().filter(|(_, c)| c[0].mix < 0.5 && c[1].mix >= 0.5);
                    all.extend(turns.map(|(i, c)| (format!("{} to {}", act.cast[c[1].from].0, act.cast[c[1].to].0), i + 1)));
                }
                _ if at.starts_with("climax") => {
                    let by: f64 = Some(&at["climax".len()..]).filter(|by| !by.is_empty()).map_or(Ok(0.), str::parse).map_err(|e| format!("{at}: {e}"))?;
                    let i = ((act.show.climax().at + by).max(0.) * f.fps as f64).round() as usize;
                    all.push((at.to_string(), i.min(f.n - 1)));
                }
                _ => all.push((at.to_string(), still::moment(act, song, at)?)),
            }
        }
        Ok(all)
    }

    /// The parts of the song, and the look that plays each.
    fn parts(&self, asked: &[Asked]) -> Result<(), String> {
        let song = self.song()?;
        let mut stage = Stage::new(&self.root, 320, 180, 1)?;
        for look in asked {
            let act = self.prepare(&mut stage, &song, look, 0.37, 60)?;
            println!("{}", look.name);
            for s in story::spans(&act.show.frames) {
                let cue = act.cues[s.end - 1];
                println!("  {:6} {:7.2} to {:7.2} s  {}", s.part.word(), s.start as f64 / 60., s.end as f64 / 60., act.cast[cue.to].0);
            }
        }
        Ok(())
    }

    fn tiles(&self, shots: &[(String, RgbImage)]) -> Result<RgbImage, String> {
        let cols = (self.number("cols", 3.)? as u32).clamp(1, shots.len() as u32);
        let (w, h) = shots[0].1.dimensions();
        let wide = (self.number("tile", 640.)? as u32).min(w);
        let high = (wide * h).div_ceil(w);
        let mut sheet = RgbImage::new(cols * wide, (shots.len() as u32).div_ceil(cols) * high);
        let file = File::open(Path::new(BAHNSCHRIFT))?;
        let font = Font::new(&file, (high / 20).max(11), "")?;
        for (k, (name, shot)) in shots.iter().enumerate() {
            let (x, y) = (k as u32 % cols * wide, k as u32 / cols * high);
            let small = if wide == w { shot.clone() } else { imageops::resize(shot, wide, high, imageops::FilterType::Triangle) };
            imageops::replace(&mut sheet, &small, x.into(), y.into());
            let mut mask = GrayImage::new(wide, high);
            font.draw(&mut mask, 8., 5, name, 255);
            for (px, py, ink) in mask.enumerate_pixels().filter(|(.., ink)| ink.0[0] > 0) {
                let p = sheet.get_pixel_mut(x + px, y + py);
                p.0 = p.0.map(|c| c.max(ink.0[0]));
            }
        }
        Ok(sheet)
    }

    /// Frames of one look, a part of `of` equal ones, as `KEPT` numbers each on standard output.
    fn part(&self, asked: &Asked, part: usize, of: usize) -> Result<(), String> {
        let song = self.song()?;
        let mut stage = Stage::new(&self.root, SMALL.0, SMALL.1, 2)?;
        let act = self.prepare(&mut stage, &song, asked, self.number("seed", 0.37)?, FPS)?;
        let n = act.show.frames.n;
        let (first, end) = (n * part / of, n * (part + 1) / of);
        let past = [Some(&asked.main), asked.drop.as_ref()].into_iter().flatten().any(|id| stage.scene(id).is_ok_and(|s| s.feedback));
        for i in first.saturating_sub(if past { RUN_UP } else { 0 })..first {
            stage.frame(&act, i, 1., 0.)?;
        }
        let mut out = std::io::stdout().lock();
        for i in first..end {
            let row = seen(&stage.frame(&act, i, 1., 0.)?);
            let bytes: Vec<u8> = row.iter().flat_map(|v| v.to_le_bytes()).collect();
            out.write_all(&bytes).map_err(|e| e.to_string())?;
        }
        out.flush().map_err(|e| e.to_string())
    }

    fn qa(&self, asked: &[Asked]) -> Result<(), String> {
        let song = self.song()?;
        let jobs = (self.number("jobs", 4.)? as usize).max(1);
        println!(
            "{:32} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>5} {:>6}",
            "look", "luma", "p5", "p95", "dark%", "fog%", "flash", "over%", "red", "jump", "drop/x"
        );
        for look in asked {
            let given = self.given.iter().filter(|(k, _)| !matches!(k.as_str(), "part" | "palette" | "jobs")).flat_map(|(k, v)| [format!("--{k}"), v.clone()]);
            let given: Vec<String> = given.collect();
            let me = std::env::current_exe().map_err(|e| e.to_string())?;
            let start = |k: usize| {
                // The name says which look: its own words, or its set's.
                let word = if look.colors.is_some() || look.parts != self.own_parts()? || look.rings.iter().any(Option::is_some) {
                    format!("set:{}", look.name)
                } else {
                    words(look)
                };
                Command::new(&me).args(["part", &word, "--part", &format!("{k}/{jobs}")]).args(&given).stdout(Stdio::piped()).spawn().map_err(|e| e.to_string())
            };
            let parts = (0..jobs).map(start).collect::<Result<Vec<_>, _>>()?;
            // Read side by side: a pipe that fills up holds its part.
            let readers: Vec<_> = parts
                .into_iter()
                .map(|mut child| {
                    std::thread::spawn(move || {
                        let mut bytes = vec![];
                        child.stdout.take().ok_or("no output")?.read_to_end(&mut bytes).map_err(|e| e.to_string())?;
                        if child.wait().map_err(|e| e.to_string())?.success() { Ok(bytes) } else { Err("a part of the song was not drawn".to_string()) }
                    })
                })
                .collect();
            let mut rows: Vec<Vec<f32>> = vec![];
            for reader in readers {
                let bytes = reader.join().map_err(|_| "a reader stopped")??;
                rows.extend(bytes.chunks_exact(4 * KEPT).map(|row| row.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()));
            }
            println!("{:32} {}", look.name, numbers(&rows, &song)?);
        }
        Ok(())
    }

    fn bench(&self, asked: &[Asked]) -> Result<(), String> {
        let (song, size) = (self.song()?, self.size("2560x1440")?);
        let samples = self.number("samples", 4.)? as usize;
        let mut stage = Stage::new(&self.root, size.0, size.1, samples)?;
        println!("{} x {}, {samples} samples, {}", size.0, size.1, stage.draw.card());
        for look in asked {
            let act = self.prepare(&mut stage, &song, look, 0.37, 60)?;
            for at in self.get("at", "drop").split(',') {
                let i = still::moment(&act, &song, at)?;
                stage.still(&act, i)?;
                let started = Instant::now();
                for k in 1..=10 {
                    stage.frame(&act, i + k, 1., 0.)?;
                }
                println!("{:32} {:6.1} ms a frame at {at}", look.name, started.elapsed().as_secs_f64() * 100.);
            }
        }
        Ok(())
    }
}

/// A look that is no set, as it is written.
fn words(look: &Asked) -> String {
    let drop = look.drop.as_ref().map_or(String::new(), |d| format!(">{d}"));
    format!("{}{drop}:{}", look.main, look.palette)
}

/// What `qa` keeps of a frame, from 160 x 90 of its points.
fn seen(rgb: &[u8]) -> Vec<f32> {
    let (w, h) = (SMALL.0 as usize, SMALL.1 as usize);
    let (mut luma, mut fog, mut red) = (0_f64, 0_f64, [0_f64; flash::CELLS]);
    for y in 0..90 {
        for x in 0..160 {
            let p = &rgb[(y * h / 90 * w + x * w / 160) * 3..][..3];
            let [r, g, b] = [0, 1, 2].map(|c| f64::from(p[c]));
            let bright = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            luma += bright;
            fog += f64::from(u8::from(bright > 200.));
            // Saturated red: four fifths of the light or more (WCAG 2.3.1), on a scale of 320.
            let [r, g, b] = [r, g, b].map(|v| (v / 255.).powf(2.2) * 200.);
            if r >= 0.8 * (r + g + b) {
                red[y / 10 * 16 + x / 10] += (r - g - b).max(0.) * 1.6 / 100.;
            }
        }
    }
    let mut row = vec![(luma / 14400.) as f32, (fog / 14400.) as f32];
    row.extend(flash::luminance(rgb, w, h));
    row.extend(red.map(|v| v as f32));
    row
}

fn numbers(rows: &[Vec<f32>], song: &Song) -> Result<String, String> {
    let frames = song.track.analysis.project(&song.events, FPS)?;
    if rows.len() != frames.n {
        return Err(format!("{} frames drawn of {}", rows.len(), frames.n));
    }
    let cells = |from: usize| rows.iter().map(|r| std::array::from_fn(|k| r[from + k])).collect::<Vec<[f32; flash::CELLS]>>();
    let light = cells(2);
    let (white, red) = (flash::rate(&light, FPS, flash::CEILING), flash::rate(&cells(2 + flash::CELLS), FPS, f32::INFINITY));
    let s = &frames.scalars;
    let mean = |v: &[f32]| v.iter().map(|&x| f64::from(x)).sum::<f64>() / v.len().max(1) as f64;
    let of = |keep: &dyn Fn(usize) -> bool, at: usize| (0..frames.n).filter(|&i| keep(i)).map(|i| rows[i][at]).collect::<Vec<f32>>();
    let heard = |i: usize| s.level[i] > 0.15;
    let (luma, fog) = (of(&heard, 0), of(&heard, 1));
    let share = |v: &[f32], is: &dyn Fn(f32) -> bool| 100. * v.iter().filter(|&&x| is(x)).count() as f64 / v.len().max(1) as f64;
    let whole: Vec<f64> = light.iter().map(|c| mean(c)).collect();
    let calm = |i: usize| s.impact[i] < 0.35;
    let jump = (1..frames.n).filter(|&i| calm(i) && calm(i - 1)).map(|i| (whole[i] - whole[i - 1]).abs()).fold(0., f64::max);
    let (inside, outside) = (of(&|i| heard(i) && s.drop[i] > 0.5, 0), of(&|i| heard(i) && s.drop[i] <= 0.5, 0));
    let more = if inside.is_empty() { "-".to_string() } else { format!("{:.2}", mean(&inside) / mean(&outside).max(1e-6)) };
    let most = |v: &[f64]| v.iter().copied().fold(0., f64::max);
    let over = 100. * white.iter().filter(|&&x| x > flash::LIMIT).count() as f64 / white.len().max(1) as f64;
    Ok(format!(
        "{:5.1} {:5.1} {:5.1} {:5.1} {:5.1} {:5.1} {over:5.1} {:5.1} {jump:5.1} {more:>6}",
        mean(&luma),
        percentile(&luma, 0.05),
        percentile(&luma, 0.95),
        share(&luma, &|v| v < 6.),
        share(&fog, &|v| v > 1. / 3.),
        most(&white),
        most(&red),
    ))
}

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let usage = "look sheet|qa|bench|parts <looks> --song <file> (the top of engine/examples/look.rs says the rest)";
    let (what, list) = (args.next().ok_or(usage)?, args.next().ok_or(usage)?);
    let mut given = HashMap::new();
    while let Some(key) = args.next() {
        let key = key.strip_prefix("--").ok_or_else(|| format!("{key}? {usage}"))?.to_string();
        given.insert(key.clone(), args.next().ok_or_else(|| format!("--{key} takes a value"))?);
    }
    let root = given.get("root").map_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join(".."), PathBuf::from);
    let root = config::real_path(&root);
    let mut cfg = config::load(None, &root, true)?;
    if let (Some(films), Some(song)) = (given.get("footage"), given.get("song")) {
        let film = |film: &str| film.rsplit_once('@').map(|(file, at)| Some(json!({ "file": file, "at": at.parse::<f64>().ok()? })))?;
        let films: Option<Vec<Value>> = films.split(',').map(film).collect();
        cfg["footage"][config::stem_str(Path::new(song))] = films.ok_or("--footage is file@second, with commas between")?.into();
    }
    if let (Some(drops), Some(song)) = (given.get("drops"), given.get("song")) {
        cfg["drops"][config::stem_str(Path::new(song))] = drops.split(',').map(str::trim).collect();
    }
    let tool = Tool { cfg, root, given };
    let asked = tool.asked(&list)?;
    match what.as_str() {
        "sheet" => tool.sheet(&asked),
        "parts" => tool.parts(&asked),
        "qa" => tool.qa(&asked),
        "bench" => tool.bench(&asked),
        "part" => {
            let (part, of) = tool.get("part", "0/1").split_once('/').ok_or("--part is k/n")?;
            tool.part(asked.first().ok_or(usage)?, part.parse().map_err(|_| "--part")?, of.parse().map_err(|_| "--part")?)
        }
        _ => Err(usage.into()),
    }
}
