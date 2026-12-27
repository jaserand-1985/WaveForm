//! The sound of a song's drums alone: the drum network of Deezer's Spleeter, run on the processor. It looks at a picture of the
//! sound, how loud each pitch is at each moment, and tells for every spot of it how much of it is drums.

use std::collections::BTreeMap;
use std::ops::Range;

use rayon::prelude::*;
use realfft::RealFftPlanner;
use realfft::num_complex::Complex32;

/// The network learned from sound of 44.1 kHz in windows of 4096 samples, 1024 apart. At 48 kHz these are as long and as far apart,
/// within half a percent, so nothing has to be resampled.
const WINDOW: usize = 4480;
const HOP: usize = WINDOW / 4;
/// What the network looks at: so many windows at a time, and the frequencies up to 11 kHz of each.
const FRAMES: usize = 512;
const BINS: usize = 1024;

/// How many results are worked out side by side, and for how many places at once: what fits a processor's registers.
const LANES: usize = 16;
const PLACES: usize = 6;

/// Numbers in rows of places with `deep` of them each, and as many zeros after them for what lies outside.
struct Plane {
    rows: usize,
    cols: usize,
    deep: usize,
    v: Vec<f32>,
}

impl Plane {
    fn new(rows: usize, cols: usize, deep: usize) -> Self {
        Self { rows, cols, deep, v: vec![0.; (rows * cols + 1) * deep] }
    }

    fn inside(&mut self) -> &mut [f32] {
        let end = self.v.len() - self.deep;
        &mut self.v[..end]
    }

    /// Both side by side in every place.
    fn beside(&self, other: &Self) -> Self {
        let mut out = Self::new(self.rows, self.cols, self.deep + other.deep);
        for ((to, a), b) in out.v.chunks_exact_mut(self.deep + other.deep).zip(self.v.chunks_exact(self.deep)).zip(other.v.chunks_exact(other.deep)) {
            to[..self.deep].copy_from_slice(a);
            to[self.deep..].copy_from_slice(b);
        }
        out
    }
}

/// The places a result is made from, counted from its own, and their weights.
struct Taps {
    at: Vec<(isize, isize)>,
    w: Vec<f32>,
}

#[derive(Clone, Copy)]
enum Kind {
    /// Half as many rows and columns come out.
    Down,
    /// Twice as many.
    Up,
    /// As many, from places two apart.
    Wide,
}

struct Layer {
    kind: Kind,
    ins: usize,
    outs: usize,
    /// One, or for `Up` one for each of the four results that a place turns into.
    taps: Vec<Taps>,
    bias: Vec<f32>,
}

impl Layer {
    /// `weight(row, column, from, to)`.
    fn new(kind: Kind, ins: usize, outs: usize, bias: Vec<f32>, weight: impl Fn(usize, usize, usize, usize) -> f32) -> Self {
        let sides: Vec<Vec<(usize, isize)>> = match kind {
            Kind::Down => vec![(0..5).map(|k| (k, k as isize - 1)).collect()],
            Kind::Wide => vec![(0..4).map(|k| (k, 2 * k as isize - 3)).collect()],
            Kind::Up => vec![vec![(1, 0), (3, -1)], vec![(0, 1), (2, 0), (4, -1)]],
        };
        let mut taps = Vec::new();
        for rows in &sides {
            for cols in &sides {
                let places: Vec<_> = rows.iter().flat_map(|&r| cols.iter().map(move |&c| (r, c))).collect();
                let mut w = Vec::new();
                // Few results: each one's weights in a row. Many: `LANES` results side by side.
                if outs < LANES {
                    for o in 0..outs {
                        for &((r, _), (c, _)) in &places {
                            w.extend((0..ins).map(|i| weight(r, c, i, o)));
                        }
                    }
                } else {
                    for lane in (0..outs).step_by(LANES) {
                        for &((r, _), (c, _)) in &places {
                            w.extend((0..ins).flat_map(|i| (lane..lane + LANES).map(move |o| (i, o))).map(|(i, o)| weight(r, c, i, o)));
                        }
                    }
                }
                taps.push(Taps { at: places.iter().map(|&((_, r), (_, c))| (r, c)).collect(), w });
            }
        }
        Self { kind, ins, outs, taps, bias }
    }

    fn run(&self, x: &Plane) -> Plane {
        #[cfg(target_arch = "x86_64")]
        if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") {
            // Safe: the processor has both.
            return unsafe { self.run_fused(x) };
        }
        self.work::<false>(x)
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    fn run_fused(&self, x: &Plane) -> Plane {
        self.work::<true>(x)
    }

    #[inline(always)]
    fn work<const FUSED: bool>(&self, x: &Plane) -> Plane {
        let (rows, cols) = match self.kind {
            Kind::Down => (x.rows / 2, x.cols / 2),
            Kind::Up => (x.rows * 2, x.cols * 2),
            Kind::Wide => (x.rows, x.cols),
        };
        let from = |i: usize| match self.kind {
            Kind::Down => 2 * i,
            Kind::Up => i / 2,
            Kind::Wide => i,
        } as isize;
        let (step, nothing) = (if self.taps.len() == 4 { 2 } else { 1 }, x.rows * x.cols * self.ins);
        let mut out = Plane::new(rows, cols, self.outs);
        let mut places = Vec::new();
        for r in 0..rows {
            for half in 0..step {
                let taps = &self.taps[r % step * step + half];
                for first in (half..cols).step_by(step * PLACES) {
                    let many = PLACES.min((cols - first).div_ceil(step));
                    places.clear();
                    places.extend(taps.at.iter().map(|&(dr, dc)| {
                        std::array::from_fn::<usize, PLACES, _>(|p| {
                            let (r, c) = (from(r) + dr, from(first + p.min(many - 1) * step) + dc);
                            if (0..x.rows as isize).contains(&r) && (0..x.cols as isize).contains(&c) {
                                (r as usize * x.cols + c as usize) * self.ins
                            } else {
                                nothing
                            }
                        })
                    }));
                    let to = |p: usize| (r * cols + first + p * step) * self.outs;
                    if self.outs < LANES {
                        for (o, w) in taps.w.chunks_exact(places.len() * self.ins).enumerate() {
                            for p in 0..many {
                                out.v[to(p) + o] = self.bias[o] + dot::<FUSED>(&x.v, p, &places, w, self.ins);
                            }
                        }
                    } else {
                        for (lane, w) in taps.w.chunks_exact(places.len() * self.ins * LANES).enumerate() {
                            let mut sum = [[0.; LANES]; PLACES];
                            add::<FUSED>(&x.v, &places, w, self.ins, &mut sum);
                            for (p, sum) in sum.iter().enumerate().take(many) {
                                let at = to(p) + lane * LANES;
                                for ((to, sum), bias) in out.v[at..at + LANES].iter_mut().zip(sum).zip(&self.bias[lane * LANES..]) {
                                    *to = sum + bias;
                                }
                            }
                        }
                    }
                }
            }
        }
        out
    }
}

/// `PLACES` places of the outcome at a time, `LANES` numbers of each.
#[inline(always)]
fn add<const FUSED: bool>(x: &[f32], places: &[[usize; PLACES]], w: &[f32], ins: usize, out: &mut [[f32; LANES]; PLACES]) {
    #[cfg(target_arch = "x86_64")]
    if FUSED {
        // Safe: only `run_fused` asks for it.
        return unsafe { fused::add(x, places, w, ins, out) };
    }
    for (at, w) in places.iter().zip(w.chunks_exact(ins * LANES)) {
        for (i, w) in w.as_chunks::<LANES>().0.iter().enumerate() {
            for (sum, at) in out.iter_mut().zip(at) {
                let v = x[at + i];
                for (sum, w) in sum.iter_mut().zip(w) {
                    *sum += v * w;
                }
            }
        }
    }
}

#[inline(always)]
fn dot<const FUSED: bool>(x: &[f32], p: usize, places: &[[usize; PLACES]], w: &[f32], ins: usize) -> f32 {
    #[cfg(target_arch = "x86_64")]
    if FUSED {
        // Safe: only `run_fused` asks for it.
        return unsafe { fused::dot(x, p, places, w, ins) };
    }
    places.iter().zip(w.chunks_exact(ins)).map(|(at, w)| x[at[p]..at[p] + ins].iter().zip(w).map(|(x, w)| x * w).sum::<f32>()).sum()
}

/// `add` and `dot` in the processor's own words. Left to the compiler, the same lines came out five times as slow in WaveForm.exe as in a
/// small program.
#[cfg(target_arch = "x86_64")]
mod fused {
    use super::{LANES, PLACES};
    use std::arch::x86_64::{__m256, _mm256_fmadd_ps, _mm256_loadu_ps, _mm256_set1_ps, _mm256_setzero_ps, _mm256_storeu_ps};

    /// The eight numbers of a register.
    const WIDE: usize = 8;

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    fn load(from: &[f32; WIDE]) -> __m256 {
        // Safe: eight numbers are there.
        unsafe { _mm256_loadu_ps(from.as_ptr()) }
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    fn store(from: __m256) -> [f32; WIDE] {
        let mut to = [0.; WIDE];
        // Safe: there is room for eight.
        unsafe { _mm256_storeu_ps(to.as_mut_ptr(), from) };
        to
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub fn add(x: &[f32], places: &[[usize; PLACES]], w: &[f32], ins: usize, out: &mut [[f32; LANES]; PLACES]) {
        let mut sums = [[_mm256_setzero_ps(); LANES / WIDE]; PLACES];
        for (at, w) in places.iter().zip(w.chunks_exact(ins * LANES)) {
            let x: [&[f32]; PLACES] = std::array::from_fn(|p| &x[at[p]..at[p] + ins]);
            for (i, w) in w.as_chunks::<LANES>().0.iter().enumerate() {
                let w: [__m256; LANES / WIDE] = std::array::from_fn(|k| load(&w.as_chunks().0[k]));
                for (sums, x) in sums.iter_mut().zip(&x) {
                    let v = _mm256_set1_ps(x[i]);
                    for (sum, w) in sums.iter_mut().zip(w) {
                        *sum = _mm256_fmadd_ps(v, w, *sum);
                    }
                }
            }
        }
        for (to, sums) in out.iter_mut().zip(sums) {
            for (to, sum) in to.as_chunks_mut().0.iter_mut().zip(sums) {
                *to = store(sum);
            }
        }
    }

    #[inline]
    #[target_feature(enable = "avx2,fma")]
    pub fn dot(x: &[f32], p: usize, places: &[[usize; PLACES]], w: &[f32], ins: usize) -> f32 {
        let (mut sum, mut rest) = (_mm256_setzero_ps(), 0.);
        for (at, w) in places.iter().zip(w.chunks_exact(ins)) {
            let ((x, last), (w, last_w)) = (x[at[p]..at[p] + ins].as_chunks(), w.as_chunks());
            for (x, w) in x.iter().zip(w) {
                sum = _mm256_fmadd_ps(load(x), load(w), sum);
            }
            rest += last.iter().zip(last_w).map(|(x, w)| x * w).sum::<f32>();
        }
        rest + store(sum).iter().sum::<f32>()
    }
}

/// Brings each of the numbers of a place to the size the network expects.
struct Norm {
    scale: Vec<f32>,
    shift: Vec<f32>,
}

impl Norm {
    fn run(&self, x: &mut Plane) {
        for place in x.inside().chunks_exact_mut(self.scale.len()) {
            for ((v, scale), shift) in place.iter_mut().zip(&self.scale).zip(&self.shift) {
                *v = *v * scale + shift;
            }
        }
    }
}

fn bend(x: &mut Plane) {
    for v in x.inside() {
        if *v < 0. {
            *v = v.exp_m1();
        }
    }
}

/// Six steps down to fewer and deeper places, six up again, each with what the step down as deep left.
pub struct Network {
    down: Vec<Layer>,
    up: Vec<Layer>,
    last: Layer,
    norms: Vec<Norm>,
}

/// How deep the network's six steps are.
const DEEP: [usize; 6] = [16, 32, 64, 128, 256, 512];

/// The networks in the model (voices, drums, bass, the rest), and the one that is kept of it.
pub const ALL: Range<usize> = 0..4;
pub const DRUMS: Range<usize> = 1..2;

fn table_name(kind: &str, i: usize, what: &str) -> String {
    if i == 0 { format!("{kind}/{what}") } else { format!("{kind}_{i}/{what}") }
}

/// Where the tables of these networks start in their file and how many numbers each has: one after the other by name.
pub fn tables(nets: Range<usize>) -> BTreeMap<String, Range<usize>> {
    let mut sizes = BTreeMap::new();
    for net in nets {
        for (i, (ins, outs, side)) in [(2, 16, 5), (16, 32, 5), (32, 64, 5), (64, 128, 5), (128, 256, 5), (256, 512, 5), (1, 2, 4)].into_iter().enumerate() {
            sizes.insert(table_name("conv2d", 7 * net + i, "kernel"), side * side * ins * outs);
            sizes.insert(table_name("conv2d", 7 * net + i, "bias"), outs);
        }
        for (i, (ins, outs)) in [(512, 256), (512, 128), (256, 64), (128, 32), (64, 16), (32, 1)].into_iter().enumerate() {
            sizes.insert(table_name("conv2d_transpose", 6 * net + i, "kernel"), 25 * ins * outs);
            sizes.insert(table_name("conv2d_transpose", 6 * net + i, "bias"), outs);
        }
        for (i, deep) in [16, 32, 64, 128, 256, 512, 256, 128, 64, 32, 16, 1].into_iter().enumerate() {
            for what in ["beta", "gamma", "moving_mean", "moving_variance"] {
                sizes.insert(table_name("batch_normalization", 12 * net + i, what), deep);
            }
        }
    }
    let mut end = 0;
    sizes
        .into_iter()
        .map(|(name, n)| {
            end += n;
            (name, end - n..end)
        })
        .collect()
}

impl Network {
    /// `bytes`: the tables of the drums (`tables(DRUMS)`).
    pub fn new(bytes: &[u8]) -> Result<Self, String> {
        let (tables, net) = (tables(DRUMS), DRUMS.start);
        if bytes.len() != 4 * tables.values().map(|t| t.end).max().unwrap_or(0) {
            return Err("the drum model is damaged: download it again (Settings, Real drums)".into());
        }
        let table = |kind: &str, i: usize, what: &str| -> Vec<f32> {
            let at = &tables[&table_name(kind, i, what)];
            bytes[4 * at.start..4 * at.end].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect()
        };
        let conv = |i: usize, kind: Kind, side: usize, ins: usize, outs: usize| {
            let k = table("conv2d", 7 * net + i, "kernel");
            Layer::new(kind, ins, outs, table("conv2d", 7 * net + i, "bias"), |r, c, i, o| k[((r * side + c) * ins + i) * outs + o])
        };
        let down = (0..6).map(|i| conv(i, Kind::Down, 5, if i == 0 { 2 } else { DEEP[i - 1] }, DEEP[i])).collect();
        let up = (0..6)
            .map(|i| {
                let (ins, outs) = (if i == 0 { 512 } else { 2 * DEEP[5 - i] }, if i == 5 { 1 } else { DEEP[4 - i] });
                let k = table("conv2d_transpose", 6 * net + i, "kernel");
                Layer::new(Kind::Up, ins, outs, table("conv2d_transpose", 6 * net + i, "bias"), |r, c, i, o| k[((r * 5 + c) * outs + o) * ins + i])
            })
            .collect();
        let norms = (0..12)
            .map(|i| {
                let [beta, gamma, mean, variance] =
                    ["beta", "gamma", "moving_mean", "moving_variance"].map(|what| table("batch_normalization", 12 * net + i, what));
                let scale: Vec<f32> = gamma.iter().zip(&variance).map(|(g, v)| g / (v + 1e-3).sqrt()).collect();
                let shift = beta.iter().zip(&mean).zip(&scale).map(|((b, m), s)| b - m * s).collect();
                Norm { scale, shift }
            })
            .collect();
        Ok(Self { down, up, last: conv(6, Kind::Wide, 4, 1, 2), norms })
    }

    /// How much of each number of `x` is its own, 0 to 1.
    fn share(&self, x: &Plane) -> Plane {
        let mut kept: Vec<Plane> = Vec::new();
        for (i, layer) in self.down.iter().enumerate() {
            let next = match kept.last() {
                None => layer.run(x),
                Some(before) => {
                    let mut before = Plane { v: before.v.clone(), ..*before };
                    self.norms[i - 1].run(&mut before);
                    bend(&mut before);
                    layer.run(&before)
                }
            };
            kept.push(next);
        }
        let mut now = kept.pop().expect("six steps down");
        for (layer, norm) in self.up.iter().zip(&self.norms[6..]) {
            let mut next = layer.run(&now);
            bend(&mut next);
            norm.run(&mut next);
            now = match kept.pop() {
                Some(before) => before.beside(&next),
                None => next,
            };
        }
        let mut share = self.last.run(&now);
        for v in share.inside() {
            *v = 1. / (1. + (-*v).exp());
        }
        share
    }
}

/// The drums of a song of 48 kHz, both sides together.
pub fn separate(pcm: &[[f32; 2]], net: &Network) -> Vec<f32> {
    let mut planner = RealFftPlanner::<f32>::new();
    let (forward, inverse) = (planner.plan_fft_forward(WINDOW), planner.plan_fft_inverse(WINDOW));
    let window: Vec<f32> = (0..WINDOW).map(|i| (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / WINDOW as f64).cos()) as f32).collect();
    let frames = (pcm.len() + WINDOW).div_ceil(HOP);
    let parts: Vec<Vec<f32>> = (0..frames.div_ceil(FRAMES))
        .into_par_iter()
        .map(|part| {
            let mut x = Plane::new(FRAMES, BINS, 2);
            let mut heard = vec![Complex32::default(); 2 * FRAMES * BINS];
            let (mut frame, mut bins, mut scratch) = (forward.make_input_vec(), forward.make_output_vec(), forward.make_scratch_vec());
            for f in 0..FRAMES {
                let start = (part * FRAMES + f) * HOP;
                for side in 0..2 {
                    for (i, (v, w)) in frame.iter_mut().zip(&window).enumerate() {
                        *v = pcm.get((start + i).wrapping_sub(WINDOW)).map_or(0., |s| s[side]) * w;
                    }
                    forward.process_with_scratch(&mut frame, &mut bins, &mut scratch).expect("buffers of its own making");
                    for (b, z) in bins[..BINS].iter().enumerate() {
                        let at = 2 * (f * BINS + b) + side;
                        (heard[at], x.v[at]) = (*z, z.norm() * 4096. / WINDOW as f32);
                    }
                }
            }
            let share = net.share(&x);
            let mut out = vec![0.; (FRAMES - 1) * HOP + WINDOW];
            let mut scratch = inverse.make_scratch_vec();
            for f in 0..FRAMES {
                bins.fill(Complex32::default());
                for (b, z) in bins[..BINS].iter_mut().enumerate() {
                    let at = 2 * (f * BINS + b);
                    *z = (heard[at] * share.v[at] + heard[at + 1] * share.v[at + 1]) * 0.5;
                }
                bins[0].im = 0.;
                inverse.process_with_scratch(&mut bins, &mut frame, &mut scratch).expect("buffers of its own making");
                for ((o, v), w) in out[f * HOP..].iter_mut().zip(&frame).zip(&window) {
                    *o += v * w / (1.5 * WINDOW as f32);
                }
            }
            out
        })
        .collect();
    let mut out = vec![0.; pcm.len()];
    for (part, sound) in parts.iter().enumerate() {
        for (i, v) in sound.iter().enumerate() {
            if let Some(o) = out.get_mut((part * FRAMES * HOP + i).wrapping_sub(WINDOW)) {
                *o += v;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers that look like chance and are the same each time.
    fn some(n: usize) -> impl Iterator<Item = f32> {
        (0..n).map(|i| (i as f32 * 12.9898).sin() * 0.7)
    }

    /// Each step against the sums it stands for, on processors with and without the wide instructions.
    #[test]
    fn a_layer_sums_what_it_should() {
        for (kind, side, ins, outs) in [(Kind::Down, 5, 2, 16), (Kind::Down, 5, 16, 32), (Kind::Up, 5, 32, 16), (Kind::Up, 5, 20, 1), (Kind::Wide, 4, 1, 2)] {
            let k: Vec<f32> = some(side * side * ins * outs).collect();
            let weight = |r: usize, c: usize, i: usize, o: usize| k[((r * side + c) * ins + i) * outs + o];
            let bias: Vec<f32> = some(outs + 9).skip(9).collect();
            let layer = Layer::new(kind, ins, outs, bias.clone(), weight);
            let mut x = Plane::new(6, 8, ins);
            x.inside().iter_mut().zip(some(6 * 8 * ins + 5).skip(5)).for_each(|(to, v)| *to = v);
            let (rows, cols, reach) = match kind {
                Kind::Down => (3, 4, 1),
                Kind::Up => (12, 16, 1),
                Kind::Wide => (6, 8, 3),
            };
            let mut right = vec![bias; rows * cols].concat();
            for (r, c, dr, dc) in (0..6).flat_map(|r| (0..8).map(move |c| (r, c))).flat_map(|(r, c)| (0..side * side).map(move |k| (r, c, k / side, k % side)))
            {
                // Where this number of `x` goes to by this weight.
                let to = |at: usize, d: usize| match kind {
                    Kind::Down => (at + reach).checked_sub(d).filter(|t| t % 2 == 0).map(|t| t / 2),
                    Kind::Up => (2 * at + d).checked_sub(reach),
                    Kind::Wide => (at + reach).checked_sub(2 * d),
                };
                if let (Some(tr), Some(tc)) = (to(r, dr).filter(|&t| t < rows), to(c, dc).filter(|&t| t < cols)) {
                    for (i, o) in (0..ins).flat_map(|i| (0..outs).map(move |o| (i, o))) {
                        right[(tr * cols + tc) * outs + o] += x.v[(r * 8 + c) * ins + i] * weight(dr, dc, i, o);
                    }
                }
            }
            for mut out in [layer.run(&x), layer.work::<false>(&x)] {
                assert_eq!((out.rows, out.cols, out.deep), (rows, cols, outs));
                let off = out.inside().iter().zip(&right).map(|(a, b)| (a - b).abs()).fold(0., f32::max);
                assert!(off < 1e-4, "{side} {ins} {outs}: off by {off}");
            }
        }
    }

    /// With a network that lets half of everything through, half the song comes back: in time, and as loud.
    #[test]
    fn the_sound_comes_back_in_time() {
        let bytes = vec![0; 4 * tables(DRUMS).values().map(|t| t.end).max().unwrap()];
        // A steady tone on the left; on the right a short thump now and then.
        let thump = |i: usize| if i < 480 { 0.8 * (i as f32 * std::f32::consts::PI / 480.).sin().powi(2) } else { 0. };
        let pcm: Vec<[f32; 2]> = (0..48_000 * 14).map(|i| [(i as f32 * 0.05).sin() * 0.5, thump(i % 24_000)]).collect();
        let out = separate(&pcm, &Network::new(&bytes).unwrap());
        assert_eq!(out.len(), pcm.len());
        // (Where the tone breaks off at the end there is a click, higher than the network hears.)
        let off = out.iter().zip(&pcm).take(48_000 * 13).map(|(o, [l, r])| (o - (l + r) / 4.).abs()).fold(0., f32::max);
        assert!(off < 0.002, "{off}");
        assert!(Network::new(&bytes[4..]).is_err());
    }
}
