//! Stable audio-only timeline cache. Pins and display resolution are read per request.
use crate::{analyze, config, drops, hits, onsets, structure};
use std::path::Path;

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Timeline {
    pub level: Vec<f32>,
    pub last_ms: i64,
    pub hits: Vec<[f64; 2]>,
    pub found: Vec<drops::Found>,
}

impl Timeline {
    pub fn analyze(mono: &[f32], trim: bool) -> Result<Self, String> {
        let events = onsets::detect(mono)?;
        let (levels, music) = structure::measure(mono, trim, &events.percussion)?;
        let found = drops::detect(&music, &events.drums);
        drop(music);
        let hits = hits::detect(mono)?
            .into_iter()
            .filter_map(|row| {
                // Project directly from the 240 Hz tick. An exact tie goes forward.
                let tick = (row[0] as usize + 2) / 4;
                (row[1] >= 0.6 && tick < levels.curve.len()).then(|| [analyze::tick_seconds(tick), (row[1] as f64 * 100.).round_ties_even() / 100.])
            })
            .collect();
        Ok(Self { last_ms: levels.last_ms(), level: levels.curve, hits, found })
    }

    pub fn load(root: &Path, song: &Path, trim: bool) -> Result<Self, String> {
        let cache = analyze::cache_path(root, song, trim, "timeline-v1")?;
        if let Ok(bytes) = std::fs::read(&cache)
            && let Ok(t) = serde_json::from_slice::<Self>(&bytes)
            && !t.level.is_empty()
        {
            return Ok(t);
        }
        let last = analyze::cache_path(root, song, trim, "last")?;
        let timeline = Self::analyze(&analyze::decode_mono(song)?, trim)?;
        if analyze::cache_path(root, song, trim, "timeline-v1")? != cache {
            return Err("song changed during analysis".into());
        }
        if let Ok(data) = serde_json::to_vec(&timeline) {
            let _ = config::write_atomic(&cache, &data);
        }
        let _ = config::write_atomic(&last, timeline.last_ms.to_string().as_bytes());
        Ok(timeline)
    }

    pub fn peaks(&self, points: usize) -> Vec<f64> {
        let step = self.level.len() as f64 / points as f64;
        let top = self.level.iter().copied().fold(1e-6_f32, f32::max) as f64;
        (0..points)
            .map(|i| {
                let a = (i as f64 * step) as usize;
                let b = if i + 1 == points { self.level.len() } else { ((i + 1) as f64 * step) as usize };
                let peak = self.level[a..b.max(a + 1)].iter().copied().fold(0_f32, f32::max);
                (peak as f64 / top * 1000.).round_ties_even() / 1000.
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peaks_repeat_short_slots_and_keep_local_maxima() {
        let data = Timeline { level: vec![0.25, 0.5, 1., 0.75], last_ms: 0, hits: vec![], found: vec![] };
        assert_eq!(data.peaks(2), [0.5, 1.]);
        assert_eq!(data.peaks(8), [0.25, 0.25, 0.5, 0.5, 1., 1., 0.75, 0.75]);
    }

    #[test]
    fn one_partial_tick_is_safe_and_has_no_events() {
        let timeline = Timeline::analyze(&[0.; 100], true).unwrap();
        assert!(timeline.found.is_empty() && timeline.hits.is_empty());
        assert_eq!(timeline.level.len(), 1);
        assert!(timeline.last_ms < 0);
        assert!(Timeline::analyze(&[], true).is_err());
    }
}
