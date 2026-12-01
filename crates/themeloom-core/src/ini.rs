//! Line-preserving INI documents, as used for the class/part/state
//! properties of XP visual styles. Edits keep comments, spacing and line
//! endings, so a changed file diffs cleanly against the original.

use crate::color::Rgb;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IniDoc {
    lines: Vec<String>,
    /// Line ending used when the document is serialized.
    eol: &'static str,
}

/// A `key = value` entry with its position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub line: usize,
    pub section: String,
    pub key: String,
    /// Value without trailing comment, trimmed.
    pub value: String,
}

fn split_comment(s: &str) -> (&str, &str) {
    match s.find(';') {
        Some(i) => (&s[..i], &s[i..]),
        None => (s, ""),
    }
}

/// Parses `R G B` (three integers 0..=255 separated by whitespace or commas).
pub fn parse_rgb(value: &str) -> Option<Rgb> {
    let parts: Vec<&str> = value
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|p| !p.is_empty())
        .collect();
    if parts.len() != 3 {
        return None;
    }
    let mut v = [0u8; 3];
    for (i, p) in parts.iter().enumerate() {
        v[i] = p.parse::<u8>().ok()?;
    }
    Some(Rgb(v[0], v[1], v[2]))
}

/// Keys that reference bitmap resources inside the style.
pub fn is_image_key(key: &str) -> bool {
    let k = key.to_ascii_lowercase();
    k == "imagefile"
        || k == "glyphimagefile"
        || (k.starts_with("imagefile") && k[9..].chars().all(|c| c.is_ascii_digit()))
}

impl IniDoc {
    pub fn parse(text: &str) -> Self {
        let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let lines = text
            .split('\n')
            .map(|l| l.strip_suffix('\r').unwrap_or(l).to_string())
            .collect();
        IniDoc { lines, eol }
    }

    pub fn to_text(&self) -> String {
        self.lines.join(self.eol)
    }

    /// Decodes a UTF-16LE `TEXTFILE` resource (with or without BOM).
    pub fn from_utf16le(data: &[u8]) -> Self {
        let mut units: Vec<u16> = data
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        if units.first() == Some(&0xfeff) {
            units.remove(0);
        }
        while units.last() == Some(&0) {
            units.pop();
        }
        Self::parse(&String::from_utf16_lossy(&units))
    }

    pub fn to_utf16le(&self) -> Vec<u8> {
        self.to_text()
            .encode_utf16()
            .flat_map(|u| u.to_le_bytes())
            .collect()
    }

    pub fn line_count(&self) -> usize {
        self.lines.len()
    }

    pub fn entries(&self) -> Vec<Entry> {
        let mut out = Vec::new();
        let mut section = String::new();
        for (i, raw) in self.lines.iter().enumerate() {
            let (body, _) = split_comment(raw);
            let t = body.trim();
            if t.is_empty() {
                continue;
            }
            if t.starts_with('[') {
                if let Some(end) = t.find(']') {
                    section = t[1..end].trim().to_string();
                }
                continue;
            }
            if let Some(eq) = t.find('=') {
                out.push(Entry {
                    line: i,
                    section: section.clone(),
                    key: t[..eq].trim().to_string(),
                    value: t[eq + 1..].trim().to_string(),
                });
            }
        }
        out
    }

    pub fn sections(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for raw in &self.lines {
            let t = split_comment(raw).0.trim();
            if t.starts_with('[') {
                if let Some(end) = t.find(']') {
                    out.push(t[1..end].trim().to_string());
                }
            }
        }
        out
    }

    pub fn get(&self, section: &str, key: &str) -> Option<String> {
        self.entries()
            .into_iter()
            .find(|e| e.section.eq_ignore_ascii_case(section) && e.key.eq_ignore_ascii_case(key))
            .map(|e| e.value)
    }

    /// Replaces the value on a given line, keeping indentation, the spacing
    /// around `=` and any trailing comment.
    pub fn replace_value(&mut self, line: usize, new_value: &str) {
        let raw = &self.lines[line];
        let (body, comment) = split_comment(raw);
        let Some(eq) = body.find('=') else { return };
        let after = &body[eq + 1..];
        let lead_ws: String = after.chars().take_while(|c| c.is_whitespace()).collect();
        let trail_ws: String = after
            .chars()
            .rev()
            .take_while(|c| c.is_whitespace())
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let trail_ws = if comment.is_empty() {
            String::new()
        } else {
            trail_ws
        };
        let rebuilt = format!(
            "{}={}{}{}{}",
            &body[..eq],
            lead_ws,
            new_value,
            trail_ws,
            comment
        );
        self.lines[line] = rebuilt;
    }

    /// Sets a key, appending it to the section (or a new section) if missing.
    pub fn set(&mut self, section: &str, key: &str, value: &str) {
        if let Some(e) = self
            .entries()
            .into_iter()
            .find(|e| e.section.eq_ignore_ascii_case(section) && e.key.eq_ignore_ascii_case(key))
        {
            self.replace_value(e.line, value);
            return;
        }
        // Find the section header, insert after its last entry.
        let mut current = String::new();
        let mut insert_at = None;
        for (i, raw) in self.lines.iter().enumerate() {
            let t = split_comment(raw).0.trim();
            if t.starts_with('[') {
                if let Some(end) = t.find(']') {
                    current = t[1..end].trim().to_string();
                    if current.eq_ignore_ascii_case(section) {
                        insert_at = Some(i + 1);
                    }
                }
            } else if current.eq_ignore_ascii_case(section) && !t.is_empty() {
                insert_at = Some(i + 1);
            }
        }
        let line = format!("{key} = {value}");
        match insert_at {
            Some(i) => self.lines.insert(i, line),
            None => {
                if self.lines.last().is_some_and(|l| !l.is_empty()) {
                    self.lines.push(String::new());
                }
                self.lines.push(format!("[{section}]"));
                self.lines.push(line);
            }
        }
    }

    /// All entries whose value is an RGB color.
    pub fn colors(&self) -> Vec<(Entry, Rgb)> {
        self.entries()
            .into_iter()
            .filter_map(|e| parse_rgb(&e.value).map(|c| (e, c)))
            .collect()
    }

    /// Rewrites every RGB value through `f`. `f` returns `None` to keep a
    /// value. Returns the number of changed lines.
    pub fn map_colors(&mut self, mut f: impl FnMut(&Entry, Rgb) -> Option<Rgb>) -> usize {
        let mut changed = 0;
        for (e, c) in self.colors() {
            if let Some(n) = f(&e, c) {
                if n != c {
                    self.replace_value(e.line, &format!("{} {} {}", n.0, n.1, n.2));
                    changed += 1;
                }
            }
        }
        changed
    }

    /// Image paths referenced by the document, in order of appearance.
    pub fn image_refs(&self) -> Vec<Entry> {
        self.entries()
            .into_iter()
            .filter(|e| is_image_key(&e.key))
            .collect()
    }
}

/// Resource name for an image path, the way packthem derives it:
/// `Blue\button.bmp` becomes `BLUE_BUTTON_BMP`.
pub fn image_resource_name(path: &str) -> String {
    path.trim()
        .chars()
        .map(|c| match c {
            '\\' | '/' | '.' | ' ' | '-' => '_',
            c => c.to_ascii_uppercase(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "; header\r\n[SysMetrics]\r\nActiveCaption = 0 84 227\r\nCaptionFont = Trebuchet MS, 10, bold\r\n\r\n[button.pushbutton]\r\nImageFile = Blue\\button.bmp\r\nFillColorHint = 243 243 239; Average fill color\r\nTransparentColor = 255 0 255\r\n";

    #[test]
    fn parses_entries_and_sections() {
        let d = IniDoc::parse(SAMPLE);
        assert_eq!(d.sections(), ["SysMetrics", "button.pushbutton"]);
        assert_eq!(
            d.get("sysmetrics", "activecaption").as_deref(),
            Some("0 84 227")
        );
        assert_eq!(
            d.get("button.pushbutton", "FillColorHint").as_deref(),
            Some("243 243 239")
        );
        assert_eq!(d.image_refs()[0].value, "Blue\\button.bmp");
    }

    #[test]
    fn untouched_doc_serializes_identically() {
        assert_eq!(IniDoc::parse(SAMPLE).to_text(), SAMPLE);
        let utf16 = IniDoc::parse(SAMPLE).to_utf16le();
        assert_eq!(IniDoc::from_utf16le(&utf16).to_text(), SAMPLE);
    }

    #[test]
    fn replace_keeps_comment_and_spacing() {
        let mut d = IniDoc::parse(SAMPLE);
        let n = d.map_colors(|e, c| (e.key != "TransparentColor").then_some(Rgb(c.2, c.1, c.0)));
        assert_eq!(n, 2);
        let t = d.to_text();
        assert!(t.contains("ActiveCaption = 227 84 0\r\n"));
        assert!(t.contains("FillColorHint = 239 243 243; Average fill color"));
        assert!(t.contains("TransparentColor = 255 0 255"));
    }

    #[test]
    fn set_inserts_and_creates_sections() {
        let mut d = IniDoc::parse(SAMPLE);
        d.set("SysMetrics", "Window", "255 255 255");
        d.set("New.Part", "TextColor", "1 2 3");
        assert_eq!(
            d.get("SysMetrics", "Window").as_deref(),
            Some("255 255 255")
        );
        assert_eq!(d.get("new.part", "textcolor").as_deref(), Some("1 2 3"));
        let t = d.to_text();
        assert!(t.find("Window = 255").unwrap() < t.find("[button.pushbutton]").unwrap());
    }

    #[test]
    fn resource_names() {
        assert_eq!(image_resource_name("Blue\\button.bmp"), "BLUE_BUTTON_BMP");
        assert_eq!(
            image_resource_name("Royale\\StartButton.bmp"),
            "ROYALE_STARTBUTTON_BMP"
        );
    }

    #[test]
    fn rgb_parsing() {
        assert_eq!(parse_rgb("1 2 3"), Some(Rgb(1, 2, 3)));
        assert_eq!(parse_rgb("1, 2, 3"), Some(Rgb(1, 2, 3)));
        assert_eq!(parse_rgb("1 2"), None);
        assert_eq!(parse_rgb("Tahoma, 8, bold"), None);
        assert_eq!(parse_rgb("300 2 3"), None);
    }
}
