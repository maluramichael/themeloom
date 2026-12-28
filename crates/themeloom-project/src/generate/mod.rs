//! Draws a complete style from a few parameters, without a base style.
//!
//! [`Look`] goes in, a [`Project`] comes out. The same look always gives the
//! same bytes. `color` derives the palette and keeps text readable, `paint`
//! draws, `sheet` holds what all parts share; `window`, `controls`, `taskbar`
//! and `menu` write one group of parts each, bitmaps and INI together.
//! `explorer` draws the Explorer bar, with rules written by `uifile`.

mod color;
mod controls;
mod explorer;
mod ini;
mod menu;
mod paint;
mod sheet;
mod taskbar;
mod uifile;
mod window;

use std::collections::BTreeMap;

use themeloom_core::color::Rgb;
use themeloom_core::pe::{ResourceSet, LANG_EN_US};
use themeloom_core::{IniDoc, VisualStyle};

use crate::manifest::{IniFile, Manifest, Scheme, DEFAULT_MIN_DEPTH, FORMAT};
use crate::{crlf, finish_style, Project};
use color::Palette;
use ini::Ini;
use sheet::{Sheet, Size, SIZES};

/// Largest radius of window corners, in pixels.
pub const MAX_RADIUS: f32 = 12.0;

/// Id of the only color scheme, the one XP uses by default.
const SCHEME: &str = "NormalColor";

/// What a generated style looks like.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub color: Rgb,
    /// Shine of the surfaces, 0 (flat) to 1 (glass).
    pub gloss: f32,
    /// Corner radius of windows in pixels, 0 to [`MAX_RADIUS`]. Smaller parts
    /// follow as far as their size allows.
    pub radius: f32,
    /// Light around what is active or under the mouse, 0 to 1.
    pub glow: f32,
    /// Light text on dark windows.
    pub dark: bool,
}

impl Look {
    pub const PRESETS: [&'static str; 3] = ["glass", "flat", "neon"];

    /// A ready-made look by its name in [`Look::PRESETS`].
    pub fn preset(name: &str) -> Option<Look> {
        let (color, gloss, radius, glow, dark) = match name {
            "glass" => (Rgb(38, 112, 214), 0.85, 8.0, 0.35, false),
            "flat" => (Rgb(62, 142, 120), 0.0, 0.0, 0.0, false),
            "neon" => (Rgb(190, 60, 255), 0.4, 12.0, 1.0, true),
            _ => return None,
        };
        Some(Look {
            color,
            gloss,
            radius,
            glow,
            dark,
        })
    }

    fn check(&self) -> Result<(), String> {
        for (name, value, max) in [
            ("gloss", self.gloss, 1.0),
            ("radius", self.radius, MAX_RADIUS),
            ("glow", self.glow, 1.0),
        ] {
            // Also false for NaN.
            if !(0.0..=max).contains(&value) {
                return Err(format!("{name} has to be between 0 and {max}, not {value}"));
            }
        }
        Ok(())
    }
}

impl Project {
    /// Draws a new style called `name`, with its Explorer bar.
    pub fn generate(name: &str, look: &Look) -> Result<Project, String> {
        look.check()?;
        let name = name.trim();
        if name.is_empty() || name.contains([';', '\n', '\r', '\0']) {
            return Err(format!("{name:?} does not work as a name"));
        }
        let mut style = VisualStyle {
            resources: ResourceSet::new(),
            was_signed: false,
        };
        let palette = Palette::new(look);
        // Sorted by name, the order in which a project folder is read.
        let mut inis = BTreeMap::from([("THEMES_INI".to_string(), themes_ini(name))]);
        let mut bitmaps = BTreeMap::new();
        for size in &SIZES {
            let mut s = Sheet {
                p: palette,
                size,
                ini: Ini::default(),
                bitmaps: &mut bitmaps,
            };
            general(&mut s);
            window::write(&mut s);
            controls::write(&mut s);
            taskbar::write(&mut s);
            menu::write(&mut s);
            inis.insert(resource(size), s.ini.to_text());
        }
        for (name, text) in &inis {
            style.set_ini(name, &IniDoc::parse(&crlf(text)));
        }
        for (name, dib) in &bitmaps {
            style.set_bitmap(name, dib);
        }
        let style = finish_style(style, &manifest(name))?;
        let mut project = Project::new(style);
        let shell = explorer::draw(&palette);
        project.shell.insert(SCHEME.into(), shell);
        Ok(project)
    }
}

fn resource(size: &Size) -> String {
    format!("{}_INI", size.file.to_uppercase())
}

/// Colors, metrics and fonts of the whole system.
fn general(s: &mut Sheet) {
    let p = s.p;
    let size = s.size;
    let light = if p.dark {
        color::mix(p.face, color::WHITE, 0.12)
    } else {
        color::WHITE
    };
    let shadow = color::mix(p.face, color::BLACK, 0.35);
    let dark = color::mix(p.face, color::BLACK, 0.65);
    s.ini
        .section("Globals")
        .color("EdgeLightColor", p.face)
        .color("EdgeHighlightColor", light)
        .color("EdgeShadowColor", shadow)
        .color("EdgeDkShadowColor", dark)
        .color("EdgeFillColor", p.face)
        .color("FillColorHint", p.face)
        .color("BorderColorHint", p.line)
        .color("AccentColorHint", p.light)
        .text(p.text);
    let desktop = color::mix(p.accent, color::BLACK, if p.dark { 0.75 } else { 0.35 });
    // Plain areas behind the caption text, without a ramp that gives way.
    let caption = color::legible(p.caption, p.caption_text);
    let caption_off = color::legible(p.caption_off, p.caption_off_text);
    let caption_end = color::legible(color::mix(caption, p.light, 0.5), p.caption_text);
    let font = format!("Tahoma, {}", size.font);
    s.ini
        .section("SysMetrics")
        .color("Scrollbar", color::mix(p.face, p.lift(), 0.06))
        .color("Background", desktop)
        .color("ActiveCaption", caption)
        .color("InactiveCaption", caption_off)
        .color("GradientActiveCaption", caption_end)
        .color("GradientInactiveCaption", caption_off)
        .color("CaptionText", p.caption_text)
        .color("InactiveCaptionText", p.caption_off_text)
        .color("Menu", p.window)
        .color("MenuBar", p.face)
        .color("MenuText", p.text)
        .color("MenuHilight", p.highlight)
        .color("Window", p.window)
        .color("WindowFrame", p.line)
        .color("WindowText", p.text)
        .color("ActiveBorder", p.face)
        .color("InactiveBorder", p.face)
        .color("AppWorkspace", shadow)
        .color("Highlight", p.highlight)
        .color("HighlightText", p.highlight_text)
        .color("HotTracking", p.mark(p.window, sheet::State::Normal))
        .color("BtnFace", p.face)
        .color("BtnShadow", shadow)
        .color("BtnHighlight", light)
        .color("BtnText", p.text)
        .color("GrayText", p.gray)
        .color("DkShadow3d", dark)
        .color("Light3d", p.face)
        .color("InfoBk", p.window)
        .color("InfoText", p.text)
        .set("ScrollbarWidth", size.scrollbar)
        .set("ScrollbarHeight", size.scrollbar)
        .set("CaptionBarHeight", size.caption_bar)
        .set("SMCaptionBarWidth", size.small_bar)
        .set("SMCaptionBarHeight", size.small_bar)
        .set("FlatMenus", "True")
        .set("MinColorDepth", DEFAULT_MIN_DEPTH)
        .set(
            "CaptionFont",
            format_args!("Trebuchet MS, {}, bold", size.caption_font),
        )
        .set("SmallCaptionFont", format_args!("{font}, bold"))
        .set("MenuFont", &font)
        .set("StatusFont", &font)
        .set("MsgBoxFont", &font)
        .set("IconTitleFont", &font);
}

fn themes_ini(name: &str) -> String {
    let mut ini = Ini::default();
    ini.section("documentation")
        .set("DisplayName", name)
        .set("ToolTip", name)
        .set("Description", "Generated by Themeloom");
    ini.section(&format!("ColorScheme.{SCHEME}"))
        .set("DisplayName", "Default")
        .set("ToolTip", "Default color scheme");
    for s in &SIZES {
        ini.section(&format!("Size.{}", s.id))
            .set("DisplayName", s.name)
            .set("ToolTip", s.name);
    }
    for s in &SIZES {
        ini.section(&format!("File.{}", s.file))
            .set("FileName", format_args!("{}.ini", s.file))
            .set("ColorSchemes", SCHEME)
            .set("Sizes", s.id);
    }
    ini.to_text()
}

fn manifest(name: &str) -> Manifest {
    let mut strings = BTreeMap::from([
        ("2000".to_string(), "Default color scheme".to_string()),
        ("5001".to_string(), name.to_string()),
        ("5007".to_string(), "Generated by Themeloom".to_string()),
    ]);
    for (i, s) in SIZES.iter().enumerate() {
        strings.insert((3000 + i).to_string(), s.name.to_string());
        strings.insert((4000 + i).to_string(), s.name.to_string());
    }
    Manifest {
        format: FORMAT,
        name: name.to_string(),
        version: "1.0.0.0".into(),
        language: LANG_EN_US,
        string_language: None,
        sizes: SIZES.iter().map(|s| s.id.to_string()).collect(),
        scheme: vec![Scheme {
            id: SCHEME.into(),
            name: "Default".into(),
            ini: SIZES.iter().map(resource).collect(),
        }],
        ini: SIZES
            .iter()
            .map(|s| IniFile {
                resource: resource(s),
                original: format!("{}.ini", s.file),
                min_depth: DEFAULT_MIN_DEPTH,
            })
            .collect(),
        resource: Vec::new(),
        desktop: None,
        bitmaps: BTreeMap::new(),
        strings,
    }
}
