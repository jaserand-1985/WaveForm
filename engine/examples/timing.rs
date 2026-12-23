//! The parity script's way into lyric timing (`tests/parity_timing.py`): one JSON request a line on stdin, one answer
//! a line on stdout.

use std::io::{BufRead, stdin};
use std::path::Path;

use serde_json::{Value, json};
use waveform_engine::listen::{Listener, Mel, Timed, Tokens, Word, assign, stretches, timed};
use waveform_engine::timing::{self, Ear, Heard};
use waveform_engine::{api, config, lyrics, speech, whisper};

fn strings(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().map(|s| s.as_str().unwrap_or_default().to_string()).collect()
}

fn numbers(v: &Value) -> Vec<f64> {
    v.as_array().into_iter().flatten().filter_map(Value::as_f64).collect()
}

fn ids(v: &Value) -> Vec<i32> {
    v.as_array().into_iter().flatten().filter_map(Value::as_i64).map(|n| n as i32).collect()
}

fn heard(v: &Value) -> Vec<Heard> {
    let word = |w: &Value| Heard { word: w[0].as_str().unwrap_or_default().into(), start: w[1].as_f64().unwrap_or(0.), end: w[2].as_f64().unwrap_or(0.) };
    v.as_array().into_iter().flatten().map(word).collect()
}

fn times(v: &Value) -> Vec<Option<(f64, f64)>> {
    v.as_array().into_iter().flatten().map(|t| Some((t[0].as_f64()?, t[1].as_f64()?))).collect()
}

/// Hears what it is told to; places lines by a rule the script also knows.
struct Pretend {
    heard: Vec<Heard>,
    asked: Vec<Value>,
}

impl Ear for Pretend {
    fn seconds(&self) -> f64 {
        90.
    }

    fn hear(&mut self, say: &mut dyn FnMut(f64)) -> Result<Vec<Heard>, String> {
        say(0.5);
        Ok(self.heard.clone())
    }

    fn place(&mut self, text: &str, t0: f64, t1: f64) -> Result<Option<Vec<(f64, f64)>>, String> {
        self.asked.push(json!([text, t0, t1]));
        let n = text.split(' ').count();
        let step = (t1 - t0) / (n + 1) as f64;
        Ok((!text.chars().count().is_multiple_of(4)).then(|| (0..n).map(|k| (t0 + step * k as f64, t0 + step * (k as f64 + 0.8))).collect()))
    }
}

fn answer(q: &Value) -> Result<Value, String> {
    let kind = q["do"].as_str().unwrap_or_default();
    Ok(match kind {
        "match" => {
            let written = strings(&q["written"]);
            let (times, hits) = timing::match_words(&written.iter().map(String::as_str).collect::<Vec<_>>(), &heard(&q["heard"]));
            json!([times, hits])
        }
        "fill" => {
            let words = strings(&q["words"]);
            json!(timing::fill(&words.iter().map(String::as_str).collect::<Vec<_>>(), &times(&q["times"]), q["duration"].as_f64().unwrap_or(0.)))
        }
        "doubts" => {
            let placed: Vec<bool> = q["placed"].as_array().into_iter().flatten().map(|b| b == true).collect();
            let full: Vec<_> = times(&q["full"]).into_iter().flatten().collect();
            json!(timing::doubts(&strings(&q["lines"]), &times(&q["heard"]), &placed, &full))
        }
        "hand" => timing::hand_lrc("Song", &q["lines"], &[]).map_or_else(|e| json!({ "error": e }), |lrc| json!(lrc)),
        "carry" => {
            let old = lyrics::editor_lines(q["old"].as_str().unwrap_or_default());
            let new = strings(&q["new"]);
            json!([timing::carry_times(&old, &new), timing::times_lines(&old, &new)])
        }
        "english" => json!(timing::english(q["text"].as_str().unwrap_or_default())),
        "time" => {
            let mut ear = Pretend { heard: heard(&q["heard"]), asked: Vec::new() };
            let mut said = Vec::new();
            let duration = q["duration"].as_f64().unwrap_or(0.);
            let (lrc, share) = timing::time_lines(&mut ear, &strings(&q["lines"]), duration, "Song", &mut |x| said.push(x))?;
            json!([lrc, share, said, ear.asked])
        }
        "assign" => {
            // A window's tokens, their ends and the words they make: to stretches with their words.
            let (first_time, seek) = (q["first_time"].as_i64().unwrap_or(0) as i32, q["seek"].as_u64().unwrap_or(0) as usize);
            let (mut parts, next, ends) = stretches(&ids(&q["tokens"]), first_time, seek, q["frames"].as_u64().unwrap_or(0) as usize);
            let words = q["words"].as_array().into_iter().flatten();
            let words: Vec<Word> =
                words.map(|w| Word { text: w[0].as_str().unwrap_or_default().into(), tokens: w[1].as_u64().unwrap_or(0) as usize }).collect();
            let words: Vec<Timed> = timed(words, &numbers(&q["ends"]));
            assign(&mut parts, words, seek, q["spoken"].as_f64().unwrap_or(0.));
            let parts = parts.iter().map(|p| json!([p.start, p.end, p.words.iter().map(|w| json!([w.word, w.start, w.end])).collect::<Vec<_>>()]));
            json!([parts.collect::<Vec<_>>(), next, ends])
        }
        "prepare" => {
            let root = Path::new(q["root"].as_str().unwrap_or_default());
            let mut said = Vec::new();
            let song = Path::new(q["song"].as_str().unwrap_or_default());
            let note = timing::prepare(root, song, &config::load(None, root, true)?, q["duration"].as_f64().unwrap_or(0.), &mut |x| said.push(x));
            json!([note.unwrap_or_default(), said])
        }
        "mel" => {
            let sound = std::fs::read(q["sound"].as_str().unwrap_or_default()).map_err(|e| e.to_string())?;
            let mel = Mel::of(&sound.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect::<Vec<_>>());
            let bytes: Vec<u8> = mel.window(0, mel.len()).iter().flat_map(|x| x.to_le_bytes()).collect();
            std::fs::write(q["out"].as_str().unwrap_or_default(), bytes).map_err(|e| e.to_string())?;
            json!(mel.len())
        }
        "tokens" => {
            let tokens = Tokens::new(whisper::Model::load(&speech::library(), None, &speech::model())?.vocabulary());
            let texts = strings(&q["texts"]);
            let one = |text: &String| {
                let ids = tokens.encode(text);
                let words = |language| tokens.words(&ids, language).into_iter().map(|w| json!([w.text, w.tokens])).collect::<Vec<_>>();
                json!([ids, words("en"), words("ja")])
            };
            json!(texts.iter().map(one).collect::<Vec<_>>())
        }
        "listen" => {
            let clock = std::time::Instant::now();
            let text = q["text"].as_str().unwrap_or_default();
            let card = (q["card"] != false).then(speech::card);
            let mut ear = Listener::new(&speech::library(), card.as_deref(), &speech::model(), Path::new(q["song"].as_str().unwrap_or_default()), text)?;
            let loaded = clock.elapsed().as_secs_f64();
            let heard = if q["only"] == "places" { Vec::new() } else { ear.hear(&mut |_| ())? };
            let done = clock.elapsed().as_secs_f64();
            let mut places = Vec::new();
            for p in q["places"].as_array().into_iter().flatten() {
                places.push(ear.place(p[0].as_str().unwrap_or_default(), p[1].as_f64().unwrap_or(0.), p[2].as_f64().unwrap_or(0.))?);
            }
            let heard: Vec<_> = heard.iter().map(|w| json!([w.word, w.start, w.end])).collect();
            json!({ "heard": heard, "places": places, "card": ear.on_card(), "seconds": [loaded, done - loaded, clock.elapsed().as_secs_f64() - done] })
        }
        _ => return Err(format!("cannot do {kind:?}")),
    })
}

fn main() {
    // The engine starts itself again to listen, and here this is the engine.
    if let Some(command) = std::env::args().nth(1) {
        let request = std::io::read_to_string(stdin()).expect("a request");
        std::process::exit(api::dispatch(Path::new("."), &command, &serde_json::from_str(&request).expect("JSON")));
    }
    for line in stdin().lock().lines() {
        let line = line.expect("a request a line");
        let q: Value = serde_json::from_str(&line).expect("JSON");
        println!("{}", answer(&q).unwrap_or_else(|e| json!({ "error": e })));
    }
}
