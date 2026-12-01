//! Color math for recoloring themes.

/// An 8-bit RGB color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub const MAGENTA: Rgb = Rgb(255, 0, 255);

    pub fn to_hsl(self) -> Hsl {
        let r = self.0 as f32 / 255.0;
        let g = self.1 as f32 / 255.0;
        let b = self.2 as f32 / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let l = (max + min) / 2.0;
        let d = max - min;
        if d < 1e-6 {
            return Hsl { h: 0.0, s: 0.0, l };
        }
        let s = if l > 0.5 {
            d / (2.0 - max - min)
        } else {
            d / (max + min)
        };
        let h = if max == r {
            ((g - b) / d).rem_euclid(6.0)
        } else if max == g {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        } * 60.0;
        Hsl { h, s, l }
    }

    /// Difference between the strongest and weakest channel, 0..1.
    pub fn chroma(self) -> f32 {
        let max = self.0.max(self.1).max(self.2);
        let min = self.0.min(self.1).min(self.2);
        (max - min) as f32 / 255.0
    }

    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    /// Parses `#rrggbb` or `rrggbb`.
    pub fn parse_hex(s: &str) -> Option<Rgb> {
        let s = s.trim().trim_start_matches('#');
        if s.len() != 6 {
            return None;
        }
        let v = u32::from_str_radix(s, 16).ok()?;
        Some(Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
    }
}

/// Hue in degrees [0, 360), saturation and lightness in [0, 1].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hsl {
    pub h: f32,
    pub s: f32,
    pub l: f32,
}

impl Hsl {
    pub fn to_rgb(self) -> Rgb {
        let Hsl { h, s, l } = self;
        let s = s.clamp(0.0, 1.0);
        let l = l.clamp(0.0, 1.0);
        let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
        let hp = h.rem_euclid(360.0) / 60.0;
        let x = c * (1.0 - (hp.rem_euclid(2.0) - 1.0).abs());
        let (r1, g1, b1) = match hp as u32 {
            0 => (c, x, 0.0),
            1 => (x, c, 0.0),
            2 => (0.0, c, x),
            3 => (0.0, x, c),
            4 => (x, 0.0, c),
            _ => (c, 0.0, x),
        };
        let m = l - c / 2.0;
        let to8 = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
        Rgb(to8(r1), to8(g1), to8(b1))
    }
}

/// A recolor operation applied to every chromatic color of a scheme.
#[derive(Clone, Debug, PartialEq)]
pub struct Adjust {
    /// Degrees added to the hue.
    pub hue_shift: f32,
    /// Saturation multiplier (1.0 = unchanged).
    pub saturation: f32,
    /// Lightness offset in [-1, 1] (0.0 = unchanged).
    pub lightness: f32,
    /// Colors whose chroma (max - min channel, 0..1) is below this stay
    /// untouched: greys, white, black and the beige of dialog faces.
    pub min_chroma: f32,
    /// Only recolor hues around this one (degrees). `None` recolors all hues.
    pub focus_hue: Option<f32>,
    /// Half-width of the fully affected hue band around `focus_hue`.
    pub focus_width: f32,
    /// Width of the soft edge outside the band.
    pub focus_feather: f32,
}

impl Default for Adjust {
    fn default() -> Self {
        Adjust {
            hue_shift: 0.0,
            saturation: 1.0,
            lightness: 0.0,
            min_chroma: 0.13,
            focus_hue: None,
            focus_width: 40.0,
            focus_feather: 20.0,
        }
    }
}

impl Adjust {
    pub fn hue(shift: f32) -> Self {
        Adjust {
            hue_shift: shift,
            ..Default::default()
        }
    }

    pub fn is_identity(&self) -> bool {
        self.hue_shift.rem_euclid(360.0) == 0.0 && self.saturation == 1.0 && self.lightness == 0.0
    }

    /// Restricts the operation to hues near `hue` (e.g. only the blues of a
    /// theme, leaving a green start button alone).
    pub fn focused(mut self, hue: f32) -> Self {
        self.focus_hue = Some(hue);
        self
    }

    /// How strongly a color is affected, 0..1.
    pub fn weight(&self, c: Rgb) -> f32 {
        let chroma = c.chroma();
        let lo = self.min_chroma * 0.65;
        let chroma_w = if chroma <= lo {
            0.0
        } else if chroma >= self.min_chroma {
            1.0
        } else {
            smoothstep((chroma - lo) / (self.min_chroma - lo))
        };
        if chroma_w == 0.0 {
            return 0.0;
        }
        let hue_w = match self.focus_hue {
            None => 1.0,
            Some(f) => {
                let d = hue_delta(f, c.to_hsl().h).abs();
                if d <= self.focus_width {
                    1.0
                } else if d >= self.focus_width + self.focus_feather {
                    0.0
                } else {
                    smoothstep(1.0 - (d - self.focus_width) / self.focus_feather)
                }
            }
        };
        chroma_w * hue_w
    }

    pub fn apply(&self, c: Rgb) -> Rgb {
        let w = self.weight(c);
        if w == 0.0 {
            return c;
        }
        let hsl = c.to_hsl();
        Hsl {
            h: hsl.h + self.hue_shift * w,
            s: hsl.s * (1.0 + (self.saturation - 1.0) * w),
            l: hsl.l + self.lightness * w,
        }
        .to_rgb()
    }
}

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Circular mean of hues, weighted by saturation, over colors that are
/// chromatic enough. Returns `None` for a grey-only set.
pub fn dominant_hue<I: IntoIterator<Item = Rgb>>(colors: I) -> Option<f32> {
    // Mode, not mean: a few strong accents (green start button, red close
    // button) must not drag the scheme's main hue. Find the densest 10° bin
    // (smoothed over its neighbours), then average the hues within ±25° of it.
    let samples: Vec<(f32, f32)> = colors
        .into_iter()
        .filter_map(|c| {
            let hsl = c.to_hsl();
            (c.chroma() >= 0.15 && hsl.l >= 0.08 && hsl.l <= 0.95).then_some((hsl.h, hsl.s))
        })
        .collect();
    if samples.is_empty() {
        return None;
    }
    let mut bins = [0.0f32; 36];
    for &(h, w) in &samples {
        bins[(h / 10.0) as usize % 36] += w;
    }
    let peak = (0..36)
        .max_by(|&a, &b| {
            let s = |i: usize| bins[(i + 35) % 36] + 2.0 * bins[i] + bins[(i + 1) % 36];
            s(a).total_cmp(&s(b))
        })
        .unwrap();
    let center = peak as f32 * 10.0 + 5.0;
    let (mut x, mut y) = (0.0f64, 0.0f64);
    for &(h, w) in &samples {
        if hue_delta(center, h).abs() <= 25.0 {
            let rad = (h as f64).to_radians();
            x += rad.cos() * w as f64;
            y += rad.sin() * w as f64;
        }
    }
    Some((y.atan2(x).to_degrees() as f32).rem_euclid(360.0))
}

/// Smallest signed angle that turns `from` into `to`.
pub fn hue_delta(from: f32, to: f32) -> f32 {
    let d = (to - from).rem_euclid(360.0);
    if d > 180.0 {
        d - 360.0
    } else {
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsl_roundtrip_is_stable() {
        for c in [
            Rgb(0, 84, 227),
            Rgb(255, 255, 255),
            Rgb(12, 200, 99),
            Rgb(255, 0, 255),
            Rgb(1, 2, 3),
        ] {
            let back = c.to_hsl().to_rgb();
            let diff = |a: u8, b: u8| (a as i16 - b as i16).abs();
            assert!(
                diff(c.0, back.0) <= 1 && diff(c.1, back.1) <= 1 && diff(c.2, back.2) <= 1,
                "{c:?} -> {back:?}"
            );
        }
    }

    #[test]
    fn hue_shift_turns_blue_violet() {
        let blue = Rgb(0, 84, 227);
        let violet = Adjust::hue(55.0).apply(blue);
        let h = violet.to_hsl().h;
        assert!((h - 273.0).abs() < 3.0, "hue {h}");
    }

    #[test]
    fn greys_are_untouched() {
        let a = Adjust::hue(120.0);
        assert_eq!(a.apply(Rgb(236, 233, 216)), Rgb(236, 233, 216));
        assert_eq!(a.apply(Rgb(0, 0, 0)), Rgb(0, 0, 0));
    }

    #[test]
    fn dominant_hue_of_blues() {
        let h = dominant_hue([Rgb(0, 84, 227), Rgb(61, 149, 255), Rgb(128, 128, 128)]).unwrap();
        assert!((h - 215.0).abs() < 6.0, "hue {h}");
        assert!(dominant_hue([Rgb(10, 10, 10)]).is_none());
    }

    #[test]
    fn focus_leaves_other_hues_alone() {
        let a = Adjust::hue(60.0).focused(215.0);
        let green = Rgb(40, 180, 40);
        let red = Rgb(200, 40, 30);
        assert_eq!(a.apply(green), green);
        assert_eq!(a.apply(red), red);
        let blue = a.apply(Rgb(0, 84, 227));
        assert!((blue.to_hsl().h - 278.0).abs() < 4.0);
    }

    #[test]
    fn hue_delta_takes_short_way() {
        assert_eq!(hue_delta(350.0, 10.0), 20.0);
        assert_eq!(hue_delta(10.0, 350.0), -20.0);
        assert_eq!(hue_delta(215.0, 275.0), 60.0);
    }

    #[test]
    fn hex_parse() {
        assert_eq!(Rgb::parse_hex("#7b2fbe"), Some(Rgb(0x7b, 0x2f, 0xbe)));
        assert_eq!(Rgb(0x7b, 0x2f, 0xbe).hex(), "#7b2fbe");
        assert_eq!(Rgb::parse_hex("zz"), None);
    }
}
