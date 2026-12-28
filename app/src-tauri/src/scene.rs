//! Preview scenes and images as the frontend gets them.

use base64::Engine;
use serde::Deserialize;
use serde_json::{json, Value};
use themeloom_core::render::{
    render_explorer_bar, render_scene, Align, ExplorerLabels, Labels, SceneKind,
};
use themeloom_project::Project;

use crate::api::Res;

pub fn png_bytes(width: u32, height: u32, rgba: &[u8]) -> Res<Vec<u8>> {
    let mut buf = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut buf, width, height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        // Previews are re-rendered constantly; speed beats size here.
        enc.set_compression(png::Compression::Fast);
        let mut w = enc.write_header().map_err(|e| e.to_string())?;
        w.write_image_data(rgba).map_err(|e| e.to_string())?;
    }
    Ok(buf)
}

pub fn data_url(png: &[u8]) -> String {
    format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    )
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct LabelsArg {
    active_window: Option<String>,
    inactive_window: Option<String>,
    start: Option<String>,
    ok: Option<String>,
    cancel: Option<String>,
    apply: Option<String>,
    option: Option<String>,
    group: Option<String>,
    tabs: Option<[String; 3]>,
    states: Option<[String; 5]>,
    user: Option<String>,
    all_programs: Option<String>,
    log_off: Option<String>,
    turn_off: Option<String>,
    programs: Option<Vec<String>>,
    places: Option<Vec<String>>,
    all_programs_menu: Option<Vec<String>>,
    explorer: Option<ExplorerArg>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderArg {
    /// The first one if left out.
    scheme: Option<String>,
    size: Option<String>,
    scene: String,
    width: u32,
    height: u32,
    #[serde(default)]
    labels: LabelsArg,
}

/// Texts of the Explorer bar, see [`ExplorerLabels`].
#[derive(Deserialize)]
struct ExplorerArg {
    special: SectionArg,
    tasks: SectionArg,
    places: SectionArg,
    details: String,
    page: [String; 3],
}

#[derive(Deserialize)]
struct SectionArg {
    title: String,
    items: Vec<String>,
}

fn explorer_labels(a: Option<ExplorerArg>) -> ExplorerLabels {
    let Some(a) = a else {
        return ExplorerLabels::default();
    };
    let section = |s: SectionArg| (s.title, s.items);
    ExplorerLabels {
        special: section(a.special),
        tasks: section(a.tasks),
        places: section(a.places),
        details: a.details,
        page: a.page,
    }
}

fn labels(a: LabelsArg) -> Labels {
    let mut l = Labels::default();
    macro_rules! take {
        ($($f:ident),*) => { $( if let Some(v) = a.$f { l.$f = v; } )* };
    }
    take!(
        active_window,
        inactive_window,
        start,
        ok,
        cancel,
        apply,
        option,
        group,
        tabs,
        states,
        user,
        all_programs,
        log_off,
        turn_off,
        programs,
        places,
        all_programs_menu
    );
    l.clock = {
        // Local wall-clock time is not available without extra crates; a
        // fixed time keeps screenshots reproducible anyway.
        "12:00".into()
    };
    l
}

/// Draws one scene of a document.
pub fn render(doc: &Project, a: RenderArg, revision: u64) -> Res<Value> {
    let style = &doc.style;
    let first = |names: Vec<String>| names.into_iter().next().unwrap_or_default();
    let scheme = a.scheme.unwrap_or_else(|| first(style.color_names()));
    let size = a.size.unwrap_or_else(|| first(style.size_names()));
    let kind = match a.scene.as_str() {
        "explorerbar" => None,
        "controls" => Some(SceneKind::Controls),
        "startmenu" => Some(SceneKind::StartMenu),
        _ => Some(SceneKind::Desktop),
    };
    let sc = match kind {
        Some(kind) => {
            let labels = labels(a.labels);
            render_scene(style, &scheme, &size, kind, a.width, a.height, &labels)?
        }
        None => {
            let shell = doc.shell_of(&scheme);
            let shell = shell.ok_or_else(|| format!("no Explorer bar for {scheme}"))?;
            let labels = explorer_labels(a.labels.explorer);
            render_explorer_bar(shell, a.width, a.height, &labels)?
        }
    };
    let png = png_bytes(sc.canvas.width, sc.canvas.height, &sc.canvas.rgba)?;
    let regions: Vec<Value> = sc
                .regions
                .iter()
                .map(|r| json!({ "x": r.rect.x, "y": r.rect.y, "w": r.rect.w, "h": r.rect.h, "section": r.section, "state": r.state }))
                .collect();
    let texts: Vec<Value> = sc
                .texts
                .iter()
                .map(|t| {
                    json!({
                        "x": t.rect.x, "y": t.rect.y, "w": t.rect.w, "h": t.rect.h,
                        "text": t.text,
                        "font": { "family": t.font.family, "size": t.font.size, "bold": t.font.bold, "italic": t.font.italic, "underline": t.font.underline },
                        "color": t.color.hex(),
                        "shadow": t.shadow.map(|(c, dx, dy)| json!({ "color": c.hex(), "dx": dx, "dy": dy })),
                        "align": match t.align { Align::Left => "left", Align::Center => "center", Align::Right => "right" },
                    })
                })
                .collect();
    Ok(json!({
        "width": sc.canvas.width, "height": sc.canvas.height,
        "png": data_url(&png), "regions": regions, "texts": texts,
        "revision": revision,
    }))
}
