//! Drawing: shapes with anti-aliased edges, filled with a [`Ramp`].

use themeloom_core::color::Rgb;
use themeloom_core::Dib;

use super::color::{Ramp, WHITE};

/// Depth in pixels to which a halo reaches into a shape.
pub const HALO: i32 = 5;

/// RGBA image, straight alpha from 0 to 1, top-down.
#[derive(Clone, Debug)]
pub struct Image {
    pub w: i32,
    pub h: i32,
    px: Vec<[f32; 4]>,
}

/// How the pixels of an image are stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    /// 32 bit with alpha channel.
    Alpha,
    /// 24 bit, magenta is transparent. XP cuts windows to this shape.
    Keyed,
    /// 24 bit without transparency.
    Opaque,
}

/// Rectangle with rounded corners: top left, top right, bottom right, bottom
/// left. It may reach out of the image, which leaves that side without border.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub r: [f32; 4],
}

impl Shape {
    pub fn new(x: i32, y: i32, w: i32, h: i32, r: f32) -> Self {
        Shape {
            x: x as f32,
            y: y as f32,
            w: w as f32,
            h: h as f32,
            r: [r; 4],
        }
    }

    pub fn corners(self, r: [f32; 4]) -> Self {
        Shape { r, ..self }
    }

    /// Distance from the center of a pixel to the edge, negative outside.
    fn depth(&self, x: i32, y: i32) -> f32 {
        let px = x as f32 + 0.5 - self.x - self.w / 2.0;
        let py = y as f32 + 0.5 - self.y - self.h / 2.0;
        let r = match (px < 0.0, py < 0.0) {
            (true, true) => self.r[0],
            (false, true) => self.r[1],
            (false, false) => self.r[2],
            (true, false) => self.r[3],
        }
        .min(self.w / 2.0)
        .min(self.h / 2.0);
        let qx = px.abs() - self.w / 2.0 + r;
        let qy = py.abs() - self.h / 2.0 + r;
        let (ox, oy) = (qx.max(0.0), qy.max(0.0));
        r - (ox * ox + oy * oy).sqrt() - qx.max(qy).min(0.0)
    }
}

fn cover(depth: f32) -> f32 {
    (depth + 0.5).clamp(0.0, 1.0)
}

/// Fill, border and light of a shape.
#[derive(Clone, Copy, Debug)]
pub struct Coat {
    pub ramp: Ramp,
    pub border: Option<Rgb>,
    /// White line inside the upper border, 0 to 1.
    pub shine: f32,
    /// Light along the inside of the border and how strong it is.
    pub halo: Option<(Rgb, f32)>,
    /// The ramp runs from left to right.
    pub across: bool,
}

impl Coat {
    pub fn new(ramp: Ramp) -> Self {
        Coat {
            ramp,
            border: None,
            shine: 0.0,
            halo: None,
            across: false,
        }
    }

    pub fn border(self, c: Rgb) -> Self {
        Coat {
            border: Some(c),
            ..self
        }
    }

    pub fn across(self, across: bool) -> Self {
        Coat { across, ..self }
    }
}

/// A line from one point to another.
pub type Stroke = ((f32, f32), (f32, f32));

fn distance(p: (f32, f32), (a, b): Stroke) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len = dx * dx + dy * dy;
    let t = if len > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let (ex, ey) = (p.0 - a.0 - t * dx, p.1 - a.1 - t * dy);
    (ex * ex + ey * ey).sqrt()
}

impl Image {
    pub fn new(w: i32, h: i32) -> Self {
        Image {
            w,
            h,
            px: vec![[0.0; 4]; (w * h) as usize],
        }
    }

    /// State frames below each other.
    pub fn frames(count: i32, w: i32, h: i32, mut draw: impl FnMut(i32, &mut Image)) -> Self {
        let mut all = Image::new(w, 0);
        for i in 0..count {
            let mut f = Image::new(w, h);
            draw(i, &mut f);
            all.h += h;
            all.px.append(&mut f.px);
        }
        all
    }

    /// Lays a color over a pixel.
    pub fn dab(&mut self, x: i32, y: i32, c: Rgb, alpha: f32) {
        if x < 0 || y < 0 || x >= self.w || y >= self.h || alpha <= 0.0 {
            return;
        }
        let d = &mut self.px[(y * self.w + x) as usize];
        let alpha = alpha.min(1.0);
        let out = alpha + d[3] * (1.0 - alpha);
        for (d, s) in d.iter_mut().zip([c.0, c.1, c.2]) {
            *d += (s as f32 - *d) * (alpha / out);
        }
        d[3] = out;
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb, alpha: f32) {
        for y in y..y + h {
            for x in x..x + w {
                self.dab(x, y, c, alpha);
            }
        }
    }

    /// One pixel wide outline.
    pub fn outline(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgb, alpha: f32) {
        self.rect(x, y, w, 1, c, alpha);
        self.rect(x, y + h - 1, w, 1, c, alpha);
        self.rect(x, y + 1, 1, h - 2, c, alpha);
        self.rect(x + w - 1, y + 1, 1, h - 2, c, alpha);
    }

    /// Draws a shape. The ramp spans the part of it inside the image.
    pub fn coat(&mut self, s: &Shape, c: &Coat) {
        let (from, to) = if c.across {
            (s.x.max(0.0), (s.x + s.w).min(self.w as f32))
        } else {
            (s.y.max(0.0), (s.y + s.h).min(self.h as f32))
        };
        let span = (to - from - 1.0).max(1.0);
        for y in 0..self.h {
            for x in 0..self.w {
                let d = s.depth(x, y);
                let a = cover(d);
                if a == 0.0 {
                    continue;
                }
                let along = if c.across { x } else { y };
                let t = (along as f32 - from) / span;
                self.dab(x, y, c.ramp.at(t), a);
                if let Some((light, strength)) = c.halo {
                    let fade = 1.0 - (d - 1.0).max(0.0) / HALO as f32;
                    if fade > 0.0 {
                        self.dab(x, y, light, a * strength * fade * fade);
                    }
                }
                // Between one and two pixels deep, only along the top.
                if c.shine > 0.0 && y as f32 <= s.y + s.r[0].max(s.r[1]).max(2.0) {
                    let line = cover(d - 1.0) - cover(d - 2.0);
                    self.dab(x, y, WHITE, line * c.shine);
                }
                if let Some(b) = c.border {
                    self.dab(x, y, b, a - cover(d - 1.0));
                }
            }
        }
    }

    /// Only the border of a shape.
    pub fn ring(&mut self, s: &Shape, c: Rgb) {
        for y in 0..self.h {
            for x in 0..self.w {
                let d = s.depth(x, y);
                self.dab(x, y, c, cover(d) - cover(d - 1.0));
            }
        }
    }

    /// Covers the first `rows` rows of a shape.
    pub fn top_rows(&mut self, s: &Shape, rows: i32, c: Rgb) {
        for y in 0..rows {
            for x in 0..self.w {
                self.dab(x, y, c, cover(s.depth(x, y)));
            }
        }
    }

    /// Draws strokes of the same width as one shape.
    pub fn strokes(&mut self, lines: &[Stroke], width: f32, c: Rgb, alpha: f32) {
        for y in 0..self.h {
            for x in 0..self.w {
                let p = (x as f32 + 0.5, y as f32 + 0.5);
                let near = lines
                    .iter()
                    .map(|l| distance(p, *l))
                    .fold(f32::MAX, f32::min);
                self.dab(x, y, c, cover(width / 2.0 - near) * alpha);
            }
        }
    }

    pub fn to_dib(&self, format: Format) -> Dib {
        let mut dib = Dib::new_rgba(self.w as u32, self.h as u32);
        for (d, s) in dib.rgba.chunks_exact_mut(4).zip(&self.px) {
            let mut c = [s[0], s[1], s[2]].map(|v| v.round().clamp(0.0, 255.0) as u8);
            let mut alpha = 255;
            match format {
                Format::Alpha => alpha = (s[3] * 255.0).round() as u8,
                Format::Keyed if s[3] < 0.5 => c = [255, 0, 255],
                Format::Keyed if c == [255, 0, 255] => c = [254, 0, 254],
                _ => {}
            }
            if alpha == 0 {
                c = [0; 3];
            }
            d.copy_from_slice(&[c[0], c[1], c[2], alpha]);
        }
        dib.bpp = if format == Format::Alpha { 32 } else { 24 };
        dib
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgb = Rgb(200, 0, 0);

    fn disc(format: Format) -> Dib {
        let mut i = Image::new(9, 9);
        let coat = Coat::new(Ramp::flat(Rgb(0, 0, 200))).border(RED);
        i.coat(&Shape::new(0, 0, 9, 9, 4.5), &coat);
        i.to_dib(format)
    }

    #[test]
    fn corners_are_smooth_or_cut() {
        let d = disc(Format::Alpha);
        assert_eq!(d.pixel(0, 0)[3], 0);
        assert!((1..255).contains(&d.pixel(1, 1)[3]), "{:?}", d.pixel(1, 1));
        assert_eq!(d.pixel(4, 0), [200, 0, 0, 255], "border");
        assert_eq!(d.pixel(4, 4)[2], 200, "fill");
        let k = disc(Format::Keyed);
        assert_eq!((k.bpp, k.pixel(0, 0)), (24, [255, 0, 255, 255]));
    }

    #[test]
    fn shapes_are_symmetric() {
        let d = disc(Format::Alpha);
        for y in 0..9 {
            for x in 0..9 {
                assert_eq!(d.pixel(x, y), d.pixel(8 - x, y));
                assert_eq!(d.pixel(x, y)[3], d.pixel(x, 8 - y)[3]);
            }
        }
    }

    #[test]
    fn a_side_outside_the_image_has_no_border() {
        let mut i = Image::new(6, 6);
        let coat = Coat::new(Ramp::flat(WHITE)).border(RED);
        i.coat(&Shape::new(0, 0, 6, 20, 0.0), &coat);
        let d = i.to_dib(Format::Opaque);
        assert_eq!(d.pixel(3, 0), [200, 0, 0, 255]);
        assert_ne!(d.pixel(3, 5), [200, 0, 0, 255]);
    }
}
