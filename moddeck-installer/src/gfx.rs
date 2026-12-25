//! Software renderer: anti-aliased shapes and glyph masks on an opaque 32-bit canvas.

/// 0xRRGGBBAA, the same order as in the site's CSS.
#[derive(Clone, Copy)]
pub struct Color(pub u32);

impl Color {
    fn rgb(self) -> u32 {
        self.0 >> 8
    }
    fn alpha(self) -> f32 {
        (self.0 & 255) as f32 / 255.0
    }
    pub fn fade(self, k: f32) -> Color {
        Color(self.0 & !255 | (self.alpha() * k.clamp(0.0, 1.0) * 255.0).round() as u32)
    }
    pub fn mix(self, to: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let at = |shift: u32| {
            let (a, b) = ((self.0 >> shift & 255) as f32, (to.0 >> shift & 255) as f32);
            ((a + (b - a) * t).round() as u32) << shift
        };
        Color(at(24) | at(16) | at(8) | at(0))
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }
    pub fn contains(self, x: f32, y: f32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    pub fn grow(self, d: f32) -> Rect {
        Rect::new(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d)
    }
    /// Signed distance to this rectangle with corners of radius `r`.
    fn distance(self, r: f32, px: f32, py: f32) -> f32 {
        let qx = (px - self.x - self.w / 2.0).abs() - self.w / 2.0 + r;
        let qy = (py - self.y - self.h / 2.0).abs() - self.h / 2.0 + r;
        (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r
    }
}

/// An 8-bit coverage mask positioned relative to its origin.
pub struct Mask {
    pub x: i32,
    pub y: i32,
    pub w: usize,
    pub h: usize,
    pub data: Vec<u8>,
}

impl Mask {
    /// Fills closed polygons (in pixels) with exact area coverage.
    pub fn fill(polygons: &[Vec<(f32, f32)>]) -> Mask {
        let points = || polygons.iter().flatten();
        let x0 = points().fold(f32::MAX, |m, p| m.min(p.0)).floor();
        let y0 = points().fold(f32::MAX, |m, p| m.min(p.1)).floor();
        let x1 = points().fold(f32::MIN, |m, p| m.max(p.0)).ceil();
        let y1 = points().fold(f32::MIN, |m, p| m.max(p.1)).ceil();
        if x1 <= x0 || y1 <= y0 {
            return Mask { x: 0, y: 0, w: 0, h: 0, data: Vec::new() };
        }
        let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
        let stride = w + 2;
        let mut acc = vec![0f32; stride * h];
        for polygon in polygons {
            for (i, &a) in polygon.iter().enumerate() {
                let b = polygon[(i + 1) % polygon.len()];
                edge(&mut acc, stride, h, (a.0 - x0, a.1 - y0), (b.0 - x0, b.1 - y0));
            }
        }
        let mut data = Vec::with_capacity(w * h);
        for row in acc.chunks(stride) {
            let mut sum = 0.0;
            data.extend(row[..w].iter().map(|v| {
                sum += v;
                (f32::abs(sum).min(1.0) * 255.0 + 0.5) as u8
            }));
        }
        Mask { x: x0 as i32, y: y0 as i32, w, h, data }
    }
}

/// Adds the signed area to the right of one edge, spread over the pixels it crosses.
fn edge(acc: &mut [f32], stride: usize, h: usize, a: (f32, f32), b: (f32, f32)) {
    if a.1 == b.1 {
        return;
    }
    let (dir, top, bottom) = if a.1 < b.1 { (1.0, a, b) } else { (-1.0, b, a) };
    let slope = (bottom.0 - top.0) / (bottom.1 - top.1);
    let mut x = top.0;
    for y in top.1 as usize..h.min(bottom.1.ceil() as usize) {
        let row = y * stride;
        let dy = (y as f32 + 1.0).min(bottom.1) - (y as f32).max(top.1);
        let next = x + slope * dy;
        let d = dy * dir;
        let (l, r) = if x < next { (x, next) } else { (next, x) };
        let first = l.floor();
        let i = first as usize;
        let last = r.ceil();
        if last <= first + 1.0 {
            let mid = 0.5 * (x + next) - first;
            acc[row + i] += d * (1.0 - mid);
            acc[row + i + 1] += d * mid;
        } else {
            let s = 1.0 / (r - l);
            let lf = l - first;
            let a0 = 0.5 * s * (1.0 - lf) * (1.0 - lf);
            let rf = r - last + 1.0;
            let am = 0.5 * s * rf * rf;
            let n = last as usize;
            acc[row + i] += d * a0;
            if n == i + 2 {
                acc[row + i + 1] += d * (1.0 - a0 - am);
            } else {
                let a1 = s * (1.5 - lf);
                acc[row + i + 1] += d * (a1 - a0);
                for k in i + 2..n - 1 {
                    acc[row + k] += d * s;
                }
                let a2 = a1 + (n - i - 3) as f32 * s;
                acc[row + n - 1] += d * (1.0 - a2 - am);
            }
            acc[row + n] += d * am;
        }
        x = next;
    }
}

pub struct Canvas {
    pub w: usize,
    pub h: usize,
    /// 0xFFRRGGBB, which is BGRA in memory: what GDI expects.
    pub px: Vec<u32>,
    /// Multiplies the opacity of everything drawn. Used for screen transitions.
    pub alpha: f32,
    clip: (usize, usize, usize, usize),
}

#[inline]
fn blend(dst: &mut u32, rgb: u32, a: u32) {
    if a == 0 {
        return;
    }
    // Two channels at a time; a is 0..=256.
    let inv = 256 - a;
    let rb = ((rgb & 0xff00ff) * a + (*dst & 0xff00ff) * inv + 0x800080) >> 8 & 0xff00ff;
    let g = ((rgb & 0x00ff00) * a + (*dst & 0x00ff00) * inv + 0x008000) >> 8 & 0x00ff00;
    *dst = 0xff000000 | rb | g;
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Canvas {
        Canvas { w, h, px: vec![0xff000000; w * h], alpha: 1.0, clip: (0, 0, w, h) }
    }

    fn empty(w: usize, h: usize) -> Canvas {
        Canvas { w, h, px: Vec::new(), alpha: 1.0, clip: (0, 0, w, h) }
    }

    pub fn clip(&mut self, r: Option<Rect>) {
        let r = r.unwrap_or(Rect::new(0.0, 0.0, self.w as f32, self.h as f32));
        self.clip = (0, 0, self.w, self.h);
        self.clip = self.bounds(r);
    }

    /// The pixels of `r` that may be painted: x0, y0, x1, y1.
    fn bounds(&self, r: Rect) -> (usize, usize, usize, usize) {
        let (x0, y0, x1, y1) = self.clip;
        (
            (r.x.floor().max(0.0) as usize).clamp(x0, x1),
            (r.y.floor().max(0.0) as usize).clamp(y0, y1),
            ((r.x + r.w).ceil().max(0.0) as usize).clamp(x0, x1),
            ((r.y + r.h).ceil().max(0.0) as usize).clamp(y0, y1),
        )
    }

    fn shade(&mut self, area: Rect, color: Color, coverage: impl Fn(f32, f32) -> f32) {
        let (x0, y0, x1, y1) = self.bounds(area);
        let k = color.alpha() * self.alpha * 256.0;
        if k <= 0.0 {
            return;
        }
        for y in y0..y1 {
            for x in x0..x1 {
                let c = coverage(x as f32 + 0.5, y as f32 + 0.5);
                blend(&mut self.px[y * self.w + x], color.rgb(), (c * k + 0.5) as u32);
            }
        }
    }

    pub fn rounded(&mut self, r: Rect, radius: f32, color: Color) {
        self.shade(r, color, |x, y| (0.5 - r.distance(radius, x, y)).clamp(0.0, 1.0));
    }

    /// An outline of the given width drawn just inside the rectangle.
    pub fn outline(&mut self, r: Rect, radius: f32, width: f32, color: Color) {
        self.shade(r, color, |x, y| {
            let d = r.distance(radius, x, y);
            (0.5 - d).clamp(0.0, 1.0) * (d + width + 0.5).clamp(0.0, 1.0)
        });
    }

    /// A soft shadow or glow, like CSS box-shadow.
    pub fn glow(&mut self, r: Rect, radius: f32, blur: f32, color: Color) {
        self.shade(r.grow(blur), color, |x, y| {
            let t = (0.5 - r.distance(radius, x, y) / (2.0 * blur)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        });
    }

    /// The same glow for something big, as a mask for this canvas.
    pub fn glow_mask(&self, r: Rect, radius: f32, blur: f32) -> Mask {
        Canvas::soft(self.w, self.h, r.grow(blur), |x, y| {
            let t = (0.5 - r.distance(radius, x, y) / (2.0 * blur)).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        })
    }

    /// radial-gradient(closest-side, white, transparent), rotated by `angle` radians.
    pub fn halo_mask(&self, cx: f32, cy: f32, rx: f32, ry: f32, angle: f32) -> Mask {
        let (sin, cos) = angle.sin_cos();
        let reach = rx.max(ry);
        Canvas::soft(self.w, self.h, Rect::new(cx - reach, cy - reach, 2.0 * reach, 2.0 * reach), |x, y| {
            let (x, y) = (x - cx, y - cy);
            let (u, v) = ((x * cos + y * sin) / rx, (y * cos - x * sin) / ry);
            // Ordered noise hides the banding of a faint gradient on near-black.
            let noise = ((x * 0.7548 + y * 0.5698).fract().abs() - 0.5) * 0.02;
            let t = 1.0 - (u * u + v * v).sqrt();
            if t <= 0.0 { 0.0 } else { (t + noise).max(0.0) }
        })
    }

    pub fn mask(&mut self, m: &Mask, x: i32, y: i32, color: Color) {
        let (x, y) = (x + m.x, y + m.y);
        let (x0, y0, x1, y1) = self.clip;
        let k = (color.alpha() * self.alpha * 256.0) as u32;
        for row in 0..m.h as i32 {
            let py = y + row;
            if py < y0 as i32 || py >= y1 as i32 {
                continue;
            }
            for col in 0..m.w as i32 {
                let px = x + col;
                if px < x0 as i32 || px >= x1 as i32 {
                    continue;
                }
                let c = m.data[row as usize * m.w + col as usize] as u32;
                blend(&mut self.px[py as usize * self.w + px as usize], color.rgb(), (c * k + 127) / 255);
            }
        }
    }

    /// Strokes polylines with round caps and joins.
    pub fn stroke(&mut self, lines: &[&[(f32, f32)]], x: f32, y: f32, scale: f32, width: f32, color: Color) {
        let at = |p: (f32, f32)| (x + p.0 * scale, y + p.1 * scale);
        let area = Rect::new(x, y, 24.0 * scale, 24.0 * scale).grow(width);
        self.shade(area, color, |px, py| {
            let mut best = f32::MAX;
            for pair in lines.iter().flat_map(|l| l.windows(2)) {
                let (a, b) = (at(pair[0]), at(pair[1]));
                let (dx, dy) = (b.0 - a.0, b.1 - a.1);
                let len = (dx * dx + dy * dy).max(1e-6);
                let t = (((px - a.0) * dx + (py - a.1) * dy) / len).clamp(0.0, 1.0);
                best = best.min((px - a.0 - t * dx).powi(2) + (py - a.1 - t * dy).powi(2));
            }
            (width / 2.0 + 0.5 - best.sqrt()).clamp(0.0, 1.0)
        });
    }

    /// A large soft shape as a mask, so it is computed once and not on every frame.
    fn soft(w: usize, h: usize, area: Rect, coverage: impl Fn(f32, f32) -> f32) -> Mask {
        let (x0, y0, x1, y1) = Canvas::empty(w, h).bounds(area);
        let mut data = Vec::with_capacity((x1 - x0) * (y1 - y0));
        for y in y0..y1 {
            data.extend((x0..x1).map(|x| (coverage(x as f32 + 0.5, y as f32 + 0.5) * 255.0 + 0.5) as u8));
        }
        Mask { x: x0 as i32, y: y0 as i32, w: x1 - x0, h: y1 - y0, data }
    }

    /// Copies an image of exactly the rectangle's size, with rounded corners.
    pub fn image(&mut self, src: &[u32], x: usize, y: usize, w: usize, h: usize, radius: f32, opacity: f32) {
        let r = Rect::new(x as f32, y as f32, w as f32, h as f32);
        let a = (opacity * self.alpha * 256.0) as u32;
        let corner = radius.ceil() as usize;
        for row in 0..h.min(self.h.saturating_sub(y)) {
            let from = &src[row * w..(row + 1) * w];
            let to = &mut self.px[(y + row) * self.w + x..][..w];
            let edge = if row < corner || row + corner >= h { corner } else { 0 };
            for i in (0..edge).chain(w - edge..w) {
                let d = r.distance(radius, (x + i) as f32 + 0.5, (y + row) as f32 + 0.5);
                blend(&mut to[i], from[i] & 0xffffff, (a as f32 * (0.5 - d).clamp(0.0, 1.0)) as u32);
            }
            if a >= 256 {
                to[edge..w - edge].copy_from_slice(&from[edge..w - edge]);
            } else {
                for i in edge..w - edge {
                    blend(&mut to[i], from[i] & 0xffffff, a);
                }
            }
        }
    }
}

/// Which source pixels make up each destination pixel, along one axis.
struct Axis(Vec<(usize, Vec<u32>)>);

impl Axis {
    fn new(from: usize, to: usize) -> Axis {
        let step = from as f32 / to as f32;
        Axis(
            (0..to)
                .map(|i| {
                    // Area average when shrinking, linear interpolation when enlarging.
                    let half = step.max(1.0) / 2.0;
                    let center = (i as f32 + 0.5) * step;
                    let first = (center - half).max(0.0);
                    let last = (center + half).min(from as f32);
                    let start = first as usize;
                    let end = (last.ceil() as usize).clamp(start + 1, from);
                    let part = |k: usize| last.min(k as f32 + 1.0) - first.max(k as f32);
                    let total: f32 = (start..end).map(part).sum();
                    let mut weights: Vec<u32> = (start..end).map(|k| (part(k) / total * 256.0).round() as u32).collect();
                    let sum: u32 = weights.iter().sum();
                    weights[0] = weights[0] + 256 - sum;
                    (start, weights)
                })
                .collect(),
        )
    }
    /// Destination pixels that depend on source pixels a..b.
    fn touched(&self, a: usize, b: usize) -> std::ops::Range<usize> {
        let start = self.0.partition_point(|(s, w)| s + w.len() <= a);
        start..self.0.partition_point(|(s, _)| *s < b).max(start)
    }
}

/// Resamples an image, or just the part of it that changed.
pub struct Scaler {
    from: (usize, usize),
    x: Axis,
    y: Axis,
    rows: Vec<u32>,
}

impl Scaler {
    pub fn new(from: (usize, usize), to: (usize, usize)) -> Scaler {
        Scaler { from, x: Axis::new(from.0, to.0), y: Axis::new(from.1, to.1), rows: vec![0; to.0 * from.1] }
    }

    pub fn update(&mut self, src: &[u32], dst: &mut [u32], (x, y, w, h): (usize, usize, usize, usize)) {
        let sum = |weights: &[u32], at: &dyn Fn(usize) -> u32| {
            let (mut rb, mut g) = (0x800080u32, 0x8000u32);
            for (k, m) in weights.iter().enumerate() {
                let p = at(k);
                rb += (p & 0xff00ff) * m;
                g += (p & 0xff00) * m;
            }
            0xff000000 | rb >> 8 & 0xff00ff | g >> 8 & 0xff00
        };
        let width = self.x.0.len();
        let cols = self.x.touched(x, x + w);
        for row in y..y + h {
            let line = &src[row * self.from.0..][..self.from.0];
            for i in cols.clone() {
                let (start, weights) = &self.x.0[i];
                self.rows[row * width + i] = sum(weights, &|k| line[start + k]);
            }
        }
        for j in self.y.touched(y, y + h) {
            let (start, weights) = &self.y.0[j];
            for i in cols.clone() {
                dst[j * width + i] = sum(weights, &|k| self.rows[(start + k) * width + i]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_has_exact_coverage() {
        let m = Mask::fill(&[vec![(0.5, 0.0), (3.0, 0.0), (3.0, 2.0), (0.5, 2.0)]]);
        assert_eq!((m.w, m.h), (3, 2));
        assert_eq!(&m.data[..3], &[128, 255, 255]);
    }

    #[test]
    fn scaling_keeps_flat_color_and_partial_updates_match() {
        for to in [(904, 468), (1808, 936), (1356, 702), (1130, 585)] {
            let mut s = Scaler::new((1356, 702), to);
            let mut src = vec![0xff123456; 1356 * 702];
            let mut out = vec![0; to.0 * to.1];
            s.update(&src, &mut out, (0, 0, 1356, 702));
            assert!(out.iter().all(|&p| p == 0xff123456));
            for y in 48..96 {
                src[y * 1356 + 160..y * 1356 + 208].fill(0xfffedcba);
            }
            s.update(&src, &mut out, (160, 48, 48, 48));
            let mut full = vec![0; to.0 * to.1];
            Scaler::new((1356, 702), to).update(&src, &mut full, (0, 0, 1356, 702));
            assert!(out == full);
        }
    }
}
