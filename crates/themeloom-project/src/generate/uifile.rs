//! Writes the rules of an Explorer bar, the `UIFILE` text that
//! [`themeloom_core::uifile`] reads.
//!
//! Names of sheets, elements, ids and properties are the ones Explorer looks
//! up in every `shellstyle.dll`. `dtb(handlemap(1), part, state)` draws a part
//! of the style's `ScrollBar`, numbered as in the Windows SDK (`SBP_...`), and
//! `sysmetric()` is `GetSystemMetrics`.

use std::fmt::Write;

use themeloom_core::color::Rgb;
use themeloom_core::UiFile;

pub const CLEAR: &str = "argb(0,0,0,0)";

pub fn rgb(Rgb(r, g, b): Rgb) -> String {
    format!("rgb({r},{g},{b})")
}

/// From top to bottom, or from left to right.
pub fn gradient(Rgb(r, g, b): Rgb, Rgb(x, y, z): Rgb, down: bool) -> String {
    let down = u8::from(down);
    format!("gradient(argb(0,{r},{g},{b}), argb(0,{x},{y},{z}), {down})")
}

/// Left, top, right, bottom, in pixels that grow with the screen's dpi.
pub fn sides([left, top, right, bottom]: [i32; 4]) -> String {
    format!("rect({left}rp,{top}rp,{right}rp,{bottom}rp)")
}

/// The same in pixels of the screen, for borders and the margins of bitmaps.
pub fn pixels([left, top, right, bottom]: [i32; 4]) -> String {
    format!("rect({left},{top},{right},{bottom})")
}

/// An element with an id.
pub fn id(element: &str, id: &str) -> String {
    format!("{element} [id=atom({id})]")
}

#[derive(Default)]
pub struct Rules {
    text: String,
}

impl Rules {
    /// Writes one `<style>` block.
    pub fn sheet(&mut self, name: &str, write: impl FnOnce(&mut Rules)) {
        let _ = write!(self.text, "<style resid={name}>\r\n");
        write(self);
        self.text.push_str("</style>\r\n");
    }

    /// Writes one rule. States follow the element: `button [pressed]`.
    pub fn rule(&mut self, of: &str, values: &[(&str, &str)]) {
        let _ = write!(self.text, "{of}\r\n{{\r\n");
        for (property, value) in values {
            let _ = write!(self.text, "{property}: {value};\r\n");
        }
        self.text.push_str("}\r\n");
    }

    /// The scroll bar next to a long page.
    pub fn scrollbar(&mut self) {
        self.rule("viewer", &[("layoutpos", "nineclient")]);
        self.rule("scrollbar", &[("layoutpos", "ninebottom")]);
        self.rule("scrollbar [vertical]", &[("layoutpos", "nineright")]);
        let part = |part: i32, state: i32| format!("dtb(handlemap(1), {part}, {state})");
        for (i, state) in ["", " [mousefocused]", " [captured]"].iter().enumerate() {
            let state_id = i as i32 + 1;
            // SBP_THUMBBTNVERT and the SBP_GRIPPERVERT on it.
            let (thumb, grip) = (part(3, state_id), part(9, state_id));
            let mut values = vec![("background", thumb.as_str()), ("content", &grip)];
            if i == 0 {
                values.push(("contentalign", "middlecenter"));
            }
            self.rule(&format!("thumb{state}"), &values);
        }
        // SBP_ARROWBTN counts its states on from up to down.
        for (name, number, first, arrow) in [
            ("lineup", 1, 1, true),
            ("linedown", 1, 5, true),
            ("pageup", 7, 1, false),
            ("pagedown", 6, 1, false),
        ] {
            for (i, state) in ["", "[mousefocused]", "[pressed]"].iter().enumerate() {
                let picture = part(number, first + i as i32);
                let mut values = vec![("background", picture.as_str())];
                if arrow && i == 0 {
                    // SM_CXVSCROLL and SM_CYVSCROLL.
                    values.push(("width", "sysmetric(2)"));
                    values.push(("height", "sysmetric(20)"));
                }
                self.rule(&format!("{}{state}", id("repeatbutton", name)), &values);
            }
        }
    }

    pub fn into_file(self) -> UiFile {
        UiFile::new(self.text)
    }
}
