//! A small TrueType reader: enough for the bundled Hanken Grotesk and for Segoe UI.
use crate::gfx::{Canvas, Color, Mask};
use std::collections::HashMap;

pub struct Font {
    data: Vec<u8>,
    glyf: usize,
    loca: usize,
    hmtx: usize,
    cmap: usize,
    kern: Option<usize>,
    long_loca: bool,
    glyphs: usize,
    metrics: usize,
    units: f32,
}

impl Font {
    pub fn parse(data: Vec<u8>) -> Option<Font> {
        let mut f = Font { data, glyf: 0, loca: 0, hmtx: 0, cmap: 0, kern: None, long_loca: false, glyphs: 0, metrics: 0, units: 0.0 };
        let count = f.u16(4)?;
        let table = |tag: &[u8]| {
            (0..count).map(|i| 12 + i * 16).find(|&r| f.data.get(r..r + 4) == Some(tag)).and_then(|r| f.u32(r + 8))
        };
        let (head, hhea, maxp) = (table(b"head")?, table(b"hhea")?, table(b"maxp")?);
        let (glyf, loca, hmtx, cmap, kern) = (table(b"glyf")?, table(b"loca")?, table(b"hmtx")?, table(b"cmap")?, table(b"kern"));
        let subtable = (0..f.u16(cmap + 2)?)
            .filter_map(|i| f.u32(cmap + 4 + i * 8 + 4))
            .map(|o| cmap + o)
            .filter(|&s| matches!(f.u16(s), Some(4 | 12)))
            .max_by_key(|&s| f.u16(s))?;
        f.units = f.u16(head + 18)? as f32;
        f.long_loca = f.u16(head + 50)? == 1;
        f.metrics = f.u16(hhea + 34)?;
        f.glyphs = f.u16(maxp + 4)?;
        (f.glyf, f.loca, f.hmtx, f.cmap) = (glyf, loca, hmtx, subtable);
        f.kern = kern.filter(|&k| f.u16(k) == Some(0) && f.u16(k + 8).map(|c| c >> 8) == Some(0));
        (f.units > 0.0 && f.metrics > 0).then_some(f)
    }

    fn u16(&self, at: usize) -> Option<usize> {
        Some(u16::from_be_bytes(self.data.get(at..at + 2)?.try_into().ok()?) as usize)
    }
    fn i16(&self, at: usize) -> Option<f32> {
        Some(self.u16(at)? as u16 as i16 as f32)
    }
    fn u32(&self, at: usize) -> Option<usize> {
        Some(u32::from_be_bytes(self.data.get(at..at + 4)?.try_into().ok()?) as usize)
    }

    fn glyph(&self, c: char) -> Option<usize> {
        let (c, t) = (c as usize, self.cmap);
        let id = if self.u16(t)? == 12 {
            (0..self.u32(t + 12)?).map(|i| t + 16 + i * 12).find_map(|g| {
                let (start, end) = (self.u32(g)?, self.u32(g + 4)?);
                (start..=end).contains(&c).then(|| self.u32(g + 8).map(|id| id + c - start))?
            })?
        } else {
            let n = self.u16(t + 6)? / 2;
            let i = (0..n).find(|i| self.u16(t + 14 + i * 2).is_some_and(|end| end >= c))?;
            let start = self.u16(t + 16 + (n + i) * 2)?;
            let delta = self.u16(t + 16 + (2 * n + i) * 2)?;
            let at = t + 16 + (3 * n + i) * 2;
            if start > c {
                return None;
            }
            match self.u16(at)? {
                0 => c + delta & 0xffff,
                offset => match self.u16(at + offset + (c - start) * 2)? {
                    0 => 0,
                    id => id + delta & 0xffff,
                },
            }
        };
        (id > 0 && id < self.glyphs).then_some(id)
    }

    fn advance(&self, glyph: usize) -> f32 {
        self.u16(self.hmtx + glyph.min(self.metrics - 1) * 4).unwrap_or(0) as f32 / self.units
    }

    fn kerning(&self, a: usize, b: usize) -> f32 {
        let Some(k) = self.kern else { return 0.0 };
        let (mut low, mut high) = (0, self.u16(k + 10).unwrap_or(0));
        while low < high {
            let mid = (low + high) / 2;
            let at = k + 18 + mid * 6;
            match self.u32(at).unwrap_or(0).cmp(&(a << 16 | b)) {
                std::cmp::Ordering::Equal => return self.i16(at + 4).unwrap_or(0.0) / self.units,
                std::cmp::Ordering::Less => low = mid + 1,
                std::cmp::Ordering::Greater => high = mid,
            }
        }
        0.0
    }

    /// Appends the glyph's contours in font units, transformed by `m` = [a, b, c, d, dx, dy].
    fn outline(&self, glyph: usize, m: [f32; 6], depth: u32, out: &mut Vec<Vec<(f32, f32)>>) -> Option<()> {
        let offset = |i: usize| if self.long_loca { self.u32(self.loca + i * 4) } else { Some(self.u16(self.loca + i * 2)? * 2) };
        let (start, end) = (offset(glyph)?, offset(glyph + 1)?);
        if end <= start || depth > 5 {
            return Some(());
        }
        let g = self.glyf + start;
        let apply = |x: f32, y: f32| (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5]);
        let contours = self.i16(g)?;
        let mut at = g + 10;
        if contours < 0.0 {
            loop {
                let (flags, child) = (self.u16(at)?, self.u16(at + 2)?);
                at += 4;
                let byte = |i: usize| self.data.get(i).map(|&b| b as i8 as f32);
                let (dx, dy) = if flags & 1 != 0 { (self.i16(at)?, self.i16(at + 2)?) } else { (byte(at)?, byte(at + 1)?) };
                at += if flags & 1 != 0 { 4 } else { 2 };
                let mut next = || {
                    at += 2;
                    self.i16(at - 2).map(|v| v / 16384.0)
                };
                let [a, b, c, d] = if flags & 8 != 0 {
                    let s = next()?;
                    [s, 0.0, 0.0, s]
                } else if flags & 0x40 != 0 {
                    [next()?, 0.0, 0.0, next()?]
                } else if flags & 0x80 != 0 {
                    [next()?, next()?, next()?, next()?]
                } else {
                    [1.0, 0.0, 0.0, 1.0]
                };
                let (ox, oy) = apply(dx, dy);
                let child_m = [m[0] * a + m[2] * b, m[1] * a + m[3] * b, m[0] * c + m[2] * d, m[1] * c + m[3] * d, ox, oy];
                self.outline(child, child_m, depth + 1, out)?;
                if flags & 0x20 == 0 {
                    return Some(());
                }
            }
        }
        let ends: Vec<usize> = (0..contours as usize).map(|i| self.u16(at + i * 2)).collect::<Option<_>>()?;
        at += ends.len() * 2;
        at += 2 + self.u16(at)?;
        let total = ends.last()? + 1;
        let mut flags = Vec::with_capacity(total);
        while flags.len() < total {
            let f = *self.data.get(at)?;
            at += 1;
            let mut repeat = 1;
            if f & 8 != 0 {
                repeat += *self.data.get(at)? as usize;
                at += 1;
            }
            flags.extend(std::iter::repeat(f).take(repeat));
        }
        let mut axis = |short: u8, same: u8| {
            let mut v = 0.0;
            flags[..total]
                .iter()
                .map(|f| {
                    if f & short != 0 {
                        let d = *self.data.get(at)? as f32;
                        at += 1;
                        v += if f & same != 0 { d } else { -d };
                    } else if f & same == 0 {
                        v += self.i16(at)?;
                        at += 2;
                    }
                    Some(v)
                })
                .collect::<Option<Vec<f32>>>()
        };
        let (xs, ys) = (axis(2, 16)?, axis(4, 32)?);
        let mut first = 0;
        for end in ends {
            let n = (end + 1).saturating_sub(first);
            let point = |i: usize| (apply(xs[first + i % n], ys[first + i % n]), flags[first + i % n] & 1 != 0);
            let mid = |a: (f32, f32), b: (f32, f32)| ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
            if n > 2 {
                let begin = (0..n).find(|&i| point(i).1);
                let mut pen = begin.map_or_else(|| mid(point(0).0, point(1).0), |i| point(i).0);
                let base = begin.unwrap_or(0) + 1;
                let mut line = vec![pen];
                let mut i = 0;
                while i < n {
                    let (p, on) = point(base + i);
                    if on {
                        line.push(p);
                        pen = p;
                    } else {
                        let (q, q_on) = point(base + i + 1);
                        let to = if q_on { q } else { mid(p, q) };
                        for s in 1..=8 {
                            let t = s as f32 / 8.0;
                            let u = 1.0 - t;
                            let mix = |a: f32, b: f32, c: f32| u * u * a + 2.0 * u * t * b + t * t * c;
                            line.push((mix(pen.0, p.0, to.0), mix(pen.1, p.1, to.1)));
                        }
                        pen = to;
                        i += q_on as usize;
                    }
                    i += 1;
                }
                out.push(line);
            }
            first = end + 1;
        }
        Some(())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Weight {
    Regular,
    Medium,
    Bold,
}

#[derive(Clone, Copy)]
pub struct Style {
    pub weight: Weight,
    /// Pixels on the canvas.
    pub size: f32,
    /// Letter spacing in em.
    pub tracking: f32,
    /// Gives every digit the same width, so counters do not jitter.
    pub tabular: bool,
}

const FALLBACK: usize = 3;

pub struct Fonts {
    fonts: Vec<Option<Font>>,
    cache: HashMap<(usize, usize, u32, u8), Mask>,
}

impl Fonts {
    /// `system` covers characters missing from the brand font, such as Cyrillic in folder names.
    pub fn new(system: Option<Vec<u8>>) -> Fonts {
        let own = |b: &[u8]| Font::parse(b.to_vec());
        let fonts = vec![
            own(include_bytes!("../assets/hanken-regular.ttf")),
            own(include_bytes!("../assets/hanken-medium.ttf")),
            own(include_bytes!("../assets/hanken-bold.ttf")),
            system.and_then(Font::parse),
        ];
        Fonts { fonts, cache: HashMap::new() }
    }

    /// Glyph positions and the total width.
    fn layout(&self, style: Style, text: &str) -> (Vec<(usize, usize, f32)>, f32) {
        let mut x = 0.0;
        let mut last = None;
        let mut out = Vec::new();
        for c in text.chars() {
            let find = |f: usize| Some((f, self.fonts[f].as_ref()?.glyph(c)?));
            let own = style.weight as usize;
            let Some((f, g)) = find(own).or_else(|| find(FALLBACK)).or_else(|| find(own).or(Some((own, 0)))) else { continue };
            let Some(font) = &self.fonts[f] else { continue };
            let digit = style.tabular && c.is_ascii_digit();
            if let Some((lf, lg)) = last {
                if lf == f && !digit {
                    x += font.kerning(lg, g) * style.size;
                }
            }
            let advance = font.advance(g);
            let cell = if digit { font.glyph('0').map_or(advance, |z| font.advance(z)) } else { advance };
            out.push((f, g, x + (cell - advance) / 2.0 * style.size));
            x += (cell + style.tracking) * style.size;
            last = Some((f, g));
        }
        (out, x)
    }

    pub fn width(&self, style: Style, text: &str) -> f32 {
        self.layout(style, text).1
    }

    /// Draws text with its baseline at `y` and returns its width.
    pub fn draw(&mut self, canvas: &mut Canvas, style: Style, x: f32, y: f32, color: Color, text: &str) -> f32 {
        let (glyphs, width) = self.layout(style, text);
        for (f, g, dx) in glyphs {
            let quarter = ((x + dx) * 4.0).round();
            let (px, sub) = ((quarter / 4.0).floor(), quarter.rem_euclid(4.0));
            let key = (f, g, (style.size * 16.0) as u32, sub as u8);
            let mask = self.cache.entry(key).or_insert_with(|| {
                let mut lines = Vec::new();
                if let Some(font) = &self.fonts[f] {
                    let k = style.size / font.units;
                    let _ = font.outline(g, [k, 0.0, 0.0, -k, sub / 4.0, 0.0], 0, &mut lines);
                }
                Mask::fill(&lines)
            });
            canvas.mask(mask, px as i32, y.round() as i32, color);
        }
        width
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_fonts_cover_the_interface() {
        let fonts = Fonts::new(None);
        for f in &fonts.fonts[..3] {
            let f = f.as_ref().unwrap();
            for c in (' '..='~').chain("’…·".chars()) {
                assert!(f.glyph(c).is_some(), "{c:?}");
                if c != ' ' {
                    let mut out = Vec::new();
                    f.outline(f.glyph(c).unwrap(), [1.0, 0.0, 0.0, 1.0, 0.0, 0.0], 0, &mut out).unwrap();
                    assert!(!out.is_empty());
                }
            }
        }
        let f = fonts.fonts[0].as_ref().unwrap();
        assert!(f.kerning(f.glyph('A').unwrap(), f.glyph('V').unwrap()) < 0.0);
    }
}
