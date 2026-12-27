//! Start menu: the panel with two columns and the menus that open from it.

use themeloom_core::color::Rgb;

use super::color::{mix, Ramp, WHITE};
use super::paint::{Coat, Format, Image, Shape, Stroke};
use super::sheet::{chevron, Pic, Sheet, Side, State};

/// Width of the open panel and of its left column.
const PANEL: i32 = 380;
const LEFT: i32 = 190;

pub fn write(s: &mut Sheet) {
    panel(s);
    menus(s);
}

/// A menu item: nothing, then highlighted, then pressed.
pub fn item(s: &mut Sheet) -> Pic {
    let p = s.p;
    s.pic("MenuItem", Format::Alpha, 3, (12, 22), |i, f| {
        if i > 0 {
            let ramp = Ramp::new(p.highlight, p.gloss * 0.5).behind(p.highlight_text);
            let ramp = if i == 2 { ramp.sunken() } else { ramp };
            f.coat(&Shape::new(0, 0, 12, 22, p.round(3.0)), &Coat::new(ramp));
        }
    })
}

fn size(w: i32, h: i32) -> String {
    format!("0, 0, {w}, {h}")
}

/// A line that fades towards both ends.
fn separator(s: &mut Sheet, name: &str, w: i32, c: Rgb) -> Pic {
    s.pic(name, Format::Alpha, 1, (w, 2), |_, f| {
        for x in 0..w {
            let out = (2 * x + 1 - w).abs() as f32 / w as f32;
            f.dab(x, 0, c, 1.0 - out * out);
        }
    })
}

fn panel(s: &mut Sheet) {
    let p = s.p;
    let font = s.size.font;
    let places = mix(p.window, p.accent, if p.dark { 0.14 } else { 0.13 });
    let places = super::color::legible(places, p.text);
    let line = p.frame_line;
    let list_font = format!("Tahoma, {font}");

    s.ini
        .section("StartPanel")
        .nothing()
        .set("DefaultPaneSize", size(PANEL, 440))
        .set("Font", &list_font)
        .text(p.text);

    let r = p.radius;
    let side = (r.ceil() as i32).max(6) + 2;
    let w = 2 * side + 4;
    let bright = |f: &mut Image, y: i32, dir: i32| {
        for (k, a) in [0.9, 0.4, 0.15].into_iter().enumerate() {
            let y = y + dir * k as i32;
            f.rect(1, y, f.w - 2, 1, p.light, a * p.glow);
        }
    };
    let user = s.pic("StartUser", Format::Keyed, 1, (w, 64), |_, f| {
        let ramp = Ramp::new(p.caption, p.gloss * 0.8).behind(p.caption_text);
        let coat = Coat {
            shine: 0.4 * p.gloss,
            ..Coat::new(ramp).border(line)
        };
        let shape = Shape::new(0, 0, w, 90, r).corners([r, r, 0.0, 0.0]);
        f.coat(&shape, &coat);
        bright(f, 63, -1);
    });
    let name_font = format!("Trebuchet MS, {}, bold", s.size.title_font);
    s.stretch("StartPanel.UserPane", &user, [side, side, 12, 12])
        .set("DefaultPaneSize", size(PANEL, 64))
        .set("UserPicture", "True")
        .content([6, 6, 4, 4])
        .set("Font", name_font)
        .text(p.caption_text);
    let picture = s.pic("StartPicture", Format::Alpha, 1, (54, 54), |_, f| {
        let rim = mix(p.caption, WHITE, 0.65);
        for k in 0..3 {
            let radius = (p.round(6.0) - k as f32).max(0.0);
            let ring = Shape::new(k, k, 54 - 2 * k, 54 - 2 * k, radius);
            f.ring(&ring, if k == 0 { line } else { rim });
        }
    });
    s.stretch("StartPanel.UserPicture", &picture, [8; 4])
        .content([3; 4]);

    // A column with the outer border on one side.
    let column = |s: &mut Sheet, name: &str, fill: Rgb, left: bool| {
        s.pic(name, Format::Opaque, 1, (8, 8), |_, f| {
            f.rect(0, 0, 8, 8, fill, 1.0);
            f.rect(if left { 0 } else { 7 }, 0, 1, 8, line, 1.0);
            if !left {
                f.rect(0, 0, 1, 8, p.hairline, 1.0);
            }
        })
    };
    let programs = column(s, "StartPrograms", p.window, true);
    let places_pic = column(s, "StartPlaces", places, false);
    s.stretch("StartPanel.ProgList", &programs, [2, 1, 1, 1])
        .set("DefaultPaneSize", size(LEFT, 306))
        .content([6, 4, 6, 4])
        .color("HotTracking", p.highlight)
        .set("Font", &list_font)
        .text(p.text);
    s.stretch("StartPanel.MorePrograms", &programs, [2, 1, 1, 1])
        .set("DefaultPaneSize", size(LEFT, 30))
        .content([6, 4, 3, 3])
        .color("HotTracking", p.highlight)
        .set("Font", format!("Tahoma, {font}, bold"))
        .text(p.text);
    s.stretch("StartPanel.PlacesList", &places_pic, [1, 2, 1, 1])
        .set("DefaultPaneSize", size(PANEL - LEFT, 336))
        .content([4, 6, 6, 4])
        .color("HotTracking", p.highlight)
        .set("Font", &list_font)
        .text(p.text);
    let line_left = separator(s, "StartLine", 170, p.line);
    s.true_size("StartPanel.ProgListSeparator", &line_left);
    s.true_size("StartPanel.PlacesListSeparator", &line_left);

    // XP asks for the hot arrow as a state with its own picture.
    for (section, name, state) in [
        ("StartPanel.MoreProgramsArrow", "StartArrow", State::Normal),
        (
            "StartPanel.MoreProgramsArrow(Hot)",
            "StartArrowHot",
            State::Hot,
        ),
    ] {
        let pic = s.pic(name, Format::Alpha, 1, (18, 18), |_, f| {
            let edge = mix(p.start, p.light, 0.5);
            let coat = p.coat(p.start, edge, state, None);
            f.coat(&Shape::new(0, 0, 18, 18, p.round(9.0)), &coat);
            f.strokes(&chevron(Side::Right, 18, 18, 3.6), 2.2, p.start_text, 1.0);
        });
        s.true_size(section, &pic);
    }

    let logoff = s.pic("StartLogoff", Format::Opaque, 1, (12, 40), |_, f| {
        let ramp = Ramp::new(p.caption, p.gloss * 0.6).behind(p.caption_text);
        f.coat(
            &Shape::new(0, -9, 12, 49, 0.0),
            &Coat::new(ramp).border(line),
        );
        bright(f, 0, 1);
    });
    s.stretch("StartPanel.Logoff", &logoff, [2, 2, 6, 6])
        .set("DefaultPaneSize", size(PANEL, 40))
        .content([6, 6, 4, 4])
        // Text under the mouse stays on the same background.
        .color("HotTracking", p.caption_text)
        .set("Font", &list_font)
        .text(p.caption_text);
    for (section, name, state) in [
        ("StartPanel.LogoffButtons", "StartButtons", State::Normal),
        (
            "StartPanel.LogoffButtons(Hot)",
            "StartButtonsHot",
            State::Hot,
        ),
    ] {
        let pic = s.pic(name, Format::Alpha, 1, (72, 24), |_, f| {
            logoff_buttons(f, &p, state);
        });
        s.true_size(section, &pic);
    }
}

/// Undock, log off and turn off, next to each other.
fn logoff_buttons(f: &mut Image, p: &super::color::Palette, state: State) {
    for (i, base) in [p.start, p.alert, p.close].into_iter().enumerate() {
        let x = 24 * i as i32;
        let coat = p.coat(base, mix(base, WHITE, 0.55), state, None);
        let r = p.round(12.0).min(11.0);
        f.coat(&Shape::new(x + 1, 1, 22, 22, r), &coat);
        let o = x as f32;
        let lines: Vec<Stroke> = match i {
            // An arrow out of a tray.
            0 => vec![
                ((o + 8.0, 11.0), (o + 12.0, 7.0)),
                ((o + 12.0, 7.0), (o + 16.0, 11.0)),
                ((o + 12.0, 7.5), (o + 12.0, 13.5)),
                ((o + 7.5, 16.5), (o + 16.5, 16.5)),
            ],
            // An arrow through a door.
            1 => vec![
                ((o + 11.0, 6.5), (o + 7.0, 6.5)),
                ((o + 7.0, 6.5), (o + 7.0, 17.5)),
                ((o + 7.0, 17.5), (o + 11.0, 17.5)),
                ((o + 10.5, 12.0), (o + 17.0, 12.0)),
                ((o + 14.0, 9.0), (o + 17.0, 12.0)),
                ((o + 17.0, 12.0), (o + 14.0, 15.0)),
            ],
            // The power sign, its circle open at the top.
            _ => vec![
                ((o + 12.0, 6.0), (o + 12.0, 11.0)),
                ((o + 8.8, 8.2), (o + 7.0, 11.0)),
                ((o + 7.0, 11.0), (o + 7.2, 14.0)),
                ((o + 7.2, 14.0), (o + 9.2, 16.6)),
                ((o + 9.2, 16.6), (o + 12.0, 17.4)),
                ((o + 12.0, 17.4), (o + 14.8, 16.6)),
                ((o + 14.8, 16.6), (o + 16.8, 14.0)),
                ((o + 16.8, 14.0), (o + 17.0, 11.0)),
                ((o + 17.0, 11.0), (o + 15.2, 8.2)),
            ],
        };
        f.strokes(&lines, 1.9, WHITE, 1.0);
    }
}

fn menus(s: &mut Sheet) {
    let p = s.p;
    let font = format!("Tahoma, {}", s.size.font);
    let menu = s.pic("StartMenu", Format::Opaque, 1, (16, 16), |_, f| {
        let coat = Coat::new(Ramp::flat(p.window)).border(p.line);
        f.coat(&Shape::new(0, 0, 16, 16, 0.0), &coat);
    });
    s.stretch("StartMenu::ToolBar", &menu, [2; 4])
        .set("Font", font)
        .text(p.text);
    s.state_text("StartMenu::ToolBar", &[("Hot", p.highlight_text)]);
    let item = item(s);
    s.stretch("StartMenu::ToolBar.Button", &item, [3; 4])
        .content([3, 3, 1, 1])
        .text(p.text);
    let hot = [("Hot", p.highlight_text), ("Pressed", p.highlight_text)];
    s.state_text("StartMenu::ToolBar.Button", &hot);
    s.ini.section("StartMenu::MenuBand").nothing().text(p.text);
    // New programs stand out. The spelling "Seperator" is the one of XP.
    let new = s.pic("StartNew", Format::Alpha, 1, (8, 8), |_, f| {
        let base = super::color::legible(mix(p.window, p.light, 0.22), p.text);
        f.rect(0, 0, 8, 8, base, 1.0);
    });
    s.stretch("StartMenu::MenuBand.NewAppButton", &new, [2; 4])
        .text(p.text);
    let line = s.pic("MenuLine", Format::Alpha, 1, (16, 9), |_, f| {
        f.rect(3, 4, 10, 1, p.hairline, 1.0);
    });
    s.stretch("StartMenu::MenuBand.Seperator", &line, [4, 4, 1, 1]);
}
