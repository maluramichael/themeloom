//! What all parts share: one INI, the bitmaps it names and the coats of
//! controls in their states.

use std::collections::BTreeMap;

use themeloom_core::color::Rgb;
use themeloom_core::ini::image_resource_name;
use themeloom_core::Dib;

use super::color::{legible, mix, Palette, Ramp, BLACK, WHITE};
use super::ini::{Ini, Section};
use super::paint::{Coat, Format, Image, Shape, Stroke, HALO};

/// One of XP's three font sizes.
pub struct Size {
    /// Id in `SIZENAMES`.
    pub id: &'static str,
    pub name: &'static str,
    /// Section in `THEMES_INI`; with `_INI` the resource name.
    pub file: &'static str,
    /// Suffix of the bitmaps drawn for this size only.
    pub suffix: &'static str,
    pub caption_bar: i32,
    pub small_bar: i32,
    pub scrollbar: i32,
    /// Points of the interface font.
    pub font: i32,
    pub caption_font: i32,
    pub title_font: i32,
    pub start_width: i32,
}

pub const SIZES: [Size; 3] = [
    Size {
        id: "NormalSize",
        name: "Normal",
        file: "Normal",
        suffix: "",
        caption_bar: 25,
        small_bar: 17,
        scrollbar: 17,
        font: 8,
        caption_font: 10,
        title_font: 13,
        start_width: 96,
    },
    Size {
        id: "LargeFonts",
        name: "Large Fonts",
        file: "Large",
        suffix: "Large",
        caption_bar: 29,
        small_bar: 19,
        scrollbar: 19,
        font: 10,
        caption_font: 12,
        title_font: 15,
        start_width: 108,
    },
    Size {
        id: "ExtraLargeFonts",
        name: "Extra Large Fonts",
        file: "ExtraLarge",
        suffix: "ExtraLarge",
        caption_bar: 35,
        small_bar: 21,
        scrollbar: 21,
        font: 12,
        caption_font: 15,
        title_font: 17,
        start_width: 120,
    },
];

/// A bitmap of the style and how it is cut into state frames.
#[derive(Clone)]
pub struct Pic {
    path: String,
    count: i32,
    pub w: i32,
    pub h: i32,
    format: Format,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Normal,
    Hot,
    Pressed,
    Disabled,
    /// The button that Enter presses, or the control with the focus.
    Default,
    Checked,
    HotChecked,
}

use State::*;

pub const FOUR: [State; 4] = [Normal, Hot, Pressed, Disabled];
/// States of toolbar buttons.
pub const TOOL: [State; 6] = [Normal, Hot, Pressed, Disabled, Checked, HotChecked];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Up,
    Down,
    Left,
    Right,
}

/// An arrow of two strokes, centered in `w`×`h`.
pub fn chevron(side: Side, w: i32, h: i32, reach: f32) -> [Stroke; 2] {
    let (cx, cy) = (w as f32 / 2.0, h as f32 / 2.0);
    let half = reach / 2.0;
    let at = |along: f32, across: f32| match side {
        Side::Up => (cx + across, cy - along),
        Side::Down => (cx + across, cy + along),
        Side::Left => (cx - along, cy + across),
        Side::Right => (cx + along, cy + across),
    };
    let tip = at(half, 0.0);
    [(at(-half, -reach), tip), (tip, at(-half, reach))]
}

/// Two small arrows below each other around a center, for sections that open
/// and close.
pub fn double_chevron(side: Side, cx: f32, cy: f32) -> [Stroke; 4] {
    let (from, to) = match side {
        Side::Up => (-0.5, -3.5),
        _ => (-4.0, -1.0),
    };
    let v = |y: f32| {
        let tip = (cx, cy + y + to - from);
        [((cx - 3.0, cy + y), tip), (tip, (cx + 3.0, cy + y))]
    };
    let ([a, b], [c, d]) = (v(from), v(from + 4.0));
    [a, b, c, d]
}

pub struct Sheet<'a> {
    pub p: Palette,
    pub size: &'static Size,
    pub ini: Ini,
    pub bitmaps: &'a mut BTreeMap<String, Dib>,
}

impl Palette {
    /// Radius of controls up to `most`.
    pub fn round(&self, most: f32) -> f32 {
        self.radius.min(most)
    }

    /// Sizing margin that holds a rounded corner and the halo.
    pub fn corner(&self, most: i32) -> i32 {
        (self.radius.ceil() as i32 + 1).max(HALO + 1).min(most)
    }

    /// The coat of a control. `text` stays readable on it.
    pub fn coat(&self, base: Rgb, border: Rgb, state: State, text: Option<Rgb>) -> Coat {
        let hover = 0.25 + 0.5 * self.glow;
        let (base, border, halo) = match state {
            Normal => (base, border, 0.0),
            Hot => (
                mix(base, self.light, 0.12),
                mix(border, self.light, 0.7),
                hover,
            ),
            Default => (base, mix(border, self.light, 0.6), 0.15 + 0.45 * self.glow),
            Pressed => (mix(mix(base, self.accent, 0.18), BLACK, 0.06), border, 0.0),
            Checked => (mix(base, self.light, 0.16), border, 0.0),
            HotChecked => (
                mix(base, self.light, 0.24),
                mix(border, self.light, 0.7),
                hover,
            ),
            Disabled => (mix(base, self.face, 0.6), mix(border, self.face, 0.55), 0.0),
        };
        let mut ramp = match state {
            Disabled => Ramp::new(base, self.gloss * 0.3),
            _ => Ramp::new(base, self.gloss),
        };
        let sunken = matches!(state, Pressed | Checked | HotChecked);
        if sunken {
            ramp = ramp.sunken();
        }
        if let Some(text) = text {
            ramp = ramp.behind(text);
        }
        Coat {
            border: Some(border),
            shine: match (sunken || state == Disabled, self.dark) {
                (true, _) => 0.0,
                (_, true) => 0.25 * self.gloss,
                (_, false) => 0.55 * self.gloss,
            },
            halo: (halo > 0.0).then_some((self.light, halo)),
            ..Coat::new(ramp)
        }
    }

    /// Color of a check mark, arrow or icon on `ground`.
    pub fn mark(&self, ground: Rgb, state: State) -> Rgb {
        match state {
            Disabled => mix(self.gray, ground, 0.35),
            Hot | HotChecked => legible(self.light, ground),
            _ => legible(self.accent, ground),
        }
    }
}

impl Sheet<'_> {
    /// Draws a bitmap with `count` state frames, or returns the one already
    /// drawn under that name for another size.
    pub fn pic(
        &mut self,
        name: &str,
        format: Format,
        count: i32,
        (w, h): (i32, i32),
        draw: impl FnMut(i32, &mut Image),
    ) -> Pic {
        let path = format!("Loom\\{name}.bmp");
        self.bitmaps
            .entry(image_resource_name(&path))
            .or_insert_with(|| Image::frames(count, w, h, draw).to_dib(format));
        Pic {
            path,
            count,
            w,
            h,
            format,
        }
    }

    /// Bitmap name for the current font size.
    pub fn sized(&self, name: &str) -> String {
        format!("{name}{}", self.size.suffix)
    }

    fn image(&mut self, section: &str, pic: &Pic) -> &mut Section {
        let s = self.ini.section(section);
        s.set("BgType", "ImageFile")
            .set("ImageFile", &pic.path)
            .set("ImageCount", pic.count)
            .set("ImageLayout", "Vertical")
            .set(
                "Transparent",
                if pic.format == Format::Opaque {
                    "False"
                } else {
                    "True"
                },
            );
        if pic.format == Format::Keyed {
            s.color("TransparentColor", Rgb::MAGENTA);
        }
        s
    }

    /// A part whose bitmap grows between its margins (left, right, top,
    /// bottom).
    pub fn stretch(&mut self, section: &str, pic: &Pic, margins: [i32; 4]) -> &mut Section {
        debug_assert!(margins[0] + margins[1] < pic.w && margins[2] + margins[3] < pic.h);
        self.image(section, pic)
            .set("SizingType", "Stretch")
            .margins("SizingMargins", margins)
    }

    /// A part drawn at the size of its bitmap.
    pub fn true_size(&mut self, section: &str, pic: &Pic) -> &mut Section {
        self.image(section, pic).set("SizingType", "TrueSize")
    }

    /// A rounded box in several states with the same margin on all sides.
    pub fn boxes(
        &mut self,
        name: &str,
        states: &[State],
        (w, h): (i32, i32),
        radius: f32,
        coat: impl Fn(State) -> Option<Coat>,
    ) -> Pic {
        self.pic(name, Format::Alpha, states.len() as i32, (w, h), |i, f| {
            if let Some(c) = coat(states[i as usize]) {
                f.coat(&Shape::new(0, 0, w, h, radius), &c);
            }
        })
    }

    /// Arrows for the states of a button, one frame each.
    pub fn arrows(
        &mut self,
        name: &str,
        sides: &[Side],
        states: &[State],
        size: i32,
        color: impl Fn(State) -> Rgb,
    ) -> Pic {
        let count = (sides.len() * states.len()) as i32;
        let glow = self.p.glow;
        let light = self.p.light;
        self.pic(name, Format::Alpha, count, (size, size), |i, f| {
            let i = i as usize;
            let state = states[i % states.len()];
            let lines = chevron(sides[i / states.len()], size, size, size as f32 * 0.32);
            if state == Hot {
                f.strokes(&lines, 3.6, light, 0.5 * glow);
            }
            f.strokes(&lines, 1.8, color(state), 1.0);
        })
    }

    /// Text colors for states that differ from the part's own.
    pub fn state_text(&mut self, section: &str, states: &[(&str, Rgb)]) {
        for (state, c) in states {
            self.ini.section(&format!("{section}({state})")).text(*c);
        }
    }
}

impl Section {
    /// A picture centered on the background, with a frame for every state.
    pub fn glyph(&mut self, pic: &Pic) -> &mut Self {
        self.set("GlyphType", "ImageGlyph")
            .set("GlyphImageFile", &pic.path)
            .set("GlyphTransparent", "True")
    }
}

/// White over a dark color, black over a light one.
pub fn shade(p: &Palette, c: Rgb, t: f32) -> Rgb {
    mix(c, if p.dark { WHITE } else { BLACK }, t)
}
