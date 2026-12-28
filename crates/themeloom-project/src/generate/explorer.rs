//! The Explorer bar: rules, bitmaps and strings of a `shellstyle.dll`.
//!
//! The numbers of the resources are the ones Explorer asks for, see
//! [`themeloom_core::shellstyle`].

use themeloom_core::color::Rgb;
use themeloom_core::pe::{ResId, ResourceSet};
use themeloom_core::ShellStyle;

use super::color::{contrast, legible, mix, text_on, Palette, Ramp, BLACK, WHITE};
use super::paint::{Coat, Format, Image, Shape, Stroke};
use super::sheet::{double_chevron, Side, State};
use super::uifile::{gradient, id, pixels, rgb, sides, Rules, CLEAR};

/// Header of a section at 96 dpi. Arrow and upper border add up to the same
/// height, so that the bitmap is not stretched.
const HEAD: (i32, i32) = (186, 25);
const ARROW: (i32, i32) = (21, 23);

/// Strings the rules name.
const FONT: u16 = 1;
const TITLE_FONT: u16 = 2;
const BOLD: u16 = 10;
const TITLE_WEIGHT: u16 = 11;
const PLAIN: u16 = 12;
const SIZE: u16 = 15;
const MESSAGE_SIZE: u16 = 17;
const TITLE_SIZE: u16 = 18;
const TINT: u16 = 100;

const QUICK: &str = "rectanglev | s | fast";

/// Colors of the Explorer bar on top of the palette.
struct Tones {
    /// Upper end of the task pane; it ends in `page`.
    pane: Rgb,
    /// Pages of the Control Panel and in place of system folders.
    page: Rgb,
    page_text: Rgb,
    page_mark: Rgb,
    /// Body of the normal sections, watermark of the special one.
    tint: Rgb,
    link: Rgb,
    link_hot: Rgb,
    /// Border of the special section.
    strong_line: Rgb,
}

impl Tones {
    fn new(p: &Palette) -> Self {
        let base = if p.dark {
            mix(p.window, p.accent, 0.18)
        } else {
            mix(p.accent, WHITE, 0.25)
        };
        let page_text = text_on(base);
        let page = legible(base, page_text);
        let mark = if p.dark {
            mix(page, p.light, 0.28)
        } else if page_text == WHITE {
            mix(page, BLACK, 0.12)
        } else {
            mix(page, WHITE, 0.22)
        };
        let tint = mix(p.window, p.light, 0.10);
        // On dark looks the glossy headers are the hardest to read on.
        let ground = if p.dark {
            mix(p.control, WHITE, 0.22 * p.gloss)
        } else {
            tint
        };
        Tones {
            pane: mix(
                page,
                if p.dark { p.light } else { WHITE },
                0.08 + 0.22 * p.gloss,
            ),
            page,
            page_text,
            page_mark: legible(mark, page_text),
            tint,
            link: legible(p.accent, ground),
            link_hot: legible(p.light, ground),
            strong_line: mix(p.caption, p.light, 0.4),
        }
    }

    /// The link color that is harder to read on `ground`.
    fn weakest(&self, ground: Rgb) -> Rgb {
        if contrast(self.link_hot, ground) < contrast(self.link, ground) {
            self.link_hot
        } else {
            self.link
        }
    }
}

pub fn draw(p: &Palette) -> ShellStyle {
    let t = Tones::new(p);
    let mut shell = ShellStyle {
        resources: ResourceSet::new(),
    };
    // Room for the rounded corners beside the part that gets wider.
    let radius = p.round(6.0);
    let edge = (radius.ceil() as i32).max(2);
    shell.set_uifile(&ResId::Id(1), &task_pane(p, &t, edge));
    shell.set_uifile(&ResId::Id(2), &control_panel(p, &t));
    bitmaps(&mut shell, p, &t, radius);
    let Rgb(r, g, b) = t.tint;
    for (id, text) in [
        (FONT, "Tahoma"),
        (TITLE_FONT, "Trebuchet MS"),
        (BOLD, "700"),
        (TITLE_WEIGHT, "700"),
        (PLAIN, "400"),
        (SIZE, "8"),
        // Not used by the rules, XP's own files have it as well.
        (16, "10"),
        (MESSAGE_SIZE, "13"),
        (TITLE_SIZE, "20"),
        (TINT, &format!("0x{b:02X}{g:02X}{r:02X}")),
    ] {
        shell.set_string(id.into(), text);
    }
    shell
}

/// Font, size and weight by the numbers of their strings.
fn font(face: u16, size: u16, weight: u16) -> [(&'static str, String); 3] {
    [
        ("fontface", format!("rcstr({face})")),
        ("fontsize", format!("rcint({size})pt")),
        ("fontweight", format!("rcint({weight})")),
    ]
}

/// A rule for text of its own font.
fn text(r: &mut Rules, of: &str, font: [(&'static str, String); 3], more: &[(&str, &str)]) {
    let mut values: Vec<(&str, &str)> = font.iter().map(|(k, v)| (*k, v.as_str())).collect();
    values.extend(more);
    r.rule(of, &values);
}

/// `UIFILE/1`: the task pane and the page in place of system folders.
fn task_pane(p: &Palette, t: &Tones, edge: i32) -> themeloom_core::UiFile {
    let mut r = Rules::default();
    let ink = rgb(t.page_text);
    r.sheet("main", |r| page(r, t, &ink));
    r.sheet("taskpane", |r| {
        r.rule(
            &id("element", "sectionlist"),
            &[
                ("background", &gradient(t.pane, t.page, true)),
                ("padding", &sides([12; 4])),
                ("borderthickness", &pixels([1, 0, 0, 1])),
                ("bordercolor", &rgb(t.page_mark)),
            ],
        );
        r.scrollbar();
    });
    let special = rgb(p.caption_text);
    let (link, hot) = (rgb(t.link), rgb(t.link_hot));
    r.sheet("mainsectionss", |r| {
        section(r, edge, [0, 5, 0, 0], 110, 104, [&special, &special]);
        r.rule(
            &id("element", "watermark"),
            &[
                ("background", &rgb(p.window)),
                ("contentalign", "bottomright"),
                ("animation", QUICK),
            ],
        );
        task_list(r, CLEAR, t.strong_line);
    });
    r.sheet("sectionss", |r| {
        section(r, edge, [0, 15, 0, 15], 112, 100, [&link, &hot]);
        task_list(r, &rgb(t.tint), p.hairline);
    });
    for name in ["mainsectiontaskss", "sectiontaskss"] {
        r.sheet(name, |r| tasks(r, &link, &hot));
    }
    r.sheet("NameSpaceItemInfoList", |r| {
        let info = "NameSpaceItemInfo";
        r.rule(
            info,
            &[
                ("background", CLEAR),
                ("contentalign", "wrapleft"),
                ("margin", &sides([0, 5, 0, 0])),
            ],
        );
        let bold = format!("rcint({BOLD})");
        r.rule(&id(info, "InfoName"), &[("fontweight", &bold)]);
        r.rule(&id(info, "InfoType"), &[("margin", &sides([0; 4]))]);
    });
    r.into_file()
}

/// The page Explorer shows before it opens a system folder, and the preview
/// of the picture folder.
fn page(r: &mut Rules, t: &Tones, ink: &str) {
    // The font of desktop icons.
    r.rule(
        &id("DUIListView", "listview"),
        &[
            ("contentalign", "middlecenter"),
            ("fontface", "sysmetricstr(6)"),
            ("fontsize", "sysmetric(-16)"),
            ("fontweight", "sysmetric(-17)"),
            ("fontstyle", "sysmetric(-18)"),
        ],
    );
    r.rule(
        &id("DUIAxHost", "preview"),
        &[
            ("contentalign", "middlecenter"),
            ("borderthickness", &sides([5; 4])),
            ("bordercolor", &rgb(t.tint)),
        ],
    );
    r.rule("Element", &[("background", CLEAR)]);
    r.rule(
        &id("Element", "blockade"),
        &[
            ("background", &rgb(t.page)),
            ("borderthickness", &sides([0, 0, 1, 1])),
            ("bordercolor", &rgb(t.page_mark)),
        ],
    );
    let accent = gradient(t.pane, t.page, true);
    r.rule(&id("Element", "blockadeaccent"), &[("background", &accent)]);
    r.rule(
        &id("Element", "blockadeclient"),
        &[
            ("contentalign", "bottomright"),
            ("padding", &sides([10, 0, 0, 0])),
        ],
    );
    let line = |r: &mut Rules, name: &str, font, padding: [i32; 4]| {
        let padding = sides(padding);
        let more = [
            ("foreground", ink),
            ("background", CLEAR),
            ("contentalign", "wrapleft"),
            ("padding", &padding),
        ];
        text(r, &id("Element", name), font, &more);
    };
    let title = font(TITLE_FONT, TITLE_SIZE, TITLE_WEIGHT);
    let message = font(TITLE_FONT, MESSAGE_SIZE, PLAIN);
    line(r, "blockadetitle", title, [0, 20, 10, 0]);
    line(r, "blockademessage", message, [0, 12, 10, 0]);
    let link = font(FONT, SIZE, BOLD);
    line(r, "blockadecleartext", link, [3, 0, 0, 0]);
    let hot = format!("{}[mousefocused]", id("Element", "blockadecleartext"));
    r.rule(&hot, &[("cursor", "hand"), ("fontstyle", "underline")]);
    let clear = id("Element", "blockadeclear");
    r.rule(&clear, &[("margin", &sides([0, 20, 0, 0]))]);
    let button = format!("{}[keyfocused]", id("Button", "blockadeclearbutton"));
    r.rule(&button, &[("contentalign", "focusrect")]);
}

/// A section that opens and closes. `head` is the bitmap of its header,
/// `arrow` the first of four: open, open under the mouse, closed, closed
/// under the mouse.
fn section(
    r: &mut Rules,
    edge: i32,
    margin: [i32; 4],
    head: u16,
    arrow: u16,
    [ink, hot]: [&str; 2],
) {
    r.rule("element", &[("background", CLEAR)]);
    r.rule(
        "expando",
        &[
            ("fontface", &format!("rcstr({FONT})")),
            ("fontsize", &format!("rcint({SIZE})pt")),
            ("margin", &sides(margin)),
            ("background", CLEAR),
            ("animation", QUICK),
        ],
    );
    let upper = HEAD.1 - ARROW.1;
    r.rule(
        &id("button", "header"),
        &[
            ("background", &format!("rcbmp({head},6,#FF00FF,0,0,1,0)")),
            ("borderthickness", &pixels([edge, upper, edge, 0])),
            ("padding", &sides([12 - edge, 0, 0, 0])),
            ("foreground", ink),
            ("fontweight", &format!("rcint({BOLD})")),
            ("cursor", "hand"),
            ("animation", QUICK),
        ],
    );
    r.rule("button [keyfocused]", &[("contentalign", "focusrect")]);
    let title = id("element", "title");
    r.rule(
        &title,
        &[
            ("foreground", ink),
            ("contentalign", "middleleft"),
            ("padding", &sides([0, 0, 4, 0])),
            ("animation", QUICK),
        ],
    );
    r.rule(&format!("{title}[mousefocused]"), &[("foreground", hot)]);
    let states = [
        ("", 2),
        ("[selected]", 0),
        ("[mousefocused]", 3),
        ("[selected][mousefocused]", 1),
    ];
    for (state, offset) in states {
        let picture = format!("rcbmp({},2,255,0,0,0,0)", arrow + offset);
        let mut values = vec![("content", picture.as_str())];
        if state.is_empty() {
            values.push(("animation", QUICK));
        }
        r.rule(&format!("{}{state}", id("element", "arrow")), &values);
    }
    // Fades the tasks in and out.
    let fade = format!("alpha | {QUICK}");
    r.rule(
        "clipper",
        &[("alpha", "0"), ("background", CLEAR), ("animation", &fade)],
    );
    r.rule("clipper [selected]", &[("alpha", "255")]);
}

fn task_list(r: &mut Rules, background: &str, line: Rgb) {
    r.rule(
        &id("tasklist", "tasklist"),
        &[
            ("background", background),
            ("borderthickness", &pixels([1, 0, 1, 1])),
            ("bordercolor", &rgb(line)),
            ("padding", &sides([12, 10, 12, 10])),
            ("animation", QUICK),
        ],
    );
}

fn tasks(r: &mut Rules, link: &str, hot: &str) {
    let below = sides([0, 4, 0, 0]);
    for task in ["destinationtask", "actiontask"] {
        r.rule(task, &[("margin", &below)]);
    }
    r.rule("element", &[("background", CLEAR)]);
    r.rule(
        "button",
        &[
            ("foreground", link),
            ("background", CLEAR),
            ("contentalign", "wrapleft"),
        ],
    );
    r.rule("button [keyfocused]", &[("contentalign", "focusrect")]);
    r.rule(
        "button [mousefocused]",
        &[("cursor", "hand"), ("fontstyle", "underline")],
    );
    let title = id("element", "title");
    r.rule(
        &title,
        &[
            ("contentalign", "wrapleft"),
            ("padding", &sides([6, 0, 4, 0])),
        ],
    );
    r.rule(&format!("{title}[mousefocused]"), &[("foreground", hot)]);
}

/// `UIFILE/2`: the category view of the Control Panel.
fn control_panel(p: &Palette, t: &Tones) -> themeloom_core::UiFile {
    let mut r = Rules::default();
    let ink = rgb(t.page_text);
    let title_font = || font(TITLE_FONT, TITLE_SIZE, TITLE_WEIGHT);
    let clear = |r: &mut Rules| r.rule("element", &[("background", CLEAR)]);
    r.sheet("ScrollerSS", |r| {
        r.rule("scrollviewer", &[("contentalign", "bottomright")]);
        r.scrollbar();
    });
    r.sheet("BannerSS", |r| {
        for name in ["banner", "icon"] {
            r.rule(&id("element", name), &[("background", CLEAR)]);
        }
        let site = id("element", "iconsite");
        r.rule(&site, &[("padding", &sides([10, 7, 0, 0]))]);
        let from = legible(p.caption, p.caption_text);
        let to = legible(mix(from, p.light, 0.3), p.caption_text);
        r.rule(
            &id("element", "header"),
            &[
                ("background", &gradient(from, to, false)),
                ("padding", &sides([50, 1, 3, 1])),
            ],
        );
        let more = [
            ("foreground", &*rgb(p.caption_text)),
            ("contentalign", "middleleft"),
            ("margin", &sides([0, 4, 0, 4])),
        ];
        text(r, &id("element", "title"), font(FONT, SIZE, BOLD), &more);
    });
    r.sheet("DirectiveSS", |r| {
        let more = [
            ("foreground", ink.as_str()),
            ("background", CLEAR),
            ("contentalign", "wrapleft"),
            ("margin", &sides([0, 30, 0, 0])),
        ];
        text(r, "element", title_font(), &more);
    });
    let lists: [(&str, &[&str]); 2] = [
        ("CategoryListSS", &["categorylist"]),
        ("CategoryViewSS", &["categorytasklist", "appletlist"]),
    ];
    for (sheet, names) in lists {
        r.sheet(sheet, |r| {
            clear(r);
            r.rule(
                &id("element", "view"),
                &[
                    ("background", &rgb(t.page)),
                    ("borderthickness", &pixels([0, 0, 0, 1])),
                    ("bordercolor", &rgb(t.page_mark)),
                ],
            );
            let line = gradient(t.pane, t.page, true);
            r.rule(&id("element", "separator"), &[("background", &line)]);
            let room = sides([20; 4]);
            r.rule(&id("element", "container"), &[("padding", &room)]);
            for name in names {
                let below = sides([0, 12, 0, 0]);
                r.rule(&id("element", name), &[("margin", &below)]);
            }
        });
    }
    for sheet in ["CategoryListItemSS", "CategoryTaskListItemSS"] {
        r.sheet(sheet, |r| {
            let more = [
                ("foreground", ink.as_str()),
                ("background", CLEAR),
                ("margin", &sides([12; 4])),
                ("padding", &pixels([1; 4])),
                ("cursor", "hand"),
            ];
            text(r, "linkelement", font(FONT, SIZE, BOLD), &more);
            let focus = [("contentalign", "focusrect")];
            r.rule("linkelement [keyfocused]", &focus);
            let hot = [("fontstyle", "underline")];
            r.rule("linkelement [mousefocused]", &hot);
            clear(r);
            let icon = id("element", "icon");
            r.rule(&icon, &[("contentalign", "middleleft")]);
            r.rule(
                &id("element", "title"),
                &[
                    ("contentalign", "wrapleft"),
                    ("padding", &sides([5, 0, 0, 0])),
                ],
            );
        });
    }
    r.sheet("BarricadeSS", |r| {
        let message = font(TITLE_FONT, MESSAGE_SIZE, PLAIN);
        let lines = [
            ("barricadetitle", title_font(), 20),
            ("barricademsg", message, 12),
        ];
        for (name, font, above) in lines {
            let more = [
                ("foreground", ink.as_str()),
                ("background", CLEAR),
                ("contentalign", "wrapleft"),
                ("padding", &sides([10, above, 10, 0])),
            ];
            text(r, &id("element", name), font, &more);
        }
    });
    r.into_file()
}

fn bitmaps(shell: &mut ShellStyle, p: &Palette, t: &Tones, radius: f32) {
    let mut put = |id: u16, image: &Image, format| {
        shell.set_bitmap(&ResId::Id(id), &image.to_dib(format));
    };
    // The large watermarks belong to an empty folder, on the window's color.
    for (first, motif) in [
        (10, Motif::Music),
        (13, Motif::Picture),
        (16, Motif::Search),
        (19, Motif::Video),
    ] {
        put(first, &icon(p, motif), Format::Alpha);
        for (i, size) in [60, 150].into_iter().enumerate() {
            let mark = watermark(motif, size, p.window, t.tint);
            put(first + 1 + i as u16, &mark, Format::Opaque);
        }
    }
    put(22, &icon(p, Motif::Tasks), Format::Alpha);
    for (id, motif) in [(25, Motif::Computer), (26, Motif::Tasks)] {
        let mark = watermark(motif, 300, t.page, t.page_mark);
        put(id, &mark, Format::Opaque);
    }

    // One text color per header: the coat gives way to it.
    let link = t.weakest(p.control);
    let normal = p.coat(p.control, p.hairline, State::Normal, Some(link));
    let special = p.coat(
        p.caption,
        t.strong_line,
        State::Normal,
        Some(p.caption_text),
    );
    for (id, coat) in [(110, special), (112, normal)] {
        let (w, h) = HEAD;
        let mut head = Image::new(w, h);
        let shape = Shape::new(0, 0, w, h, 0.0).corners([radius, radius, 0.0, 0.0]);
        head.coat(&shape, &coat);
        put(id, &head, Format::Keyed);
    }
    for (first, base, inks) in [
        (100, p.control, [t.link, t.link_hot]),
        (104, p.caption, [p.caption_text; 2]),
    ] {
        for i in 0..4 {
            let hot = i % 2 == 1;
            let side = if i < 2 { Side::Up } else { Side::Down };
            let ink = inks[usize::from(hot)];
            let state = if hot { State::Hot } else { State::Normal };
            let (w, h) = ARROW;
            let mut arrow = Image::new(w, h);
            let coat = p.coat(base, mix(base, ink, 0.45), state, Some(ink));
            let round = Shape::new(2, 3, 17, 17, p.round(8.5));
            arrow.coat(&round, &coat);
            let lines = double_chevron(side, 10.5, 11.5);
            arrow.strokes(&lines, 1.6, ink, 1.0);
            put(first + i, &arrow, Format::Alpha);
        }
    }
}

#[derive(Clone, Copy)]
enum Motif {
    Music,
    Picture,
    Search,
    Video,
    Tasks,
    Computer,
}

/// A motif on a small tile, so that it stands out on every header.
fn icon(p: &Palette, motif: Motif) -> Image {
    let mut image = Image::new(32, 32);
    let tile = Coat::new(Ramp::new(p.window, p.gloss * 0.3)).border(p.line);
    image.coat(&Shape::new(1, 1, 30, 30, p.round(6.0)), &tile);
    let mut pen = Pen {
        image: &mut image,
        at: 5.0,
        size: 22.0,
        ink: legible(p.accent, p.window),
        soft: mix(p.window, p.light, 0.5),
        ground: p.window,
    };
    pen.draw(motif);
    image
}

/// A motif that hardly stands out from its ground.
fn watermark(motif: Motif, size: i32, ground: Rgb, ink: Rgb) -> Image {
    let mut image = Image::new(size, size);
    image.rect(0, 0, size, size, ground, 1.0);
    let mut pen = Pen {
        image: &mut image,
        at: size as f32 * 0.08,
        size: size as f32 * 0.84,
        ink,
        soft: mix(ground, ink, 0.45),
        ground,
    };
    pen.draw(motif);
    image
}

/// Draws in a square from 0 to 1, whatever its size in pixels.
struct Pen<'a> {
    image: &'a mut Image,
    /// Left and upper edge of the square.
    at: f32,
    size: f32,
    ink: Rgb,
    soft: Rgb,
    ground: Rgb,
}

impl Pen<'_> {
    /// Left, top, width and height.
    fn block(&mut self, [x, y, w, h]: [f32; 4], radius: f32, c: Rgb) {
        let k = self.size;
        let shape = Shape {
            x: self.at + x * k,
            y: self.at + y * k,
            w: w * k,
            h: h * k,
            r: [radius * k; 4],
        };
        self.image.coat(&shape, &Coat::new(Ramp::flat(c)));
    }

    fn disc(&mut self, x: f32, y: f32, radius: f32, c: Rgb) {
        let d = 2.0 * radius;
        self.block([x - radius, y - radius, d, d], radius, c);
    }

    fn line(&mut self, points: &[(f32, f32)], width: f32, c: Rgb) {
        let at = |(x, y): (f32, f32)| (self.at + x * self.size, self.at + y * self.size);
        let lines: Vec<Stroke> = points.windows(2).map(|w| (at(w[0]), at(w[1]))).collect();
        self.image.strokes(&lines, width * self.size, c, 1.0);
    }

    fn draw(&mut self, motif: Motif) {
        let (ink, soft, ground) = (self.ink, self.soft, self.ground);
        match motif {
            Motif::Music => {
                self.line(
                    &[(0.36, 0.80), (0.36, 0.16), (0.88, 0.08), (0.88, 0.70)],
                    0.07,
                    ink,
                );
                self.line(&[(0.36, 0.24), (0.88, 0.16)], 0.12, ink);
                self.disc(0.23, 0.81, 0.165, ink);
                self.disc(0.75, 0.71, 0.165, ink);
            }
            Motif::Picture => {
                self.block([0.0, 0.10, 1.0, 0.80], 0.08, ink);
                self.block([0.08, 0.18, 0.84, 0.64], 0.03, ground);
                self.disc(0.30, 0.38, 0.09, ink);
                let hills = [
                    (0.16, 0.72),
                    (0.40, 0.54),
                    (0.52, 0.64),
                    (0.70, 0.42),
                    (0.86, 0.66),
                ];
                self.line(&hills, 0.08, ink);
            }
            Motif::Search => {
                self.line(&[(0.62, 0.62), (0.92, 0.92)], 0.15, ink);
                self.disc(0.40, 0.40, 0.38, ink);
                self.disc(0.40, 0.40, 0.28, soft);
                self.line(&[(0.24, 0.38), (0.30, 0.28), (0.40, 0.23)], 0.06, ground);
            }
            Motif::Video => {
                self.block([0.0, 0.10, 1.0, 0.80], 0.06, ink);
                for i in 0..5 {
                    let x = 0.07 + 0.19 * i as f32;
                    self.block([x, 0.16, 0.10, 0.09], 0.02, ground);
                    self.block([x, 0.75, 0.10, 0.09], 0.02, ground);
                }
                self.block([0.07, 0.31, 0.86, 0.38], 0.03, soft);
                let play = [(0.44, 0.41), (0.60, 0.50), (0.44, 0.59), (0.44, 0.41)];
                self.line(&play, 0.09, ground);
            }
            Motif::Tasks => {
                self.block([0.10, 0.08, 0.80, 0.92], 0.08, ink);
                self.block([0.18, 0.18, 0.64, 0.74], 0.03, ground);
                self.block([0.32, 0.0, 0.36, 0.17], 0.05, ink);
                self.line(&[(0.32, 0.56), (0.45, 0.70), (0.69, 0.38)], 0.10, ink);
            }
            Motif::Computer => {
                self.block([0.0, 0.06, 1.0, 0.68], 0.06, ink);
                self.block([0.07, 0.13, 0.86, 0.54], 0.02, soft);
                self.block([0.42, 0.74, 0.16, 0.12], 0.0, ink);
                self.block([0.24, 0.86, 0.52, 0.08], 0.04, ink);
            }
        }
    }
}
