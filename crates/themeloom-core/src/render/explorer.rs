//! The Explorer bar of a `shellstyle.dll`, drawn from its own bitmaps and
//! `UIFILE` rules: the task pane, and next to it the page Explorer shows
//! before it opens a system folder.

use super::{blit, nine_grid, strings, Align, Canvas, Font, Frame, Rect, Region, Scene, TextItem};
use crate::color::Rgb;
use crate::pe::ResId;
use crate::shellstyle::ShellStyle;
use crate::uifile::{call, Sheet, UiFile};

/// Texts of the scene, so the frontend can localize them.
#[derive(Clone, Debug)]
pub struct ExplorerLabels {
    /// Title and tasks of the highlighted section.
    pub special: (String, Vec<String>),
    pub tasks: (String, Vec<String>),
    pub places: (String, Vec<String>),
    /// Title of the collapsed section.
    pub details: String,
    /// Title, message and link of the page for system folders.
    pub page: [String; 3],
}

impl Default for ExplorerLabels {
    fn default() -> Self {
        ExplorerLabels {
            special: (
                "Bildaufgaben".into(),
                strings(&["Als Diashow anzeigen", "Bilder drucken", "Auf CD kopieren"]),
            ),
            tasks: (
                "Dateiaufgaben".into(),
                strings(&["Neuer Ordner", "Ordner freigeben"]),
            ),
            places: (
                "Andere Orte".into(),
                strings(&["Eigene Dateien", "Arbeitsplatz", "Netzwerk"]),
            ),
            details: "Details".into(),
            page: [
                "Systemordner".into(),
                "Diese Dateien sind ausgeblendet.".into(),
                "Inhalt dieses Ordners anzeigen".into(),
            ],
        }
    }
}

/// A `background` or `content` value.
enum Paint {
    Solid(Rgb, u8),
    Gradient(Rgb, Rgb, bool),
    Image {
        id: ResId,
        /// Mode 6: sized with the border widths as margins.
        sized: bool,
        key: Option<Rgb>,
    },
}

fn numbers<const N: usize>(args: &[&str]) -> Option<[u8; N]> {
    let v: Option<Vec<u8>> = args.iter().map(|a| a.parse().ok()).collect();
    v?.try_into().ok()
}

/// A color and its alpha.
fn color(value: &str) -> Option<(Rgb, u8)> {
    match value.trim().to_ascii_lowercase().as_str() {
        "white" => return Some((Rgb(255, 255, 255), 255)),
        "black" => return Some((Rgb(0, 0, 0), 255)),
        _ => {}
    }
    let (name, args) = call(value)?;
    match name.as_str() {
        "rgb" => numbers(&args).map(|[r, g, b]| (Rgb(r, g, b), 255)),
        "argb" => numbers(&args).map(|[a, r, g, b]| (Rgb(r, g, b), a)),
        _ => None,
    }
}

fn paint(value: &str) -> Option<Paint> {
    if let Some((c, alpha)) = color(value) {
        return Some(Paint::Solid(c, alpha));
    }
    let (name, args) = call(value)?;
    match (name.as_str(), args.as_slice()) {
        ("gradient", [from, to, rest @ ..]) => Some(Paint::Gradient(
            color(from)?.0,
            color(to)?.0,
            rest.first() != Some(&"0"),
        )),
        ("rcbmp", [id, mode, key, ..]) => Some(Paint::Image {
            id: ResId::Id(id.parse().ok()?),
            sized: *mode == "6",
            key: key.strip_prefix('#').and_then(Rgb::parse_hex),
        }),
        _ => None,
    }
}

/// `rect(left, top, right, bottom)`, with or without `rp` (pixels that grow
/// with the screen's dpi; the scene is drawn at 96 dpi).
fn sides(value: Option<&str>) -> [i32; 4] {
    let mut out = [0; 4];
    if let Some((_, args)) = value.and_then(call) {
        for (o, a) in out.iter_mut().zip(args) {
            let n: i32 = a.trim_end_matches("rp").trim().parse().unwrap_or(0);
            *o = n.clamp(0, 200);
        }
    }
    out
}

fn inset(r: Rect, [left, top, right, bottom]: [i32; 4]) -> Rect {
    r.inset(left, right, top, bottom)
}

/// An element of a sheet, in some states.
#[derive(Clone, Copy)]
struct Element<'a> {
    sheet: &'a Sheet,
    /// `<style>` id, for the regions.
    of: &'a str,
    element: &'a str,
    id: &'a str,
    states: &'a [&'a str],
}

impl<'a> Element<'a> {
    fn get(&self, property: &str) -> Option<&'a str> {
        self.sheet.get(self.element, self.id, self.states, property)
    }

    fn sides(&self, property: &str) -> [i32; 4] {
        sides(self.get(property))
    }
}

struct Section<'a> {
    title: &'a str,
    items: &'a [String],
    special: bool,
    expanded: bool,
    /// The mouse is over the header.
    hot: bool,
    /// The mouse is over this task.
    hot_item: Option<usize>,
}

struct Painter<'a> {
    shell: &'a ShellStyle,
    files: Vec<UiFile>,
    canvas: Canvas,
    regions: Vec<Region>,
    texts: Vec<TextItem>,
}

/// Draws the Explorer bar. Texts are listed in the scene, not drawn.
pub fn render_explorer_bar(
    shell: &ShellStyle,
    width: u32,
    height: u32,
    labels: &ExplorerLabels,
) -> Result<Scene, String> {
    let ids = shell.uifile_ids();
    let mut p = Painter {
        shell,
        files: ids.iter().filter_map(|id| shell.uifile(id)).collect(),
        canvas: Canvas::new(width.clamp(64, 4096), height.clamp(64, 4096)),
        regions: Vec::new(),
        texts: Vec::new(),
    };
    let all = Rect::new(0, 0, p.canvas.width as i32, p.canvas.height as i32);
    p.canvas.fill(all, Rgb(255, 255, 255));
    let pane = p.pane(all, labels)?;
    p.page(Rect::new(pane.w, 0, all.w - pane.w, all.h), &labels.page);
    Ok(Scene {
        canvas: p.canvas,
        regions: p.regions,
        texts: p.texts,
    })
}

impl Painter<'_> {
    fn sheet(&self, name: &str) -> Result<Sheet, String> {
        self.files
            .iter()
            .find_map(|f| f.sheet(name))
            .ok_or_else(|| format!("no <style resid={name}> in the UIFILE resources"))
    }

    fn image_size(&self, value: Option<&str>) -> Option<(i32, i32)> {
        let Paint::Image { id, .. } = paint(value?)? else {
            return None;
        };
        let d = self.shell.bitmap(&id).ok()?;
        Some((d.width as i32, d.height as i32))
    }

    fn paint(&mut self, value: Option<&str>, r: Rect, margins: [i32; 4]) {
        match value.and_then(paint) {
            None => {}
            Some(Paint::Solid(c, alpha)) => self.canvas.fill_alpha(r, c, alpha),
            Some(Paint::Gradient(from, to, true)) => self.canvas.vgradient(r, from, to),
            Some(Paint::Gradient(from, to, false)) => {
                for x in 0..r.w {
                    let t = x as f32 / (r.w - 1).max(1) as f32;
                    let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
                    let c = Rgb(mix(from.0, to.0), mix(from.1, to.1), mix(from.2, to.2));
                    self.canvas.fill(Rect::new(r.x + x, r.y, 1, r.h), c);
                }
            }
            Some(Paint::Image { id, sized, key }) => {
                let [left, top, right, bottom] = margins;
                let sized = sized.then_some([left, right, top, bottom]);
                self.image(&id, key, sized, r);
            }
        }
    }

    /// Draws a bitmap at the top left of `r`, or sized to it with margins.
    fn image(&mut self, id: &ResId, key: Option<Rgb>, sized: Option<[i32; 4]>, r: Rect) {
        let Ok(dib) = self.shell.bitmap(id) else {
            return;
        };
        let (w, h) = (dib.width as i32, dib.height as i32);
        let frame = Frame {
            dib: &dib,
            sx: 0,
            sy: 0,
            w,
            h,
            key,
            use_alpha: dib.bpp == 32,
        };
        match sized {
            Some(m) => nine_grid(&mut self.canvas, &frame, m, r, false, false),
            None => {
                // Cut off what does not fit.
                let cut = Rect::new(0, 0, w.min(r.w), h.min(r.h));
                blit(
                    &mut self.canvas,
                    &frame,
                    cut,
                    Rect::new(r.x, r.y, cut.w, cut.h),
                    false,
                );
            }
        }
    }

    /// Bitmap in the lower right corner of `r`.
    fn watermark(&mut self, id: u16, r: Rect) {
        let id = ResId::Id(id);
        if let Ok(d) = self.shell.bitmap(&id) {
            let (w, h) = ((d.width as i32).min(r.w), (d.height as i32).min(r.h));
            self.image(
                &id,
                None,
                None,
                Rect::new(r.x + r.w - w, r.y + r.h - h, w, h),
            );
        }
    }

    fn border(&mut self, e: Element, r: Rect) {
        let [left, top, right, bottom] = e.sides("borderthickness");
        let Some((c, _)) = e.get("bordercolor").and_then(color) else {
            return;
        };
        let c = |canvas: &mut Canvas, x, y, w, h| canvas.fill(Rect::new(x, y, w, h), c);
        c(&mut self.canvas, r.x, r.y, left, r.h);
        c(&mut self.canvas, r.x + r.w - right, r.y, right, r.h);
        c(&mut self.canvas, r.x, r.y, r.w, top);
        c(&mut self.canvas, r.x, r.y + r.h - bottom, r.w, bottom);
    }

    fn region(&mut self, e: Element, rect: Rect) {
        self.regions.push(Region {
            rect,
            section: format!("{}.{}#{}", e.of, e.element, e.id),
            state: e.states.join(" "),
        });
    }

    /// String `n` for `rcint(n)pt`, `rcint(n)` or `rcstr(n)`.
    fn resource_string(&self, value: Option<&str>) -> Option<String> {
        let (_, args) = call(value?)?;
        self.shell.strings().remove(&args.first()?.parse().ok()?)
    }

    fn font(&self, family: Element, weight: Element, link: Element) -> Font {
        let mut f = Font::tahoma();
        if let Some(name) = self.resource_string(family.get("fontface")) {
            f.family = name;
        }
        let number = |v| self.resource_string(v).and_then(|s| s.parse::<f32>().ok());
        if let Some(size) = number(family.get("fontsize")) {
            f.size = size;
        }
        f.bold = number(weight.get("fontweight")).is_some_and(|w| w >= 600.0);
        f.underline = link.get("fontstyle") == Some("underline");
        f
    }

    fn text(&mut self, rect: Rect, text: &str, font: Font, color: Rgb) {
        self.texts.push(TextItem {
            rect,
            text: text.to_string(),
            font,
            color,
            shadow: None,
            align: Align::Left,
        });
    }

    /// The task pane at the left of `all`. Returns its area.
    fn pane(&mut self, all: Rect, labels: &ExplorerLabels) -> Result<Rect, String> {
        let sheet = self.sheet("taskpane")?;
        let list = Element {
            sheet: &sheet,
            of: "taskpane",
            element: "element",
            id: "sectionlist",
            states: &[],
        };
        let (border, padding) = (list.sides("borderthickness"), list.sides("padding"));
        let around = border[0] + border[2] + padding[0] + padding[2];
        // Explorer's sections are as wide as Luna's header bitmap.
        let pane = Rect::new(0, 0, (186 + around).min(all.w), all.h);
        self.region(list, pane);
        self.paint(list.get("background"), pane, [0; 4]);
        self.border(list, pane);

        let inner = inset(inset(pane, border), padding);
        let plain = |title, items| Section {
            title,
            items,
            special: false,
            expanded: true,
            hot: false,
            hot_item: None,
        };
        let sections = [
            Section {
                special: true,
                ..plain(&labels.special.0, &labels.special.1)
            },
            Section {
                hot_item: Some(0),
                ..plain(&labels.tasks.0, &labels.tasks.1)
            },
            Section {
                hot: true,
                ..plain(&labels.places.0, &labels.places.1)
            },
            Section {
                expanded: false,
                ..plain(&labels.details, &[])
            },
        ];
        let mut y = inner.y;
        let mut gap = 0;
        for s in sections {
            let (bottom, margin) = self.section(inner, y, gap, &s)?;
            (y, gap) = (bottom, margin);
        }
        Ok(pane)
    }

    /// Draws one section below `y`, at least `gap` away from the last one.
    /// Returns its lower edge and the margin below it.
    fn section(&mut self, area: Rect, y: i32, gap: i32, s: &Section) -> Result<(i32, i32), String> {
        let (of, tasks_of) = match s.special {
            true => ("mainsectionss", "mainsectiontaskss"),
            false => ("sectionss", "sectiontaskss"),
        };
        let (sheet, tasks) = (self.sheet(of)?, self.sheet(tasks_of)?);
        let states: &[&str] = match (s.expanded, s.hot) {
            (true, true) => &["selected", "mousefocused"],
            (true, false) => &["selected"],
            (false, true) => &["mousefocused"],
            (false, false) => &[],
        };
        let part = |element, id| Element {
            sheet: &sheet,
            of,
            element,
            id,
            states,
        };
        let expando = part("expando", "");
        let margin = expando.sides("margin");
        let y = if y == area.y {
            y
        } else {
            y + gap.max(margin[1])
        };

        // Header: the arrow decides the height, an icon stands out at the top.
        let head = part("button", "header");
        let arrow = part("element", "arrow");
        let title = part("element", "title");
        let border = head.sides("borderthickness");
        let (aw, ah) = self.image_size(arrow.get("content")).unwrap_or((21, 23));
        let head_h = ah + border[1] + border[3];
        let icon = s.special.then(|| self.shell.bitmap(&ResId::Id(13)).ok());
        let icon = icon.flatten().map(|d| (d.width as i32, d.height as i32));
        let above = icon.map_or(0, |(_, h)| (h - head_h).max(0));
        let r = Rect::new(area.x, y + above, area.w, head_h);
        self.region(head, r);
        self.paint(head.get("background"), r, border);
        let mut inner = inset(inset(r, border), head.sides("padding"));
        if let Some((w, h)) = icon {
            let at = Rect::new(r.x, r.y + r.h - h, w, h);
            self.image(&ResId::Id(13), None, None, at);
            inner = inner.inset((w + 2 - (inner.x - r.x)).max(0), 0, 0, 0);
        }
        let at = Rect::new(r.x + r.w - border[2] - aw, r.y + border[1], aw, ah);
        self.region(arrow, at);
        self.paint(arrow.get("content"), at, [0; 4]);
        let fg = title.get("foreground").or(head.get("foreground"));
        let fg = fg.and_then(color).map_or(Rgb(0, 0, 0), |c| c.0);
        let font = self.font(expando, head, title);
        inner.w = (at.x - inner.x).max(0);
        self.text(inner, s.title, font, fg);
        let mut bottom = r.y + r.h;
        if !s.expanded {
            return Ok((bottom, margin[3]));
        }

        // Tasks: a 16 pixel icon from the shell and a line of text each.
        let list = part("tasklist", "tasklist");
        let (border, padding) = (list.sides("borderthickness"), list.sides("padding"));
        let link = |id, states| Element {
            sheet: &tasks,
            of: tasks_of,
            element: if id == "title" { "element" } else { "button" },
            id,
            states,
        };
        let space = link("", &[]).sides("margin")[1].max(4);
        let rows = s.items.len() as i32 * (16 + space);
        let h = border[1] + border[3] + padding[1] + padding[3] + rows;
        let body = Rect::new(r.x, bottom, r.w, h);
        bottom += h;
        self.region(list, body);
        if s.special {
            self.paint(part("element", "watermark").get("background"), body, [0; 4]);
            self.watermark(14, body);
        }
        self.paint(list.get("background"), body, border);
        self.border(list, body);
        let inner = inset(inset(body, border), padding);
        for (i, item) in s.items.iter().enumerate() {
            let states: &[&str] = match s.hot_item == Some(i) {
                true => &["mousefocused"],
                false => &[],
            };
            let (button, title) = (link("", states), link("title", states));
            let row = Rect::new(
                inner.x,
                inner.y + space + i as i32 * (16 + space),
                inner.w,
                16,
            );
            self.region(button, row);
            let fg = title.get("foreground").or(button.get("foreground"));
            let fg = fg.and_then(color).map_or(Rgb(0, 0, 0), |c| c.0);
            self.canvas.icon_slot(Rect::new(row.x, row.y, 16, 16), fg);
            let font = self.font(expando, button, button);
            let left = 16 + title.sides("padding")[0];
            self.text(row.inset(left, 0, 0, 0), item, font, fg);
        }
        Ok((bottom, margin[3]))
    }

    /// The page that hides system folders. Left out if there is no room for
    /// it or the file has no rules for it.
    fn page(&mut self, r: Rect, labels: &[String; 3]) {
        let Ok(sheet) = self.sheet("main") else {
            return;
        };
        if r.w < 240 {
            return;
        }
        let part = |id| Element {
            sheet: &sheet,
            of: "main",
            element: "element",
            id,
            states: &[],
        };
        let page = part("blockade");
        self.region(page, r);
        self.paint(page.get("background"), r, [0; 4]);
        self.watermark(25, r);
        self.border(page, r);
        let mut y = r.y + 10;
        let left = part("blockadeclient").sides("padding")[0].max(10);
        let ids = ["blockadetitle", "blockademessage", "blockadecleartext"];
        for (id, label) in ids.into_iter().zip(labels) {
            let e = part(id);
            let font = self.font(e, e, e);
            let line = (font.size * 1.8).ceil() as i32;
            let pad = e.sides("padding");
            let at = Rect::new(r.x + left, y + pad[1], r.w - left, line);
            let fg = e.get("foreground").and_then(color);
            self.region(e, at);
            let text = at.inset(pad[0], pad[2], 0, 0);
            self.text(text, label, font, fg.map_or(Rgb(255, 255, 255), |c| c.0));
            y = at.y + at.h + pad[3];
        }
    }
}
