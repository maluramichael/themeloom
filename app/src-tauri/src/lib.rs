//! Tauri command layer. The frontend talks to the core only through the
//! commands below; the API is documented in `docs/app-api.md`.

mod session;

use std::sync::Mutex;

use base64::Engine;
use serde::{Deserialize, Serialize};
use session::Session;
use tauri::State;
use themeloom_core::color::{hue_delta, Adjust, Rgb};
use themeloom_core::Dib;

type Res<T> = Result<T, String>;

pub struct AppState(pub Mutex<Session>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SchemeInfo {
    id: String,
    name: String,
    hue: Option<f32>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SizeInfo {
    id: String,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IniEntry {
    line: usize,
    key: String,
    value: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IniSection {
    name: String,
    entries: Vec<IniEntry>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IniData {
    resource: String,
    sections: Vec<IniSection>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BitmapInfo {
    name: String,
    width: u32,
    height: u32,
    bpp: u16,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BitmapData {
    name: String,
    width: u32,
    height: u32,
    bpp: u16,
    /// `data:image/png;base64,...`
    png: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecolorOptions {
    scheme: String,
    /// Target hue in degrees. Ignored when `shift` is set.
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecolorResult {
    summary: Summary,
    shift: f32,
    bitmaps_changed: usize,
    ini_values_changed: usize,
}

fn summary(s: &Session) -> Summary {
    let Some(style) = s.current() else {
        return Summary {
            path: None,
            file_name: None,
            name: String::new(),
            signed: false,
            schemes: vec![],
            sizes: vec![],
            bitmap_count: 0,
            dirty: false,
            can_undo: false,
            can_redo: false,
            revision: s.revision,
            previewing: false,
        };
    };
    let strings = style.strings();
    let schemes = style
        .color_names()
        .into_iter()
        .map(|id| SchemeInfo {
            name: style.color_display_name(&id).unwrap_or_else(|| id.clone()),
            hue: style.scheme_hue(&id).ok().flatten(),
            id,
        })
        .collect();
    let sizes = style
        .size_names()
        .into_iter()
        .enumerate()
        .map(|(i, id)| SizeInfo {
            name: strings.get(&(3000 + i as u32)).cloned().unwrap_or_else(|| id.clone()),
            id,
        })
        .collect();
    Summary {
        path: s.path.as_ref().map(|p| p.display().to_string()),
        file_name: s
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned()),
        name: style.display_name().unwrap_or_default(),
        signed: style.was_signed,
        schemes,
        sizes,
        bitmap_count: style.bitmap_names().len(),
        dirty: s.dirty,
        can_undo: s.can_undo(),
        can_redo: s.can_redo(),
        revision: s.revision,
        previewing: s.preview.is_some(),
    }
}

fn png_data_url(dib: &Dib) -> Res<String> {
    let mut buf = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut buf, dib.width, dib.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().map_err(|e| e.to_string())?;
        w.write_image_data(&dib.rgba).map_err(|e| e.to_string())?;
    }
    Ok(format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&buf)
    ))
}

#[tauri::command]
fn get_summary(state: State<AppState>) -> Summary {
    summary(&state.0.lock().unwrap())
}

#[tauri::command]
fn open_style(path: String, state: State<AppState>) -> Res<Summary> {
    let mut s = state.0.lock().unwrap();
    s.open(path.into())?;
    Ok(summary(&s))
}

#[tauri::command]
fn close_style(state: State<AppState>) -> Summary {
    let mut s = state.0.lock().unwrap();
    *s = Session::default();
    summary(&s)
}

#[tauri::command]
fn get_ini(scheme: String, size: String, state: State<AppState>) -> Res<IniData> {
    let s = state.0.lock().unwrap();
    let style = s.current().ok_or("no style open")?;
    let resource = if scheme.is_empty() {
        "THEMES_INI".to_string()
    } else {
        style
            .variants()
            .map_err(|e| e.to_string())?
            .into_iter()
            .find(|v| v.color.eq_ignore_ascii_case(&scheme) && v.size.eq_ignore_ascii_case(&size))
            .ok_or_else(|| format!("no variant {scheme}/{size}"))?
            .resource
    };
    let doc = style.ini(&resource).ok_or_else(|| format!("missing {resource}"))?;
    let mut sections: Vec<IniSection> = Vec::new();
    for e in doc.entries() {
        if sections.last().map(|s| &s.name) != Some(&e.section) {
            sections.push(IniSection {
                name: e.section.clone(),
                entries: vec![],
            });
        }
        sections.last_mut().unwrap().entries.push(IniEntry {
            line: e.line,
            key: e.key,
            value: e.value,
        });
    }
    Ok(IniData { resource, sections })
}

#[tauri::command]
fn list_bitmaps(state: State<AppState>) -> Res<Vec<BitmapInfo>> {
    let s = state.0.lock().unwrap();
    let style = s.current().ok_or("no style open")?;
    let mut out = Vec::new();
    for name in style.bitmap_names() {
        if let Ok(d) = style.bitmap(&name) {
            out.push(BitmapInfo {
                name,
                width: d.width,
                height: d.height,
                bpp: d.bpp,
            });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// A bitmap as PNG. With `transparent`, pixels of exactly that color become
/// fully transparent (how XP draws parts with `Transparent = true`).
#[tauri::command]
fn get_bitmap(name: String, transparent: Option<[u8; 3]>, state: State<AppState>) -> Res<BitmapData> {
    let s = state.0.lock().unwrap();
    let style = s.view().ok_or("no style open")?;
    let mut dib = style.bitmap(&name).map_err(|e| e.to_string())?;
    if let Some([r, g, b]) = transparent {
        for px in dib.rgba.chunks_exact_mut(4) {
            if px[0] == r && px[1] == g && px[2] == b {
                px[3] = 0;
            }
        }
    }
    Ok(BitmapData {
        png: png_data_url(&dib)?,
        name,
        width: dib.width,
        height: dib.height,
        bpp: dib.bpp,
    })
}

#[tauri::command]
fn set_value(resource: String, section: String, key: String, value: String, state: State<AppState>) -> Res<Summary> {
    let mut s = state.0.lock().unwrap();
    s.edit(|style| {
        let mut doc = style.ini(&resource).ok_or_else(|| format!("missing {resource}"))?;
        doc.set(&section, &key, &value);
        style.set_ini(&resource, &doc);
        Ok(())
    })?;
    Ok(summary(&s))
}

/// Sets a value in every size variant of a scheme (colors are usually the
/// same across sizes).
#[tauri::command]
fn set_value_all_sizes(scheme: String, section: String, key: String, value: String, state: State<AppState>) -> Res<Summary> {
    let mut s = state.0.lock().unwrap();
    s.edit(|style| {
        let variants = style.variants().map_err(|e| e.to_string())?;
        for v in variants.into_iter().filter(|v| v.color.eq_ignore_ascii_case(&scheme)) {
            let mut doc = style.ini(&v.resource).ok_or_else(|| format!("missing {}", v.resource))?;
            doc.set(&section, &key, &value);
            style.set_ini(&v.resource, &doc);
        }
        Ok(())
    })?;
    Ok(summary(&s))
}

#[tauri::command]
fn set_names(name: Option<String>, scheme: Option<String>, scheme_name: Option<String>, state: State<AppState>) -> Res<Summary> {
    let mut s = state.0.lock().unwrap();
    s.edit(|style| {
        if let Some(n) = &name {
            style.set_display_name(n);
        }
        if let (Some(id), Some(n)) = (&scheme, &scheme_name) {
            style.set_color_display_name(id, n).map_err(|e| e.to_string())?;
        }
        Ok(())
    })?;
    Ok(summary(&s))
}

fn adjust_for(style: &themeloom_core::VisualStyle, o: &RecolorOptions) -> Res<Adjust> {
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

/// Live preview of a recolor: computed from the committed state, shown by
/// `get_bitmap` until committed or cancelled.
#[tauri::command]
fn preview_recolor(options: RecolorOptions, state: State<AppState>) -> Res<RecolorResult> {
    let mut s = state.0.lock().unwrap();
    let base = s.current().ok_or("no style open")?.clone();
    let adjust = adjust_for(&base, &options)?;
    let mut preview = base;
    let rep = preview.recolor_scheme(&options.scheme, &adjust).map_err(|e| e.to_string())?;
    s.set_preview(preview);
    Ok(RecolorResult {
        summary: summary(&s),
        shift: adjust.hue_shift,
        bitmaps_changed: rep.bitmaps_changed,
        ini_values_changed: rep.ini_values_changed,
    })
}

#[tauri::command]
fn commit_preview(state: State<AppState>) -> Res<Summary> {
    let mut s = state.0.lock().unwrap();
    s.commit_preview()?;
    Ok(summary(&s))
}

#[tauri::command]
fn cancel_preview(state: State<AppState>) -> Summary {
    let mut s = state.0.lock().unwrap();
    s.cancel_preview();
    summary(&s)
}

#[tauri::command]
fn undo(state: State<AppState>) -> Summary {
    let mut s = state.0.lock().unwrap();
    s.undo();
    summary(&s)
}

#[tauri::command]
fn redo(state: State<AppState>) -> Summary {
    let mut s = state.0.lock().unwrap();
    s.redo();
    summary(&s)
}

#[tauri::command]
fn save_style(path: String, state: State<AppState>) -> Res<Summary> {
    let mut s = state.0.lock().unwrap();
    s.save_as(path.into())?;
    Ok(summary(&s))
}

#[tauri::command]
fn export_bitmap(name: String, path: String, state: State<AppState>) -> Res<()> {
    let s = state.0.lock().unwrap();
    let style = s.view().ok_or("no style open")?;
    let dib = style.bitmap(&name).map_err(|e| e.to_string())?;
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".bmp") {
        std::fs::write(&path, dib.to_bmp_file()).map_err(|e| e.to_string())
    } else {
        let url = png_data_url(&dib)?;
        let b64 = url.trim_start_matches("data:image/png;base64,");
        let bytes = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|e| e.to_string())?;
        std::fs::write(&path, bytes).map_err(|e| e.to_string())
    }
}

/// Replaces a bitmap with a PNG or BMP file. The image must have the same
/// size, so state frames and sizing margins keep working.
#[tauri::command]
fn replace_bitmap(name: String, path: String, state: State<AppState>) -> Res<Summary> {
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let new = if bytes.starts_with(b"\x89PNG") {
        decode_png(&bytes)?
    } else {
        Dib::decode(&bytes).map_err(|e| e.to_string())?
    };
    let mut s = state.0.lock().unwrap();
    s.edit(|style| {
        let old = style.bitmap(&name).map_err(|e| e.to_string())?;
        if (old.width, old.height) != (new.width, new.height) {
            return Err(format!(
                "image is {}x{}, expected {}x{}",
                new.width, new.height, old.width, old.height
            ));
        }
        let mut d = new.clone();
        // Keep 24bpp parts at 24bpp so their transparent key still works.
        d.bpp = if old.bpp == 24 { 24 } else { 32 };
        d.palette.clear();
        d.indices.clear();
        style.set_bitmap(&name, &d);
        Ok(())
    })?;
    Ok(summary(&s))
}

fn decode_png(bytes: &[u8]) -> Res<Dib> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or("image too large")?];
    let info = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let (w, h) = (info.width, info.height);
    let mut dib = Dib::new_rgba(w, h);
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

#[tauri::command]
fn parse_color(value: String) -> Option<String> {
    themeloom_core::ini::parse_rgb(&value).map(Rgb::hex)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState(Mutex::new(Session::default())))
        .invoke_handler(tauri::generate_handler![
            get_summary,
            open_style,
            close_style,
            get_ini,
            list_bitmaps,
            get_bitmap,
            set_value,
            set_value_all_sizes,
            set_names,
            preview_recolor,
            commit_preview,
            cancel_preview,
            undo,
            redo,
            save_style,
            export_bitmap,
            replace_bitmap,
            parse_color,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Themeloom");
}
