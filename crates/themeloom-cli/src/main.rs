//! `themeloom`: build and edit Windows XP visual styles from the command line.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use themeloom_core::color::{hue_delta, Adjust};
use themeloom_core::{Dib, VisualStyle};

#[derive(Parser)]
#[command(
    name = "themeloom",
    version,
    about = "Build and edit Windows XP visual styles"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Show name, color schemes, sizes and resource counts of a style
    Info { file: PathBuf },
    /// Recolor one color scheme and write a new, unsigned style
    Recolor {
        input: PathBuf,
        output: PathBuf,
        /// Color scheme id, e.g. NormalColor
        #[arg(long, default_value = "NormalColor")]
        scheme: String,
        /// Target hue in degrees (0-360); the scheme's dominant hue is rotated onto it
        #[arg(long, conflicts_with = "shift")]
        hue: Option<f32>,
        /// Hue rotation in degrees
        #[arg(long)]
        shift: Option<f32>,
        /// Saturation multiplier
        #[arg(long, default_value_t = 1.0)]
        saturation: f32,
        /// Recolor every hue, not only the scheme's own color family
        #[arg(long)]
        all_hues: bool,
        /// Half-width in degrees of the hue band that gets recolored
        #[arg(long, default_value_t = 40.0)]
        band: f32,
        /// Lightness offset (-1 to 1)
        #[arg(long, default_value_t = 0.0, allow_negative_numbers = true)]
        lightness: f32,
        /// New display name of the style
        #[arg(long)]
        name: Option<String>,
        /// New display name of the recolored scheme
        #[arg(long)]
        scheme_name: Option<String>,
    },
    /// Write every bitmap as PNG and every INI as UTF-8 text into a folder
    Extract { file: PathBuf, dir: PathBuf },
    /// Rewrite a style unchanged (except VERSION strings and signature):
    /// checks that XP accepts files written by Themeloom
    Repack {
        input: PathBuf,
        output: PathBuf,
        /// New display name of the style
        #[arg(long)]
        name: Option<String>,
    },
    /// Write a copy of XP's uxtheme.dll that accepts unsigned visual styles
    /// (or, with --restore, the original bytes back)
    PatchUxtheme {
        input: PathBuf,
        output: PathBuf,
        #[arg(long)]
        restore: bool,
    },
    /// Render a preview scene as PNG (text is listed, not drawn)
    Preview {
        file: PathBuf,
        output: PathBuf,
        #[arg(long, default_value = "NormalColor")]
        scheme: String,
        #[arg(long, default_value = "NormalSize")]
        size: String,
        /// desktop or controls
        #[arg(long, default_value = "desktop")]
        scene: String,
        #[arg(long, default_value_t = 1024)]
        width: u32,
        #[arg(long, default_value_t = 700)]
        height: u32,
    },
}

fn load(path: &Path) -> Result<VisualStyle, String> {
    let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    VisualStyle::from_bytes(&data).map_err(|e| format!("{}: {e}", path.display()))
}

/// The style as written to disk: VERSION strings describe this theme.
fn stamp(s: &VisualStyle, output: &Path) -> VisualStyle {
    let name = output
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    themeloom_core::version::stamped(s, &name)
}

fn write_png(path: &Path, dib: &Dib) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), dib.width, dib.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(&dib.rgba).map_err(|e| e.to_string())
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.cmd {
        Cmd::Info { file } => {
            let s = load(&file)?;
            println!("Name:      {}", s.display_name().unwrap_or_default());
            println!(
                "Signed:    {}",
                if s.was_signed {
                    "yes (Microsoft signature appended)"
                } else {
                    "no"
                }
            );
            for c in s.color_names() {
                let hue = s.scheme_hue(&c).map_err(|e| e.to_string())?;
                println!(
                    "Scheme:    {c} \"{}\"{}",
                    s.color_display_name(&c).unwrap_or_default(),
                    hue.map(|h| format!(", hue {h:.0}")).unwrap_or_default()
                );
            }
            println!("Sizes:     {}", s.size_names().join(", "));
            println!("Bitmaps:   {}", s.bitmap_names().len());
            let missing = s.missing_images().map_err(|e| e.to_string())?;
            if !missing.is_empty() {
                println!("Missing:   {}", missing.join(", "));
            }
        }
        Cmd::Recolor {
            input,
            output,
            scheme,
            hue,
            shift,
            saturation,
            all_hues,
            band,
            lightness,
            name,
            scheme_name,
        } => {
            let mut s = load(&input)?;
            let source = s.scheme_hue(&scheme).map_err(|e| e.to_string())?;
            let hue_shift = match (hue, shift, source) {
                (Some(target), _, Some(src)) => hue_delta(src, target),
                (Some(_), _, None) => {
                    return Err(format!("scheme {scheme} has no dominant hue, use --shift"))
                }
                (None, Some(d), _) => d,
                (None, None, _) => 0.0,
            };
            let focus_hue = if all_hues { None } else { source };
            let adjust = Adjust {
                hue_shift,
                saturation,
                lightness,
                focus_hue,
                focus_width: band,
                ..Default::default()
            };
            let rep = s
                .recolor_scheme(&scheme, &adjust)
                .map_err(|e| e.to_string())?;
            if let Some(n) = name {
                s.set_display_name(&n);
            }
            if let Some(n) = scheme_name {
                s.set_color_display_name(&scheme, &n)
                    .map_err(|e| e.to_string())?;
            }
            std::fs::write(&output, stamp(&s, &output).to_bytes())
                .map_err(|e| format!("{}: {e}", output.display()))?;
            println!(
                "{}: shifted hue by {:.0} degrees, {} bitmaps recolored ({} copied), {} INI values changed",
                output.display(),
                hue_shift,
                rep.bitmaps_changed,
                rep.bitmaps_copied,
                rep.ini_values_changed
            );
        }
        Cmd::PatchUxtheme {
            input,
            output,
            restore,
        } => {
            use themeloom_core::uxtheme;
            let data = std::fs::read(&input).map_err(|e| format!("{}: {e}", input.display()))?;
            let before = uxtheme::identify(&data).map_err(|e| e.to_string())?;
            let out = if restore {
                uxtheme::unpatch(&data).map_err(|e| e.to_string())?
            } else {
                uxtheme::patch(&data).map_err(|e| e.to_string())?.0
            };
            std::fs::write(&output, &out).map_err(|e| format!("{}: {e}", output.display()))?;
            let after = uxtheme::identify(&out).map_err(|e| e.to_string())?;
            println!(
                "{} {} ({}): {:?} -> {:?}, written to {}",
                input.display(),
                before.build.version,
                before.build.label,
                before.state,
                after.state,
                output.display()
            );
        }
        Cmd::Repack {
            input,
            output,
            name,
        } => {
            let mut s = load(&input)?;
            if let Some(n) = name {
                s.set_display_name(&n);
            }
            let bytes = stamp(&s, &output).to_bytes();
            std::fs::write(&output, &bytes).map_err(|e| format!("{}: {e}", output.display()))?;
            println!("{}: {} bytes, unsigned", output.display(), bytes.len());
        }
        Cmd::Preview {
            file,
            output,
            scheme,
            size,
            scene,
            width,
            height,
        } => {
            use themeloom_core::render::{render_scene, Labels, SceneKind};
            let s = load(&file)?;
            let kind = match scene.as_str() {
                "desktop" => SceneKind::Desktop,
                "controls" => SceneKind::Controls,
                other => return Err(format!("unknown scene {other}, use desktop or controls")),
            };
            let sc = render_scene(&s, &scheme, &size, kind, width, height, &Labels::default())?;
            let mut d = Dib::new_rgba(sc.canvas.width, sc.canvas.height);
            d.rgba = sc.canvas.rgba;
            write_png(&output, &d)?;
            println!(
                "{} regions, {} text items",
                sc.regions.len(),
                sc.texts.len()
            );
            for t in &sc.texts {
                println!(
                    "  text {:?} at {},{} {}x{} ({} {}pt)",
                    t.text, t.rect.x, t.rect.y, t.rect.w, t.rect.h, t.font.family, t.font.size
                );
            }
        }
        Cmd::Extract { file, dir } => {
            let s = load(&file)?;
            std::fs::create_dir_all(dir.join("bitmaps")).map_err(|e| e.to_string())?;
            std::fs::create_dir_all(dir.join("ini")).map_err(|e| e.to_string())?;
            let mut n = 0;
            for name in s.bitmap_names() {
                match s.bitmap(&name) {
                    Ok(d) => {
                        write_png(&dir.join("bitmaps").join(format!("{name}.png")), &d)?;
                        n += 1;
                    }
                    Err(e) => eprintln!("skipped {name}: {e}"),
                }
            }
            let mut inis = vec!["THEMES_INI".to_string()];
            inis.extend(s.file_res_names());
            for r in inis {
                if let Some(doc) = s.ini(&r) {
                    std::fs::write(dir.join("ini").join(format!("{r}.ini")), doc.to_text())
                        .map_err(|e| e.to_string())?;
                }
            }
            println!("{n} bitmaps and INI files written to {}", dir.display());
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
