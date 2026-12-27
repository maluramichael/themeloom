//! Colors of a generated style.
//!
//! Only basic arithmetic, no `powf`: its last bit differs between platforms,
//! and the same parameters have to give the same bytes everywhere.

use themeloom_core::color::{Hsl, Rgb};

use super::Look;

pub const WHITE: Rgb = Rgb(255, 255, 255);
pub const BLACK: Rgb = Rgb(0, 0, 0);

/// Contrast every text gets. Slightly more than the 4.5 of WCAG AA.
const READABLE: f64 = 4.6;

/// Part of a surface's height that text can cover.
const TEXT_BAND: (f32, f32) = (0.18, 0.86);

pub fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let c = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    Rgb(c(a.0, b.0), c(a.1, b.1), c(a.2, b.2))
}

/// `x^2.4` for `x` in 0.05..=1, as `x² · (x^(1/5))²`.
fn pow_2_4(x: f64) -> f64 {
    let mut root = 1.0;
    for _ in 0..12 {
        let r4 = root * root * root * root;
        root -= (r4 * root - x) / (5.0 * r4);
    }
    x * x * root * root
}

/// Relative luminance as WCAG defines it.
fn luminance(c: Rgb) -> f64 {
    let lin = |v: u8| {
        let v = v as f64 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            pow_2_4((v + 0.055) / 1.055)
        }
    };
    0.2126 * lin(c.0) + 0.7152 * lin(c.1) + 0.0722 * lin(c.2)
}

/// WCAG contrast ratio, 1 to 21.
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `c`, moved away from `text` just far enough to be readable behind it.
pub fn legible(c: Rgb, text: Rgb) -> Rgb {
    let away = if luminance(text) > 0.18 { BLACK } else { WHITE };
    (0..=32)
        .map(|i| mix(c, away, i as f32 / 32.0))
        .find(|c| contrast(*c, text) >= READABLE)
        .unwrap_or(away)
}

/// White or nearly black, whichever suits a surface of this color.
pub fn text_on(base: Rgb) -> Rgb {
    if contrast(WHITE, base) >= 3.0 {
        WHITE
    } else {
        let hsl = base.to_hsl();
        Hsl {
            s: hsl.s.min(0.4),
            l: 0.08,
            ..hsl
        }
        .to_rgb()
    }
}

/// How a surface runs from its top (0) to its bottom (1).
#[derive(Clone, Copy, Debug)]
pub struct Ramp {
    base: Rgb,
    gloss: f32,
    /// Darkest at the top and without gloss, as if pressed in.
    sunken: bool,
    text: Option<Rgb>,
}

impl Ramp {
    pub fn new(base: Rgb, gloss: f32) -> Self {
        Ramp {
            base,
            gloss,
            sunken: false,
            text: None,
        }
    }

    pub fn flat(base: Rgb) -> Self {
        Self::new(base, 0.0)
    }

    pub fn sunken(self) -> Self {
        Ramp {
            sunken: true,
            ..self
        }
    }

    /// Makes `text` readable on the surface: the whole surface gives way a
    /// little to keep its gloss, single rows do the rest.
    pub fn behind(self, text: Rgb) -> Self {
        let away = if luminance(text) > 0.18 { BLACK } else { WHITE };
        let shaded = |i: i32| Ramp {
            base: mix(self.base, away, i as f32 / 32.0),
            ..self
        };
        let fits = |r: &Ramp| {
            (0..=32)
                .map(|i| i as f32 / 32.0)
                .filter(|t| in_text_band(*t))
                .all(|t| contrast(r.raw(t), text) >= READABLE)
        };
        let ramp = (0..8).map(shaded).find(fits).unwrap_or(shaded(8));
        Ramp {
            text: Some(text),
            ..ramp
        }
    }

    fn raw(&self, t: f32) -> Rgb {
        let g = self.gloss;
        if self.sunken {
            return mix(self.base, BLACK, (0.06 + 0.16 * g) * (1.0 - t));
        }
        let body = if t < 0.5 {
            mix(self.base, WHITE, 0.12 * g * (1.0 - 2.0 * t))
        } else {
            mix(self.base, BLACK, 0.18 * g * (2.0 * t - 1.0))
        };
        if t < 0.5 {
            mix(body, WHITE, 0.36 * g * (1.0 - t))
        } else {
            body
        }
    }

    pub fn at(&self, t: f32) -> Rgb {
        let c = self.raw(t.clamp(0.0, 1.0));
        match self.text {
            Some(text) if in_text_band(t) => legible(c, text),
            _ => c,
        }
    }
}

fn in_text_band(t: f32) -> bool {
    t >= TEXT_BAND.0 && t <= TEXT_BAND.1
}

/// Every color a style uses, derived from its [`Look`].
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub gloss: f32,
    pub glow: f32,
    pub radius: f32,
    pub dark: bool,
    /// The chosen color.
    pub accent: Rgb,
    /// What shines: halos, focus, the line along the taskbar.
    pub light: Rgb,
    /// Dialogs, toolbars.
    pub face: Rgb,
    /// Edit fields, lists, menus.
    pub window: Rgb,
    pub text: Rgb,
    pub gray: Rgb,
    /// Borders of controls.
    pub line: Rgb,
    /// Separators.
    pub hairline: Rgb,
    /// Push buttons and everything built like them.
    pub control: Rgb,
    pub highlight: Rgb,
    pub highlight_text: Rgb,
    pub caption: Rgb,
    pub caption_text: Rgb,
    pub caption_off: Rgb,
    pub caption_off_text: Rgb,
    pub frame_line: Rgb,
    pub frame_line_off: Rgb,
    pub close: Rgb,
    pub bar: Rgb,
    pub bar_text: Rgb,
    pub start: Rgb,
    pub start_text: Rgb,
    /// Taskbar buttons that want attention.
    pub alert: Rgb,
}

impl Palette {
    pub fn new(look: &Look) -> Self {
        let Hsl { h, s, l } = look.color.to_hsl();
        let tone = |turn: f32, s: f32, l: f32| Hsl { h: h + turn, s, l }.to_rgb();
        let dark = look.dark;
        let pick = |on_light: Rgb, on_dark: Rgb| if dark { on_dark } else { on_light };

        let accent = look.color;
        let light = tone(0.0, s, l.max(if dark { 0.62 } else { 0.55 }));
        let face = pick(tone(0.0, s * 0.35, 0.93), tone(0.0, s * 0.35, 0.15));
        let window = pick(WHITE, tone(0.0, s * 0.4, 0.09));
        let text = pick(tone(0.0, s * 0.4, 0.09), tone(0.0, s * 0.3, 0.94));
        let caption = pick(accent, tone(0.0, s * 0.8, (l * 0.5).clamp(0.14, 0.30)));
        let caption_off = pick(tone(0.0, s * 0.3, 0.78), tone(0.0, s * 0.25, 0.19));
        let bar = pick(
            tone(0.0, s * 0.95, l * 0.88),
            tone(0.0, s * 0.6, (l * 0.3).clamp(0.09, 0.16)),
        );
        // A neighbor of the main color, so that the button stands out.
        let start = pick(
            tone(-24.0, s, l.clamp(0.28, 0.36)),
            tone(22.0, s, l.clamp(0.36, 0.52)),
        );
        let highlight = tone(0.0, s, l.clamp(0.30, 0.48));
        let highlight_text = text_on(highlight);
        Palette {
            gloss: look.gloss,
            glow: look.glow,
            radius: look.radius,
            dark,
            accent,
            light,
            face,
            window,
            text,
            gray: pick(tone(0.0, s * 0.15, 0.55), tone(0.0, s * 0.15, 0.48)),
            line: pick(tone(0.0, s * 0.5, 0.50), tone(0.0, s * 0.5, 0.42)),
            hairline: pick(tone(0.0, s * 0.35, 0.78), tone(0.0, s * 0.35, 0.28)),
            control: pick(tone(0.0, s * 0.4, 0.95), tone(0.0, s * 0.4, 0.22)),
            highlight: legible(highlight, highlight_text),
            highlight_text,
            caption,
            caption_text: text_on(caption),
            caption_off,
            caption_off_text: text_on(caption_off),
            frame_line: pick(mix(accent, BLACK, 0.42), light),
            frame_line_off: pick(tone(0.0, s * 0.25, 0.55), tone(0.0, s * 0.25, 0.36)),
            close: pick(Rgb(205, 58, 52), Rgb(150, 34, 48)),
            bar,
            bar_text: text_on(bar),
            start,
            start_text: text_on(start),
            alert: Rgb(214, 122, 20),
        }
    }

    /// Black or white, the opposite of the background.
    pub fn lift(&self) -> Rgb {
        if self.dark {
            WHITE
        } else {
            BLACK
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_matches_known_ratios() {
        assert!((contrast(WHITE, BLACK) - 21.0).abs() < 0.001);
        // #767676 is the lightest gray that passes on white.
        assert!((contrast(Rgb(0x76, 0x76, 0x76), WHITE) - 4.54).abs() < 0.01);
        assert!((contrast(Rgb(0, 0, 255), WHITE) - 8.59).abs() < 0.01);
    }

    #[test]
    fn surfaces_give_way_to_their_text() {
        for base in [Rgb(255, 210, 0), Rgb(128, 128, 128), Rgb(40, 120, 255)] {
            for gloss in [0.0, 0.5, 1.0] {
                for text in [WHITE, Rgb(12, 12, 20)] {
                    let r = Ramp::new(base, gloss).behind(text);
                    for i in 6..=27 {
                        let c = r.at(i as f32 / 32.0);
                        assert!(contrast(c, text) >= 4.5, "{base:?} {gloss} {i}: {c:?}");
                    }
                }
            }
        }
    }
}
