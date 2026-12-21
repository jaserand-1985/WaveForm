//! A font file at one size and weight, drawn as Pillow draws text: hinted letters at whole pixels.
//!
//! skrifa runs the font's own hinting, as FreeType does for Pillow, and `raster` fills the outlines as FreeType does. The
//! few places where the two libraries part ways are put right here.

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use image::GrayImage;
use skrifa::instance::{LocationRef, NormalizedCoord, Size};
use skrifa::outline::{DrawSettings, HintingInstance, HintingOptions, OutlineGlyph};
use skrifa::raw::TableProvider;
use skrifa::raw::tables::glyf::{CompositeGlyphFlags, Glyph as Glyf};
use skrifa::raw::tables::gpos::{PairPos, PositionSubtables};
use skrifa::raw::tables::kern::{Kern, Subtable, SubtableKind};
use skrifa::{FontRef, GlyphId, MetadataProvider, Tag};

use crate::pillow::{blend, muldiv255};
use crate::raster::{Bitmap, Outline};

pub const BAHNSCHRIFT: &str = r"C:\Windows\Fonts\bahnschrift.ttf";

/// The bytes of a font file. Of a collection, the first font.
#[derive(Clone)]
pub struct File(Arc<Vec<u8>>);

impl File {
    pub fn open(path: &Path) -> Result<Self, String> {
        let wrong = |e: String| format!("{}: {e}", path.display());
        let data = fs::read(path).map_err(|e| wrong(e.to_string()))?;
        FontRef::from_index(&data, 0).and_then(|f| f.head().map(|_| ())).map_err(|e| wrong(e.to_string()))?;
        Ok(Self(Arc::new(data)))
    }

    fn font(&self) -> FontRef<'_> {
        FontRef::from_index(&self.0, 0).expect("read once already")
    }

    pub fn units_per_em(&self) -> f64 {
        self.font().head().map_or(1000., |h| f64::from(h.units_per_em()))
    }

    /// The glyph of a character, unless the font has none.
    pub fn glyph(&self, ch: char) -> Option<GlyphId> {
        let font = self.font();
        let map = font.charmap();
        if map.is_symbol() { None } else { map.map(ch).filter(|g| g.to_u32() != 0) }
    }

    /// The pair adjustments of the GPOS "kern" feature, at the font's default weight.
    pub fn kerning(&self) -> Kerning {
        let mut out = Kerning::default();
        let font = self.font();
        let Ok(gpos) = font.gpos() else { return out };
        let (Ok(features), Ok(lookups)) = (gpos.feature_list(), gpos.lookup_list()) else { return out };
        let mut wanted: Vec<u16> = Vec::new();
        for record in features.feature_records().iter().filter(|r| r.feature_tag() == Tag::new(b"kern")) {
            if let Ok(feature) = record.feature(features.offset_data()) {
                wanted.extend(feature.lookup_list_indices().iter().map(|i| i.get()));
            }
        }
        wanted.sort_unstable();
        wanted.dedup();
        for lookup in wanted.into_iter().filter_map(|i| lookups.lookups().get(usize::from(i)).ok()) {
            if let Ok(PositionSubtables::Pair(tables)) = lookup.subtables() {
                tables.iter().flatten().for_each(|table| out.add(&table));
            }
        }
        out
    }
}

/// Font units between two glyphs (`_Kerning` in `stviz/text.py`).
#[derive(Default)]
pub struct Kerning {
    pairs: HashMap<(u32, u32), i16>,
    classes: Vec<Classes>,
}

/// Pairs by the class of either glyph. It decides for every first glyph it covers.
struct Classes {
    first: HashMap<u32, u32>,
    second: HashMap<u32, u32>,
    values: HashMap<(u32, u32), i16>,
}

impl Kerning {
    fn add(&mut self, table: &PairPos) {
        match table {
            PairPos::Format1(t) => {
                let Ok(coverage) = t.coverage() else { return };
                for (first, set) in coverage.iter().zip(t.pair_sets().iter()) {
                    let Ok(set) = set else { continue };
                    for record in set.pair_value_records().iter().flatten() {
                        if let Some(v) = record.value_record1().x_advance().filter(|v| *v != 0) {
                            self.pairs.entry((first.to_u32(), record.second_glyph().to_u32())).or_insert(v);
                        }
                    }
                }
            }
            PairPos::Format2(t) => {
                let (Ok(coverage), Ok(one), Ok(two)) = (t.coverage(), t.class_def1(), t.class_def2()) else { return };
                let records = t.class_value_records();
                let mut values = HashMap::new();
                for a in 0..records.class1_count() {
                    for b in 0..records.class2_count() {
                        if let Some(v) = records.get(a, b).and_then(|[v, _]| v.x_advance()).filter(|v| *v != 0) {
                            values.insert((u32::from(a), u32::from(b)), v);
                        }
                    }
                }
                if !values.is_empty() {
                    let first = coverage.iter().map(|g| (g.to_u32(), one.get(g))).collect();
                    let second = two.iter().map(|(g, class)| (g.to_u32(), class)).collect();
                    self.classes.push(Classes { first, second, values });
                }
            }
            _ => {}
        }
    }

    pub fn between(&self, a: GlyphId, b: GlyphId) -> i16 {
        let (a, b) = (a.to_u32(), b.to_u32());
        if let Some(v) = self.pairs.get(&(a, b)) {
            return *v;
        }
        let Some((table, class)) = self.classes.iter().find_map(|t| Some((t, *t.first.get(&a)?))) else { return 0 };
        table.values.get(&(class, table.second.get(&b).copied().unwrap_or(0))).copied().unwrap_or(0)
    }
}

/// A letter ready to draw.
struct Glyph {
    id: GlyphId,
    /// In 1/64 pixel, whole pixels once hinted.
    advance: i64,
    picture: Bitmap,
}

pub struct Font {
    file: File,
    pub size: u32,
    /// Pixels above and below the baseline.
    pub ascent: i32,
    pub descent: i32,
    place: Vec<NormalizedCoord>,
    hints: HintingInstance,
    /// FreeType 2.14 puts the parts of a composite glyph at whole pixels when the font is hinted for ClearType.
    whole_parts: bool,
    glyphs: RefCell<HashMap<char, Rc<Glyph>>>,
}

/// Whole pixels from 1/64 pixel.
fn pixels(v: i64) -> i32 {
    ((v + 32) >> 6) as i32
}

/// `a * b / c`, a half rounded away from zero, as FreeType does.
fn muldiv(a: i64, b: i64, c: i64) -> i64 {
    let (n, d) = (a * b * c.signum(), c.abs());
    (n.abs() + d / 2) / d * n.signum()
}

/// Where a named instance of a variable font lies, as FreeType works it out: whole steps, cut down to 1/16384.
fn instance(font: &FontRef, name: &str) -> Option<Vec<NormalizedCoord>> {
    let fvar = font.fvar().ok()?;
    let axes = fvar.axes().ok()?;
    let named = fvar.instances().ok()?.iter().flatten().find(|i| {
        let strings = font.localized_strings(i.subfamily_name_id);
        strings.english_or_first().is_some_and(|s| s.chars().eq(name.chars()))
    })?;
    let maps: Vec<_> = font.avar().map(|a| a.axis_segment_maps().iter().flatten().collect()).unwrap_or_default();
    let place = axes.iter().zip(named.coordinates).enumerate().map(|(k, (axis, at))| {
        let [low, rest, high, at] = [axis.min_value(), axis.default_value(), axis.max_value(), at.get()].map(|v| i64::from(v.to_bits()));
        let mut v = match at.clamp(low, high) - rest {
            0 => 0,
            d if d < 0 => muldiv(d, 1 << 16, rest - low),
            d => muldiv(d, 1 << 16, high - rest),
        };
        if let Some(map) = maps.get(k) {
            let ends: Vec<[i64; 2]> =
                map.axis_value_maps().iter().map(|m| [m.from_coordinate(), m.to_coordinate()].map(|c| i64::from(c.to_bits()) * 4)).collect();
            if let Some([a, b]) = ends.windows(2).map(|w| [w[0], w[1]]).find(|[_, b]| v < b[0]) {
                v = muldiv(v - a[0], b[1] - a[1], b[0] - a[0]) + a[1];
            }
        }
        NormalizedCoord::from_bits((v >> 2) as i16)
    });
    Some(place.collect())
}

impl Font {
    /// `weight` names an instance of a variable font. Any other font, or an unknown name, keeps its own weight.
    pub fn new(file: &File, size: u32, weight: &str) -> Result<Self, String> {
        let font = file.font();
        let place = if weight.is_empty() { None } else { instance(&font, weight) }.unwrap_or_default();
        let outlines = font.outline_glyphs();
        let hints = HintingInstance::new(&outlines, Size::new(size as f32), LocationRef::new(&place), HintingOptions::default())
            .map_err(|e| format!("the font's hinting at {size} px: {e}"))?;
        // PUSHB[2] 4 3 INSTCTRL: "native ClearType"
        let whole_parts = font.data_for_tag(Tag::new(b"prep")).is_some_and(|d| d.as_bytes().windows(4).any(|w| w == [0xb1, 4, 3, 0x8e]));

        let head = font.head().map_err(|e| e.to_string())?;
        let units = font.metrics(Size::unscaled(), LocationRef::new(&place));
        let scale = muldiv(i64::from(size) * 64, 1 << 16, i64::from(head.units_per_em()));
        let scaled = |v: f32| muldiv(v.round() as i64, scale, 1 << 16);
        let (ascent, descent) = (((scaled(units.ascent) + 63) >> 6) as i32, -((scaled(units.descent) >> 6) as i32));
        Ok(Self { size, ascent, descent, hints, whole_parts, glyphs: RefCell::default(), file: file.clone(), place })
    }

    fn outline(&self, glyph: &OutlineGlyph) -> Option<(Outline, bool, Option<f32>)> {
        let mut path = Outline::default();
        let drawn = glyph.draw(DrawSettings::hinted(&self.hints, false), &mut path).ok()?;
        Some((path, drawn.has_overlaps, drawn.advance_width))
    }

    /// Move a composite glyph's parts to whole pixels. How far each part was moved shows in where its first contour starts.
    fn straighten(&self, font: &FontRef, id: GlyphId, path: &mut Outline) -> Option<()> {
        let Glyf::Composite(whole) = font.loca(None).ok()?.get_glyf(id, &font.glyf().ok()?).ok()?? else { return None };
        let (outlines, starts, mut by) = (font.outline_glyphs(), path.starts(), Vec::new());
        for part in whole.components() {
            let own = self.outline(&outlines.get(part.glyph)?)?.0.starts();
            let Some(first) = own.first() else { continue };
            // 1/64 pixel, counted in 1/256
            let offset = starts.get(by.len())? - first;
            let rounded = i64::from(pixels(offset.div_euclid(4))) * 256;
            let plain = part.flags.contains(CompositeGlyphFlags::ROUND_XY_TO_GRID) && part.flags.contains(CompositeGlyphFlags::ARGS_ARE_XY_VALUES);
            by.extend(own.iter().map(|_| if plain { rounded - offset } else { 0 }));
        }
        path.shift(&by);
        Some(())
    }

    fn glyph(&self, ch: char) -> Rc<Glyph> {
        if let Some(known) = self.glyphs.borrow().get(&ch) {
            return known.clone();
        }
        let font = self.file.font();
        let id = font.charmap().map(ch).unwrap_or_default();
        let drawn = font.outline_glyphs().get(id).and_then(|g| self.outline(&g));
        let plain = || font.glyph_metrics(Size::new(self.size as f32), LocationRef::new(&self.place)).advance_width(id).unwrap_or(0.).round();
        let (picture, advance) = match drawn {
            Some((mut path, overlaps, advance)) => {
                if self.whole_parts {
                    self.straighten(&font, id, &mut path);
                }
                (path.fill(overlaps), advance.unwrap_or_else(plain))
            }
            None => (Bitmap::default(), plain()),
        };
        let made = Rc::new(Glyph { id, advance: (advance * 64.).round() as i64, picture });
        self.glyphs.borrow_mut().insert(ch, made.clone());
        made
    }

    /// The old "kern" table's pairs in 1/64 pixel, whole pixels of them. FreeType softens them below 25 px.
    fn old_kerning(&self, a: GlyphId, b: GlyphId) -> i64 {
        let font = self.file.font();
        let Ok(kern @ Kern::Ot(_)) = font.kern() else { return 0 };
        let mut units = 0;
        for table in kern.subtables().flatten() {
            let Subtable::Ot(t) = &table else { continue };
            let coverage = t.coverage();
            if coverage & 3 == 1
                && let Ok(SubtableKind::Format0(pairs)) = table.kind()
                && let Some(v) = pairs.kerning(a, b)
            {
                units = if coverage & 8 != 0 { v } else { units + v };
            }
        }
        let scale = muldiv(i64::from(self.size) * 64, 1 << 16, self.file.units_per_em() as i64);
        let mut v = muldiv(i64::from(units), scale, 1 << 16);
        if self.size < 25 {
            v = muldiv(v, i64::from(self.size), 25);
        }
        (v + 32) & !63
    }

    /// Each letter with the pen before it, in 1/64 pixel, and the pen after the last.
    fn lay(&self, text: &str) -> (Vec<(Rc<Glyph>, i64)>, i64) {
        let (mut out, mut pen, mut before) = (Vec::new(), 0, None::<GlyphId>);
        for ch in text.chars() {
            let glyph = self.glyph(ch);
            if let Some(a) = before.filter(|a| a.to_u32() != 0 && glyph.id.to_u32() != 0) {
                // Pillow takes whole pixels here for 1/64ths, so this kerning only shows in a long line.
                pen += i64::from(pixels(self.old_kerning(a, glyph.id)));
            }
            before = Some(glyph.id);
            let next = pen + glyph.advance;
            out.push((glyph, pen));
            pen = next;
        }
        (out, pen)
    }

    /// `getlength`, in pixels.
    pub fn length(&self, text: &str) -> f64 {
        self.lay(text).1 as f64 / 64.
    }

    /// `getbbox(text)[3]`: the lowest pixel row's end, down from the top of the ascent.
    pub fn bottom(&self, text: &str) -> i32 {
        let low = self.lay(text).0.iter().filter(|(g, _)| g.picture.height > 0).map(|(g, _)| g.picture.top - g.picture.height as i32).min();
        self.ascent - low.unwrap_or(0).min(0)
    }

    /// `ImageDraw.text` on a grey picture: `x` is the pen's start, `y` the top of the ascent.
    pub fn draw(&self, onto: &mut GrayImage, x: f64, y: i32, text: &str, ink: u8) {
        let glyphs = self.lay(text).0;
        let shown = || glyphs.iter().filter(|(g, _)| !g.picture.px.is_empty());
        let left = shown().map(|(g, pen)| g.picture.left + pixels(*pen)).min().unwrap_or(0).min(0);
        let start = f64::from((x.fract() as f32 - left as f32) * 64.).round() as i64;
        // The letters first meet each other, then the picture.
        let (w, h) = (onto.width() as i32, onto.height() as i32);
        let mut mask: HashMap<(i32, i32), u8> = HashMap::new();
        for (glyph, pen) in shown() {
            let p = &glyph.picture;
            let (x0, y0) = (x as i32 + left + pixels(start + pen) + p.left, y + self.ascent - p.top);
            for (i, &v) in p.px.iter().enumerate().filter(|(_, v)| **v > 0) {
                let at = (x0 + (i % p.width) as i32, y0 + (i / p.width) as i32);
                if (0..w).contains(&at.0) && (0..h).contains(&at.1) {
                    let under = mask.entry(at).or_insert(0);
                    *under = v.saturating_add(muldiv255(*under, 255 - v));
                }
            }
        }
        for ((x, y), v) in mask {
            let out = &mut onto.get_pixel_mut(x as u32, y as u32).0[0];
            *out = blend(v, *out, ink);
        }
    }
}
