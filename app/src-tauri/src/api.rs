//! One entry point for every frontend call: `dispatch(state, command, args)`.
//! The Tauri app exposes it as the `call` command, the dev server over HTTP,
//! so the browser build runs against the very same code.

use std::sync::Mutex;

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use themeloom_core::color::{hue_delta, Adjust, Rgb};
use themeloom_core::render::{render_scene, Align, Labels, SceneKind, Theme};
use themeloom_core::{Dib, VisualStyle};

use crate::session::Session;

pub type Res<T> = Result<T, String>;

pub struct AppState(pub Mutex<Session>);

impl Default for AppState {
    fn default() -> Self {
        AppState(Mutex::new(Session::default()))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SchemeInfo {
    id: String,
    name: String,
    hue: Option<f32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SizeInfo {
    id: String,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Summary {
    open: bool,
    path: Option<String>,
    file_name: Option<String>,
    name: String,
    signed: bool,
    schemes: Vec<SchemeInfo>,
    sizes: Vec<SizeInfo>,
    bitmap_count: usize,
    dirty: bool,
    can_undo: bool,
    can_redo: bool,
    revision: u64,
    previewing: bool,
}

fn summary(s: &Session) -> Summary {
    let mut out = Summary {
        open: false,
        path: s.path.as_ref().map(|p| p.display().to_string()),
        file_name: s
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned()),
        name: String::new(),
        signed: false,
        schemes: vec![],
        sizes: vec![],
        bitmap_count: 0,
        dirty: s.dirty,
        can_undo: s.can_undo(),
        can_redo: s.can_redo(),
        revision: s.revision,
        previewing: s.preview.is_some(),
    };
    // Names and hues come from what the user sees, so a recolor preview
    // shows its effect in the scheme picker too.
    let Some(style) = s.view() else { return out };
    let strings = style.strings();
    out.open = true;
    out.name = style.display_name().unwrap_or_default();
    out.signed = style.was_signed;
    out.bitmap_count = style.bitmap_names().len();
    out.schemes = style
        .color_names()
        .into_iter()
        .map(|id| SchemeInfo {
            name: style.color_display_name(&id).unwrap_or_else(|| id.clone()),
            hue: style.scheme_hue(&id).ok().flatten(),
            id,
        })
        .collect();
    out.sizes = style
        .size_names()
        .into_iter()
        .enumerate()
        .map(|(i, id)| SizeInfo {
            name: strings
                .get(&(3000 + i as u32))
                .cloned()
                .unwrap_or_else(|| id.clone()),
            id,
        })
        .collect();
    out
}

fn png_bytes(width: u32, height: u32, rgba: &[u8]) -> Res<Vec<u8>> {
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

fn data_url(png: &[u8]) -> String {
    format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    )
}

fn variant_resource(style: &VisualStyle, scheme: &str, size: &str) -> Res<String> {
    if scheme.is_empty() {
        return Ok("THEMES_INI".into());
    }
    style
        .variants()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|v| v.color.eq_ignore_ascii_case(scheme) && v.size.eq_ignore_ascii_case(size))
        .map(|v| v.resource)
        .ok_or_else(|| format!("no variant {scheme}/{size}"))
}

fn arg<T: for<'de> Deserialize<'de>>(args: &Value) -> Res<T> {
    serde_json::from_value(args.clone()).map_err(|e| format!("bad arguments: {e}"))
}

#[derive(Deserialize)]
struct PathArg {
    path: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VariantArg {
    scheme: String,
    #[serde(default)]
    size: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BitmapArg {
    name: String,
    /// Key color drawn transparent, as `#rrggbb`.
    transparent: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetValueArg {
    scheme: String,
    #[serde(default)]
    size: String,
    section: String,
    key: String,
    value: String,
    /// Apply to every size of the scheme.
    #[serde(default)]
    all_sizes: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NamesArg {
    name: Option<String>,
    scheme: Option<String>,
    scheme_name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RecolorArg {
    scheme: String,
    target_hue: Option<f32>,
    shift: Option<f32>,
    #[serde(default = "one")]
    saturation: f32,
    #[serde(default)]
    lightness: f32,
    #[serde(default = "default_band")]
    band: f32,
    #[serde(default)]
    all_hues: bool,
}

fn one() -> f32 {
    1.0
}

fn default_band() -> f32 {
    40.0
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExportBitmapArg {
    name: String,
    path: String,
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
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RenderArg {
    scheme: String,
    size: String,
    scene: String,
    width: u32,
    height: u32,
    #[serde(default)]
    labels: LabelsArg,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SectionArg {
    scheme: String,
    size: String,
    section: String,
    #[serde(default)]
    state: String,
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

fn adjust_for(style: &VisualStyle, o: &RecolorArg) -> Res<Adjust> {
    let source = style.scheme_hue(&o.scheme).map_err(|e| e.to_string())?;
    let shift = match (o.shift, o.target_hue, source) {
        (Some(d), _, _) => d,
        (None, Some(t), Some(src)) => hue_delta(src, t),
        _ => 0.0,
    };
    Ok(Adjust {
        hue_shift: shift,
        saturation: o.saturation,
        lightness: o.lightness,
        focus_hue: if o.all_hues { None } else { source },
        focus_width: o.band,
        ..Default::default()
    })
}

fn decode_png(bytes: &[u8]) -> Res<Dib> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("image too large")?];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let mut dib = Dib::new_rgba(info.width, info.height);
    let px = &buf[..info.buffer_size()];
    match info.color_type {
        png::ColorType::Rgba => dib.rgba.copy_from_slice(px),
        png::ColorType::Rgb => {
            for (i, c) in px.chunks_exact(3).enumerate() {
                dib.rgba[i * 4..i * 4 + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for (i, c) in px.chunks_exact(2).enumerate() {
                dib.rgba[i * 4..i * 4 + 4].copy_from_slice(&[c[0], c[0], c[0], c[1]]);
            }
        }
        png::ColorType::Grayscale => {
            for (i, c) in px.iter().enumerate() {
                dib.rgba[i * 4..i * 4 + 4].copy_from_slice(&[*c, *c, *c, 255]);
            }
        }
        png::ColorType::Indexed => return Err("unexpected indexed PNG".into()),
    }
    Ok(dib)
}

/// Runs one command. Everything the frontend can do goes through here.
pub fn dispatch(state: &AppState, cmd: &str, args: Value) -> Res<Value> {
    let mut s = state.0.lock().map_err(|_| "state poisoned")?;
    let to = |v: Summary| serde_json::to_value(v).map_err(|e| e.to_string());
    match cmd {
        "summary" => to(summary(&s)),
        "open" => {
            let a: PathArg = arg(&args)?;
            s.open(a.path.into())?;
            to(summary(&s))
        }
        "close" => {
            *s = Session::default();
            to(summary(&s))
        }
        "ini" => {
            let a: VariantArg = arg(&args)?;
            let style = s.view().ok_or("no style open")?;
            let resource = variant_resource(style, &a.scheme, &a.size)?;
            let doc = style
                .ini(&resource)
                .ok_or_else(|| format!("missing {resource}"))?;
            let mut sections: Vec<Value> = Vec::new();
            let mut current: Option<(String, Vec<Value>)> = None;
            for e in doc.entries() {
                if current.as_ref().map(|c| &c.0) != Some(&e.section) {
                    if let Some((n, en)) = current.take() {
                        sections.push(json!({ "name": n, "entries": en }));
                    }
                    current = Some((e.section.clone(), vec![]));
                }
                current
                    .as_mut()
                    .unwrap()
                    .1
                    .push(json!({ "key": e.key, "value": e.value }));
            }
            if let Some((n, en)) = current {
                sections.push(json!({ "name": n, "entries": en }));
            }
            Ok(json!({ "resource": resource, "sections": sections }))
        }
        "bitmaps" => {
            let style = s.view().ok_or("no style open")?;
            let mut out: Vec<Value> = style
                .bitmap_names()
                .into_iter()
                .filter_map(|name| {
                    style.bitmap(&name).ok().map(|d| {
                        json!({ "name": name, "width": d.width, "height": d.height, "bpp": d.bpp })
                    })
                })
                .collect();
            out.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
            Ok(Value::Array(out))
        }
        "bitmap" => {
            let a: BitmapArg = arg(&args)?;
            let style = s.view().ok_or("no style open")?;
            let mut dib = style.bitmap(&a.name).map_err(|e| e.to_string())?;
            if let Some(k) = a.transparent.as_deref().and_then(Rgb::parse_hex) {
                for px in dib.rgba.chunks_exact_mut(4) {
                    if px[0] == k.0 && px[1] == k.1 && px[2] == k.2 {
                        px[3] = 0;
                    }
                }
            }
            if dib.bpp == 32 && dib.rgba.chunks_exact(4).all(|p| p[3] == 0) {
                dib.rgba.chunks_exact_mut(4).for_each(|p| p[3] = 255);
            }
            let png = png_bytes(dib.width, dib.height, &dib.rgba)?;
            Ok(json!({
                "name": a.name, "width": dib.width, "height": dib.height, "bpp": dib.bpp,
                "png": data_url(&png),
            }))
        }
        "render" => {
            let a: RenderArg = arg(&args)?;
            let style = s.view().ok_or("no style open")?;
            let kind = match a.scene.as_str() {
                "controls" => SceneKind::Controls,
                "startmenu" => SceneKind::StartMenu,
                _ => SceneKind::Desktop,
            };
            let sc = render_scene(
                style,
                &a.scheme,
                &a.size,
                kind,
                a.width,
                a.height,
                &labels(a.labels),
            )?;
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
                        "font": { "family": t.font.family, "size": t.font.size, "bold": t.font.bold, "italic": t.font.italic },
                        "color": t.color.hex(),
                        "shadow": t.shadow.map(|(c, dx, dy)| json!({ "color": c.hex(), "dx": dx, "dy": dy })),
                        "align": match t.align { Align::Left => "left", Align::Center => "center", Align::Right => "right" },
                    })
                })
                .collect();
            Ok(json!({
                "width": sc.canvas.width, "height": sc.canvas.height,
                "png": data_url(&png), "regions": regions, "texts": texts,
                "revision": s.revision,
            }))
        }
        "section" => {
            // Effective properties of one section with their origin, for the inspector.
            let a: SectionArg = arg(&args)?;
            let style = s.view().ok_or("no style open")?;
            let resource = variant_resource(style, &a.scheme, &a.size)?;
            let doc = style
                .ini(&resource)
                .ok_or_else(|| format!("missing {resource}"))?;
            let theme = Theme::new(style, &doc);
            let chain = theme.chain_for(&a.section, &a.state);
            let mut seen = std::collections::BTreeSet::new();
            let mut props = Vec::new();
            for sec in &chain {
                for e in doc
                    .entries()
                    .into_iter()
                    .filter(|e| e.section.eq_ignore_ascii_case(sec))
                {
                    if seen.insert(e.key.to_ascii_lowercase()) {
                        props.push(json!({ "key": e.key, "value": e.value, "from": e.section }));
                    }
                }
            }
            let wanted = if a.state.is_empty() {
                a.section.clone()
            } else {
                format!("{}({})", a.section, a.state)
            };
            let exists = doc
                .sections()
                .iter()
                .any(|x| x.eq_ignore_ascii_case(&wanted));
            Ok(json!({ "section": wanted, "exists": exists, "chain": chain, "props": props }))
        }
        "set_value" => {
            let a: SetValueArg = arg(&args)?;
            s.edit(|style| {
                let resources: Vec<String> = if a.all_sizes && !a.scheme.is_empty() {
                    style
                        .variants()
                        .map_err(|e| e.to_string())?
                        .into_iter()
                        .filter(|v| v.color.eq_ignore_ascii_case(&a.scheme))
                        .map(|v| v.resource)
                        .collect()
                } else {
                    vec![variant_resource(style, &a.scheme, &a.size)?]
                };
                for r in resources {
                    let mut doc = style.ini(&r).ok_or_else(|| format!("missing {r}"))?;
                    doc.set(&a.section, &a.key, &a.value);
                    style.set_ini(&r, &doc);
                }
                Ok(())
            })?;
            to(summary(&s))
        }
        "set_names" => {
            let a: NamesArg = arg(&args)?;
            s.edit(|style| {
                if let Some(n) = a.name.as_deref().filter(|n| !n.trim().is_empty()) {
                    style.set_display_name(n.trim());
                }
                if let (Some(id), Some(n)) = (&a.scheme, a.scheme_name.as_deref()) {
                    if !n.trim().is_empty() {
                        style
                            .set_color_display_name(id, n.trim())
                            .map_err(|e| e.to_string())?;
                    }
                }
                Ok(())
            })?;
            to(summary(&s))
        }
        "preview_recolor" => {
            let a: RecolorArg = arg(&args)?;
            let base = s.current().ok_or("no style open")?.clone();
            let adjust = adjust_for(&base, &a)?;
            let mut preview = base;
            let rep = preview
                .recolor_scheme(&a.scheme, &adjust)
                .map_err(|e| e.to_string())?;
            s.set_preview(preview);
            Ok(json!({
                "summary": summary(&s),
                "shift": adjust.hue_shift,
                "sourceHue": rep.source_hue,
                "bitmapsChanged": rep.bitmaps_changed,
                "iniValuesChanged": rep.ini_values_changed,
            }))
        }
        "commit_preview" => {
            s.commit_preview()?;
            to(summary(&s))
        }
        "cancel_preview" => {
            s.cancel_preview();
            to(summary(&s))
        }
        "undo" => {
            s.undo();
            to(summary(&s))
        }
        "redo" => {
            s.redo();
            to(summary(&s))
        }
        "save" => {
            let a: PathArg = arg(&args)?;
            s.save_as(a.path.into())?;
            to(summary(&s))
        }
        "export_bitmap" => {
            let a: ExportBitmapArg = arg(&args)?;
            let style = s.view().ok_or("no style open")?;
            let dib = style.bitmap(&a.name).map_err(|e| e.to_string())?;
            let bytes = if a.path.to_ascii_lowercase().ends_with(".bmp") {
                dib.to_bmp_file()
            } else {
                png_bytes(dib.width, dib.height, &dib.rgba)?
            };
            std::fs::write(&a.path, bytes).map_err(|e| format!("{}: {e}", a.path))?;
            Ok(Value::Null)
        }
        "replace_bitmap" => {
            let a: ExportBitmapArg = arg(&args)?;
            let bytes = std::fs::read(&a.path).map_err(|e| format!("{}: {e}", a.path))?;
            let new = if bytes.starts_with(b"\x89PNG") {
                decode_png(&bytes)?
            } else {
                Dib::decode(&bytes).map_err(|e| e.to_string())?
            };
            s.edit(|style| {
                let old = style.bitmap(&a.name).map_err(|e| e.to_string())?;
                if (old.width, old.height) != (new.width, new.height) {
                    return Err(format!(
                        "size mismatch: image is {}x{}, the part needs {}x{}",
                        new.width, new.height, old.width, old.height
                    ));
                }
                let mut d = new.clone();
                // Keep 24bpp parts at 24bpp so their transparent key still works.
                d.bpp = if old.bpp == 24 { 24 } else { 32 };
                d.palette.clear();
                d.indices.clear();
                style.set_bitmap(&a.name, &d);
                Ok(())
            })?;
            to(summary(&s))
        }
        "uxtheme_inspect" => {
            let a: PathArg = arg(&args)?;
            let data = std::fs::read(&a.path).map_err(|e| format!("{}: {e}", a.path))?;
            let id = themeloom_core::uxtheme::identify(&data).map_err(|e| e.to_string())?;
            Ok(json!({
                "version": id.build.version,
                "label": id.build.label,
                "patched": id.state == themeloom_core::uxtheme::State::Patched,
            }))
        }
        "uxtheme_patch" => {
            #[derive(Deserialize)]
            struct A {
                input: String,
                output: String,
                #[serde(default)]
                restore: bool,
            }
            let a: A = arg(&args)?;
            use themeloom_core::uxtheme;
            let data = std::fs::read(&a.input).map_err(|e| format!("{}: {e}", a.input))?;
            let out = if a.restore {
                uxtheme::unpatch(&data)
            } else {
                uxtheme::patch(&data).map(|(d, _)| d)
            }
            .map_err(|e| e.to_string())?;
            let id = uxtheme::identify(&out).map_err(|e| e.to_string())?;
            let tmp = format!("{}.themeloom-tmp", a.output);
            std::fs::write(&tmp, &out).map_err(|e| format!("{tmp}: {e}"))?;
            std::fs::rename(&tmp, &a.output).map_err(|e| format!("{}: {e}", a.output))?;
            Ok(json!({
                "version": id.build.version,
                "label": id.build.label,
                "patched": id.state == uxtheme::State::Patched,
                "output": a.output,
            }))
        }
        "parse_color" => {
            let v = args
                .get("value")
                .and_then(Value::as_str)
                .unwrap_or_default();
            Ok(themeloom_core::ini::parse_rgb(v).map_or(Value::Null, |c| Value::String(c.hex())))
        }
        other => Err(format!("unknown command {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_command_is_an_error() {
        let st = AppState::default();
        assert!(dispatch(&st, "nope", Value::Null)
            .unwrap_err()
            .contains("unknown"));
    }

    #[test]
    fn summary_without_style() {
        let st = AppState::default();
        let v = dispatch(&st, "summary", Value::Null).unwrap();
        assert_eq!(v["open"], false);
        assert!(dispatch(&st, "bitmaps", Value::Null).is_err());
    }

    #[test]
    fn bad_arguments_are_reported() {
        let st = AppState::default();
        let e = dispatch(&st, "open", json!({ "nope": 1 })).unwrap_err();
        assert!(e.starts_with("bad arguments"), "{e}");
    }

    fn fixture() -> Option<String> {
        let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../themeloom-fixtures/RoyalNoir.msstyles");
        p.exists().then(|| p.display().to_string())
    }

    #[test]
    fn open_render_recolor_undo() {
        let Some(path) = fixture() else { return };
        let st = AppState::default();
        let v = dispatch(&st, "open", json!({ "path": path })).unwrap();
        assert_eq!(v["schemes"][0]["id"], "NormalColor");
        let original = v["schemes"][0]["hue"].as_f64().unwrap();
        let r = dispatch(
            &st,
            "render",
            json!({ "scheme": "NormalColor", "size": "NormalSize", "scene": "desktop", "width": 640, "height": 480 }),
        )
        .unwrap();
        assert!(r["png"]
            .as_str()
            .unwrap()
            .starts_with("data:image/png;base64,"));
        assert!(r["regions"].as_array().unwrap().len() > 10);

        let sec = dispatch(
            &st,
            "section",
            json!({ "scheme": "NormalColor", "size": "NormalSize", "section": "Window.Caption", "state": "active" }),
        )
        .unwrap();
        let props = sec["props"].as_array().unwrap();
        assert!(props
            .iter()
            .any(|p| p["key"] == "ImageFile" && p["from"] == "Window.Caption"));
        assert!(
            props.iter().any(|p| p["from"] == "Window"),
            "inherits from [Window]"
        );

        let p = dispatch(
            &st,
            "preview_recolor",
            json!({ "scheme": "NormalColor", "targetHue": 275.0 }),
        )
        .unwrap();
        assert!(p["bitmapsChanged"].as_u64().unwrap() > 50);
        assert_eq!(p["summary"]["previewing"], true);
        let hue = p["summary"]["schemes"][0]["hue"].as_f64().unwrap();
        assert!((hue - 275.0).abs() < 12.0, "preview hue {hue}");
        let v = dispatch(&st, "commit_preview", Value::Null).unwrap();
        assert_eq!(v["canUndo"], true);
        let v = dispatch(&st, "undo", Value::Null).unwrap();
        let hue = v["schemes"][0]["hue"].as_f64().unwrap();
        assert!(
            (hue - original).abs() < 0.01,
            "undo restores the blue, got {hue}"
        );
    }
}
