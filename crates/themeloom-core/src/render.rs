//! Software renderer for XP visual style parts.
//!
//! Draws parts the way `uxtheme` does for `BgType = ImageFile`: state frames
//! from `ImageCount`/`ImageLayout`, nine-grid scaling with `SizingMargins`
//! (stretch, tile or true size), `BorderOnly`, `Transparent` with a key
//! color, 32bpp alpha, and image glyphs. Text is not rasterized here: the
//! scene lists text items with font, color and shadow, and the frontend draws
//! them on top (the XP fonts cannot be shipped).
//!
//! Every drawn part also becomes a [`Region`], so a click on the preview can
//! select the INI section behind it.

mod explorer;

pub use explorer::{render_explorer_bar, ExplorerLabels};

use std::collections::{BTreeMap, HashMap};

use crate::color::Rgb;
use crate::dib::Dib;
use crate::ini::{image_resource_name, parse_rgb, IniDoc};
use crate::msstyles::VisualStyle;

/// RGBA canvas, straight alpha, top-down.
#[derive(Clone, Debug)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Rect { x, y, w, h }
    }

    fn inset(self, l: i32, r: i32, t: i32, b: i32) -> Rect {
        Rect::new(
            self.x + l,
            self.y + t,
            (self.w - l - r).max(0),
            (self.h - t - b).max(0),
        )
    }

    fn is_empty(self) -> bool {
        self.w <= 0 || self.h <= 0
    }
}

/// A clickable area of the scene.
#[derive(Clone, Debug, PartialEq)]
pub struct Region {
    pub rect: Rect,
    /// INI section of the part, e.g. `Window.CloseButton` or `Start::Button`.
    pub section: String,
    /// State name as used in INI sections, e.g. `active`, `hot`; may be empty.
    pub state: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Font {
    pub family: String,
    /// Size in points at 96 dpi.
    pub size: f32,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
}

impl Font {
    /// Parses `Trebuchet MS, 10, bold` style values.
    pub fn parse(value: &str) -> Option<Font> {
        let mut parts = value.split(',').map(str::trim);
        let family = parts.next().filter(|f| !f.is_empty())?.to_string();
        let size = parts.next().and_then(|s| s.parse().ok()).unwrap_or(8.0);
        let mut f = Font {
            family,
            size,
            bold: false,
            italic: false,
            underline: false,
        };
        for flag in parts {
            match flag.to_ascii_lowercase().as_str() {
                "bold" => f.bold = true,
                "italic" => f.italic = true,
                "underline" => f.underline = true,
                _ => {}
            }
        }
        Some(f)
    }

    fn tahoma() -> Font {
        Font::parse("Tahoma, 8").unwrap()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TextItem {
    pub rect: Rect,
    pub text: String,
    pub font: Font,
    pub color: Rgb,
    pub shadow: Option<(Rgb, i32, i32)>,
    pub align: Align,
}

/// A rendered scene: pixels plus everything the frontend draws or hit-tests
/// on top.
#[derive(Clone, Debug)]
pub struct Scene {
    pub canvas: Canvas,
    /// Back to front; hit-test from the end.
    pub regions: Vec<Region>,
    pub texts: Vec<TextItem>,
}

/// Which preview to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneKind {
    Desktop,
    Controls,
    StartMenu,
}

/// Labels used in scenes, so the frontend can localize them.
#[derive(Clone, Debug)]
pub struct Labels {
    pub active_window: String,
    pub inactive_window: String,
    pub start: String,
    pub clock: String,
    pub ok: String,
    pub cancel: String,
    pub apply: String,
    pub option: String,
    pub group: String,
    pub tabs: [String; 3],
    pub states: [String; 5],
    pub user: String,
    pub all_programs: String,
    pub log_off: String,
    pub turn_off: String,
    /// Start menu program list. Items before the first empty entry are the
    /// pinned ones (bold), an empty entry draws a separator.
    pub programs: Vec<String>,
    /// Places column, same rules as `programs`.
    pub places: Vec<String>,
    /// The open "All Programs" menu; empty entries are separators, the first
    /// item after the first separator is drawn hot.
    pub all_programs_menu: Vec<String>,
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

impl Default for Labels {
    fn default() -> Self {
        Labels {
            active_window: "Arbeitsplatz".into(),
            inactive_window: "Eigene Dateien".into(),
            start: "start".into(),
            clock: "12:00".into(),
            ok: "OK".into(),
            cancel: "Abbrechen".into(),
            apply: "Übernehmen".into(),
            option: "Option".into(),
            group: "Gruppe".into(),
            tabs: ["Allgemein".into(), "Hardware".into(), "Erweitert".into()],
            states: [
                "Normal".into(),
                "Hover".into(),
                "Gedrückt".into(),
                "Deaktiviert".into(),
                "Standard".into(),
            ],
            user: "Benutzer".into(),
            all_programs: "Alle Programme".into(),
            log_off: "Abmelden".into(),
            turn_off: "Ausschalten".into(),
            programs: strings(&[
                "Internet",
                "E-Mail",
                "",
                "Windows Media Player",
                "Paint",
                "Editor",
                "Rechner",
            ]),
            places: strings(&[
                "Eigene Dateien",
                "Eigene Bilder",
                "Eigene Musik",
                "Arbeitsplatz",
                "",
                "Systemsteuerung",
                "Drucker und Faxgeräte",
                "",
                "Hilfe und Support",
                "Suchen",
                "Ausführen …",
            ]),
            all_programs_menu: strings(&[
                "Zubehör",
                "Autostart",
                "Spiele",
                "",
                "Internet Explorer",
                "Outlook Express",
                "Windows Media Player",
                "Remoteunterstützung",
            ]),
        }
    }
}

impl Canvas {
    pub fn new(width: u32, height: u32) -> Self {
        Canvas {
            width,
            height,
            rgba: vec![0; width as usize * height as usize * 4],
        }
    }

    fn blend(&mut self, x: i32, y: i32, px: [u8; 4]) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 || px[3] == 0 {
            return;
        }
        let i = (y as usize * self.width as usize + x as usize) * 4;
        let d = &mut self.rgba[i..i + 4];
        if px[3] == 255 || d[3] == 0 {
            d.copy_from_slice(&px);
            return;
        }
        // Source-over with straight alpha.
        let sa = px[3] as u32;
        let da = d[3] as u32 * (255 - sa) / 255;
        let oa = sa + da;
        for c in 0..3 {
            d[c] = ((px[c] as u32 * sa + d[c] as u32 * da) / oa.max(1)) as u8;
        }
        d[3] = oa as u8;
    }

    pub fn fill(&mut self, r: Rect, c: Rgb) {
        for y in r.y..r.y + r.h {
            for x in r.x..r.x + r.w {
                self.blend(x, y, [c.0, c.1, c.2, 255]);
            }
        }
    }

    /// Fills with a translucent color (`alpha` 0..=255).
    fn fill_alpha(&mut self, r: Rect, c: Rgb, alpha: u8) {
        for y in r.y..r.y + r.h {
            for x in r.x..r.x + r.w {
                self.blend(x, y, [c.0, c.1, c.2, alpha]);
            }
        }
    }

    /// Neutral stand-in for a program icon: icons come from the system, not
    /// from the visual style.
    fn icon_slot(&mut self, r: Rect, tint: Rgb) {
        for y in 0..r.h {
            let inset = match y.min(r.h - 1 - y) {
                0 => 2,
                1 => 1,
                _ => 0,
            };
            self.fill_alpha(
                Rect::new(r.x + inset, r.y + y, r.w - 2 * inset, 1),
                tint,
                56,
            );
        }
    }

    fn frame(&mut self, r: Rect, c: Rgb, size: i32) {
        if r.is_empty() {
            return;
        }
        let s = size.max(1);
        self.fill(Rect::new(r.x, r.y, r.w, s), c);
        self.fill(Rect::new(r.x, r.y + r.h - s, r.w, s), c);
        self.fill(Rect::new(r.x, r.y, s, r.h), c);
        self.fill(Rect::new(r.x + r.w - s, r.y, s, r.h), c);
    }

    fn vgradient(&mut self, r: Rect, top: Rgb, bottom: Rgb) {
        for y in 0..r.h {
            let t = if r.h > 1 {
                y as f32 / (r.h - 1) as f32
            } else {
                0.0
            };
            let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
            let c = Rgb(
                mix(top.0, bottom.0),
                mix(top.1, bottom.1),
                mix(top.2, bottom.2),
            );
            self.fill(Rect::new(r.x, r.y + y, r.w, 1), c);
        }
    }
}

/// A source image prepared for drawing: one state frame, with the
/// transparency rule already applied to its alpha.
struct Frame<'a> {
    dib: &'a Dib,
    sx: i32,
    sy: i32,
    w: i32,
    h: i32,
    key: Option<Rgb>,
    use_alpha: bool,
}

impl Frame<'_> {
    fn px(&self, x: i32, y: i32) -> [u8; 4] {
        let p = self.dib.pixel((self.sx + x) as u32, (self.sy + y) as u32);
        if let Some(k) = self.key {
            if p[0] == k.0 && p[1] == k.1 && p[2] == k.2 {
                return [0, 0, 0, 0];
            }
        }
        if self.use_alpha {
            p
        } else {
            [p[0], p[1], p[2], 255]
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sizing {
    Stretch,
    Tile,
    TrueSize,
}

/// Resolved drawing properties of one part in one state.
struct PartProps {
    bg: String,
    image: Option<String>,
    count: i32,
    horizontal: bool,
    margins: [i32; 4],
    sizing: Sizing,
    transparent: bool,
    key: Rgb,
    border_only: bool,
    fill: Option<Rgb>,
    border: Option<Rgb>,
    border_size: i32,
    content: [i32; 4],
}

/// `1, 2, 3, 4` or `1 2 3 4` (both occur in Microsoft's own INI files).
fn parse_ints(v: &str) -> Vec<i32> {
    v.split(|c: char| c == ',' || c.is_whitespace())
        .filter_map(|p| p.trim().parse().ok())
        .collect()
}

/// INI lookup with XP's inheritance: `app::class.part(state)` →
/// `app::class.part` → `app::class` → `class.part(state)` → `class.part` →
/// `class` → `globals`.
pub struct Theme<'a> {
    style: &'a VisualStyle,
    sections: HashMap<String, BTreeMap<String, String>>,
    images: HashMap<String, Option<Dib>>,
}

impl<'a> Theme<'a> {
    pub fn new(style: &'a VisualStyle, ini: &IniDoc) -> Self {
        let mut sections: HashMap<String, BTreeMap<String, String>> = HashMap::new();
        for e in ini.entries() {
            sections
                .entry(e.section.to_ascii_lowercase())
                .or_default()
                .insert(e.key.to_ascii_lowercase(), e.value);
        }
        Theme {
            style,
            sections,
            images: HashMap::new(),
        }
    }

    /// Candidate section names, most specific first. `section` is
    /// `[app::]class[.part]`.
    fn chain(section: &str, state: &str) -> Vec<String> {
        let s = section.to_ascii_lowercase();
        let (app, rest) = match s.split_once("::") {
            Some((a, r)) => (Some(a.to_string()), r.to_string()),
            None => (None, s.clone()),
        };
        let class = rest.split('.').next().unwrap_or(&rest).to_string();
        let mut plain = Vec::new();
        if !state.is_empty() {
            plain.push(format!("{rest}({})", state.to_ascii_lowercase()));
        }
        plain.push(rest.clone());
        if class != rest {
            plain.push(class);
        }
        let mut out = Vec::new();
        if let Some(app) = app {
            out.extend(plain.iter().map(|p| format!("{app}::{p}")));
        }
        out.extend(plain);
        out.push("globals".into());
        out
    }

    /// Lookup order for a section, lower-cased, most specific first.
    pub fn chain_for(&self, section: &str, state: &str) -> Vec<String> {
        Self::chain(section, state)
    }

    pub fn get(&self, section: &str, state: &str, key: &str) -> Option<&str> {
        let key = key.to_ascii_lowercase();
        Self::chain(section, state).into_iter().find_map(|s| {
            self.sections
                .get(&s)
                .and_then(|m| m.get(&key))
                .map(String::as_str)
        })
    }

    pub fn sys(&self, key: &str) -> Option<&str> {
        self.sections
            .get("sysmetrics")
            .and_then(|m| m.get(&key.to_ascii_lowercase()))
            .map(String::as_str)
    }

    pub fn sys_color(&self, key: &str, fallback: Rgb) -> Rgb {
        self.sys(key).and_then(parse_rgb).unwrap_or(fallback)
    }

    fn sys_int(&self, key: &str, fallback: i32) -> i32 {
        self.sys(key)
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(fallback)
    }

    fn color(&self, section: &str, state: &str, key: &str) -> Option<Rgb> {
        self.get(section, state, key).and_then(parse_rgb)
    }

    fn int(&self, section: &str, state: &str, key: &str) -> Option<i32> {
        self.get(section, state, key)
            .and_then(|v| v.trim().parse().ok())
    }

    fn bool(&self, section: &str, state: &str, key: &str) -> Option<bool> {
        self.get(section, state, key)
            .map(|v| v.trim().eq_ignore_ascii_case("true") || v.trim() == "1")
    }

    fn ints(&self, section: &str, state: &str, key: &str) -> Option<Vec<i32>> {
        self.get(section, state, key).map(parse_ints)
    }

    /// Integer list from the section itself, without inheritance.
    fn own_ints(&self, section: &str, key: &str) -> Option<Vec<i32>> {
        self.sections
            .get(&section.to_ascii_lowercase())
            .and_then(|m| m.get(&key.to_ascii_lowercase()))
            .map(|v| parse_ints(v))
    }

    fn margins(&self, section: &str, state: &str, key: &str) -> [i32; 4] {
        match self.ints(section, state, key) {
            Some(v) if v.len() == 4 => [v[0], v[1], v[2], v[3]],
            _ => [0; 4],
        }
    }

    pub fn has_section(&self, section: &str) -> bool {
        self.sections.contains_key(&section.to_ascii_lowercase())
    }

    fn image(&mut self, path: &str) -> Option<&Dib> {
        let name = image_resource_name(path);
        if !self.images.contains_key(&name) {
            let mut dib = self.style.bitmap(&name).ok();
            if let Some(d) = dib.as_mut() {
                // 32bpp images whose alpha channel is all zero are opaque.
                if d.bpp == 32 && d.rgba.chunks_exact(4).all(|p| p[3] == 0) {
                    d.rgba.chunks_exact_mut(4).for_each(|p| p[3] = 255);
                }
            }
            self.images.insert(name.clone(), dib);
        }
        self.images.get(&name).and_then(Option::as_ref)
    }

    fn image_candidates(&self, section: &str, state: &str) -> Vec<String> {
        (1..=7)
            .filter_map(|i| {
                self.get(section, state, &format!("ImageFile{i}"))
                    .map(str::to_string)
            })
            .collect()
    }

    fn props(&self, section: &str, state: &str) -> PartProps {
        let sizing = match self
            .get(section, state, "SizingType")
            .map(|s| s.trim().to_ascii_lowercase())
            .as_deref()
        {
            Some("tile") => Sizing::Tile,
            Some("truesize") => Sizing::TrueSize,
            _ => Sizing::Stretch,
        };
        let glyph_mode = self
            .get(section, state, "GlyphType")
            .is_some_and(|g| g.trim().eq_ignore_ascii_case("imageglyph"));
        let image = self
            .get(section, state, "ImageFile")
            .map(str::to_string)
            .or_else(|| {
                if glyph_mode {
                    None
                } else {
                    // DPI-selected images: at 96 dpi the first one applies.
                    self.image_candidates(section, state).into_iter().next()
                }
            });
        PartProps {
            bg: self
                .get(section, state, "BgType")
                .map(|s| s.trim().to_ascii_lowercase())
                .unwrap_or_else(|| "imagefile".into()),
            image,
            count: self.int(section, state, "ImageCount").unwrap_or(1).max(1),
            horizontal: self
                .get(section, state, "ImageLayout")
                .is_some_and(|l| l.trim().eq_ignore_ascii_case("horizontal")),
            margins: self.margins(section, state, "SizingMargins"),
            sizing,
            transparent: self.bool(section, state, "Transparent").unwrap_or(false),
            key: self
                .color(section, state, "TransparentColor")
                .unwrap_or(Rgb::MAGENTA),
            border_only: self.bool(section, state, "BorderOnly").unwrap_or(false),
            fill: self.color(section, state, "FillColor"),
            border: self.color(section, state, "BorderColor"),
            border_size: self.int(section, state, "BorderSize").unwrap_or(1),
            content: self.margins(section, state, "ContentMargins"),
        }
    }

    /// Size of one state frame of the part's image.
    pub fn frame_size(&mut self, section: &str, state: &str) -> Option<(i32, i32)> {
        let p = self.props(section, state);
        let path = p.image?;
        let d = self.image(&path)?;
        Some(frame_dims(d, p.count, p.horizontal))
    }
}

fn frame_dims(d: &Dib, count: i32, horizontal: bool) -> (i32, i32) {
    let (w, h) = (d.width as i32, d.height as i32);
    if horizontal {
        (w / count, h)
    } else {
        (w, h / count)
    }
}

fn frame_of(d: &Dib, count: i32, horizontal: bool, index: i32) -> (i32, i32, i32, i32) {
    let (fw, fh) = frame_dims(d, count, horizontal);
    let i = if index >= 0 && index < count {
        index
    } else {
        0
    };
    if horizontal {
        (i * fw, 0, fw, fh)
    } else {
        (0, i * fh, fw, fh)
    }
}

/// Draws `src` (w×h) into `dst`, stretching (nearest neighbour) or tiling.
fn blit(c: &mut Canvas, f: &Frame, s: Rect, dst: Rect, tile: bool) {
    if s.is_empty() || dst.is_empty() {
        return;
    }
    for dy in 0..dst.h {
        let sy = if tile {
            dy % s.h
        } else {
            (dy as i64 * s.h as i64 / dst.h as i64) as i32
        };
        for dx in 0..dst.w {
            let sx = if tile {
                dx % s.w
            } else {
                (dx as i64 * s.w as i64 / dst.w as i64) as i32
            };
            c.blend(dst.x + dx, dst.y + dy, f.px(s.x + sx, s.y + sy));
        }
    }
}

/// Nine-grid draw of one frame into `dst`.
fn nine_grid(c: &mut Canvas, f: &Frame, m: [i32; 4], dst: Rect, tile: bool, border_only: bool) {
    let [mut l, mut r, mut t, mut b] = m;
    // Shrink margins proportionally if the target is smaller than them.
    if l + r > dst.w && l + r > 0 {
        l = l * dst.w / (l + r);
        r = dst.w - l;
    }
    if t + b > dst.h && t + b > 0 {
        t = t * dst.h / (t + b);
        b = dst.h - t;
    }
    let (sl, sr, st, sb) = (m[0].min(f.w), m[1].min(f.w), m[2].min(f.h), m[3].min(f.h));
    let scw = (f.w - sl - sr).max(0);
    let sch = (f.h - st - sb).max(0);
    let dcw = (dst.w - l - r).max(0);
    let dch = (dst.h - t - b).max(0);
    let cols = [(0, sl, 0, l), (sl, scw, l, dcw), (f.w - sr, sr, l + dcw, r)];
    let rows = [(0, st, 0, t), (st, sch, t, dch), (f.h - sb, sb, t + dch, b)];
    for (ri, &(sy, sh, dy, dh)) in rows.iter().enumerate() {
        for (ci, &(sx, sw, dx, dw)) in cols.iter().enumerate() {
            let center = ri == 1 && ci == 1;
            if center && border_only {
                continue;
            }
            let edge_or_center = ri == 1 || ci == 1;
            blit(
                c,
                f,
                Rect::new(sx, sy, sw, sh),
                Rect::new(dst.x + dx, dst.y + dy, dw, dh),
                tile && edge_or_center,
            );
        }
    }
}

/// Renders scenes of a visual style variant.
pub struct Renderer<'a> {
    pub theme: Theme<'a>,
    pub canvas: Canvas,
    pub regions: Vec<Region>,
    pub texts: Vec<TextItem>,
    /// Opaque areas drawn after the first `n` texts; those texts get clipped
    /// so they don't shine through windows in front of them.
    occluders: Vec<(usize, Rect)>,
}

impl<'a> Renderer<'a> {
    pub fn new(style: &'a VisualStyle, ini: &IniDoc, width: u32, height: u32) -> Self {
        Renderer {
            theme: Theme::new(style, ini),
            canvas: Canvas::new(width, height),
            regions: Vec::new(),
            texts: Vec::new(),
            occluders: Vec::new(),
        }
    }

    /// Draws the background of a part. `index` is the 1-based state number
    /// (frame), `state` the INI state name used for property lookup.
    pub fn part(&mut self, section: &str, state: &str, index: i32, dst: Rect) {
        if dst.is_empty() {
            return;
        }
        self.regions.push(Region {
            rect: dst,
            section: section.to_string(),
            state: state.to_string(),
        });
        let p = self.theme.props(section, state);
        match p.bg.as_str() {
            "none" => {}
            "borderfill" => {
                if let Some(f) = p.fill {
                    if !p.border_only {
                        self.canvas.fill(dst, f);
                    }
                }
                if let Some(b) = p.border {
                    self.canvas.frame(dst, b, p.border_size);
                }
            }
            _ => {
                let Some(path) = p.image.clone() else {
                    if let Some(f) = p.fill {
                        self.canvas.fill(dst, f);
                    }
                    return;
                };
                let Some(dib) = self.theme.image(&path) else {
                    return;
                };
                let dib = dib.clone();
                let (sx, sy, w, h) = frame_of(&dib, p.count, p.horizontal, index - 1);
                let frame = Frame {
                    dib: &dib,
                    sx,
                    sy,
                    w,
                    h,
                    key: (p.transparent && dib.bpp != 32).then_some(p.key),
                    use_alpha: dib.bpp == 32,
                };
                match p.sizing {
                    Sizing::TrueSize => {
                        let x = dst.x + (dst.w - w) / 2;
                        let y = dst.y + (dst.h - h) / 2;
                        blit(
                            &mut self.canvas,
                            &frame,
                            Rect::new(0, 0, w, h),
                            Rect::new(x, y, w, h),
                            false,
                        );
                    }
                    s => nine_grid(
                        &mut self.canvas,
                        &frame,
                        p.margins,
                        dst,
                        s == Sizing::Tile,
                        p.border_only,
                    ),
                }
            }
        }
        self.glyph(section, state, index, dst, &p);
    }

    fn glyph(&mut self, section: &str, state: &str, index: i32, dst: Rect, p: &PartProps) {
        let t = &self.theme;
        let mode = t
            .get(section, state, "GlyphType")
            .map(|g| g.trim().to_ascii_lowercase());
        if mode.as_deref() != Some("imageglyph") {
            return;
        }
        let content = dst.inset(p.content[0], p.content[1], p.content[2], p.content[3]);
        let transparent = t.bool(section, state, "GlyphTransparent").unwrap_or(false);
        let key = t
            .color(section, state, "GlyphTransparentColor")
            .unwrap_or(Rgb::MAGENTA);
        let mut paths: Vec<String> = t
            .get(section, state, "GlyphImageFile")
            .map(|g| vec![g.to_string()])
            .unwrap_or_default();
        if paths.is_empty() {
            paths = t.image_candidates(section, state);
        }
        // ImageSelectType = size: the largest glyph that fits.
        let mut best: Option<(Dib, i32, i32)> = None;
        for path in paths {
            let Some(d) = self.theme.image(&path) else {
                continue;
            };
            let (w, h) = frame_dims(d, p.count, p.horizontal);
            let fits = w <= content.w && h <= content.h;
            let better = match &best {
                None => true,
                Some((_, bw, _)) => fits && w > *bw,
            };
            if better && (fits || best.is_none()) {
                best = Some((d.clone(), w, h));
            }
        }
        let Some((dib, w, h)) = best else { return };
        let (sx, sy, _, _) = frame_of(&dib, p.count, p.horizontal, index - 1);
        let frame = Frame {
            dib: &dib,
            sx,
            sy,
            w,
            h,
            key: (transparent && dib.bpp != 32).then_some(key),
            use_alpha: dib.bpp == 32,
        };
        let x = content.x + (content.w - w) / 2;
        let y = content.y + (content.h - h) / 2;
        blit(
            &mut self.canvas,
            &frame,
            Rect::new(0, 0, w, h),
            Rect::new(x, y, w, h),
            false,
        );
    }

    fn font(&self, section: &str, state: &str, sys_key: &str) -> Font {
        self.theme
            .get(section, state, "Font")
            .and_then(Font::parse)
            .or_else(|| self.theme.sys(sys_key).and_then(Font::parse))
            .unwrap_or_else(Font::tahoma)
    }

    fn shadow(&self, section: &str, state: &str) -> Option<(Rgb, i32, i32)> {
        let kind = self.theme.get(section, state, "TextShadowType")?;
        if kind.trim().eq_ignore_ascii_case("none") {
            return None;
        }
        let c = self.theme.color(section, state, "TextShadowColor")?;
        let off = self
            .theme
            .ints(section, state, "TextShadowOffset")
            .unwrap_or_default();
        Some((c, *off.first().unwrap_or(&1), *off.get(1).unwrap_or(&1)))
    }

    fn text(
        &mut self,
        rect: Rect,
        text: &str,
        font: Font,
        color: Rgb,
        shadow: Option<(Rgb, i32, i32)>,
        align: Align,
    ) {
        self.texts.push(TextItem {
            rect,
            text: text.to_string(),
            font,
            color,
            shadow,
            align,
        });
    }

    fn frame_h(&mut self, section: &str, state: &str, fallback: i32) -> i32 {
        self.theme
            .frame_size(section, state)
            .map_or(fallback, |s| s.1)
    }

    fn frame_w(&mut self, section: &str, state: &str, fallback: i32) -> i32 {
        self.theme
            .frame_size(section, state)
            .map_or(fallback, |s| s.0)
    }

    /// A top-level window with caption, frame and caption buttons. Returns
    /// the client rectangle.
    pub fn window(&mut self, r: Rect, title: &str, active: bool) -> Rect {
        self.occluders.push((self.texts.len(), r));
        let st = if active { "active" } else { "inactive" };
        let idx = if active { 1 } else { 2 };
        let cap_h = self.frame_h("Window.Caption", st, 30);
        let fl = self.frame_w("Window.FrameLeft", st, 4);
        let fr = self.frame_w("Window.FrameRight", st, 4);
        let fb = self.frame_h("Window.FrameBottom", st, 4);

        let client = Rect::new(r.x + fl, r.y + cap_h, r.w - fl - fr, r.h - cap_h - fb);
        let window_color = self.theme.sys_color("Window", Rgb(255, 255, 255));
        self.canvas.fill(client, window_color);

        self.part("Window.Caption", st, idx, Rect::new(r.x, r.y, r.w, cap_h));
        self.part(
            "Window.FrameLeft",
            st,
            idx,
            Rect::new(r.x, r.y + cap_h, fl, r.h - cap_h - fb),
        );
        self.part(
            "Window.FrameRight",
            st,
            idx,
            Rect::new(r.x + r.w - fr, r.y + cap_h, fr, r.h - cap_h - fb),
        );
        self.part(
            "Window.FrameBottom",
            st,
            idx,
            Rect::new(r.x, r.y + r.h - fb, r.w, fb),
        );

        // Caption buttons: size from CaptionBarHeight, position from Offset.
        let bar = self.theme.sys_int("CaptionBarHeight", 25);
        let size = (bar - 4).max(8);
        let mut leftmost = r.x + r.w;
        let defaults = [
            ("Window.CloseButton", -(size + 4)),
            ("Window.MaxButton", -(2 * size + 6)),
            ("Window.MinButton", -(3 * size + 8)),
        ];
        for (section, fallback_dx) in defaults {
            let off = self.theme.ints(section, "", "Offset").unwrap_or_default();
            let dx = *off.first().unwrap_or(&fallback_dx);
            let dy = *off.get(1).unwrap_or(&((cap_h - size) / 2));
            let count = self.theme.int(section, "", "ImageCount").unwrap_or(4);
            // States 5-8 are the inactive-window variants when present.
            let index = if active || count < 8 { 1 } else { 5 };
            let bx = r.x + r.w + dx;
            leftmost = leftmost.min(bx);
            self.part(
                section,
                if active { "normal" } else { "inactive" },
                index,
                Rect::new(bx, r.y + dy, size, size),
            );
        }

        // Title text after a 16px icon slot.
        let cm = self.theme.margins("Window.Caption", st, "CaptionMargins");
        let font = self.font("Window.Caption", st, "CaptionFont");
        let color = if active {
            self.theme.sys_color("CaptionText", Rgb(255, 255, 255))
        } else {
            self.theme
                .sys_color("InactiveCaptionText", Rgb(216, 228, 248))
        };
        let shadow = if active {
            self.shadow("Window.Caption", st)
        } else {
            None
        };
        let tx = r.x + fl + cm[0] + 20;
        let text_rect = Rect::new(
            tx,
            r.y + cm[2],
            (leftmost - tx - 4).max(0),
            cap_h - cm[2] - cm[3],
        );
        self.text(text_rect, title, font, color, shadow, Align::Left);
        client
    }

    pub fn push_button(&mut self, r: Rect, label: &str, index: i32) {
        let state = match index {
            2 => "hot",
            3 => "pressed",
            4 => "disabled",
            5 => "defaulted",
            _ => "normal",
        };
        self.part("Button.PushButton", state, index, r);
        let color = if index == 4 {
            self.theme
                .color("Button.PushButton", state, "TextColor")
                .unwrap_or_else(|| self.theme.sys_color("GrayText", Rgb(161, 161, 146)))
        } else {
            self.theme
                .color("Button.PushButton", state, "TextColor")
                .unwrap_or(Rgb(0, 0, 0))
        };
        let font = self.font("Button.PushButton", state, "MsgBoxFont");
        self.text(r, label, font, color, None, Align::Center);
    }

    fn check_like(&mut self, section: &str, x: i32, y: i32, index: i32, label: &str) {
        let (w, h) = self.theme.frame_size(section, "").unwrap_or((13, 13));
        self.part(section, "", index, Rect::new(x, y, w, h));
        if !label.is_empty() {
            let color = self.theme.sys_color("WindowText", Rgb(0, 0, 0));
            self.text(
                Rect::new(x + w + 5, y - 2, 120, h + 4),
                label,
                Font::tahoma(),
                color,
                None,
                Align::Left,
            );
        }
    }

    /// Taskbar with start button, task buttons (`(title, active)`) and tray.
    pub fn taskbar(&mut self, labels: &Labels, tasks: &[(&str, bool)], start_pressed: bool) {
        let (w, h) = (self.canvas.width as i32, self.canvas.height as i32);
        let tb_h = self.frame_h("TaskBar.BackgroundBottom", "", 30);
        let top = h - tb_h;
        self.part(
            "TaskBar.BackgroundBottom",
            "",
            1,
            Rect::new(0, top, w, tb_h),
        );

        // Start button.
        let (sw, _) = self
            .theme
            .frame_size("Start::Button", "")
            .unwrap_or((100, tb_h));
        let start = Rect::new(0, top, sw, tb_h);
        if start_pressed {
            self.part("Start::Button", "pressed", 3, start);
        } else {
            self.part("Start::Button", "normal", 1, start);
        }
        let cm = self.theme.margins("Start::Button", "", "ContentMargins");
        let font = self.font("Start::Button", "", "MenuFont");
        let color = self
            .theme
            .color("Start::Button", "", "TextColor")
            .unwrap_or(Rgb(255, 255, 255));
        let shadow = self.shadow("Start::Button", "");
        self.text(
            start.inset(cm[0], cm[1], cm[2], cm[3]),
            &labels.start,
            font,
            color,
            shadow,
            Align::Left,
        );

        // Tray.
        let tray_w = self
            .frame_w("TrayNotifyHoriz::TrayNotify.Background", "", 100)
            .max(90);
        let tray = Rect::new(w - tray_w, top, tray_w, tb_h);
        self.part("TrayNotifyHoriz::TrayNotify.Background", "", 1, tray);
        let tcm = self.theme.margins(
            "TrayNotifyHoriz::TrayNotify.Background",
            "",
            "ContentMargins",
        );
        let clock_font = self.font("TrayNotify::Clock", "", "StatusFont");
        let clock_color = self
            .theme
            .color("TrayNotify::Clock", "", "TextColor")
            .unwrap_or(Rgb(255, 255, 255));
        self.text(
            tray.inset(tcm[0], 8, 0, 0),
            &labels.clock,
            clock_font,
            clock_color,
            None,
            Align::Right,
        );

        // Task band buttons.
        let bh = self
            .frame_h("TaskBand::Toolbar.Button", "", tb_h - 4)
            .min(tb_h - 2);
        let by = top + (tb_h - bh) / 2;
        let mut x = start.x + start.w + 8;
        let bw = 160.min((tray.x - x - 8) / 2).max(40);
        for &(title, active) in tasks {
            let (index, state) = if active {
                (5, "checked")
            } else {
                (1, "normal")
            };
            let r = Rect::new(x, by, bw, bh);
            self.part("TaskBand::Toolbar.Button", state, index, r);
            let color = self
                .theme
                .color("TaskBand::Toolbar.Button", state, "TextColor")
                .unwrap_or_else(|| self.theme.sys_color("CaptionText", Rgb(255, 255, 255)));
            let font = self.font("TaskBand::Toolbar.Button", state, "MenuFont");
            let font = Font {
                bold: index == 5 || font.bold,
                ..font
            };
            self.text(r.inset(26, 6, 0, 0), title, font, color, None, Align::Left);
            x += bw + 3;
        }
    }

    /// Desktop background in the scheme's colors.
    fn wallpaper(&mut self) {
        let (w, h) = (self.canvas.width as i32, self.canvas.height as i32);
        let bg = self.theme.sys_color("Background", Rgb(0, 78, 152));
        let top = self
            .theme
            .sys_color("GradientActiveCaption", Rgb(61, 149, 255));
        let mix = |a: u8, b: u8| ((a as u16 + b as u16) / 2) as u8;
        self.canvas.vgradient(
            Rect::new(0, 0, w, h),
            Rgb(mix(top.0, bg.0), mix(top.1, bg.1), mix(top.2, bg.2)),
            bg,
        );
        self.regions.push(Region {
            rect: Rect::new(0, 0, w, h),
            section: "SysMetrics".into(),
            state: String::new(),
        });
    }

    pub fn desktop(&mut self, labels: &Labels) {
        let (w, h) = (self.canvas.width as i32, self.canvas.height as i32);
        self.wallpaper();

        let inactive = Rect::new(w * 40 / 100, h * 20 / 100, w * 52 / 100, h * 52 / 100);
        let c = self.window(inactive, &labels.inactive_window, false);
        let _ = c;

        let active = Rect::new(w * 6 / 100, h * 6 / 100, w * 52 / 100, h * 62 / 100);
        let client = self.window(active, &labels.active_window, true);
        // A dialog-like client with a few controls.
        let face = self.theme.sys_color("Btnface", Rgb(236, 233, 216));
        self.canvas.fill(client, face);
        self.dialog_body(client, labels);

        self.taskbar(
            labels,
            &[
                (&labels.active_window, true),
                (&labels.inactive_window, false),
            ],
            false,
        );
    }

    fn tab_color(&self, state: &str) -> Rgb {
        self.theme
            .color("Tab.TabItem", state, "TextColor")
            .unwrap_or_else(|| self.theme.sys_color("WindowText", Rgb(0, 0, 0)))
    }

    fn dialog_body(&mut self, client: Rect, labels: &Labels) {
        let pad = 10;
        // Tabs with a pane.
        let tab_h = self.frame_h("Tab.TabItem", "", 21).min(22);
        let pane = Rect::new(
            client.x + pad,
            client.y + pad + tab_h - 1,
            client.w - 2 * pad,
            client.h - 2 * pad - tab_h - 34,
        );
        if pane.h > 40 {
            self.part("Tab.Pane", "", 1, pane);
            let mut tx = pane.x;
            for (i, name) in labels.tabs.iter().enumerate() {
                let selected = i == 0;
                let tw = 72;
                let r = if selected {
                    Rect::new(tx, pane.y - tab_h + 1 - 2, tw, tab_h + 2)
                } else {
                    Rect::new(tx, pane.y - tab_h + 1, tw, tab_h)
                };
                let section = if i == 0 {
                    "Tab.TabItemLeftEdge"
                } else {
                    "Tab.TabItem"
                };
                let section = if self.theme.has_section(section) {
                    section
                } else {
                    "Tab.TabItem"
                };
                self.part(
                    section,
                    if selected { "selected" } else { "normal" },
                    if selected { 3 } else { 1 },
                    r,
                );
                let state = if selected { "selected" } else { "normal" };
                let color = self.tab_color(state);
                self.text(r, name, Font::tahoma(), color, None, Align::Center);
                tx += tw - 2;
            }
            // Pane content.
            let inner = pane.inset(12, 12, 12, 12);
            self.check_like("Button.CheckBox", inner.x, inner.y, 5, &labels.option);
            self.check_like(
                "Button.RadioButton",
                inner.x,
                inner.y + 22,
                5,
                &labels.option,
            );
            self.check_like(
                "Button.RadioButton",
                inner.x,
                inner.y + 42,
                1,
                &labels.option,
            );
            let pb_y = inner.y + 70;
            if pb_y + 16 < inner.y + inner.h {
                let bar = Rect::new(inner.x, pb_y, (inner.w - 4).min(260), 16);
                self.part("Progress.Bar", "", 1, bar);
                let pm = self.theme.margins("Progress.Bar", "", "ContentMargins");
                let inside = bar.inset(pm[0].max(3), pm[1].max(3), pm[2].max(3), pm[3].max(3));
                self.part(
                    "Progress.Chunk",
                    "",
                    1,
                    Rect::new(inside.x, inside.y, inside.w * 6 / 10, inside.h),
                );
            }
            let sb_y = pb_y + 28;
            if sb_y + 17 < inner.y + inner.h {
                self.scrollbar_h(Rect::new(
                    inner.x,
                    sb_y,
                    (inner.w - 4).min(260),
                    self.theme.sys_int("ScrollbarHeight", 17),
                ));
            }
        }
        // OK / Cancel / Apply.
        let by = client.y + client.h - pad - 23;
        let mut bx = client.x + client.w - pad - 3 * 75 - 2 * 6;
        for (label, index) in [(&labels.ok, 5), (&labels.cancel, 1), (&labels.apply, 4)] {
            self.push_button(Rect::new(bx, by, 75, 23), label, index);
            bx += 81;
        }
    }

    pub fn scrollbar_h(&mut self, r: Rect) {
        let s = r.h;
        self.part(
            "ScrollBar.ArrowBtn",
            "leftnormal",
            9,
            Rect::new(r.x, r.y, s, s),
        );
        self.part(
            "ScrollBar.ArrowBtn",
            "rightnormal",
            13,
            Rect::new(r.x + r.w - s, r.y, s, s),
        );
        let track = Rect::new(r.x + s, r.y, r.w - 2 * s, s);
        self.part(
            "ScrollBar.LowerTrackHorz",
            "normal",
            1,
            Rect::new(track.x, track.y, track.w / 3, s),
        );
        self.part(
            "ScrollBar.UpperTrackHorz",
            "normal",
            1,
            Rect::new(track.x + track.w / 3, track.y, track.w - track.w / 3, s),
        );
        let thumb = Rect::new(track.x + track.w / 3, track.y, track.w / 3, s);
        self.part("ScrollBar.ThumbBtnHorz", "normal", 1, thumb);
        self.part("ScrollBar.GripperHorz", "normal", 1, thumb);
    }

    pub fn scrollbar_v(&mut self, r: Rect) {
        let s = r.w;
        self.part(
            "ScrollBar.ArrowBtn",
            "upnormal",
            1,
            Rect::new(r.x, r.y, s, s),
        );
        self.part(
            "ScrollBar.ArrowBtn",
            "downnormal",
            5,
            Rect::new(r.x, r.y + r.h - s, s, s),
        );
        let track = Rect::new(r.x, r.y + s, s, r.h - 2 * s);
        self.part(
            "ScrollBar.UpperTrackVert",
            "normal",
            1,
            Rect::new(track.x, track.y, s, track.h / 3),
        );
        self.part(
            "ScrollBar.LowerTrackVert",
            "normal",
            1,
            Rect::new(track.x, track.y + track.h / 3, s, track.h - track.h / 3),
        );
        let thumb = Rect::new(track.x, track.y + track.h / 3, s, track.h / 3);
        self.part("ScrollBar.ThumbBtnVert", "normal", 1, thumb);
        self.part("ScrollBar.GripperVert", "normal", 1, thumb);
    }

    /// Every common control in every state, on the dialog face color.
    pub fn controls(&mut self, labels: &Labels) {
        let (w, h) = (self.canvas.width as i32, self.canvas.height as i32);
        let face = self.theme.sys_color("Btnface", Rgb(236, 233, 216));
        self.canvas.fill(Rect::new(0, 0, w, h), face);
        self.regions.push(Region {
            rect: Rect::new(0, 0, w, h),
            section: "SysMetrics".into(),
            state: String::new(),
        });
        let label_color = self.theme.sys_color("WindowText", Rgb(0, 0, 0));
        let muted = self.theme.sys_color("GrayText", Rgb(120, 120, 120));
        let col = 24;
        let mut y = 20;

        // Push buttons, one per state.
        for i in 0..5 {
            let x = col + i * 96;
            self.push_button(Rect::new(x, y, 84, 23), &labels.states[i as usize], i + 1);
        }
        y += 44;

        // Checkboxes and radio buttons: rows of states.
        let check_rows: [(&str, i32); 3] = [
            ("Button.CheckBox", 1),
            ("Button.CheckBox", 5),
            ("Button.CheckBox", 9),
        ];
        for (section, first) in check_rows {
            for i in 0..4 {
                self.check_like(section, col + i * 96, y, first + i, "");
            }
            y += 22;
        }
        for first in [1, 5] {
            for i in 0..4 {
                self.check_like("Button.RadioButton", col + i * 96, y, first + i, "");
            }
            y += 22;
        }
        for i in 0..4 {
            self.text(
                Rect::new(col + i * 96 + 18, 64, 80, 13),
                &labels.states[i as usize],
                Font::tahoma(),
                muted,
                None,
                Align::Left,
            );
        }
        y += 12;

        // Group box.
        let gb = Rect::new(col, y + 6, 300, 92);
        self.part("Button.GroupBox", "normal", 1, gb);
        let gb_text = self
            .theme
            .color("Button.GroupBox", "", "TextColor")
            .unwrap_or(label_color);
        self.canvas
            .fill(Rect::new(gb.x + 8, gb.y - 6, 50, 13), face);
        self.text(
            Rect::new(gb.x + 10, gb.y - 7, 60, 14),
            &labels.group,
            Font::tahoma(),
            gb_text,
            None,
            Align::Left,
        );

        // Edit and combobox inside the group.
        self.part(
            "Edit.EditText",
            "normal",
            1,
            Rect::new(gb.x + 12, gb.y + 18, 200, 21),
        );
        let combo = Rect::new(gb.x + 12, gb.y + 50, 200, 21);
        self.part("Combobox", "normal", 1, combo);
        let bs = self.theme.sys_int("ScrollbarWidth", 17);
        self.part(
            "Combobox.DropDownButton",
            "normal",
            1,
            Rect::new(combo.x + combo.w - bs - 1, combo.y + 1, bs, combo.h - 2),
        );

        // Scrollbars.
        let sx = col + 340;
        self.scrollbar_v(Rect::new(
            sx,
            gb.y - 6,
            self.theme.sys_int("ScrollbarWidth", 17),
            140,
        ));
        self.scrollbar_h(Rect::new(
            col,
            gb.y + gb.h + 16,
            300,
            self.theme.sys_int("ScrollbarHeight", 17),
        ));
        y = gb.y + gb.h + 48;

        // Progress bar.
        let bar = Rect::new(col, y, 300, 18);
        self.part("Progress.Bar", "", 1, bar);
        let pm = self.theme.margins("Progress.Bar", "", "ContentMargins");
        let inside = bar.inset(pm[0].max(3), pm[1].max(3), pm[2].max(3), pm[3].max(3));
        self.part(
            "Progress.Chunk",
            "",
            1,
            Rect::new(inside.x, inside.y, inside.w * 65 / 100, inside.h),
        );
        y += 34;

        // Trackbar.
        let track = Rect::new(col, y + 8, 300, 4);
        self.part("TrackBar.Track", "normal", 1, track);
        let (tw, th) = self
            .theme
            .frame_size("TrackBar.ThumbBottom", "")
            .unwrap_or((11, 21));
        self.part(
            "TrackBar.ThumbBottom",
            "normal",
            1,
            Rect::new(col + 120, y, tw, th),
        );
        y += 40;

        // Tabs.
        let tab_h = self.frame_h("Tab.TabItem", "", 21).min(22);
        let pane = Rect::new(col, y + tab_h, 420, (h - y - tab_h - 20).max(40));
        self.part("Tab.Pane", "", 1, pane);
        let mut tx = col;
        for (i, name) in labels.tabs.iter().enumerate() {
            let selected = i == 1;
            let (state, index) = match i {
                0 => ("hot", 2),
                1 => ("selected", 3),
                _ => ("normal", 1),
            };
            let r = if selected {
                Rect::new(tx - 2, y - 2, 76, tab_h + 3)
            } else {
                Rect::new(tx, y + 1, 72, tab_h)
            };
            self.part("Tab.TabItem", state, index, r);
            let color = self.tab_color(state);
            self.text(r, name, Font::tahoma(), color, None, Align::Center);
            tx += 72;
        }
    }

    /// Size of a start panel pane from its own `DefaultPaneSize`
    /// (`left, top, right, bottom`), not inherited from the class.
    fn pane_size(&self, section: &str, fallback: (i32, i32)) -> (i32, i32) {
        match self.theme.own_ints(section, "DefaultPaneSize") {
            Some(v) if v.len() == 4 && v[2] > v[0] && v[3] > v[1] => (v[2] - v[0], v[3] - v[1]),
            _ => fallback,
        }
    }

    /// One cell of a strip image drawn at true size, centered in `dst`.
    /// Used for images that hold several icons side by side in one frame,
    /// like `StartPanel.LogoffButtons`.
    fn image_cell(&mut self, section: &str, state: &str, cell: i32, dst: Rect) {
        self.regions.push(Region {
            rect: dst,
            section: section.to_string(),
            state: state.to_string(),
        });
        let p = self.theme.props(section, state);
        let Some(path) = p.image.clone() else { return };
        let Some(dib) = self.theme.image(&path) else {
            return;
        };
        let dib = dib.clone();
        let (fw, fh) = frame_dims(&dib, p.count, p.horizontal);
        let cells = (fw / fh.max(1)).max(1);
        let cw = fw / cells;
        let frame = Frame {
            dib: &dib,
            sx: 0,
            sy: 0,
            w: fw,
            h: fh,
            key: (p.transparent && dib.bpp != 32).then_some(p.key),
            use_alpha: dib.bpp == 32,
        };
        let x = dst.x + (dst.w - cw) / 2;
        let y = dst.y + (dst.h - fh) / 2;
        blit(
            &mut self.canvas,
            &frame,
            Rect::new(cell.clamp(0, cells - 1) * cw, 0, cw, fh),
            Rect::new(x, y, cw, fh),
            false,
        );
    }

    /// Items of a start panel column. Items before the first empty entry are
    /// drawn bold with `big` (item height, icon size), the rest with `small`.
    /// Empty entries draw the `sep` part.
    fn start_list(
        &mut self,
        section: &str,
        sep: &str,
        r: Rect,
        items: &[String],
        big: (i32, i32),
        small: (i32, i32),
    ) {
        let cm = self.theme.margins(section, "", "ContentMargins");
        let inner = r.inset(cm[0], cm[1], cm[2], cm[3]);
        let color = self
            .theme
            .color(section, "", "TextColor")
            .unwrap_or(Rgb(0, 0, 0));
        let font = self.font(section, "", "MenuFont");
        let sep_h = self.frame_h(sep, "", 2) + 6;
        let mut y = inner.y;
        let mut first_group = true;
        for item in items {
            if item.is_empty() {
                if y + sep_h > inner.y + inner.h {
                    break;
                }
                self.part(sep, "", 1, Rect::new(inner.x, y, inner.w, sep_h));
                y += sep_h;
                first_group = false;
                continue;
            }
            let (ih, icon) = if first_group { big } else { small };
            if y + ih > inner.y + inner.h {
                break;
            }
            let slot = Rect::new(inner.x + 4, y + (ih - icon) / 2, icon, icon);
            self.canvas.icon_slot(slot, color);
            let tx = slot.x + icon + 6;
            let f = Font {
                bold: first_group || font.bold,
                ..font.clone()
            };
            self.text(
                Rect::new(tx, y, inner.x + inner.w - tx, ih),
                item,
                f,
                color,
                None,
                Align::Left,
            );
            y += ih;
        }
    }

    /// The open start menu (XP's two-column start panel) with the "All
    /// Programs" menu unfolded, over the desktop and taskbar.
    pub fn start_menu(&mut self, labels: &Labels) {
        let (w, h) = (self.canvas.width as i32, self.canvas.height as i32);
        self.wallpaper();
        if w >= 640 {
            let r = Rect::new(w * 45 / 100, h * 8 / 100, w * 50 / 100, h * 55 / 100);
            self.window(r, &labels.inactive_window, false);
        }
        self.taskbar(labels, &[(&labels.inactive_window, false)], true);
        let bottom = h - self.frame_h("TaskBar.BackgroundBottom", "", 30);

        let (uw, uh) = self.pane_size("StartPanel.UserPane", (380, 64));
        let (lw, ph) = self.pane_size("StartPanel.ProgList", (190, 306));
        let (_, mh) = self.pane_size("StartPanel.MorePrograms", (lw, 30));
        let (pw, plh) = self.pane_size("StartPanel.PlacesList", (190, 336));
        let (_, lh) = self.pane_size("StartPanel.Logoff", (380, 40));
        let total_w = (lw + pw).max(uw);
        let pw = total_w - lw;
        let middle_h = (ph + mh).max(plh);
        let total_h = uh + middle_h + lh;
        let panel = Rect::new(0, bottom - total_h, total_w, total_h);
        self.occluders.push((self.texts.len(), panel));
        self.part("StartPanel", "", 1, panel);

        // User pane: picture tile and name.
        let user = Rect::new(panel.x, panel.y, total_w, uh);
        self.part("StartPanel.UserPane", "", 1, user);
        let (fw, fh) = self
            .theme
            .frame_size("StartPanel.UserPicture", "")
            .unwrap_or((54, 54));
        let pic = Rect::new(user.x + 6, user.y + (uh - fh) / 2, fw, fh);
        self.part("StartPanel.UserPicture", "", 1, pic);
        let name_x = pic.x + pic.w + 8;
        let color = self
            .theme
            .color("StartPanel.UserPane", "", "TextColor")
            .unwrap_or(Rgb(255, 255, 255));
        let font = self.font("StartPanel.UserPane", "", "MenuFont");
        let shadow = self.shadow("StartPanel.UserPane", "");
        self.text(
            Rect::new(name_x, user.y, user.x + user.w - name_x - 8, uh),
            &labels.user,
            font,
            color,
            shadow,
            Align::Left,
        );

        // Left column: programs, then "All Programs" at the bottom.
        let mid_y = panel.y + uh;
        let prog = Rect::new(panel.x, mid_y, lw, middle_h - mh);
        self.part("StartPanel.ProgList", "", 1, prog);
        self.start_list(
            "StartPanel.ProgList",
            "StartPanel.ProgListSeparator",
            prog,
            &labels.programs,
            (36, 32),
            (36, 32),
        );
        let more = Rect::new(panel.x, prog.y + prog.h, lw, mh);
        self.part("StartPanel.MorePrograms", "", 1, more);
        let cm = self
            .theme
            .margins("StartPanel.MorePrograms", "", "ContentMargins");
        let item = more.inset(cm[0], cm[1], cm[2], cm[3]);
        // The menu is open, so the item is highlighted.
        let hot = self
            .theme
            .color("StartPanel.MorePrograms", "", "HotTracking")
            .unwrap_or_else(|| self.theme.sys_color("MenuHilight", Rgb(49, 106, 197)));
        self.canvas.fill(item, hot);
        let (aw, _) = self
            .theme
            .frame_size("StartPanel.MoreProgramsArrow", "hot")
            .unwrap_or((16, 16));
        let arrow = Rect::new(item.x + item.w - aw - 4, item.y, aw, item.h);
        self.part("StartPanel.MoreProgramsArrow", "hot", 1, arrow);
        let font = self.font("StartPanel.MorePrograms", "", "MenuFont");
        let color = self.theme.sys_color("HighlightText", Rgb(255, 255, 255));
        self.text(
            Rect::new(item.x, item.y, (arrow.x - item.x - 6).max(0), item.h),
            &labels.all_programs,
            font,
            color,
            None,
            Align::Right,
        );

        // Right column: places.
        let places = Rect::new(panel.x + lw, mid_y, pw, middle_h);
        self.part("StartPanel.PlacesList", "", 1, places);
        self.start_list(
            "StartPanel.PlacesList",
            "StartPanel.PlacesListSeparator",
            places,
            &labels.places,
            (30, 24),
            (24, 16),
        );

        // Log off / turn off.
        let logoff = Rect::new(panel.x, mid_y + middle_h, total_w, lh);
        self.part("StartPanel.Logoff", "", 1, logoff);
        let cm = self
            .theme
            .margins("StartPanel.Logoff", "", "ContentMargins");
        let inner = logoff.inset(cm[0], cm[1], cm[2], cm[3]);
        let color = self
            .theme
            .color("StartPanel.Logoff", "", "TextColor")
            .unwrap_or(Rgb(255, 255, 255));
        let font = self.font("StartPanel.Logoff", "", "MenuFont");
        // The strip holds undock, log off and turn off, in that order.
        let btn_w = 24 + 6 + 110;
        let mut x = inner.x + inner.w - 8 - 2 * btn_w - 6;
        for (label, cell) in [(&labels.log_off, 1), (&labels.turn_off, 2)] {
            let icon = Rect::new(x, inner.y + (inner.h - 24) / 2, 24, 24);
            self.image_cell("StartPanel.LogoffButtons", "", cell, icon);
            self.text(
                Rect::new(x + 30, inner.y, btn_w - 30, inner.h),
                label,
                font.clone(),
                color,
                None,
                Align::Left,
            );
            x += btn_w + 6;
        }

        // The unfolded "All Programs" menu.
        let sep_h = self.frame_h("StartMenu::MenuBand.Seperator", "", 9);
        let item_h = 22;
        let menu_h = labels
            .all_programs_menu
            .iter()
            .map(|i| if i.is_empty() { sep_h } else { item_h })
            .sum::<i32>()
            + 4;
        let menu_w = 200;
        let menu = Rect::new(
            panel.x + lw,
            (more.y + more.h - menu_h).max(0),
            menu_w,
            menu_h,
        );
        self.occluders.push((self.texts.len(), menu));
        self.part("StartMenu::Toolbar", "", 1, menu);
        let font = self.font("StartMenu::Toolbar", "", "MenuFont");
        let mut y = menu.y + 2;
        let mut seen_sep = false;
        let mut hot_done = false;
        for label in &labels.all_programs_menu {
            if label.is_empty() {
                self.part(
                    "StartMenu::MenuBand.Seperator",
                    "",
                    1,
                    Rect::new(menu.x, y, menu.w, sep_h),
                );
                y += sep_h;
                seen_sep = true;
                continue;
            }
            let r = Rect::new(menu.x, y, menu.w, item_h);
            let is_hot = seen_sep && !hot_done;
            let state = if is_hot { "hot" } else { "normal" };
            if is_hot {
                self.part("StartMenu::Toolbar.Button", "hot", 2, r);
                hot_done = true;
            }
            let color = self
                .theme
                .color("StartMenu::Toolbar", state, "TextColor")
                .unwrap_or(Rgb(0, 0, 0));
            let slot = Rect::new(r.x + 8, r.y + (item_h - 16) / 2, 16, 16);
            self.canvas.icon_slot(slot, color);
            self.text(
                Rect::new(slot.x + 22, r.y, r.w - 38, item_h),
                label,
                font.clone(),
                color,
                None,
                Align::Left,
            );
            y += item_h;
        }
    }

    pub fn finish(self) -> Scene {
        let mut texts = Vec::with_capacity(self.texts.len());
        for (i, mut t) in self.texts.into_iter().enumerate() {
            for &(n, o) in &self.occluders {
                if i >= n || t.rect.is_empty() {
                    continue;
                }
                let r = t.rect;
                let overlaps_v = o.y < r.y + r.h && o.y + o.h > r.y;
                if !overlaps_v || o.x >= r.x + r.w || o.x + o.w <= r.x {
                    continue;
                }
                if o.x <= r.x {
                    let end = (o.x + o.w).min(r.x + r.w);
                    t.rect = Rect::new(end, r.y, r.x + r.w - end, r.h);
                } else {
                    t.rect = Rect::new(r.x, r.y, o.x - r.x, r.h);
                }
            }
            if !t.rect.is_empty() {
                texts.push(t);
            }
        }
        Scene {
            canvas: self.canvas,
            regions: self.regions,
            texts,
        }
    }
}

/// Renders a scene for one color scheme and size. `scheme`/`size` are the
/// COLORNAMES/SIZENAMES ids (e.g. `NormalColor`, `NormalSize`).
pub fn render_scene(
    style: &VisualStyle,
    scheme: &str,
    size: &str,
    kind: SceneKind,
    width: u32,
    height: u32,
    labels: &Labels,
) -> Result<Scene, String> {
    let variant = style
        .variants()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|v| v.color.eq_ignore_ascii_case(scheme) && v.size.eq_ignore_ascii_case(size))
        .ok_or_else(|| format!("no variant {scheme}/{size}"))?;
    let ini = style
        .ini(&variant.resource)
        .ok_or_else(|| format!("missing {}", variant.resource))?;
    let mut r = Renderer::new(style, &ini, width.clamp(64, 4096), height.clamp(64, 4096));
    match kind {
        SceneKind::Desktop => r.desktop(labels),
        SceneKind::Controls => r.controls(labels),
        SceneKind::StartMenu => r.start_menu(labels),
    }
    Ok(r.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dib(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Dib {
        let mut d = Dib::new_rgba(w, h);
        d.bpp = 24;
        for y in 0..h {
            for x in 0..w {
                d.set_pixel(x, y, f(x, y));
            }
        }
        d
    }

    #[test]
    fn font_parse() {
        let f = Font::parse("Trebuchet MS, 10, bold").unwrap();
        assert_eq!(
            (f.family.as_str(), f.size, f.bold, f.italic),
            ("Trebuchet MS", 10.0, true, false)
        );
        assert!(
            Font::parse("Franklin Gothic Medium, 14, italic")
                .unwrap()
                .italic
        );
        assert!(Font::parse("").is_none());
    }

    #[test]
    fn section_chain() {
        assert_eq!(
            Theme::chain("TaskBand::Toolbar.Button", "hot"),
            [
                "taskband::toolbar.button(hot)",
                "taskband::toolbar.button",
                "taskband::toolbar",
                "toolbar.button(hot)",
                "toolbar.button",
                "toolbar",
                "globals"
            ]
        );
        assert_eq!(Theme::chain("Window", ""), ["window", "globals"]);
    }

    #[test]
    fn nine_grid_keeps_corners() {
        // 6x6 source: corners red, edges green, center blue; margins 2.
        let src = dib(6, 6, |x, y| {
            let ex = !(2..4).contains(&x);
            let ey = !(2..4).contains(&y);
            match (ex, ey) {
                (true, true) => [255, 0, 0, 255],
                (false, false) => [0, 0, 255, 255],
                _ => [0, 255, 0, 255],
            }
        });
        let f = Frame {
            dib: &src,
            sx: 0,
            sy: 0,
            w: 6,
            h: 6,
            key: None,
            use_alpha: false,
        };
        let mut c = Canvas::new(20, 10);
        nine_grid(
            &mut c,
            &f,
            [2, 2, 2, 2],
            Rect::new(0, 0, 20, 10),
            false,
            false,
        );
        let px = |x: u32, y: u32| {
            let i = ((y * 20 + x) * 4) as usize;
            [c.rgba[i], c.rgba[i + 1], c.rgba[i + 2]]
        };
        assert_eq!(px(0, 0), [255, 0, 0]);
        assert_eq!(px(19, 9), [255, 0, 0]);
        assert_eq!(px(10, 0), [0, 255, 0]);
        assert_eq!(px(10, 5), [0, 0, 255]);
        assert_eq!(px(1, 5), [0, 255, 0]);
    }

    #[test]
    fn transparent_key_and_border_only() {
        let src = dib(3, 3, |x, y| {
            if x == 1 && y == 1 {
                [255, 0, 255, 255]
            } else {
                [9, 9, 9, 255]
            }
        });
        let f = Frame {
            dib: &src,
            sx: 0,
            sy: 0,
            w: 3,
            h: 3,
            key: Some(Rgb::MAGENTA),
            use_alpha: false,
        };
        let mut c = Canvas::new(3, 3);
        nine_grid(
            &mut c,
            &f,
            [1, 1, 1, 1],
            Rect::new(0, 0, 3, 3),
            false,
            false,
        );
        assert_eq!(c.rgba[(4 * 4) + 3], 0, "key color stays transparent");
        assert_eq!(c.rgba[3], 255);

        let src = dib(3, 3, |_, _| [9, 9, 9, 255]);
        let f = Frame {
            dib: &src,
            sx: 0,
            sy: 0,
            w: 3,
            h: 3,
            key: None,
            use_alpha: false,
        };
        let mut c = Canvas::new(9, 9);
        nine_grid(&mut c, &f, [1, 1, 1, 1], Rect::new(0, 0, 9, 9), false, true);
        assert_eq!(
            c.rgba[(4 * 9 + 4) * 4 + 3],
            0,
            "border only leaves the center empty"
        );
    }

    #[test]
    fn texts_behind_later_windows_are_clipped() {
        let style = VisualStyle {
            resources: crate::pe::ResourceSet::new(),
            was_signed: false,
        };
        let ini = IniDoc::parse("");
        let mut r = Renderer::new(&style, &ini, 400, 300);
        r.text(
            Rect::new(100, 10, 200, 20),
            "back",
            Font::tahoma(),
            Rgb(0, 0, 0),
            None,
            Align::Left,
        );
        r.text(
            Rect::new(10, 200, 50, 20),
            "free",
            Font::tahoma(),
            Rgb(0, 0, 0),
            None,
            Align::Left,
        );
        r.occluders.push((r.texts.len(), Rect::new(0, 0, 150, 100)));
        r.text(
            Rect::new(20, 10, 100, 20),
            "front",
            Font::tahoma(),
            Rgb(0, 0, 0),
            None,
            Align::Left,
        );
        let sc = r.finish();
        let back = sc.texts.iter().find(|t| t.text == "back").unwrap();
        assert_eq!((back.rect.x, back.rect.w), (150, 150));
        assert_eq!(
            sc.texts.iter().find(|t| t.text == "front").unwrap().rect.x,
            20
        );
        assert_eq!(
            sc.texts.iter().find(|t| t.text == "free").unwrap().rect.w,
            50
        );
    }

    #[test]
    fn start_panel_follows_default_pane_sizes() {
        let style = VisualStyle {
            resources: crate::pe::ResourceSet::new(),
            was_signed: false,
        };
        // Space-separated margins and per-pane sizes as in Luna's INI. The
        // class size (300x400) must not leak into MorePrograms, which has
        // none of its own and falls back to 30 px.
        let ini = IniDoc::parse(
            "[StartPanel]\nDefaultPaneSize = 0, 0, 300, 400\n\
             [StartPanel.UserPane]\nDefaultPaneSize = 0, 0, 300, 50\n\
             [StartPanel.ProgList]\nDefaultPaneSize = 0, 0, 160, 200\nContentMargins = 6 4 9 5\n\
             [StartPanel.MorePrograms]\nFont = Tahoma, 8, Bold\n\
             [StartPanel.PlacesList]\nDefaultPaneSize = 0, 0, 140, 250\n\
             [StartPanel.Logoff]\nDefaultPaneSize = 0, 0, 300, 40\n",
        );
        let mut r = Renderer::new(&style, &ini, 640, 480);
        r.start_menu(&Labels::default());
        let sc = r.finish();
        let rect = |name: &str| {
            sc.regions
                .iter()
                .find(|g| g.section == name)
                .unwrap_or_else(|| panic!("no region {name}"))
                .rect
        };
        // Taskbar falls back to 30 px, so the panel ends at 450.
        let panel = rect("StartPanel");
        assert_eq!(panel, Rect::new(0, 450 - 340, 300, 340));
        assert_eq!(rect("StartPanel.UserPane"), Rect::new(0, 110, 300, 50));
        // Places is taller than programs + "All Programs": it sets the height.
        assert_eq!(rect("StartPanel.ProgList"), Rect::new(0, 160, 160, 220));
        assert_eq!(rect("StartPanel.MorePrograms"), Rect::new(0, 380, 160, 30));
        assert_eq!(rect("StartPanel.PlacesList"), Rect::new(160, 160, 140, 250));
        assert_eq!(rect("StartPanel.Logoff"), Rect::new(0, 410, 300, 40));
        // ContentMargins "6 4 9 5": first program text starts at top + 9.
        let first = sc.texts.iter().find(|t| t.text == "Internet").unwrap();
        assert_eq!(first.rect.y, 160 + 9);
        assert!(first.font.bold);
        // The open start button uses its pressed frame.
        assert!(sc
            .regions
            .iter()
            .any(|g| g.section == "Start::Button" && g.state == "pressed"));
    }

    #[test]
    fn frames_split_vertically() {
        let d = dib(4, 12, |_, _| [0, 0, 0, 255]);
        assert_eq!(frame_of(&d, 3, false, 1), (0, 4, 4, 4));
        assert_eq!(
            frame_of(&d, 3, false, 7),
            (0, 0, 4, 4),
            "out of range state uses the first frame"
        );
    }

    #[test]
    fn alpha_blend_over_opaque() {
        let mut c = Canvas::new(1, 1);
        c.blend(0, 0, [0, 0, 0, 255]);
        c.blend(0, 0, [255, 255, 255, 128]);
        assert!((126..=130).contains(&c.rgba[0]));
        assert_eq!(c.rgba[3], 255);
    }
}
