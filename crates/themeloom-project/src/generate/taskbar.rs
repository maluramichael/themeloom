//! Taskbar, start button and notification area.

use themeloom_core::color::Rgb;

use super::color::{mix, Ramp, WHITE};
use super::paint::{Coat, Format, Shape};
use super::sheet::{chevron, Pic, Sheet, Side, State, TOOL};

use State::*;

/// Height of the taskbar with one row, width of an upright one per unit.
const BAR: i32 = 30;

pub fn write(s: &mut Sheet) {
    background(s);
    start_button(s);
    tasks(s);
    tray(s);
}

/// Color of the light along the edge of the taskbar.
fn edge(s: &Sheet) -> Rgb {
    let p = &s.p;
    mix(shade_up(p.bar, 0.25 + 0.2 * p.gloss), p.light, p.glow)
}

fn shade_up(c: Rgb, t: f32) -> Rgb {
    mix(c, WHITE, t)
}

fn background(s: &mut Sheet) {
    let p = s.p;
    let edge = edge(s);
    let ramp = Ramp::new(p.bar, p.gloss * 0.8).behind(p.bar_text);
    for side in ["Bottom", "Top", "Left", "Right"] {
        let upright = matches!(side, "Left" | "Right");
        let (w, h) = if upright { (BAR, 16) } else { (16, BAR) };
        let pic = s.pic(
            &format!("TaskBar{side}"),
            Format::Opaque,
            1,
            (w, h),
            |_, f| {
                let shape = Shape::new(
                    -9 * i32::from(!upright),
                    -9 * i32::from(upright),
                    48,
                    48,
                    0.0,
                );
                let shape = if upright {
                    Shape {
                        w: BAR as f32,
                        ..shape
                    }
                } else {
                    Shape {
                        h: BAR as f32,
                        ..shape
                    }
                };
                f.coat(&shape, &Coat::new(ramp).across(upright));
                // The light is on the side of the desktop.
                for (k, a) in [1.0, 0.45 * p.glow, 0.2 * p.glow].into_iter().enumerate() {
                    let k = k as i32;
                    match side {
                        "Bottom" => f.rect(0, k, w, 1, edge, a),
                        "Top" => f.rect(0, h - 1 - k, w, 1, edge, a),
                        "Left" => f.rect(w - 1 - k, 0, 1, h, edge, a),
                        _ => f.rect(k, 0, 1, h, edge, a),
                    }
                }
            },
        );
        let m = if upright { [4, 4, 1, 1] } else { [1, 1, 4, 4] };
        s.stretch(&format!("TaskBar.Background{side}"), &pic, m)
            .color("FillColorHint", p.bar)
            .text(p.bar_text);
        // The strip to size the taskbar with goes on where it ends.
        let (w, h) = if upright { (4, 16) } else { (16, 4) };
        let grip = s.pic(
            &format!("TaskBarSizing{side}"),
            Format::Opaque,
            1,
            (w, h),
            |_, f| {
                f.rect(0, 0, w, h, p.bar, 1.0);
                match side {
                    "Bottom" => f.rect(0, 0, w, 1, edge, 1.0),
                    "Top" => f.rect(0, h - 1, w, 1, edge, 1.0),
                    "Left" => f.rect(w - 1, 0, 1, h, edge, 1.0),
                    _ => f.rect(0, 0, 1, h, edge, 1.0),
                }
            },
        );
        s.stretch(&format!("TaskBar.SizingBar{side}"), &grip, [1; 4]);
    }
}

fn start_button(s: &mut Sheet) {
    let p = s.p;
    let w = s.size.start_width;
    let r = p.radius.min(BAR as f32 / 2.0) * 1.2;
    let states = [Normal, Hot, Pressed];
    let name = s.sized("StartButton");
    let border = mix(p.start, p.light, 0.5);
    let pic = s.pic(&name, Format::Alpha, 3, (w, BAR), |i, f| {
        let coat = p.coat(p.start, border, states[i as usize], Some(p.start_text));
        // It grows out of the left edge of the screen.
        let shape = Shape::new(-20, 0, w + 18, BAR, 0.0).corners([0.0, r, r, 0.0]);
        f.coat(&shape, &coat);
    });
    let m = r.ceil() as i32 + 4;
    let font = format!("Trebuchet MS, {}, bold", s.size.title_font);
    let section = s
        .stretch("Start::Button", &pic, [2, m, 12, 12])
        .content([10, 14, 2, 3])
        .set("Font", font)
        .text(p.start_text);
    if p.gloss > 0.0 && p.start_text == WHITE {
        section
            .set("TextShadowType", "Single")
            .color("TextShadowColor", mix(p.start, Rgb(0, 0, 0), 0.65))
            .set("TextShadowOffset", "1, 1");
    }
}

fn tasks(s: &mut Sheet) {
    let p = s.p;
    let m = p.corner(9);
    let r = p.round(9.0);
    let w = 2 * m + 6;
    let base = shade_up(p.bar, if p.dark { 0.08 } else { 0.12 });
    let border = mix(base, if p.dark { p.light } else { WHITE }, 0.35);
    let text = Some(p.bar_text);
    let coat = |state| Some(p.coat(base, border, state, text));
    let task = s.boxes("TaskButton", &TOOL, (w, 26), r, coat);
    // Buttons of other toolbars on the taskbar only show under the mouse.
    let quiet = s.boxes("TaskTool", &TOOL, (w, 26), r, |state| match state {
        Normal | Disabled => None,
        _ => coat(state),
    });
    let flash = |s: &mut Sheet, name: &str, h: i32, r: f32| {
        s.pic(name, Format::Alpha, 1, (w, h), |_, f| {
            let border = mix(p.alert, WHITE, 0.4);
            let coat = p.coat(p.alert, border, Hot, text);
            f.coat(&Shape::new(0, 0, w, h, r), &coat);
        })
    };
    let alert = flash(s, "TaskFlash", 26, r);
    s.stretch("TaskBand.FlashButton", &alert, [m; 4])
        .content([5, 3, 2, 2])
        .text(p.bar_text);

    let ink = |state| p.mark(p.bar, state);
    let more = s.arrows("TaskChevron", &[Side::Right], &TOOL, 9, ink);
    let more_vert = s.arrows("TaskChevronVert", &[Side::Down], &TOOL, 9, ink);
    for (app, pic) in [
        ("TaskBand", &task),
        ("TaskBandVert", &task),
        ("TaskBar", &quiet),
        ("TaskBarVert", &quiet),
    ] {
        s.ini
            .section(&format!("{app}::ToolBar"))
            .nothing()
            .text(p.bar_text);
        for part in ["Button", "DropDownButton"] {
            s.stretch(&format!("{app}::ToolBar.{part}"), pic, [m; 4])
                .content([5, 3, 2, 2])
                .text(p.bar_text);
        }
    }

    let grip = |s: &mut Sheet, name: &str, (w, h): (i32, i32)| {
        s.pic(name, Format::Alpha, 1, (w, h), |_, f| {
            for k in (2..w.max(h) - 2).step_by(3) {
                let (x, y) = if w < h { (2, k) } else { (k, 2) };
                f.rect(x, y, 2, 2, p.bar_text, 0.35);
            }
        })
    };
    let gripper = grip(s, "TaskGripper", (6, 16));
    let gripper_vert = grip(s, "TaskGripperVert", (16, 6));
    for part in ["", ".Band"] {
        s.ini
            .section(&format!("TaskBar::Rebar{part}"))
            .nothing()
            .text(p.bar_text);
    }
    s.stretch("TaskBar::Rebar.Gripper", &gripper, [1; 4]);
    s.stretch("TaskBar::Rebar.GripperVert", &gripper_vert, [1; 4]);
    for (part, glyph) in [("Chevron", &more), ("ChevronVert", &more_vert)] {
        s.stretch(&format!("TaskBar::Rebar.{part}"), &quiet, [m; 4])
            .glyph(glyph);
    }

    // Windows of a group open in a menu.
    s.ini
        .section("TaskBand.GroupCount")
        .nothing()
        .text(p.bar_text);
    let menu = s.pic("GroupMenu", Format::Opaque, 1, (16, 16), |_, f| {
        let coat = Coat::new(Ramp::flat(p.window)).border(p.line);
        f.coat(&Shape::new(0, 0, 16, 16, 0.0), &coat);
    });
    s.stretch("TaskBandGroupMenu::ToolBar", &menu, [2; 4])
        .text(p.text);
    let item = super::menu::item(s);
    s.stretch("TaskBandGroupMenu::ToolBar.Button", &item, [3; 4])
        .content([5, 3, 2, 2])
        .text(p.text);
    s.state_text(
        "TaskBandGroupMenu::ToolBar.Button",
        &[("Hot", p.highlight_text), ("Pressed", p.highlight_text)],
    );
    let alert = s.pic("GroupMenuFlash", Format::Alpha, 1, (w, 22), |_, f| {
        let ramp = Ramp::flat(p.alert).behind(p.text);
        f.coat(&Shape::new(0, 0, w, 22, p.round(3.0)), &Coat::new(ramp));
    });
    s.stretch("TaskBand.FlashButtonGroupMenu", &alert, [m; 4])
        .text(p.text);
}

fn tray(s: &mut Sheet) {
    let p = s.p;
    let edge = edge(s);
    let base = shade_up(p.bar, if p.dark { 0.04 } else { 0.10 });
    let ramp = Ramp::new(base, p.gloss * 0.8).behind(p.bar_text);
    for (app, upright) in [("TrayNotifyHoriz", false), ("TrayNotifyVert", true)] {
        let (w, h) = if upright { (BAR, 40) } else { (40, BAR) };
        let pic = s.pic(app, Format::Opaque, 1, (w, h), |_, f| {
            let shape = Shape::new(-9, -9, w + 18, h + 18, 0.0);
            let coat = Coat::new(ramp).across(upright);
            f.coat(&shape, &coat);
            let light = mix(base, edge, 0.4);
            if upright {
                f.rect(w - 1, 0, 1, h, edge, 1.0);
                f.rect(0, 0, w, 1, edge, 0.8);
                f.rect(0, 1, w, 1, light, 0.5);
            } else {
                f.rect(0, 0, w, 1, edge, 1.0);
                f.rect(0, 0, 1, h, edge, 0.8);
                f.rect(1, 1, 1, h - 1, light, 0.5);
            }
        });
        let m = if upright { [4, 4, 3, 2] } else { [3, 2, 4, 4] };
        let content = if upright {
            [2, 2, 12, 4]
        } else {
            [12, 10, 2, 2]
        };
        s.stretch(&format!("{app}::TrayNotify.Background"), &pic, m)
            .content(content)
            .text(p.bar_text);
    }
    // The button that hides icons. "Open" is the state with all of them.
    let button = |s: &mut Sheet, name: &str, side: Side| -> Pic {
        s.pic(name, Format::Alpha, 3, (19, 20), |i, f| {
            let state = [Normal, Hot, Pressed][i as usize];
            let coat = p.coat(shade_up(p.bar, 0.18), edge, state, None);
            f.coat(&Shape::new(1, 1, 17, 18, p.round(8.5)), &coat);
            f.strokes(&chevron(side, 19, 20, 3.4), 1.8, p.bar_text, 1.0);
        })
    };
    for (app, name, side) in [
        ("TrayNotifyHoriz", "TrayShow", Side::Left),
        ("TrayNotifyHorizOpen", "TrayHide", Side::Right),
        ("TrayNotifyVert", "TrayShowVert", Side::Up),
        ("TrayNotifyVertOpen", "TrayHideVert", Side::Down),
    ] {
        let pic = button(s, name, side);
        s.true_size(&format!("{app}::Button"), &pic);
    }
    s.ini
        .section("TrayNotify::ToolBar")
        .nothing()
        .text(p.bar_text);
    s.ini
        .section("TrayNotify::ToolBar.Button")
        .nothing()
        .text(p.bar_text);
    let font = format!("Tahoma, {}", s.size.font);
    s.ini
        .section("TrayNotify::Clock")
        .nothing()
        .set("Font", font)
        .text(p.bar_text);
}
