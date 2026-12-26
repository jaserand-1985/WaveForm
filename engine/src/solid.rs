//! Solid models for the looks that draw them (docs/SCENES.md, 1f): their shapes, worked out here from numbers, and which copies of
//! them a camera sees, each only as fine as its size in the picture asks.

use std::ops::Range;

use rayon::prelude::*;

/// A model. Its first points are a coarser one of the same shape, and so on down.
pub struct Shape {
    /// Where each point is, within 1 of the middle, and which way it faces.
    pub points: Vec<[f32; 6]>,
    /// Three points a triangle, the coarsest first.
    pub levels: Vec<Vec<u32>>,
}

/// One copy of a model, as the graphics card reads it: where it is from the eye, how large, and how it is turned (a quaternion).
pub type Copy = [f32; 8];

/// Copies that are drawn at once: which shape, how fine, and which of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Batch {
    pub shape: usize,
    pub level: usize,
    pub copies: Range<usize>,
}

/// Where a picture is taken from. Every length is in the look's own unit.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub at: [f64; 3],
    pub right: [f64; 3],
    pub up: [f64; 3],
    pub ahead: [f64; 3],
    /// The distance at which half the picture's height is seen, if that is 1.
    pub focal: f64,
}

/// An edge of a triangle is about this long in the picture, in pixels.
const EDGE: f64 = 2.5;
/// Copies whose half is less than this many pixels are not drawn.
const SPECK: f64 = 0.3;

pub fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub fn unit(v: [f64; 3]) -> [f64; 3] {
    let long = dot(v, v).sqrt().max(1e-12);
    v.map(|c| c / long)
}

/// Numbers that look like chance and are the same every time.
pub struct Chance(u64);

impl Chance {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ 0x5bf0_3635)
    }

    /// Splitmix64.
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * ((self.next() >> 11) as f64 / (1_u64 << 53) as f64)
    }

    /// Around 0, two thirds of them within 1.
    pub fn around(&mut self) -> f64 {
        let (far, turn) = (self.between(1e-12, 1.), self.between(0., std::f64::consts::TAU));
        (-2. * far.ln()).sqrt() * turn.cos()
    }

    /// Any way, each as likely.
    pub fn way(&mut self) -> [f64; 3] {
        unit([self.around(), self.around(), self.around()])
    }

    pub fn turn(&mut self) -> [f64; 4] {
        let q: [f64; 4] = std::array::from_fn(|_| self.around());
        let long = q.iter().map(|c| c * c).sum::<f64>().sqrt().max(1e-9);
        q.map(|c| c / long)
    }
}

/// `first`, then turned by `angle` round `axis`.
pub fn turned(first: [f64; 4], axis: [f64; 3], angle: f64) -> [f64; 4] {
    let (s, c) = (0.5 * angle).sin_cos();
    let (a, b) = ([axis[0] * s, axis[1] * s, axis[2] * s, c], first);
    let v = cross([a[0], a[1], a[2]], [b[0], b[1], b[2]]);
    let part = |k: usize| a[3] * b[k] + b[3] * a[k] + v[k];
    [part(0), part(1), part(2), a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2]]
}

/// A ball of triangles cut in four again and again: its points, and the triangles after each cut but the first none.
fn ball(cuts: usize) -> (Vec<[f64; 3]>, Vec<Vec<u32>>) {
    let g = (1. + 5_f64.sqrt()) / 2.;
    let mut points: Vec<[f64; 3]> = [
        [-1., g, 0.],
        [1., g, 0.],
        [-1., -g, 0.],
        [1., -g, 0.],
        [0., -1., g],
        [0., 1., g],
        [0., -1., -g],
        [0., 1., -g],
        [g, 0., -1.],
        [g, 0., 1.],
        [-g, 0., -1.],
        [-g, 0., 1.],
    ]
    .map(unit)
    .to_vec();
    let mut faces: Vec<u32> = vec![
        0, 11, 5, 0, 5, 1, 0, 1, 7, 0, 7, 10, 0, 10, 11, 1, 5, 9, 5, 11, 4, 11, 10, 2, 10, 7, 6, 7, 1, 8, 3, 9, 4, 3, 4, 2, 3, 2, 6, 3, 6, 8, 3, 8, 9, 4, 9, 5,
        2, 4, 11, 6, 2, 10, 8, 6, 7, 9, 8, 1,
    ];
    let mut levels = vec![];
    for _ in 0..cuts {
        let mut halves = std::collections::HashMap::with_capacity(faces.len() / 2);
        let mut cut = Vec::with_capacity(4 * faces.len());
        for face in faces.chunks_exact(3) {
            let [a, b, c] = [face[0], face[1], face[2]];
            let mut half = |p: u32, q: u32| {
                *halves.entry((p.min(q), p.max(q))).or_insert_with(|| {
                    let (p, q) = (points[p as usize], points[q as usize]);
                    points.push(unit([p[0] + q[0], p[1] + q[1], p[2] + q[2]]));
                    points.len() as u32 - 1
                })
            };
            let (ab, bc, ca) = (half(a, b), half(b, c), half(c, a));
            cut.extend([a, ab, ca, b, bc, ab, c, ca, bc, ab, bc, ca]);
        }
        levels.push(cut.clone());
        faces = cut;
    }
    (points, levels)
}

/// Which way each point of a surface faces: the mean of its triangles, the larger ones more.
fn facing(points: &[[f64; 3]], faces: &[u32]) -> Vec<[f64; 3]> {
    let mut sums = vec![[0.; 3]; points.len()];
    for face in faces.chunks_exact(3) {
        let [a, b, c] = [0, 1, 2].map(|k| points[face[k] as usize]);
        let side = |p: [f64; 3]| [p[0] - a[0], p[1] - a[1], p[2] - a[2]];
        let out = cross(side(b), side(c));
        for &k in face {
            for (sum, v) in sums[k as usize].iter_mut().zip(out) {
                *sum += v;
            }
        }
    }
    sums.into_iter().map(unit).collect()
}

/// Gradient noise, about -0.7 to 0.7.
fn noise(p: [f64; 3], seed: u32) -> f64 {
    let hash = |x: i32, y: i32, z: i32| {
        let mix = |h: u32, v: u32| {
            let h = (h ^ v).wrapping_mul(0x7feb_352d);
            (h ^ (h >> 15)).wrapping_mul(0x846c_a68b) ^ (h >> 13)
        };
        mix(mix(mix(seed.wrapping_mul(0x9e37_79b9) ^ 0x68bc_21eb, x as u32), y as u32), z as u32)
    };
    let cell = p.map(f64::floor);
    let w = [0, 1, 2].map(|k| p[k] - cell[k]);
    let u = w.map(|w| w * w * w * (w * (w * 6. - 15.) + 10.));
    let mut sum = 0.;
    for corner in 0..8 {
        let d = [corner & 1, corner >> 1 & 1, corner >> 2];
        let h = hash(cell[0] as i32 + d[0], cell[1] as i32 + d[1], cell[2] as i32 + d[2]);
        // One of the twelve ways to the middle of a cube's edge.
        let (one, two) = ((if h & 1 == 0 { 1. } else { -1. }), (if h & 2 == 0 { 1. } else { -1. }));
        let way = [[one, two, 0.], [one, 0., two], [0., one, two]][(h >> 2) as usize % 3];
        let share: f64 = (0..3).map(|k| if d[k] == 1 { u[k] } else { 1. - u[k] }).product();
        sum += share * (0..3).map(|k| way[k] * (w[k] - f64::from(d[k]))).sum::<f64>();
    }
    sum * std::f64::consts::FRAC_1_SQRT_2
}

/// A rock of ice: lumpy, broken off along planes, rough all over, with a few old craters.
fn rock(seed: u32, points: &[[f64; 3]], levels: &[Vec<u32>]) -> Shape {
    let faces = levels.last().expect("a ball is cut at least once");
    let mut chance = Chance::new(u64::from(seed));
    let scaled = |p: [f64; 3], by: f64, on: f64| p.map(|c| c * by + on);
    let planes: Vec<_> = (0..9 + chance.between(0., 6.) as usize).map(|_| (chance.way(), chance.between(0.52, 0.92))).collect();
    let mut p: Vec<[f64; 3]> = points
        .iter()
        .map(|&v| {
            let warp: [f64; 3] = std::array::from_fn(|k| v[k] + 0.35 * noise(scaled(v, 1.3, 7. * k as f64), seed + k as u32));
            let r = 1. + 0.42 * noise(scaled(warp, 1.1, 3.), seed + 5) + 0.2 * noise(scaled(warp, 2.4, 0.), seed + 6);
            let mut p = v.map(|c| c * r);
            for (out, far) in &planes {
                let over = dot(p, *out) - far - 0.05 * noise(scaled(p, 5., 9.), seed + 8);
                for (c, n) in p.iter_mut().zip(out) {
                    *c -= 0.93 * over.max(0.) * n;
                }
            }
            p
        })
        .collect();
    let craters: Vec<_> = (0..7).map(|_| (p[chance.between(0., p.len() as f64) as usize], chance.between(0.1, 0.3))).collect();
    let deep: Vec<f64> = p
        .iter()
        .map(|&at| {
            let ridge = |k: f64, s: u32| 1. - 2. * noise(scaled(at, k, 0.), seed + s).abs();
            let rough = 0.035 * ridge(3.1, 11)
                + 0.02 * ridge(6.7, 12)
                + 0.011 * ridge(14., 13)
                + 0.0055 * ridge(29., 14)
                + 0.003 * noise(scaled(at, 60., 0.), seed + 15);
            let pits = craters.iter().map(|&(c, size)| {
                let far = [0, 1, 2].map(|k| at[k] - c[k]);
                let x = dot(far, far).sqrt() / size;
                size * (0.3 * (x * x - 1.).min(0.) + 0.1 * (-((x - 1.05) * 4.).powi(2)).exp())
            });
            rough + pits.sum::<f64>()
        })
        .collect();
    let out = facing(&p, faces);
    let long = [0; 3].map(|_| chance.between(0.72, 1.25));
    for ((p, out), deep) in p.iter_mut().zip(out).zip(deep) {
        *p = std::array::from_fn(|k| (p[k] + out[k] * deep) * long[k]);
    }
    let ends = p.iter().fold([[f64::MAX, f64::MIN]; 3], |e, p| std::array::from_fn(|k| [e[k][0].min(p[k]), e[k][1].max(p[k])]));
    let half = p.iter().flatten().fold(0_f64, |most, c| most.max(c.abs()));
    for p in &mut p {
        *p = std::array::from_fn(|k| (p[k] - 0.5 * (ends[k][0] + ends[k][1])) / half);
    }
    let out = facing(&p, faces);
    let points = p.iter().zip(out).map(|(p, n)| [p[0], p[1], p[2], n[0], n[1], n[2]].map(|c| c as f32)).collect();
    Shape { points, levels: levels.to_vec() }
}

/// Five rocks of ice, each cut up to `cuts` times: 20 x 4^cuts triangles.
pub fn ice(cuts: usize) -> Vec<Shape> {
    let (points, levels) = ball(cuts);
    (0..5_u32).into_par_iter().map(|k| rock(100 * k + 17, &points, &levels)).collect()
}

/// How often a model is cut so that it is fine enough for a picture this high.
pub fn cuts(height: u32) -> usize {
    match height {
        0..400 => 5,
        400..900 => 6,
        _ => 7,
    }
}

/// Which copies `eye` sees in a picture `size` pixels large, put together by shape and fineness. Each comes with its shape and
/// is told from the eye. `levels` is how many finenesses a shape has. `step` is how far they all move from one to the next of the
/// pictures that a frame is made of: a copy too small for it would be seen as many, so it goes.
pub fn seen(
    eye: &Eye,
    size: (u32, u32),
    (shapes, levels): (usize, usize),
    near: f64,
    step: [f64; 3],
    all: impl Iterator<Item = (usize, Copy)>,
) -> (Vec<Copy>, Vec<Batch>) {
    let (half, wide) = (f64::from(size.1) / 2., f64::from(size.0) / f64::from(size.1));
    // How much farther out a ball's edge is seen than its middle, across and down.
    let slant = [(1. + (eye.focal / wide).powi(2)).sqrt() * wide, (1. + eye.focal.powi(2)).sqrt()];
    let mut found: Vec<Vec<Copy>> = vec![vec![]; shapes * levels];
    for (shape, mut copy) in all {
        let (at, r) = ([0, 1, 2].map(|k| f64::from(copy[k])), f64::from(copy[3]) * 1.75);
        let far = dot(at, eye.ahead);
        if r <= 0. || far < near - r {
            continue;
        }
        let out = |way: [f64; 3], edge: f64, slant: f64| eye.focal * dot(at, way).abs() > edge * far + slant * r;
        if out(eye.right, wide, slant[0]) || out(eye.up, 1., slant[1]) {
            continue;
        }
        let away = dot(at, at).sqrt();
        let along = dot(step, at) / away.max(near);
        let across = (dot(step, step) - along * along).max(0.).sqrt();
        let (apart, gap) = (across * eye.focal * half / away.max(near), across / f64::from(copy[3]));
        // Gone when the steps between its pictures are no longer small against it, if they can be told apart at all: a trail of dots.
        copy[3] *= (1. - ((gap - 0.12) / 0.18).clamp(0., 1.) * ((apart - 1.2) / 1.).clamp(0., 1.)) as f32;
        let pixels = f64::from(copy[3]) * eye.focal * half / (away - f64::from(copy[3])).max(near);
        if pixels < SPECK {
            continue;
        }
        let level = (1.05 * pixels / EDGE).max(1.).log2().ceil() as usize;
        found[shape * levels + level.clamp(1, levels) - 1].push(copy);
    }
    let (mut copies, mut batches) = (vec![], vec![]);
    for (k, some) in found.into_iter().enumerate().filter(|(_, some)| !some.is_empty()) {
        batches.push(Batch { shape: k / levels, level: k % levels, copies: copies.len()..copies.len() + some.len() });
        copies.extend(some);
    }
    (copies, batches)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rock_is_closed_and_fills_its_ball() {
        let rocks = ice(4);
        assert_eq!(rocks.len(), 5);
        for (n, rock) in rocks.iter().enumerate() {
            assert_eq!((rock.points.len(), rock.levels.iter().map(|l| l.len() / 3).collect::<Vec<_>>()), (2562, vec![80, 320, 1280, 5120]));
            let far = rock.points.iter().flat_map(|p| &p[..3]).fold(0_f32, |most, c| most.max(c.abs()));
            assert!((0.6..1.4).contains(&far), "{far}");
            assert!(rock.points.iter().all(|p| (p[3] * p[3] + p[4] * p[4] + p[5] * p[5] - 1.).abs() < 1e-4));
            for level in &rock.levels {
                // Each edge belongs to two triangles that go along it in opposite ways, so there is no hole and no side inside out.
                let edges: std::collections::HashSet<_> = level.chunks_exact(3).flat_map(|f| [(f[0], f[1]), (f[1], f[2]), (f[2], f[0])]).collect();
                assert_eq!(edges.len(), level.len());
                assert!(edges.iter().all(|&(a, b)| edges.contains(&(b, a))));
                // It is right side out: what its triangles close in is more than nothing.
                let room: f64 = level
                    .chunks_exact(3)
                    .map(|f| {
                        let [a, b, c] = [0, 1, 2].map(|k| [0, 1, 2].map(|j| f64::from(rock.points[f[k] as usize][j])));
                        dot(a, cross(b, c)) / 6.
                    })
                    .sum();
                assert!(room > 0.5, "rock {n} holds {room}");
            }
        }
        assert!(rocks[0].points.iter().zip(&rocks[1].points).any(|(a, b)| (a[0] - b[0]).abs() > 0.1), "two are the same");
    }

    #[test]
    fn a_copy_is_as_fine_as_it_is_large() {
        let eye = Eye { at: [0.; 3], right: [0., 1., 0.], up: [0., 0., 1.], ahead: [1., 0., 0.], focal: 2. };
        let copy = |at: [f32; 3], size: f32| [at[0], at[1], at[2], size, 0., 0., 0., 1.];
        let field = [
            (0, copy([10., 0., 0.], 1.)),   // near: 2 x 500 / 9 = 111 pixels
            (1, copy([1000., 0., 0.], 1.)), // far: a pixel
            (0, copy([5000., 0., 0.], 1.)), // a speck
            (0, copy([-10., 0., 0.], 1.)),  // behind
            (0, copy([10., 30., 0.], 1.)),  // beside
            (0, copy([10., 0., -30.], 1.)), // below
            (0, copy([10., 0.5, 5.9], 1.)), // its edge is in the picture
        ];
        let (copies, batches) = seen(&eye, (1600, 1000), (2, 7), 0.01, [0.; 3], field.into_iter());
        assert_eq!(copies, [field[0].1, field[6].1, field[1].1]);
        assert_eq!(batches, [Batch { shape: 0, level: 5, copies: 0..2 }, Batch { shape: 1, level: 0, copies: 2..3 }]);
        // They all move to the side a little, then by twice their size: then they would be seen many times.
        assert_eq!(seen(&eye, (1600, 1000), (2, 7), 0.01, [0., 0.1, 0.], field.into_iter()).0.len(), 3);
        assert_eq!(seen(&eye, (1600, 1000), (2, 7), 0.01, [0., 2., 0.], field.into_iter()).0.len(), 0);
    }

    #[test]
    fn turns_follow_each_other() {
        let quarter = turned([0., 0., 0., 1.], [0., 0., 1.], std::f64::consts::FRAC_PI_2);
        let half = turned(quarter, [0., 0., 1.], std::f64::consts::FRAC_PI_2);
        assert!((half[2] - 1.).abs() < 1e-9 && half[3].abs() < 1e-9, "{half:?}");
        let mut chance = Chance::new(3);
        let sum: f64 = (0..4000).map(|_| chance.around().abs()).sum();
        assert!((sum / 4000. - 0.798).abs() < 0.03, "{sum}");
    }
}
