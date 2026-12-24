//! A song written down for another program: what WaveForm's own looks feel of it, frame by frame. Unreal Engine, for one, makes
//! footage from it (`footage.rs`) that moves with the music as they do.

use serde_json::{Value, json};

use crate::projection::{Analysis, ExactEvent};
use crate::story;

/// `fps` is that of the footage to be made. Times are in seconds from the song's first frame.
pub fn write(title: &str, analysis: &Analysis, events: &[ExactEvent], fps: usize) -> Result<Value, String> {
    let frames = analysis.project(events, fps)?;
    let seconds = |frame: usize| (frame as f64 / fps as f64 * 10_000.).round() / 10_000.;
    let short = |x: f32| (f64::from(x) * 1000.).round() / 1000.;
    let s = &frames.scalars;
    let curves: serde_json::Map<String, Value> = [
        ("level", &s.level),
        ("bass", &s.bass),
        ("mid", &s.mid),
        ("high", &s.high),
        ("energy", &s.energy),
        ("loud", &s.loud),
        ("kick", &s.kick),
        ("hit", &s.hit),
        ("build", &s.build),
        ("impact", &s.impact),
    ]
    .into_iter()
    .map(|(name, curve)| (name.to_string(), curve.iter().map(|&x| short(x)).collect()))
    .collect();
    let parts: Vec<Value> = story::spans(&frames).iter().map(|p| json!({ "part": p.part.word(), "start": seconds(p.start), "end": seconds(p.end) })).collect();
    Ok(json!({
        "title": title, "fps": fps, "frames": frames.n, "seconds": seconds(frames.n),
        "drums": analysis.drums().map(|(t, strength, low)| [(t * 10_000.).round() / 10_000., short(strength), short(low)]).collect::<Vec<_>>(),
        "drops": frames.events.iter().map(|&(a, b, main)| json!({ "start": seconds(a), "end": seconds(b), "main": main })).collect::<Vec<_>>(),
        "parts": parts, "curves": curves,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projection::EXACT;

    #[test]
    fn a_song_is_written_down_frame_by_frame() {
        // A kick each half second from the second second on.
        let kick = |t: f64| if t < 2. { 0. } else { 0.7 * (std::f64::consts::TAU * 52. * (t % 0.5)).sin() * (-(t % 0.5) / 0.09).exp() };
        let mono: Vec<f32> = (0..48_000 * 12).map(|i| kick(i as f64 / 48_000.) as f32).collect();
        let analysis = Analysis::listen(&mono, false).unwrap();
        let drop = ExactEvent { start: 6 * EXACT, end: 10 * EXACT, main: true, climax: false };
        for fps in [30, 60] {
            let told = write("Tone", &analysis, &[drop], fps).unwrap();
            assert_eq!((told["frames"].as_u64().unwrap() as usize, told["seconds"].as_f64()), (12 * fps, Some(12.)));
            assert_eq!(told["drops"], json!([{ "start": 6., "end": 10., "main": true }]));
            let curves = told["curves"].as_object().unwrap();
            assert!(curves.len() == 10 && curves.values().all(|c| c.as_array().unwrap().len() == 12 * fps));
            let drums: Vec<[f64; 3]> = serde_json::from_value(told["drums"].clone()).unwrap();
            assert!(drums.iter().filter(|d| d[1] > 0.5).count() >= 15, "{drums:?}");
            assert!(drums.iter().all(|d| ((d[0] + 0.25) % 0.5 - 0.25).abs() < 0.03 && d[0] > 1.9), "{drums:?}");
            assert_eq!((&told["parts"][0]["start"], told["parts"].as_array().unwrap().last().unwrap()["end"].as_f64()), (&json!(0.), Some(12.)));
        }
        assert!(write("Tone", &analysis, &[], 23).is_err());
    }
}
