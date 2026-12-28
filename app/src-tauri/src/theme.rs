//! Whole themes: drawing a new style, wallpaper, cursors and sounds, export.

use std::path::Path;

use serde::Deserialize;
use serde_json::{json, Value};
use themeloom_core::color::Rgb;
use themeloom_project::{Look, Position, Project, Slot, MAX_RADIUS};

use crate::api::Res;

#[derive(Deserialize)]
struct LookArg {
    color: String,
    gloss: f32,
    radius: f32,
    glow: f32,
    dark: bool,
}

#[derive(Deserialize)]
pub struct GenerateArg {
    #[serde(default)]
    name: String,
    look: LookArg,
}

/// The ready-made looks and the limits of the controls.
pub fn looks() -> Value {
    let presets = Look::PRESETS.iter().filter_map(|id| {
        let l = Look::preset(id)?;
        // Through text, so 0.35 does not become 0.3499999940395355.
        let number = |n: f32| n.to_string().parse::<f64>().unwrap_or_default();
        Some(json!({ "id": id, "look": {
            "color": l.color.hex(), "gloss": number(l.gloss), "radius": number(l.radius),
            "glow": number(l.glow), "dark": l.dark,
        }}))
    });
    json!({ "presets": presets.collect::<Vec<_>>(), "maxRadius": MAX_RADIUS })
}

pub fn generate(a: GenerateArg) -> Res<Project> {
    let l = a.look;
    let look = Look {
        color: Rgb::parse_hex(&l.color).ok_or_else(|| format!("{} is no color", l.color))?,
        gloss: l.gloss,
        radius: l.radius,
        glow: l.glow,
        dark: l.dark,
    };
    // Characters the generator refuses, because they end a line in an INI file.
    let name = a.name.replace([';', '\n', '\r', '\0'], " ");
    let name = match name.trim() {
        "" => "Theme",
        n => n,
    };
    Project::generate(name, &look)
}

/// `base` with a newly drawn style. Wallpaper, cursors and sounds stay.
pub fn regenerate(base: &Project, a: GenerateArg) -> Res<Project> {
    let name = base.style.display_name().unwrap_or_default();
    let mut doc = generate(GenerateArg { name, ..a })?;
    doc.desktop.clone_from(&base.desktop);
    doc.logon.clone_from(&base.logon);
    Ok(doc)
}

/// Wallpaper, cursors and sounds of a document by file name.
pub fn desktop_info(doc: &Project) -> Value {
    let t = doc.desktop.as_ref().map(|d| d.table.clone());
    let t = t.unwrap_or_default();
    json!({
        "wallpaper": t.wallpaper,
        "wallpaperPosition": t.wallpaper_position,
        "cursors": t.cursors,
        "sounds": t.sounds,
    })
}

/// One change: a file for a slot (none: empty the slot), or the position of
/// the wallpaper.
#[derive(Deserialize)]
#[serde(tag = "slot", rename_all = "lowercase")]
pub enum DesktopArg {
    Wallpaper { path: Option<String> },
    Cursor { key: String, path: Option<String> },
    Sound { key: String, path: Option<String> },
    Position { value: Position },
}

pub fn set_desktop(doc: &mut Project, a: DesktopArg) -> Res<()> {
    let desktop = doc.desktop.get_or_insert_with(Default::default);
    let (slot, path) = match a {
        DesktopArg::Position { value } => {
            desktop.table.wallpaper_position = value;
            return Ok(());
        }
        DesktopArg::Wallpaper { path } => (Slot::Wallpaper, path),
        DesktopArg::Cursor { key, path } => (Slot::Cursor(key), path),
        DesktopArg::Sound { key, path } => (Slot::Sound(key), path),
    };
    let Some(path) = path else {
        return desktop.assign(&slot, None);
    };
    let data = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
    let name = Path::new(&path).file_name().unwrap_or_default();
    desktop.assign(&slot, Some((&name.to_string_lossy(), data)))
}

#[derive(Deserialize)]
pub struct ExportArg {
    /// A new or empty folder, or a file ending in `.zip`.
    path: String,
    installer: bool,
}

pub fn export(doc: &Project, a: &ExportArg) -> Res<Value> {
    doc.check_images()?;
    let package = doc.package_with(a.installer).map_err(|e| e.to_string())?;
    package
        .write(Path::new(&a.path))
        .map_err(|e| e.to_string())?;
    let files: Vec<&String> = package.files().keys().collect();
    Ok(json!({ "name": package.name, "files": files }))
}
