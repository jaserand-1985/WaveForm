//! Catalogue-relative energy and brightness for look selection and kick styling.
use crate::{
    analyze::{HOP, RATE, SR, mono},
    cover,
    projection::{EXACT, ExactEvent, Track},
    rings::Style,
    sampling::Stream,
    scenes,
};
use image::RgbImage;
use realfft::RealFftPlanner;
use std::f64::consts::TAU;

#[derive(Debug, Clone, Copy, serde::Serialize)]
pub struct Measures {
    pub kick: f64,
    pub hit: f64,
    pub drops: f64,
    pub energy: f64,
    pub tone: f64,
    pub cover: f64,
}

fn per_second(x: &[f32]) -> f64 {
    let peaks: Vec<_> = x.chunks_exact(2).map(|c| c[0].max(c[1])).collect();
    let count = peaks.windows(3).filter(|p| p[1] > 0.3 && p[1] >= p[0] && p[1] > p[2]).count();
    count as f64 * 30. / peaks.len().max(1) as f64
}

fn tone(pcm: &[[f32; 2]]) -> Result<f64, String> {
    const N: usize = 8192;
    const PAD: usize = 4096;
    let len = pcm.len() + 2 * PAD + HOP;
    // Python's analysis has leading and trailing padding. For very short
    // clips where the five-second offset doesn't fit, use the middle window.
    let lo = if len >= 5 * SR + N { 5 * SR } else { (len - N) / 2 };
    let hi = len.saturating_sub(N + 5 * SR).max(lo + 1);
    let mut rng = Stream::tone();
    let fft = RealFftPlanner::<f64>::new().plan_fft_forward(N);
    let mut frame = fft.make_input_vec();
    let mut bins = fft.make_output_vec();
    let mut scratch = fft.make_scratch_vec();
    let window: Vec<_> = (0..N).map(|i| 0.5 - 0.5 * (TAU * i as f64 / (N - 1) as f64).cos()).collect();
    let mut power = vec![0.; bins.len()];
    for _ in 0..if hi == lo + 1 { 1 } else { 300 } {
        let start = lo + rng.index((hi - lo) as u32);
        for (i, x) in frame.iter_mut().enumerate() {
            *x = pcm.get((start + i).wrapping_sub(PAD)).copied().map_or(0., mono) as f64 * window[i];
        }
        fft.process_with_scratch(&mut frame, &mut bins, &mut scratch).map_err(|e| e.to_string())?;
        for (p, b) in power.iter_mut().zip(&bins) {
            *p += b.norm_sqr();
        }
    }
    let (mut total, mut weighted) = (0_f64, 0_f64);
    for (i, p) in power.into_iter().enumerate() {
        let freq = (i * SR) as f64 / N as f64;
        if freq > 20. && freq < 16000. {
            total += p;
            weighted += freq * p;
        }
    }
    Ok(weighted / total.max(if hi == lo + 1 { 1e-12 } else { 300e-12 }))
}

impl Track {
    /// Measure at the analysis rate even for a draft export.
    pub fn mood(&self, events: &[ExactEvent], art: &RgbImage) -> Result<Measures, String> {
        let f = self.analysis.project(events, RATE)?;
        let cover = cover::resize_bicubic(art, 96).pixels().map(|p| cover::oklab(p.0.map(|v| (v as f64 / 255.).powf(2.2)))[0]).sum::<f64>() / (96. * 96.);
        let millis = |q: usize| (q as f64 * 1000. / EXACT as f64).round();
        let duration = events.iter().map(|e| millis(e.end) - millis(e.start)).sum::<f64>() / 1000.;
        Ok(Measures {
            kick: per_second(&f.scalars.kick),
            hit: per_second(&f.scalars.hit),
            drops: duration * RATE as f64 / f.n as f64,
            energy: f.scalars.energy.iter().map(|&x| x as f64).sum::<f64>() / f.n as f64,
            tone: self.tone.get_or_init(|| tone(&self.pcm)).clone()?,
            cover,
        })
    }
}

impl Measures {
    /// The same two coordinates accepted by looks::Song.
    pub fn place(&self) -> [f64; 2] {
        let e =
            0.35 * (self.kick - 2.286) / 0.471 + 0.20 * (self.hit - 1.855) / 0.301 + 0.25 * (self.drops - 0.415) / 0.117 + 0.20 * (self.energy - 0.623) / 0.067;
        let b = 0.60 * (self.cover - 0.396) / 0.156 + 0.40 * (self.tone - 625.) / 85.;
        [e / 0.647, b / 0.687].map(|x| (500. * (1. + libm::erf(x / std::f64::consts::SQRT_2))).round_ties_even() / 1000.)
    }
}

impl Style {
    pub fn from_mood(mood: Option<[f64; 2]>) -> Self {
        Self { song: scenes::song_gain(mood) as f32, soft: scenes::song_soft(mood) as f32, ..Self::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalogue_midpoint_and_cover_lightness() {
        let m = Measures { kick: 2.286, hit: 1.855, drops: 0.415, energy: 0.623, tone: 625., cover: 0.396 };
        assert_eq!(m.place(), [0.5, 0.5]);
        let brighter = Measures { cover: 0.8, ..m }.place();
        assert_eq!(brighter[0], 0.5);
        assert!(brighter[1] > 0.95);
    }

    #[test]
    fn short_clip_uses_its_own_spectrum() {
        let pcm = (0..SR / 2).map(|i| [(TAU * 440. * i as f64 / SR as f64).sin() as f32; 2]).collect();
        let track = Track::listen(pcm, false).unwrap();
        let measures = track.mood(&[], &RgbImage::new(1, 1)).unwrap();
        assert!((measures.tone - 440.).abs() < 0.01);
        assert_eq!(measures.cover, 0.);
        assert_eq!(measures.drops, 0.);
    }
}
