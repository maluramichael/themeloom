//! Window frames, captions and caption buttons.

use themeloom_core::color::Rgb;

use super::color::{legible, mix, text_on, Ramp, WHITE};
use super::paint::{Coat, Format, Image, Shape, Stroke};
use super::sheet::{Sheet, State};

/// Width of the side and lower frames.
const FRAME: i32 = 4;

struct Frame {
    line: Rgb,
    ramp: Ramp,
    lit: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Glyph {
    Close,
    Max,
    Restore,
    Min,
    Help,
}

/// Draws a caption glyph into a square of `s` pixels.
fn draw_glyph(f: &mut Image, g: Glyph, s: i32, c: Rgb, alpha: f32) {
    let e = s as f32;
    let thick = (s / 6).max(1);
    match g {
        Glyph::Close => {
            let (a, b) = (e * 0.16, e * 0.84);
            let lines = [((a, a), (b, b)), ((a, b), (b, a))];
            f.strokes(&lines, e * 0.19, c, alpha);
        }
        Glyph::Max => {
            f.outline(0, 0, s, s, c, alpha);
            f.rect(1, 1, s - 2, thick, c, alpha);
        }
        Glyph::Restore => {
            let (o, b) = (s / 3, s - s / 3);
            // The window behind, without what the one in front covers.
            f.rect(o, 0, b, 1 + thick, c, alpha);
            f.rect(s - 1, 1 + thick, 1, b - 1 - thick, c, alpha);
            f.rect(b + 1, b - 1, s - b - 2, 1, c, alpha);
            f.outline(0, o, b, b, c, alpha);
            f.rect(1, o + 1, b - 2, thick, c, alpha);
        }
        Glyph::Min => f.rect(0, s - 1 - thick, s, 1 + thick, c, alpha),
        Glyph::Help => {
            let at = |x: f32, y: f32| (e * x, e * y);
            let bow: [(f32, f32); 7] = [
                at(0.24, 0.28),
                at(0.34, 0.13),
                at(0.52, 0.09),
                at(0.72, 0.18),
                at(0.74, 0.36),
                at(0.52, 0.52),
                at(0.50, 0.66),
            ];
            let mut lines: Vec<Stroke> = bow.windows(2).map(|w| (w[0], w[1])).collect();
            lines.push((at(0.50, 0.90), at(0.50, 0.91)));
            f.strokes(&lines, e * 0.18, c, alpha);
        }
    }
}

pub fn write(s: &mut Sheet) {
    let p = s.p;
    s.ini
        .section("Window")
        .fill(p.face, None)
        .text(p.caption_text);
    captions(s);
    borders(s);
    s.ini.section("Window.Dialog").fill(p.face, None);
    buttons(s);
}

fn frame(s: &Sheet, active: bool) -> Frame {
    let p = &s.p;
    if active {
        Frame {
            line: p.frame_line,
            ramp: Ramp::new(p.caption, p.gloss).behind(p.caption_text),
            lit: true,
        }
    } else {
        Frame {
            line: p.frame_line_off,
            ramp: Ramp::new(p.caption_off, p.gloss * 0.5).behind(p.caption_off_text),
            lit: false,
        }
    }
}

/// Which borders of the window a caption touches.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// Top and sides; the frame goes on below.
    Top,
    /// Everything: a minimized window is only a caption.
    All,
    /// Nothing: the window fills the screen.
    None,
}

fn captions(s: &mut Sheet) {
    let p = s.p;
    let (large, small) = (s.size.caption_bar + 5, s.size.small_bar + 5);
    let list = [
        ("Caption", "Caption", large, 1.0, Reach::Top),
        ("MinCaption", "CaptionMin", large, 1.0, Reach::All),
        ("MaxCaption", "CaptionMax", large, 1.0, Reach::None),
        ("SmallCaption", "SmallCaption", small, 0.6, Reach::Top),
        ("SmallMinCaption", "SmallCaptionMin", small, 0.6, Reach::All),
        (
            "SmallMaxCaption",
            "SmallCaptionMax",
            small,
            0.6,
            Reach::None,
        ),
    ];
    for (part, name, h, scale, reach) in list {
        let r = p.radius * scale;
        let side = (r.ceil() as i32).max(6) + 2;
        let w = 2 * side + 4;
        let shape = match reach {
            Reach::Top => Shape::new(0, 0, w, h + 40, r).corners([r, r, 0.0, 0.0]),
            Reach::All => Shape::new(0, 0, w, h, r).corners([r, r, 0.0, 0.0]),
            Reach::None => Shape::new(-9, -9, w + 18, h + 18, 0.0),
        };
        // Active, inactive, disabled.
        let frames = [true, false, false].map(|active| frame(s, active));
        let name = s.sized(name);
        let pic = s.pic(&name, Format::Keyed, 3, (w, h), |i, f| {
            let look = &frames[i as usize];
            let coat = Coat {
                border: Some(look.line),
                shine: if look.lit { 0.4 * p.gloss } else { 0.0 },
                halo: (look.lit && p.glow > 0.0).then_some((p.light, 0.35 * p.glow)),
                ..Coat::new(look.ramp)
            };
            f.coat(&shape, &coat);
            // A line of light where the caption meets the window.
            if look.lit && reach != Reach::All {
                for (k, a) in [0.85, 0.35, 0.12].into_iter().enumerate() {
                    f.rect(1, h - 1 - k as i32, w - 2, 1, p.light, a * p.glow);
                }
            }
        });
        let content = [FRAME + 2, FRAME + 2, FRAME, 1];
        let section = s
            .stretch(&format!("Window.{part}"), &pic, [side, side, 6, 5])
            .margins("CaptionMargins", content)
            .content(content)
            .set("ContentAlignment", "Left")
            .color("FillColorHint", p.caption)
            .color("BorderColorHint", p.frame_line)
            .text(p.caption_text);
        if p.gloss > 0.0 && p.caption_text == WHITE {
            section
                .set("TextShadowType", "Single")
                .color("TextShadowColor", mix(p.caption, Rgb(0, 0, 0), 0.7))
                .set("TextShadowOffset", "1, 1");
        }
    }
}

fn borders(s: &mut Sheet) {
    let frames = [frame(s, true), frame(s, false)];
    let p = s.p;
    let far = 40;
    let list = [
        ("FrameLeft", (FRAME, 16), Shape::new(0, -far, far, 99, 0.0)),
        (
            "FrameRight",
            (FRAME, 16),
            Shape::new(FRAME - far, -far, far, 99, 0.0),
        ),
        (
            "FrameBottom",
            (16, FRAME),
            Shape::new(0, FRAME - far, 16, far, 0.0),
        ),
    ];
    for (name, size, shape) in list {
        let pic = s.pic(name, Format::Opaque, 2, size, |i, f| {
            let look = &frames[i as usize];
            let coat = Coat {
                halo: (look.lit && p.glow > 0.0).then_some((p.light, 0.45 * p.glow)),
                ..Coat::new(Ramp::flat(look.ramp.at(1.0))).border(look.line)
            };
            f.coat(&shape, &coat);
        });
        let margins = match name {
            "FrameBottom" => [6, 6, 0, 0],
            _ => [0, 0, 1, 1],
        };
        s.stretch(&format!("Window.{name}"), &pic, margins)
            .color("FillColorHint", p.caption)
            .color("BorderColorHint", p.frame_line);
        s.stretch(&format!("Window.Small{name}"), &pic, margins);
    }
}

/// Normal, hot, pressed and disabled, first in the active window.
fn button_state(i: i32) -> (State, bool) {
    let state = super::sheet::FOUR[i as usize % 4];
    // Under the mouse a button wakes up in any window.
    (state, i < 4 || matches!(state, State::Hot | State::Pressed))
}

fn buttons(s: &mut Sheet) {
    let p = s.p;
    let plain = legible(mix(p.caption, WHITE, 0.12), p.caption_text);
    let quiet = mix(p.caption_off, WHITE, 0.08);
    let b = s.size.caption_bar - 4;
    let small = s.size.small_bar - 4;
    let close = s.sized("CloseButton");
    let other = s.sized("CaptionButton");
    let small_close = s.sized("SmallCloseButton");

    let list = [
        (close, b, p.close),
        (other, b, plain),
        (small_close, small, p.close),
    ];
    let pics = list.map(|(name, size, base)| {
        let r = p.radius.min(size as f32 / 2.0);
        s.pic(&name, Format::Alpha, 8, (size, size), |i, f| {
            let (state, awake) = button_state(i);
            let base = if awake { base } else { quiet };
            let rim = if p.dark { p.light } else { WHITE };
            let border = mix(base, rim, if awake { 0.55 } else { 0.3 });
            let coat = p.coat(base, border, state, None);
            f.coat(&Shape::new(0, 0, size, size, r), &coat);
        })
    });
    let glyph = |s: &mut Sheet, name: &str, g: Glyph, size: i32, base: Rgb| {
        let name = s.sized(name);
        s.pic(&name, Format::Alpha, 8, (size, size), |i, f| {
            let (state, awake) = button_state(i);
            let base = if awake { base } else { quiet };
            let ink = legible(text_on(base), base);
            let alpha = if state == State::Disabled { 0.35 } else { 1.0 };
            draw_glyph(f, g, size, ink, alpha);
        })
    };

    // An odd glyph sits exactly in the middle of an odd button.
    let gs = (b * 9 / 20) | 1;
    let right = FRAME + 2;
    let y = FRAME + 1;
    let column = |n: i32| -(right + n * b + (n - 1) * 2);
    let list = [
        ("CloseButton", "CloseGlyph", Glyph::Close, 1),
        ("MaxButton", "MaxGlyph", Glyph::Max, 2),
        ("RestoreButton", "RestoreGlyph", Glyph::Restore, 2),
        ("HelpButton", "HelpGlyph", Glyph::Help, 2),
        ("MinButton", "MinGlyph", Glyph::Min, 3),
    ];
    let m = (p.radius.ceil() as i32 + 1).clamp(3, b / 2 - 1);
    for (part, name, g, n) in list {
        let (pic, base) = match g {
            Glyph::Close => (&pics[0], p.close),
            _ => (&pics[1], plain),
        };
        let glyph = glyph(s, name, g, gs, base);
        s.stretch(&format!("Window.{part}"), pic, [m; 4])
            .glyph(&glyph)
            .top_right(column(n), y);
    }
    let gs = (small * 11 / 20) | 1;
    let g = glyph(s, "SmallCloseGlyph", Glyph::Close, gs, p.close);
    let m = m.min(small / 2 - 1);
    s.stretch("Window.SmallCloseButton", &pics[2], [m; 4])
        .glyph(&g)
        .top_right(-(FRAME + 1 + small), FRAME + 2);
    s.ini
        .section("Window.SysButton")
        .nothing()
        .set("OffsetType", "TopLeft")
        .set("Offset", format_args!("{}, {}", FRAME + 2, y));

    mdi(s);
}

/// Buttons of a maximized document window, on the menu bar.
fn mdi(s: &mut Sheet) {
    let p = s.p;
    let r = p.round(4.0);
    let pic = s.boxes("MdiButton", &super::sheet::FOUR, (14, 14), r, |state| {
        Some(p.coat(p.control, p.line, state, None))
    });
    let list = [
        ("MDICloseButton", "MdiClose", Glyph::Close, 1),
        ("MDIRestoreButton", "MdiRestore", Glyph::Restore, 2),
        ("MDIMinButton", "MdiMin", Glyph::Min, 3),
    ];
    for (part, name, g, n) in list {
        let glyph = s.pic(name, Format::Alpha, 4, (8, 8), |i, f| {
            let state = super::sheet::FOUR[i as usize];
            draw_glyph(f, g, 8, p.mark(p.control, state), 1.0);
        });
        s.stretch(&format!("Window.{part}"), &pic, [5; 4])
            .glyph(&glyph)
            .top_right(-(2 + 16 * n), 2);
    }
}
