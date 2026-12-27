//! Controls in dialogs and Explorer windows.

use themeloom_core::color::Rgb;

use super::color::{mix, Ramp, WHITE};
use super::paint::{Coat, Format, Shape, Stroke};
use super::sheet::{shade, Sheet, Side, State, FOUR, TOOL};

use State::*;

/// Color of a tab page.
fn page(s: &Sheet) -> Rgb {
    let p = &s.p;
    mix(p.face, WHITE, if p.dark { 0.04 } else { 0.6 })
}

pub fn write(s: &mut Sheet) {
    buttons(s);
    fields(s);
    scroll_bars(s);
    spin(s);
    toolbars(s);
    status_and_header(s);
    progress(s);
    tabs(s);
    track_bar(s);
    explorer_bar(s);
    let p = s.p;
    let close = s.pic("TooltipClose", Format::Alpha, 3, (16, 16), |i, f| {
        let state = FOUR[i as usize];
        if state != Normal {
            let coat = p.coat(p.control, p.line, state, None);
            f.coat(&Shape::new(0, 0, 16, 16, p.round(4.0)), &coat);
        }
        let lines = [((5.0, 5.0), (11.0, 11.0)), ((5.0, 11.0), (11.0, 5.0))];
        f.strokes(&lines, 1.8, p.mark(p.control, state), 1.0);
    });
    s.true_size("Tooltip.Close", &close);
}

fn buttons(s: &mut Sheet) {
    let p = s.p;
    let m = p.corner(11);
    let states = [Normal, Hot, Pressed, Disabled, Default];
    let size = (2 * m + 4, 23);
    let pic = s.boxes("Button", &states, size, p.round(11.0), |state| {
        let text = (state != Disabled).then_some(p.text);
        Some(p.coat(p.control, p.line, state, text))
    });
    s.stretch("Button.PushButton", &pic, [m, m, m.min(10), m.min(10)])
        .content([3; 4])
        .color("FillColorHint", p.control)
        .color("BorderColorHint", p.line)
        .color("AccentColorHint", p.light)
        .text(p.text);
    s.state_text("Button.PushButton", &[("Disabled", p.gray)]);

    // Unchecked, checked and mixed, four states each.
    let mark = |state| p.mark(p.window, state);
    let well = |state| {
        let coat = p.coat(p.window, p.line, state, None);
        let ramp = match state {
            Disabled => Ramp::flat(mix(p.window, p.face, 0.6)),
            _ => Ramp::new(p.window, p.gloss * 0.4).sunken(),
        };
        Coat {
            ramp,
            shine: 0.0,
            ..coat
        }
    };
    let check = s.pic("CheckBox", Format::Alpha, 12, (13, 13), |i, f| {
        let state = FOUR[i as usize % 4];
        f.coat(&Shape::new(0, 0, 13, 13, p.round(3.5)), &well(state));
        match i / 4 {
            1 => {
                let lines: [Stroke; 2] = [((3.2, 6.4), (5.6, 8.9)), ((5.6, 8.9), (9.9, 3.9))];
                f.strokes(&lines, 2.0, mark(state), 1.0);
            }
            2 => f.rect(4, 4, 5, 5, mark(state), 1.0),
            _ => {}
        }
    });
    s.true_size("Button.CheckBox", &check).text(p.text);
    let radio = s.pic("RadioButton", Format::Alpha, 8, (13, 13), |i, f| {
        let state = FOUR[i as usize % 4];
        f.coat(&Shape::new(0, 0, 13, 13, 6.5), &well(state));
        if i >= 4 {
            let dot = Coat::new(Ramp::new(mark(state), p.gloss * 0.6));
            f.coat(&Shape::new(4, 4, 5, 5, 2.5), &dot);
        }
    });
    s.true_size("Button.RadioButton", &radio).text(p.text);
    let gray = |names: &[&'static str]| -> Vec<(&'static str, Rgb)> {
        names.iter().map(|n| (*n, p.gray)).collect()
    };
    let off = gray(&["UncheckedDisabled", "CheckedDisabled"]);
    s.state_text("Button.RadioButton", &off);
    let off = gray(&["UncheckedDisabled", "CheckedDisabled", "MixedDisabled"]);
    s.state_text("Button.CheckBox", &off);

    let m = p.corner(8);
    let side = 2 * m + 4;
    let group = s.pic("GroupBox", Format::Alpha, 1, (side, side), |_, f| {
        let shape = Shape::new(0, 0, side, side, p.round(7.0));
        f.ring(&shape, p.hairline);
    });
    s.stretch("Button.GroupBox", &group, [m; 4])
        .set("BorderOnly", "True")
        .text(p.mark(p.face, Normal));
    s.state_text("Button.GroupBox", &[("Disabled", p.gray)]);
}

fn fields(s: &mut Sheet) {
    let p = s.p;
    let dim = mix(p.window, p.face, 0.7);
    let m = p.corner(7);
    let pic = s.boxes("ComboButton", &FOUR, (17, 19), p.round(5.0), |state| {
        Some(p.coat(p.control, p.line, state, None))
    });
    let arrow = s.arrows("ComboArrow", &[Side::Down], &FOUR, 9, |state| {
        p.mark(p.control, state)
    });
    let section = |s: &mut Sheet, name: &str, fill: Rgb, line: Rgb, text: Rgb| {
        s.ini.section(name).fill(fill, Some(line)).text(text);
    };
    section(s, "ComboBox", p.window, p.line, p.text);
    section(s, "ComboBox(Disabled)", dim, p.hairline, p.gray);
    s.stretch("ComboBox.DropDownButton", &pic, [m; 4])
        .glyph(&arrow);
    section(s, "Edit", p.window, p.line, p.text);
    section(s, "Edit.EditText", p.window, p.line, p.text);
    section(s, "Edit.EditText(Disabled)", dim, p.hairline, p.gray);
    section(s, "Edit.EditText(ReadOnly)", dim, p.line, p.text);
    section(s, "ListBox", p.window, p.line, p.text);
    section(s, "ListView", p.window, p.line, p.text);
    section(s, "TreeView", p.window, p.line, p.text);
    // Closed (plus), opened (minus).
    let glyph = s.pic("TreeGlyph", Format::Alpha, 2, (9, 9), |i, f| {
        let coat = Coat::new(Ramp::new(p.control, p.gloss)).border(p.line);
        f.coat(&Shape::new(0, 0, 9, 9, p.round(2.0)), &coat);
        f.rect(2, 4, 5, 1, p.text, 1.0);
        if i == 0 {
            f.rect(4, 2, 1, 5, p.text, 1.0);
        }
    });
    s.true_size("TreeView.Glyph", &glyph);
}

fn scroll_bars(s: &mut Sheet) {
    let p = s.p;
    let sides = [Side::Up, Side::Down, Side::Left, Side::Right];
    let thumb = mix(p.control, p.accent, if p.dark { 0.35 } else { 0.28 });
    let r = p.round(5.0);
    let coat = |state| p.coat(thumb, p.line, state, None);
    let arrow = s.pic("ScrollButton", Format::Alpha, 16, (17, 17), |i, f| {
        f.coat(&Shape::new(0, 0, 17, 17, r), &coat(FOUR[i as usize % 4]));
    });
    let glyph = s.arrows("ScrollArrow", &sides, &FOUR, 9, |state| {
        p.mark(thumb, state)
    });
    s.stretch("ScrollBar.ArrowBtn", &arrow, [7; 4])
        .glyph(&glyph);

    let track = mix(p.face, p.lift(), if p.dark { 0.02 } else { 0.05 });
    for (axis, down) in [("Horz", true), ("Vert", false)] {
        let box_ = s.pic(
            &format!("ScrollThumb{axis}"),
            Format::Alpha,
            4,
            (17, 17),
            |i, f| {
                let c = coat(FOUR[i as usize]).across(!down);
                f.coat(&Shape::new(0, 0, 17, 17, r), &c);
            },
        );
        s.stretch(&format!("ScrollBar.ThumbBtn{axis}"), &box_, [7; 4]);
        let grip = s.pic(
            &format!("ScrollGrip{axis}"),
            Format::Alpha,
            4,
            (8, 8),
            |i, f| {
                let state = FOUR[i as usize];
                if state == Disabled {
                    return;
                }
                let c = p.mark(thumb, state);
                for k in [1, 4, 7] {
                    if down {
                        f.rect(k, 0, 1, 8, c, 0.7);
                    } else {
                        f.rect(0, k, 8, 1, c, 0.7);
                    }
                }
            },
        );
        s.true_size(&format!("ScrollBar.Gripper{axis}"), &grip);
        let rail = s.pic(
            &format!("ScrollTrack{axis}"),
            Format::Opaque,
            4,
            (17, 17),
            |i, f| {
                let base = match FOUR[i as usize] {
                    Hot => mix(track, p.light, 0.08),
                    Pressed => mix(track, p.light, 0.25),
                    _ => track,
                };
                let ramp = Ramp::new(base, p.gloss * 0.4).sunken();
                let coat = Coat::new(ramp).across(!down);
                f.coat(&Shape::new(-9, -9, 35, 35, 0.0), &coat);
            },
        );
        for part in ["LowerTrack", "UpperTrack"] {
            s.stretch(&format!("ScrollBar.{part}{axis}"), &rail, [1; 4]);
        }
    }
    let grip = size_grip(s);
    s.true_size("ScrollBar.SizeBox", &grip);
}

/// Corner to size a window with, for the right and the left side.
fn size_grip(s: &mut Sheet) -> super::sheet::Pic {
    let p = s.p;
    s.pic("SizeGrip", Format::Alpha, 2, (16, 16), |i, f| {
        for (x, y) in [(12, 12), (8, 12), (4, 12), (12, 8), (8, 8), (12, 4)] {
            let x = if i == 0 { x } else { 14 - x };
            f.rect(x, y, 2, 2, p.line, 0.8);
        }
    })
}

fn spin(s: &mut Sheet) {
    let p = s.p;
    let pic = s.boxes("SpinButton", &FOUR, (15, 13), p.round(3.0), |state| {
        Some(p.coat(p.control, p.line, state, None))
    });
    for (part, side) in [
        ("Up", Side::Up),
        ("Down", Side::Down),
        ("UpHorz", Side::Right),
        ("DownHorz", Side::Left),
    ] {
        let name = format!("SpinArrow{part}");
        let glyph = s.arrows(&name, &[side], &FOUR, 7, |state| p.mark(p.control, state));
        s.stretch(&format!("Spin.{part}"), &pic, [6; 4])
            .glyph(&glyph);
    }
}

/// Buttons that only show when something happens to them.
fn tool_coat(s: &Sheet, base: Rgb, text: Rgb) -> impl Fn(State) -> Option<Coat> {
    let p = s.p;
    move |state| match state {
        Normal | Disabled => None,
        state => Some(p.coat(base, p.line, state, Some(text))),
    }
}

fn toolbars(s: &mut Sheet) {
    let p = s.p;
    let m = p.corner(9);
    let coat = tool_coat(s, p.control, p.text);
    let button = s.boxes("ToolButton", &TOOL, (2 * m + 4, 22), p.round(8.0), &coat);
    let split = s.boxes("ToolSplit", &TOOL, (13, 22), p.round(4.0), &coat);
    let bar = s.pic("ToolBar", Format::Opaque, 1, (16, 24), |_, f| {
        let ramp = Ramp::new(p.face, p.gloss * 0.5).behind(p.text);
        f.coat(&Shape::new(-9, 0, 34, 24, 0.0), &Coat::new(ramp));
    });
    let line = |s: &mut Sheet, name: &str, w: i32, h: i32| {
        s.pic(name, Format::Alpha, 1, (w, h), |_, f| {
            if w < h {
                f.rect(w / 2, 1, 1, h - 2, p.hairline, 1.0);
            } else {
                f.rect(1, h / 2, w - 2, 1, p.hairline, 1.0);
            }
        })
    };
    let upright = line(s, "ToolLine", 7, 16);
    let lying = line(s, "ToolLineVert", 16, 7);
    let grip = |s: &mut Sheet, name: &str, w: i32, h: i32| {
        s.pic(name, Format::Alpha, 1, (w, h), |_, f| {
            for k in (2..w.max(h) - 2).step_by(3) {
                let (x, y) = if w < h { (2, k) } else { (k, 2) };
                f.rect(x, y, 2, 2, p.line, 0.7);
            }
        })
    };
    let gripper = grip(s, "Gripper", 6, 16);
    let gripper_vert = grip(s, "GripperVert", 16, 6);
    let ink = |state| p.mark(p.face, state);
    let arrow = s.arrows("ToolArrow", &[Side::Down], &TOOL, 7, ink);
    let more = s.arrows("Chevron", &[Side::Right], &TOOL, 9, ink);
    let more_vert = s.arrows("ChevronVert", &[Side::Down], &TOOL, 9, ink);

    s.ini.section("ToolBar").nothing().text(p.text);
    s.state_text("ToolBar", &[("Disabled", p.gray)]);
    for part in ["Button", "DropDownButton", "SplitButton"] {
        let section = format!("ToolBar.{part}");
        s.stretch(&section, &button, [m; 4])
            .content([3; 4])
            .text(p.text);
        s.state_text(&section, &[("Disabled", p.gray)]);
    }
    s.stretch("ToolBar.SplitButtonDropDown", &split, [5, 5, 6, 6])
        .glyph(&arrow);
    s.stretch("ToolBar.Separator", &upright, [3, 3, 2, 2]);
    s.stretch("ToolBar.SeparatorVert", &lying, [2, 2, 3, 3]);

    s.stretch("Rebar", &bar, [1, 1, 2, 2]).text(p.text);
    s.ini.section("Rebar.Band").nothing().text(p.text);
    s.stretch("Rebar.Gripper", &gripper, [1, 1, 1, 1]);
    s.stretch("Rebar.GripperVert", &gripper_vert, [1, 1, 1, 1]);
    for (part, glyph) in [("Chevron", &more), ("ChevronVert", &more_vert)] {
        s.stretch(&format!("Rebar.{part}"), &split, [5, 5, 6, 6])
            .glyph(glyph);
    }

    // The bar with folders at the left of a file dialog.
    let places = s.pic("PlacesBar", Format::Opaque, 1, (16, 16), |_, f| {
        let base = shade(&p, p.face, 0.06);
        let coat = Coat::new(Ramp::flat(base)).border(p.hairline);
        f.coat(&Shape::new(0, 0, 16, 16, 0.0), &coat);
    });
    s.stretch("PlacesBar::ToolBar", &places, [2; 4])
        .text(p.text);
    s.stretch("PlacesBar::ToolBar.Button", &button, [m; 4])
        .content([3; 4])
        .text(p.text);
}

fn status_and_header(s: &mut Sheet) {
    let p = s.p;
    let bar = s.pic("StatusBar", Format::Opaque, 1, (16, 20), |_, f| {
        let ramp = Ramp::new(p.face, p.gloss * 0.4).behind(p.text);
        f.coat(&Shape::new(-9, 0, 34, 20, 0.0), &Coat::new(ramp));
        f.rect(0, 0, 16, 1, p.hairline, 1.0);
    });
    let pane = s.pic("StatusPane", Format::Alpha, 1, (5, 16), |_, f| {
        f.rect(4, 2, 1, 12, p.hairline, 1.0);
    });
    s.stretch("Status", &bar, [1, 1, 3, 2]).text(p.text);
    s.stretch("Status.Pane", &pane, [0, 2, 3, 3])
        .content([2, 2, 2, 1])
        .text(p.text);
    s.ini.section("Status.GripperPane").nothing().text(p.text);
    let grip = size_grip(s);
    s.true_size("Status.Gripper", &grip);

    let states = [Normal, Hot, Pressed];
    let head = |state| Coat {
        border: None,
        shine: 0.0,
        ..p.coat(p.control, p.line, state, Some(p.text))
    };
    let back = s.pic("HeaderBar", Format::Opaque, 1, (8, 20), |_, f| {
        f.coat(&Shape::new(-9, 0, 26, 20, 0.0), &head(Normal));
        f.rect(0, 19, 8, 1, p.line, 1.0);
    });
    let item = s.pic("Header", Format::Opaque, 3, (18, 20), |i, f| {
        let state = states[i as usize];
        f.coat(&Shape::new(0, 0, 18, 20, 0.0), &head(state));
        f.rect(17, 3, 1, 14, p.hairline, 1.0);
        let (line, h) = match state {
            Hot => (p.light, 2),
            _ => (p.line, 1),
        };
        f.rect(0, 20 - h, 18, h, line, 1.0);
    });
    s.stretch("Header", &back, [1, 1, 3, 3]).text(p.text);
    s.stretch("Header.HeaderItem", &item, [6, 6, 6, 6])
        .content([3, 3, 0, 0])
        .text(p.text);
}

fn progress(s: &mut Sheet) {
    let p = s.p;
    let r = p.round(4.0);
    let fill = if p.dark { p.light } else { p.accent };
    s.ini
        .section("Progress")
        .fill(p.window, Some(p.line))
        .set("ProgressChunkSize", 8)
        .set("ProgressSpaceSize", 2);
    for (suffix, across) in [("", false), ("Vert", true)] {
        let size = |long: i32, wide: i32| if across { (wide, long) } else { (long, wide) };
        let (w, h) = size(16, 18);
        let bar = s.pic(
            &format!("ProgressBar{suffix}"),
            Format::Alpha,
            1,
            (w, h),
            |_, f| {
                let ramp = Ramp::new(p.window, p.gloss * 0.5).sunken();
                let coat = Coat::new(ramp).border(p.line).across(across);
                f.coat(&Shape::new(0, 0, w, h, r), &coat);
            },
        );
        s.stretch(&format!("Progress.Bar{suffix}"), &bar, [5; 4])
            .content([3; 4])
            .color("FillColorHint", fill);
        let (w, h) = size(8, 12);
        let chunk = s.pic(
            &format!("ProgressChunk{suffix}"),
            Format::Alpha,
            1,
            (w, h),
            |_, f| {
                let coat = Coat {
                    halo: (p.glow > 0.0).then_some((WHITE, 0.3 * p.glow)),
                    ..Coat::new(Ramp::new(fill, p.gloss)).across(across)
                };
                f.coat(&Shape::new(0, 0, w, h, p.round(1.5)), &coat);
            },
        );
        let m = if across { [3, 3, 2, 2] } else { [2, 2, 3, 3] };
        s.stretch(&format!("Progress.Chunk{suffix}"), &chunk, m)
            .color("FillColorHint", fill);
    }
}

fn tabs(s: &mut Sheet) {
    let p = s.p;
    let page = page(s);
    s.ini.section("Tab").fill(p.face, None).text(p.text);
    let pane = s.pic("TabPane", Format::Opaque, 1, (12, 12), |_, f| {
        let coat = Coat::new(Ramp::flat(page)).border(p.line);
        f.coat(&Shape::new(0, 0, 12, 12, 0.0), &coat);
    });
    s.stretch("Tab.Pane", &pane, [3; 4]).text(p.text);
    s.ini.section("Tab.Body").fill(page, None).text(p.text);

    let r = p.round(7.0);
    let m = p.corner(8);
    let w = 2 * m + 4;
    // Checked stands for selected.
    let states = [Normal, Hot, Checked, Disabled, Default];
    let item = s.pic("Tab", Format::Alpha, 5, (w, 21), |i, f| {
        let state = states[i as usize];
        let selected = state == Checked;
        let mut coat = p.coat(p.control, p.line, state, Some(p.text));
        if selected {
            coat = Coat {
                ramp: Ramp::flat(page),
                halo: None,
                shine: 0.0,
                border: Some(p.line),
                across: false,
            };
        }
        // Open at the bottom, where the tab stands on its page.
        let shape = Shape::new(0, 0, w, 40, r).corners([r, r, 0.0, 0.0]);
        f.coat(&shape, &coat);
        if selected {
            f.top_rows(&shape, 2, p.light);
        } else {
            f.rect(0, 20, w, 1, p.line, 1.0);
        }
    });
    for row in ["", "Top"] {
        for edge in ["", "LeftEdge", "RightEdge", "BothEdge"] {
            let section = format!("Tab.{row}TabItem{edge}");
            s.stretch(&section, &item, [m, m, m, 4])
                .content([3, 3, 2, 2])
                .color("FillColorHint", page)
                .text(p.text);
            s.state_text(&section, &[("Disabled", p.gray)]);
        }
    }
}

fn track_bar(s: &mut Sheet) {
    let p = s.p;
    let rail = s.pic("Track", Format::Alpha, 1, (6, 6), |_, f| {
        let coat = Coat::new(Ramp::new(p.window, p.gloss * 0.5).sunken()).border(p.line);
        f.coat(&Shape::new(0, 0, 6, 6, p.round(2.0)), &coat);
    });
    s.ini.section("TrackBar").fill(p.face, None);
    for part in ["Track", "TrackVert"] {
        s.stretch(&format!("TrackBar.{part}"), &rail, [2; 4]);
    }
    for part in ["Tics", "TicsVert"] {
        s.ini
            .section(&format!("TrackBar.{part}"))
            .color("Color", p.gray);
    }
    let thumb = mix(p.control, p.accent, if p.dark { 0.45 } else { 0.35 });
    let states = [Normal, Hot, Pressed, Default, Disabled];
    // The side that points at the ticks is round. A flat style cuts it.
    let (blunt, tip) = (p.round(2.0), 5.5);
    let list = [
        ("Thumb", (11, 21), [blunt; 4]),
        ("ThumbBottom", (11, 21), [blunt, blunt, tip, tip]),
        ("ThumbTop", (11, 21), [tip, tip, blunt, blunt]),
        ("ThumbVert", (21, 11), [blunt; 4]),
        ("ThumbLeft", (21, 11), [tip, blunt, blunt, tip]),
        ("ThumbRight", (21, 11), [blunt, tip, tip, blunt]),
    ];
    for (part, (w, h), corners) in list {
        let pic = s.pic(&format!("Track{part}"), Format::Alpha, 5, (w, h), |i, f| {
            let shape = Shape::new(0, 0, w, h, 0.0).corners(corners);
            let coat = p.coat(thumb, p.line, states[i as usize], None);
            f.coat(&shape, &coat.across(w > h));
        });
        s.true_size(&format!("TrackBar.{part}"), &pic);
    }
}

/// The parts applications draw their own side bars with. Explorer's task pane
/// comes from `shellstyle.dll`.
fn explorer_bar(s: &mut Sheet) {
    let p = s.p;
    let base = mix(p.face, p.accent, if p.dark { 0.12 } else { 0.22 });
    s.ini
        .section("ExplorerBar")
        .fill(base, None)
        .content([12, 12, 12, 12])
        .text(p.text);
    let head = |s: &mut Sheet, name: &str, coat: Coat, r: f32| {
        s.pic(name, Format::Alpha, 1, (24, 25), |_, f| {
            let shape = Shape::new(0, 0, 24, 25, r).corners([r, r, 0.0, 0.0]);
            f.coat(&shape, &coat);
        })
    };
    let r = p.round(8.0);
    let plain = p.coat(p.control, p.hairline, Normal, Some(p.text));
    let caption_line = mix(p.caption, p.light, 0.4);
    let special = p.coat(p.caption, caption_line, Normal, Some(p.caption_text));
    let bar = head(s, "ExplorerHeader", plain, 0.0);
    let normal = head(s, "GroupHead", plain, r);
    let strong = head(s, "GroupHeadSpecial", special, r);
    s.stretch("ExplorerBar.HeaderBackground", &bar, [3, 3, 9, 9])
        .text(p.text);
    let body = |s: &mut Sheet, name: &str, line: Rgb| {
        s.pic(name, Format::Opaque, 1, (12, 12), |_, f| {
            let coat = Coat::new(Ramp::flat(p.window)).border(line);
            f.coat(&Shape::new(0, -9, 12, 21, 0.0), &coat);
        })
    };
    let normal_body = body(s, "GroupBody", p.hairline);
    let strong_body = body(s, "GroupBodySpecial", caption_line);

    let small = [Normal, Hot, Pressed];
    let icon = |s: &mut Sheet,
                name: &str,
                states: &[State],
                ground: Rgb,
                ink: Option<Rgb>,
                lines: &[Stroke]| {
        s.pic(
            name,
            Format::Alpha,
            states.len() as i32,
            (18, 18),
            |i, f| {
                let state = states[i as usize];
                if state != Normal {
                    let coat = p.coat(ground, mix(ground, p.light, 0.5), state, None);
                    f.coat(&Shape::new(0, 0, 18, 18, p.round(9.0)), &coat);
                }
                f.strokes(lines, 1.8, ink.unwrap_or(p.mark(ground, state)), 1.0);
            },
        )
    };
    let cross: [Stroke; 2] = [((5.5, 5.5), (12.5, 12.5)), ((5.5, 12.5), (12.5, 5.5))];
    let pin: [Stroke; 3] = [
        ((9.0, 10.0), (9.0, 14.5)),
        ((5.0, 10.0), (13.0, 10.0)),
        ((9.0, 4.5), (9.0, 9.0)),
    ];
    let six = [Normal, Hot, Pressed, Checked, HotChecked, Checked];
    let double = |up: bool| -> [Stroke; 4] {
        let (a, b) = if up { (8.5, 5.5) } else { (5.0, 8.0) };
        let v = |y: f32| [((6.0, y), (9.0, y + b - a)), ((9.0, y + b - a), (12.0, y))];
        let ([p, q], [r, t]) = (v(a), v(a + 4.0));
        [p, q, r, t]
    };
    let menu = super::sheet::chevron(Side::Down, 18, 18, 4.0);
    let close = icon(s, "ExplorerClose", &small, p.control, None, &cross);
    let pin = icon(s, "ExplorerPin", &six, p.control, None, &pin);
    let menu = icon(s, "ExplorerMenu", &small, p.control, None, &menu);
    s.true_size("ExplorerBar.HeaderClose", &close)
        .top_right(-21, 3);
    s.true_size("ExplorerBar.HeaderPin", &pin).top_right(-41, 3);
    s.true_size("ExplorerBar.IEBarMenu", &menu)
        .top_right(-21, 3);
    for (group, body, head, ground, ink, text) in [
        ("Normal", &normal_body, &normal, p.control, None, p.text),
        (
            "Special",
            &strong_body,
            &strong,
            p.caption,
            Some(p.caption_text),
            p.caption_text,
        ),
    ] {
        s.stretch(
            &format!("ExplorerBar.{group}GroupBackground"),
            body,
            [2, 2, 2, 2],
        )
        .text(p.text);
        for (what, up) in [("Collapse", true), ("Expand", false)] {
            let name = format!("Group{what}{group}");
            let pic = icon(s, &name, &small, ground, ink, &double(up));
            s.true_size(&format!("ExplorerBar.{group}Group{what}"), &pic)
                .top_right(-21, 3);
        }
        s.stretch(
            &format!("ExplorerBar.{group}GroupHead"),
            head,
            [10, 10, 10, 10],
        )
        .text(text);
    }
}
