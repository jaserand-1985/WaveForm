//! Fills a glyph's outline with grey levels as FreeType's smooth rasterizer does, so letters come out as Pillow's.
//!
//! For each pixel an edge crosses it keeps the exact area and height covered, in whole numbers of 1/256 pixel. The
//! rounding, the steps along curves and the 4x4 oversampling of overlapping contours follow `ftgrays.c` and `ftsmooth.c`
//! of FreeType 2.14 (The FreeType Project, FreeType License).

use skrifa::outline::OutlinePen;

/// One pixel.
const ONE: i64 = 256;

/// In 1/256 pixel, up is positive.
type Point = (i64, i64);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Segment {
    Move(Point),
    Line(Point),
    Quad(Point, Point),
    Cubic(Point, Point, Point),
}

/// An outline as skrifa draws it.
#[derive(Default)]
pub struct Outline {
    segments: Vec<Segment>,
    start: Point,
}

/// Grey levels of one glyph, the top row first. `left` and `top` say where the picture sits from the pen on the baseline.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bitmap {
    pub left: i32,
    pub top: i32,
    pub width: usize,
    pub height: usize,
    pub px: Vec<u8>,
}

fn fixed(v: f32) -> i64 {
    (v * ONE as f32).round() as i64
}

impl OutlinePen for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.start = (fixed(x), fixed(y));
        self.segments.push(Segment::Move(self.start));
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.segments.push(Segment::Line((fixed(x), fixed(y))));
    }

    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.segments.push(Segment::Quad((fixed(cx), fixed(cy)), (fixed(x), fixed(y))));
    }

    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        self.segments.push(Segment::Cubic((fixed(ax), fixed(ay)), (fixed(bx), fixed(by)), (fixed(x), fixed(y))));
    }

    fn close(&mut self) {
        self.segments.push(Segment::Line(self.start));
    }
}

impl Outline {
    fn points(&self) -> impl Iterator<Item = Point> + '_ {
        self.segments.iter().flat_map(|s| match *s {
            Segment::Move(p) | Segment::Line(p) => [p; 3],
            Segment::Quad(c, p) => [c, p, p],
            Segment::Cubic(b, c, p) => [b, c, p],
        })
    }

    /// The pixels around every point, controls included: left, bottom, right, top.
    pub fn bounds(&self) -> Option<[i64; 4]> {
        let first = self.points().next()?;
        let [l, b, r, t] = self.points().fold([first.0, first.1, first.0, first.1], |[l, b, r, t], (x, y)| [l.min(x), b.min(y), r.max(x), t.max(y)]);
        Some([l.div_euclid(ONE), b.div_euclid(ONE), (r + ONE - 1).div_euclid(ONE), (t + ONE - 1).div_euclid(ONE)])
    }

    /// Where each contour starts, across.
    pub fn starts(&self) -> Vec<i64> {
        self.segments.iter().filter_map(|s| if let Segment::Move(p) = s { Some(p.0) } else { None }).collect()
    }

    /// Move contours sideways, each by its own amount.
    pub fn shift(&mut self, by: &[i64]) {
        let mut contour = 0;
        for segment in &mut self.segments {
            contour += usize::from(matches!(segment, Segment::Move(_)));
            let dx = by.get(contour.wrapping_sub(1)).copied().unwrap_or(0);
            let to = |p: Point| (p.0 + dx, p.1);
            *segment = match *segment {
                Segment::Move(p) => Segment::Move(to(p)),
                Segment::Line(p) => Segment::Line(to(p)),
                Segment::Quad(c, p) => Segment::Quad(to(c), to(p)),
                Segment::Cubic(b, c, p) => Segment::Cubic(to(b), to(c), to(p)),
            };
        }
    }

    /// Between two controls TrueType leaves out the point halfway. FreeType rounds that half down and skrifa rounds it
    /// towards zero, both in 1/64 pixel, so the points left of or below the pen need putting back.
    fn halved_down(&self) -> Vec<Segment> {
        let mut out = self.segments.clone();
        for i in 1..out.len() {
            if let (Segment::Quad(a, m), Segment::Quad(b, _)) = (out[i - 1], out[i]) {
                let half = |a: i64, b: i64, m: i64| {
                    let sum = (a + b) / 4;
                    if sum / 2 * 4 == m { sum.div_euclid(2) * 4 } else { m }
                };
                out[i - 1] = Segment::Quad(a, (half(a.0, b.0, m.0), half(a.1, b.1, m.1)));
            }
        }
        out
    }

    /// `overlaps`: the font says that contours cross, so each pixel is the mean of 16 smaller ones.
    pub fn fill(&self, overlaps: bool) -> Bitmap {
        let Some([left, bottom, right, top]) = self.bounds() else {
            return Bitmap::default();
        };
        let k = if overlaps { 4 } else { 1 };
        let (width, height) = ((right - left) as usize, (top - bottom) as usize);
        let mut cells = Cells::new((right - left) * k, (top - bottom) * k);
        let at = |p: Point| ((p.0 - left * ONE) * k, (p.1 - bottom * ONE) * k);
        for segment in self.halved_down() {
            match segment {
                Segment::Move(p) => cells.at = at(p),
                Segment::Line(p) => cells.line(at(p)),
                Segment::Quad(c, p) => cells.quad(at(c), at(p)),
                Segment::Cubic(b, c, p) => cells.cubic(at(b), at(c), at(p), 0),
            }
        }
        let mut px = vec![0u8; width * height];
        let k = k as usize;
        for y in 0..height * k {
            let row = &mut px[(height - 1 - y / k) * width..][..width];
            cells.row(y, |x, v| {
                let out = &mut row[x / k];
                if overlaps {
                    let sum = i32::from(*out) + (v + 8) / 16;
                    *out = (sum - (sum >> 8)) as u8;
                } else {
                    *out = v as u8;
                }
            });
        }
        Bitmap { left: left as i32, top: top as i32, width, height, px }
    }
}

/// How the outline crosses each pixel, the bottom row first. One more column takes what lies to the right.
struct Cells {
    width: i64,
    height: i64,
    cover: Vec<i64>,
    area: Vec<i64>,
    at: Point,
}

impl Cells {
    fn new(width: i64, height: i64) -> Self {
        let n = ((width + 1) * height) as usize;
        Self { width, height, cover: vec![0; n], area: vec![0; n], at: (0, 0) }
    }

    /// An edge rises by `dy` inside pixel (x, y). `across` is the sum of where it enters and leaves, from the left side.
    fn add(&mut self, x: i64, y: i64, dy: i64, across: i64) {
        if (0..self.height).contains(&y) {
            let k = (y * (self.width + 1) + x.clamp(0, self.width)) as usize;
            self.cover[k] += dy;
            self.area[k] += dy * across;
        }
    }

    /// Grey levels 0 to 255 of one row, from the left.
    fn row(&self, y: usize, mut put: impl FnMut(usize, i32)) {
        let start = y * (self.width as usize + 1);
        let mut sum = 0;
        for x in 0..self.width as usize {
            sum += self.cover[start + x];
            let v = (sum * 2 * ONE - self.area[start + x]) >> 9;
            put(x, if v < 0 { !v } else { v }.min(255) as i32);
        }
    }

    /// Walk from pixel to pixel. `prod` tells which side the line leaves by. The divisions go through reciprocals cut to
    /// 32 bits, as FreeType's do: a true quotient differs by one now and then.
    fn line(&mut self, to: Point) {
        let from = std::mem::replace(&mut self.at, to);
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        if dy == 0 {
            return;
        }
        let (mut x, mut y) = (from.0 >> 8, from.1 >> 8);
        let (last_x, last_y) = (to.0 >> 8, to.1 >> 8);
        let (mut fx, mut fy) = (from.0 & 255, from.1 & 255);
        if dx == 0 {
            let edge = if dy > 0 { ONE } else { 0 };
            while y != last_y {
                self.add(x, y, edge - fy, 2 * fx);
                fy = ONE - edge;
                y += dy.signum();
            }
        } else {
            let reciprocal = |crosses: bool, d: i64| if crosses { 0xFFFF_FFFF / d } else { 0 };
            let (rx, ry) = (reciprocal(x != last_x, dx), reciprocal(y != last_y, dy));
            let divide = |a: i64, r: i64| ((a as u64).wrapping_mul(r as u64) >> 32) as i64;
            let mut prod = dx * fy - dy * fx;
            while x != last_x || y != last_y {
                if prod - dx * ONE > 0 && prod <= 0 {
                    let out = divide(-prod, -rx);
                    prod -= dy * ONE;
                    self.add(x, y, out - fy, fx);
                    (fx, fy) = (ONE, out);
                    x -= 1;
                } else if prod - dx * ONE + dy * ONE > 0 && prod - dx * ONE <= 0 {
                    prod -= dx * ONE;
                    let out = divide(-prod, ry);
                    self.add(x, y, ONE - fy, fx + out);
                    (fx, fy) = (out, 0);
                    y += 1;
                } else if prod + dy * ONE >= 0 && prod - dx * ONE + dy * ONE <= 0 {
                    prod += dy * ONE;
                    let out = divide(prod, rx);
                    self.add(x, y, out - fy, fx + ONE);
                    (fx, fy) = (0, out);
                    x += 1;
                } else {
                    let out = divide(prod, -ry);
                    prod += dx * ONE;
                    self.add(x, y, -fy, fx + out);
                    (fx, fy) = (out, ONE);
                    y -= 1;
                }
            }
        }
        self.add(x, y, (to.1 & 255) - fy, fx + (to.0 & 255));
    }

    /// In 2^n equal steps, more the further the control is from the middle of the ends.
    fn quad(&mut self, control: Point, to: Point) {
        let from = self.at;
        let (ax, ay) = (to.0 - 2 * control.0 + from.0, to.1 - 2 * control.1 + from.1);
        let (bx, by) = (control.0 - from.0, control.1 - from.1);
        let (mut away, mut n) = (ax.abs().max(ay.abs()), 0);
        while away > ONE / 4 {
            away >>= 2;
            n += 1;
        }
        if n == 0 {
            return self.line(to);
        }
        // Position, step and the step's own step, with 32 more bits.
        let bend = (ax << (33 - 2 * n), ay << (33 - 2 * n));
        let mut step = ((bx << (33 - n)) + (ax << (32 - 2 * n)), (by << (33 - n)) + (ay << (32 - 2 * n)));
        let (mut x, mut y) = (from.0 << 32, from.1 << 32);
        for _ in 0..1 << n {
            x += step.0;
            y += step.1;
            step.0 += bend.0;
            step.1 += bend.1;
            self.line((x >> 32, y >> 32));
        }
    }

    /// Halved until each piece is close to a line.
    fn cubic(&mut self, b: Point, c: Point, to: Point, depth: u32) {
        let from = self.at;
        let straight = |a: i64, b: i64, c: i64, d: i64| (2 * a - 3 * b + d).abs() <= ONE / 2 && (a - 3 * c + 2 * d).abs() <= ONE / 2;
        if depth > 16 || straight(from.0, b.0, c.0, to.0) && straight(from.1, b.1, c.1, to.1) {
            return self.line(to);
        }
        let halves = |a: i64, b: i64, c: i64, d: i64| {
            let (ab, bc, cd) = (a + b, b + c, c + d);
            [ab >> 1, (ab + bc) >> 2, (ab + 2 * bc + cd) >> 3, (bc + cd) >> 2, cd >> 1]
        };
        let (x, y) = (halves(from.0, b.0, c.0, to.0), halves(from.1, b.1, c.1, to.1));
        self.cubic((x[0], y[0]), (x[1], y[1]), (x[2], y[2]), depth + 1);
        self.cubic((x[3], y[3]), (x[4], y[4]), to, depth + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn boxed(l: f32, b: f32, r: f32, t: f32) -> Outline {
        let mut o = Outline::default();
        o.move_to(l, b);
        o.line_to(l, t);
        o.line_to(r, t);
        o.line_to(r, b);
        o.close();
        o
    }

    #[test]
    fn a_box_covers_what_it_covers() {
        let whole = boxed(1., -1., 3., 2.).fill(false);
        assert_eq!((whole.left, whole.top, whole.width, whole.height), (1, 2, 2, 3));
        assert_eq!(whole.px, [255; 6]);
        // Half of the left column, a quarter of the top row.
        let part = boxed(0.5, 0., 2., 1.25).fill(false);
        assert_eq!((part.top, part.width, &part.px[..]), (2, 2, &[32, 64, 128, 255][..]));
        assert_eq!(boxed(0.5, 0., 2., 1.25).fill(true).px, part.px);
        assert_eq!(Outline::default().fill(false), Bitmap::default());
    }

    #[test]
    fn contours_move_on_their_own() {
        let mut o = boxed(0., 0., 1., 1.);
        o.segments.extend(boxed(2., 0., 3., 1.).segments);
        assert_eq!(o.starts(), [0, 512]);
        o.shift(&[0, 128]);
        assert_eq!(o.fill(false).px, [255, 0, 128, 128]);
    }
}
