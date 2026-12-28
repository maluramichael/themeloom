//! `UIFILE` resources: the CSS-like text that lays out XP's Explorer bar.
//!
//! ```text
//! <style resid=taskpane>
//! element [id=atom(sectionlist)]
//! {
//! background: gradient(argb(0,123,162,231), argb(0,99,117,214), 1);
//! }
//! </style>
//! ```
//!
//! Colors are changed in place, number by number, so everything else in the
//! text stays as it was. The alpha of an `argb()` only means something outside
//! of `gradient()`: there `argb(0,0,0,0)` is transparent, while Luna's
//! gradients use alpha 0 for colors that are drawn.

use std::ops::Range;

use crate::color::Rgb;

/// The text of one `UIFILE` resource, 8 bits per character.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiFile {
    text: Vec<u8>,
}

/// One `rgb()` or `argb()` value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UiColor {
    pub color: Rgb,
    /// Alpha of an `argb()`.
    pub alpha: Option<u8>,
    pub in_gradient: bool,
    /// Where the three numbers stand in the text.
    channels: [Range<usize>; 3],
}

impl UiColor {
    /// Whether the color is drawn at all.
    pub fn is_visible(&self) -> bool {
        self.in_gradient || self.alpha != Some(0)
    }
}

impl UiFile {
    pub fn new(text: impl Into<Vec<u8>>) -> Self {
        UiFile { text: text.into() }
    }

    pub fn as_bytes(&self) -> &[u8] {
        &self.text
    }

    /// Every color in the order of the text. Values that are not three (or
    /// four) numbers from 0 to 255 are left out.
    pub fn colors(&self) -> Vec<UiColor> {
        let t = &self.text;
        let mut out = Vec::new();
        let mut gradient_end = 0;
        let mut i = 0;
        while i < t.len() {
            if t[i..].starts_with(b"/*") {
                i = comment_end(t, i);
                continue;
            }
            if !is_word(t[i]) {
                i += 1;
                continue;
            }
            let start = i;
            while i < t.len() && is_word(t[i]) {
                i += 1;
            }
            let word = t[start..i].to_ascii_lowercase();
            let mut open = i;
            while t.get(open).is_some_and(|c| c.is_ascii_whitespace()) {
                open += 1;
            }
            if t.get(open) != Some(&b'(') {
                continue;
            }
            match word.as_slice() {
                b"gradient" => gradient_end = closing(t, open),
                b"rgb" | b"argb" => {
                    let end = closing(t, open);
                    let numbers = numbers(t, open + 1..end);
                    let alpha = match (word.len(), numbers.as_deref()) {
                        (3, Some([_, _, _])) => None,
                        (4, Some([a, _, _, _])) => Some(a.0),
                        _ => continue,
                    };
                    let n = numbers.unwrap_or_default();
                    let [r, g, b] = &n[n.len() - 3..] else {
                        continue;
                    };
                    out.push(UiColor {
                        color: Rgb(r.0, g.0, b.0),
                        alpha,
                        in_gradient: start < gradient_end,
                        channels: [r.1.clone(), g.1.clone(), b.1.clone()],
                    });
                    i = end;
                }
                _ => {}
            }
        }
        out
    }

    /// Replaces the color at position `index` of [`UiFile::colors`]. Returns
    /// whether the text changed.
    pub fn set_color(&mut self, index: usize, color: Rgb) -> bool {
        let mut i = 0;
        self.map_colors(|_| {
            i += 1;
            (i == index + 1).then_some(color)
        }) > 0
    }

    /// Calls `f` for every color and writes the ones it returns. Returns how
    /// many colors changed.
    pub fn map_colors(&mut self, mut f: impl FnMut(&UiColor) -> Option<Rgb>) -> usize {
        let new: Vec<(UiColor, Rgb)> = self
            .colors()
            .into_iter()
            .filter_map(|c| f(&c).map(|n| (c, n)))
            .filter(|(c, n)| c.color != *n)
            .collect();
        // Back to front, so the earlier positions stay valid.
        for (c, n) in new.iter().rev() {
            for (range, v) in c.channels.iter().zip([n.0, n.1, n.2]).rev() {
                self.text.splice(range.clone(), v.to_string().into_bytes());
            }
        }
        new.len()
    }

    /// Key colors of the images in the text, the `#FF00FF` in
    /// `rcbmp(110,6,#FF00FF,0,0,1,0)`.
    pub fn image_keys(&self) -> Vec<Rgb> {
        let text = String::from_utf8_lossy(&self.text);
        text.split('#')
            .skip(1)
            .filter_map(|s| s.get(..6).and_then(Rgb::parse_hex))
            .collect()
    }

    /// Replaces the value [`Sheet::get`] finds for this property. Other
    /// elements that share the rule change with it.
    pub fn set_value(&mut self, of: &Selector, property: &str, value: &str) -> Result<(), String> {
        let value = value.trim();
        let plain = value.chars().all(|c| c == ' ' || c.is_ascii_graphic());
        if value.is_empty() || !plain || value.contains([';', '{', '}', '<', '>']) {
            return Err(format!("{value:?} does not work as a value here"));
        }
        if value.contains("/*") || value.contains("*/") {
            return Err("a value cannot contain a comment".into());
        }
        let sheet = self.sheet(&of.sheet);
        let sheet = sheet.ok_or_else(|| format!("no <style resid={}>", of.sheet))?;
        let found = sheet.find(&of.element, &of.id, &of.states(), property);
        let at = found
            .ok_or_else(|| format!("no rule sets {property}"))?
            .at
            .clone();
        self.text.splice(at, value.bytes());
        Ok(())
    }

    /// The rules of `<style resid=name>`.
    pub fn sheet(&self, name: &str) -> Option<Sheet> {
        let text = without_comments(&self.text);
        let lower = text.to_ascii_lowercase();
        let mut from = 0;
        while let Some(at) = lower[from..].find("<style").map(|p| p + from) {
            let open = at + lower[at..].find('>')?;
            let end = lower[open..]
                .find("</style")
                .map_or(text.len(), |p| p + open);
            let id = lower[at..open]
                .split_once("resid")
                .and_then(|(_, r)| r.trim_start().strip_prefix('='))
                .map(|r| r.trim().trim_matches('"'));
            if id == Some(name.to_ascii_lowercase().as_str()) {
                return Some(Sheet::parse(&text[open + 1..end], open + 1));
            }
            from = end;
        }
        None
    }
}

/// One element of a sheet in some states, as the regions of
/// [`crate::render::render_explorer_bar`] name it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selector {
    pub sheet: String,
    pub element: String,
    pub id: String,
    states: Vec<String>,
}

impl Selector {
    /// Reads `sheet.element#id` and states separated by spaces.
    pub fn parse(section: &str, states: &str) -> Option<Selector> {
        let (sheet, rest) = section.split_once('.')?;
        let (element, id) = rest.split_once('#')?;
        Some(Selector {
            sheet: sheet.into(),
            element: element.into(),
            id: id.into(),
            states: states.split_whitespace().map(String::from).collect(),
        })
    }

    fn states(&self) -> Vec<&str> {
        self.states.iter().map(String::as_str).collect()
    }
}

/// The rules of one `<style>` block.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sheet {
    rules: Vec<Rule>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Rule {
    element: String,
    id: Option<String>,
    states: Vec<String>,
    values: Vec<Value>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Value {
    property: String,
    text: String,
    /// Where the value stands in the text of the file.
    at: Range<usize>,
}

impl Sheet {
    /// `offset` is the position of `text` in the file.
    fn parse(text: &str, offset: usize) -> Sheet {
        let mut rules = Vec::new();
        let mut next = offset;
        for block in text.split('}') {
            let start = next;
            next += block.len() + 1;
            let Some((selector, body)) = block.split_once('{') else {
                continue;
            };
            let selector = selector.to_ascii_lowercase();
            let mut parts = selector.split('[');
            let mut rule = Rule {
                element: parts.next().unwrap_or_default().trim().to_string(),
                id: None,
                states: Vec::new(),
                values: Vec::new(),
            };
            for p in parts {
                let p = p.trim().trim_end_matches(']').trim();
                match p.split_once('=') {
                    Some((k, v)) if k.trim() == "id" => {
                        let v = v.trim();
                        let atom = v.strip_prefix("atom(").and_then(|v| v.strip_suffix(')'));
                        rule.id = Some(atom.unwrap_or(v).trim().to_string());
                    }
                    _ => rule.states.push(p.to_string()),
                }
            }
            let mut at = start + block.len() - body.len();
            for line in body.split(';') {
                if let Some((k, v)) = line.split_once(':') {
                    let lead = v.len() - v.trim_start().len();
                    let from = at + k.len() + 1 + lead;
                    rule.values.push(Value {
                        property: k.trim().to_ascii_lowercase(),
                        text: v.trim().to_string(),
                        at: from..from + v.trim().len(),
                    });
                }
                at += line.len() + 1;
            }
            rules.push(rule);
        }
        Sheet { rules }
    }

    /// Value of a property for an element with this id in these states. The
    /// most specific rule wins, the later one among equals.
    pub fn get(&self, element: &str, id: &str, states: &[&str], property: &str) -> Option<&str> {
        self.find(element, id, states, property)
            .map(|v| v.text.as_str())
    }

    /// Every property an element has, with its value, in the order of the text.
    pub fn properties(&self, of: &Selector) -> Vec<(&str, &str)> {
        let states = of.states();
        let mut out: Vec<(&str, &str)> = Vec::new();
        for (_, v) in self.matching(&of.element, &of.id, &states) {
            if out.iter().all(|(p, _)| *p != v.property) {
                let value = self.get(&of.element, &of.id, &states, &v.property);
                out.push((&v.property, value.unwrap_or_default()));
            }
        }
        out
    }

    /// Values of the rules that apply, with the rank of their rule.
    fn matching(&self, element: &str, id: &str, states: &[&str]) -> Vec<((bool, usize), &Value)> {
        let applies = |r: &&Rule| {
            r.element.eq_ignore_ascii_case(element)
                && r.id.as_ref().map_or(true, |i| i.eq_ignore_ascii_case(id))
                && r.states.iter().all(|s| states.contains(&s.as_str()))
        };
        let rules = self.rules.iter().filter(applies);
        let values = rules.flat_map(|r| {
            let rank = (r.id.is_some(), r.states.len());
            r.values.iter().map(move |v| (rank, v))
        });
        values.collect()
    }

    fn find(&self, element: &str, id: &str, states: &[&str], property: &str) -> Option<&Value> {
        self.matching(element, id, states)
            .into_iter()
            .filter(|(_, v)| v.property == property)
            .max_by_key(|(rank, _)| *rank)
            .map(|(_, v)| v)
    }
}

/// Name and arguments of `name(a, b(c, d), e)`.
pub(crate) fn call(value: &str) -> Option<(String, Vec<&str>)> {
    let (name, rest) = value.split_once('(')?;
    let mut depth = 0;
    let mut start = 0;
    let mut args = Vec::new();
    for (i, c) in rest.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => {
                args.push(rest[start..i].trim());
                return Some((name.trim().to_ascii_lowercase(), args));
            }
            ')' => depth -= 1,
            ',' if depth == 0 => {
                args.push(rest[start..i].trim());
                start = i + 1;
            }
            _ => {}
        }
    }
    None
}

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// Position after the comment that starts at `at`.
fn comment_end(t: &[u8], at: usize) -> usize {
    t[at + 2..]
        .windows(2)
        .position(|w| w == b"*/")
        .map_or(t.len(), |p| at + 2 + p + 2)
}

/// Position of the bracket that closes the one at `open`, or the text's end.
fn closing(t: &[u8], open: usize) -> usize {
    let mut depth = 0;
    for (i, c) in t.iter().enumerate().skip(open) {
        match c {
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
    }
    t.len()
}

/// The comma separated numbers in `range` with their positions.
fn numbers(t: &[u8], range: Range<usize>) -> Option<Vec<(u8, Range<usize>)>> {
    let mut out = Vec::new();
    let mut start = range.start;
    for part in t.get(range)?.split(|c| *c == b',') {
        let lead = part.iter().take_while(|c| c.is_ascii_whitespace()).count();
        let digits = part.trim_ascii();
        let value = std::str::from_utf8(digits).ok()?.parse().ok()?;
        let at = start + lead;
        out.push((value, at..at + digits.len()));
        start += part.len() + 1;
    }
    Some(out)
}

/// The text with spaces in place of comments and `?` for anything that is not
/// ASCII, so every position is the same as in the file.
fn without_comments(t: &[u8]) -> String {
    let mut out = String::with_capacity(t.len());
    while out.len() < t.len() {
        let i = out.len();
        if t[i..].starts_with(b"/*") {
            out.extend(std::iter::repeat(' ').take(comment_end(t, i) - i));
        } else {
            out.push(if t[i].is_ascii() { t[i].into() } else { '?' });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "<style resid=pane>\r\n\
        element\r\n{\r\nbackground: argb(0,0,0,0);\r\n}\r\n\
        /* rgb(1,2,3) */\r\n\
        element [id=atom(list)]\r\n{\r\n\
        background: gradient(argb(0,123,162,231), argb(0, 99,117,214), 1);\r\n\
        bordercolor: RGB (198, 211,247);\r\n}\r\n\
        element [id=atom(list)][selected]\r\n{\r\nbordercolor: white;\r\n}\r\n\
        button [id=atom(head)]\r\n{\r\n\
        background: rcbmp(110,6,#FF00FF,0,0,1,0);\r\nforeground: rgb(300,0,0);\r\n}\r\n\
        </style>\r\n<style resid=other>\r\nelement\r\n{\r\ncolor: rgb(9,8,7);\r\n}\r\n</style>\r\n";

    #[test]
    fn finds_colors_and_knows_which_are_drawn() {
        let found: Vec<_> = UiFile::new(TEXT)
            .colors()
            .iter()
            .map(|c| (c.color, c.alpha, c.in_gradient, c.is_visible()))
            .collect();
        assert_eq!(
            found,
            [
                (Rgb(0, 0, 0), Some(0), false, false),
                (Rgb(123, 162, 231), Some(0), true, true),
                (Rgb(99, 117, 214), Some(0), true, true),
                (Rgb(198, 211, 247), None, false, true),
                (Rgb(9, 8, 7), None, false, true),
            ]
        );
    }

    #[test]
    fn changes_only_the_numbers() {
        let mut f = UiFile::new(TEXT);
        assert!(f.set_color(3, Rgb(1, 20, 0)));
        assert!(f.set_color(2, Rgb(200, 7, 8)));
        assert!(!f.set_color(2, Rgb(200, 7, 8)));
        assert!(!f.set_color(5, Rgb(1, 1, 1)));
        let want = TEXT
            .replace("RGB (198, 211,247)", "RGB (1, 20,0)")
            .replace("argb(0, 99,117,214)", "argb(0, 200,7,8)");
        assert_eq!(String::from_utf8_lossy(f.as_bytes()), want);
    }

    #[test]
    fn sets_a_value_where_it_stands() {
        let list = Selector::parse("pane.element#list", "").unwrap();
        let selected = Selector::parse("pane.element#list", "selected").unwrap();
        let mut f = UiFile::new([b"/* \xe4 */", TEXT.as_bytes()].concat());
        let before = f.as_bytes().to_vec();
        f.set_value(&selected, "bordercolor", "rgb(1,2,3)").unwrap();
        f.set_value(&list, "bordercolor", " rgb(4,5,6) ").unwrap();
        let s = f.sheet("pane").unwrap();
        assert_eq!(
            s.properties(&selected),
            [
                (
                    "background",
                    s.get("element", "list", &[], "background").unwrap()
                ),
                ("bordercolor", "rgb(1,2,3)"),
            ]
        );
        assert_eq!(
            s.get("element", "list", &[], "bordercolor"),
            Some("rgb(4,5,6)")
        );
        let text = f.as_bytes().to_vec();
        assert!(f.set_value(&list, "padding", "1").is_err(), "no such rule");
        for bad in ["", "red; x: y", "a } b", "/* x", "\u{e4}", "a\nb"] {
            assert!(f.set_value(&list, "bordercolor", bad).is_err(), "{bad:?}");
        }
        assert_eq!(f.as_bytes(), text);
        f.set_value(&selected, "bordercolor", "white").unwrap();
        f.set_value(&list, "bordercolor", "RGB (198, 211,247)")
            .unwrap();
        assert_eq!(f.as_bytes(), before);
    }

    #[test]
    fn broken_text_does_not_panic() {
        for t in [
            "rgb(",
            "rgb(1,2",
            "argb(1,2,3)",
            "gradient(rgb(1,2,3)",
            "/*",
            "/* x *",
            "#12",
        ] {
            let f = UiFile::new(t);
            f.image_keys();
            f.sheet("x");
            assert!(f.colors().len() <= 1, "{t}");
        }
        let f = UiFile::new(&b"\xff\xfe<style resid=x> a { b: \xe4 } "[..]);
        assert!(f.sheet("x").unwrap().get("a", "", &[], "b").is_some());
    }

    #[test]
    fn the_most_specific_rule_wins() {
        let f = UiFile::new(TEXT);
        let s = f.sheet("Pane").unwrap();
        let get = |id, states: &[&str], p| s.get("element", id, states, p);
        assert_eq!(get("x", &[], "background"), Some("argb(0,0,0,0)"));
        assert_eq!(get("list", &[], "bordercolor"), Some("RGB (198, 211,247)"));
        assert_eq!(get("list", &["selected"], "bordercolor"), Some("white"));
        assert!(get("list", &["selected"], "background")
            .unwrap()
            .starts_with("gradient"));
        assert_eq!(get("list", &[], "padding"), None);
        assert!(f.sheet("missing").is_none());
        assert_eq!(f.image_keys(), [Rgb::MAGENTA]);
        let (name, args) = call(get("list", &[], "background").unwrap()).unwrap();
        assert_eq!((name.as_str(), args.len(), args[2]), ("gradient", 3, "1"));
    }
}
