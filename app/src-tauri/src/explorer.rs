//! The Explorer bar in the inspector: rules of one element of the
//! `shellstyle.dll`.

use serde::Deserialize;
use serde_json::{json, Value};
use themeloom_core::color::Rgb;
use themeloom_core::shellstyle::Resource;
use themeloom_core::{Selector, ShellStyle, UiFile};
use themeloom_project::Project;

use crate::api::Res;
use crate::scene::{data_url, png_bytes};

/// An element as the regions of the scene name it.
#[derive(Deserialize)]
pub struct PartArg {
    scheme: String,
    section: String,
    #[serde(default)]
    state: String,
}

impl PartArg {
    fn selector(&self) -> Res<Selector> {
        Selector::parse(&self.section, &self.state)
            .ok_or_else(|| format!("{} is no part of the Explorer bar", self.section))
    }
}

#[derive(Deserialize)]
pub struct ValueArg {
    #[serde(flatten)]
    part: PartArg,
    key: String,
    /// The whole value, or a color, with `index`: the color to replace in it.
    value: String,
    index: Option<usize>,
}

fn describe(shell: &ShellStyle, key: &str, value: &str) -> Res<Value> {
    let colors: Vec<String> = UiFile::new(value)
        .colors()
        .iter()
        .map(|c| c.color.hex())
        .collect();
    let mut out = json!({ "key": key, "value": value, "colors": colors });
    match shell.resource(value) {
        Some(Resource::Image(d)) => {
            let png = png_bytes(d.width, d.height, &d.rgba)?;
            out["image"] = json!({ "width": d.width, "height": d.height, "png": data_url(&png) });
        }
        Some(Resource::Text(t)) => out["text"] = json!(t),
        None => {}
    }
    Ok(out)
}

/// Properties of an element, with the images and texts they name.
pub fn part(doc: &Project, a: &PartArg) -> Res<Value> {
    let shell = doc.shell_of(&a.scheme);
    let shell = shell.ok_or_else(|| format!("no Explorer bar for {}", a.scheme))?;
    let props = shell.properties(&a.selector()?).unwrap_or_default();
    let props: Res<Vec<Value>> = props.iter().map(|(k, v)| describe(shell, k, v)).collect();
    Ok(json!({ "section": a.section, "state": a.state, "props": props? }))
}

pub fn set_value(doc: &mut Project, a: &ValueArg) -> Res<()> {
    let of = a.part.selector()?;
    let scheme = &a.part.scheme;
    let mut shells = doc.shell.iter_mut();
    let shell = shells.find(|(id, _)| id.eq_ignore_ascii_case(scheme));
    let (_, shell) = shell.ok_or_else(|| format!("no Explorer bar for {scheme}"))?;
    let Some(index) = a.index else {
        return shell.set_value(&of, &a.key, &a.value);
    };
    let color = Rgb::parse_hex(&a.value).ok_or_else(|| format!("{} is no color", a.value))?;
    let props = shell.properties(&of).unwrap_or_default();
    let old = props.iter().find(|(k, _)| *k == a.key);
    let (_, old) = old.ok_or_else(|| format!("no rule sets {}", a.key))?;
    let mut value = UiFile::new(old.as_str());
    value.set_color(index, color);
    shell.set_value(&of, &a.key, &String::from_utf8_lossy(value.as_bytes()))
}
