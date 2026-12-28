//! `themeloom`: build and edit Windows XP visual styles from the command line.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use themeloom_core::color::{hue_delta, Adjust, Rgb};
use themeloom_core::version::format_version;
use themeloom_core::{Dib, ShellStyle, VisualStyle};
use themeloom_project::{decode_png, encode_png, Look, Project, Recolored};

#[derive(Parser)]
#[command(
    name = "themeloom",
    version,
    about = "Build and edit Windows XP visual styles",
    after_help = "Every command that reads a style also takes a project folder made by `unpack`.\n\
        The Explorer bar of a color scheme is read from and written to\n\
        Shell/<Scheme>/shellstyle.dll next to the style file, a logon screen\n\
        from and to logonui.exe."
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Show name, color schemes, sizes and resource counts of a style
    Info { file: PathBuf },
    /// Turn a style into a project folder: theme.toml, INI files and PNGs
    /// that are easy to edit and to keep in git
    Unpack {
        file: PathBuf,
        /// New or empty folder
        dir: PathBuf,
    },
    /// Draw a new style from a few parameters and write it as a project
    /// folder. No base style is needed
    Generate {
        /// New or empty folder
        dir: PathBuf,
        /// Look to start from; the options below change it
        #[arg(long, default_value = "glass", value_parser = Look::PRESETS)]
        preset: String,
        /// Main color, e.g. "#2670d6"
        #[arg(long, value_parser = parse_color)]
        color: Option<Rgb>,
        /// Shine of the surfaces, 0 (flat) to 1 (glass)
        #[arg(long)]
        gloss: Option<f32>,
        /// Corner radius of windows in pixels, 0 to 12
        #[arg(long)]
        radius: Option<f32>,
        /// Light around active parts, 0 to 1
        #[arg(long)]
        glow: Option<f32>,
        /// Light text on dark windows
        #[arg(long, conflicts_with = "light")]
        dark: bool,
        /// Dark text on light windows
        #[arg(long)]
        light: bool,
        /// Name of the style; the name of the folder if left out
        #[arg(long)]
        name: Option<String>,
    },
    /// Build an unsigned style from a project folder
    Build { dir: PathBuf, output: PathBuf },
    /// Add the logon screen of a logonui.exe to a project folder, to edit,
    /// recolor and export it with the style
    Logon {
        project: PathBuf,
        /// logonui.exe from C:\\WINDOWS\\system32 of the XP it is meant for
        logonui: PathBuf,
    },
    /// Export a theme for XP: .theme file, style, Explorer bars, logon screen,
    /// wallpaper, cursors and sounds, with an installer
    Export {
        project: PathBuf,
        /// New or empty folder, or a file ending in .zip
        output: PathBuf,
    },
    /// Recolor one color scheme and write a new, unsigned style. If the output
    /// is a project folder, the result is saved into it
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
    /// Build a style from a base: optional recolor, then replacement bitmaps
    /// from a folder (RESOURCE_NAME.png, same size as the original) and INI
    /// values from a file, applied to every size of one color scheme
    Compose {
        base: PathBuf,
        output: PathBuf,
        /// Color scheme to change
        #[arg(long, default_value = "NormalColor")]
        scheme: String,
        /// Recolor the scheme to this hue first (0-360)
        #[arg(long)]
        hue: Option<f32>,
        /// Folder with replacement bitmaps
        #[arg(long)]
        bitmaps: Option<PathBuf>,
        /// INI file whose [Section] key = value pairs are set in the scheme
        #[arg(long)]
        ini: Option<PathBuf>,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        scheme_name: Option<String>,
    },
    /// Render a preview scene as PNG (text is listed, not drawn). The scene
    /// `explorerbar` also takes a shellstyle.dll
    Preview {
        file: PathBuf,
        output: PathBuf,
        #[arg(long, default_value = "NormalColor")]
        scheme: String,
        #[arg(long, default_value = "NormalSize")]
        size: String,
        /// desktop, controls, startmenu or explorerbar
        #[arg(long, default_value = "desktop")]
        scene: String,
        #[arg(long, default_value_t = 1024)]
        width: u32,
        #[arg(long, default_value_t = 700)]
        height: u32,
    },
}

fn parse_color(text: &str) -> Result<Rgb, String> {
    Rgb::parse_hex(text).ok_or_else(|| "expected a color like #2670d6".into())
}

fn need_empty(dir: &Path) -> Result<(), String> {
    if std::fs::read_dir(dir).is_ok_and(|mut d| d.next().is_some()) {
        return Err(format!("{}: folder is not empty", dir.display()));
    }
    Ok(())
}

fn load(path: &Path) -> Result<Project, String> {
    Project::open(path).map_err(|e| e.to_string())
}

/// Writes a style file and its Explorer bars, or saves into an existing
/// project folder. Returns lines that say what was written.
fn store(p: &Project, output: &Path) -> Result<String, String> {
    if Project::exists(output) {
        let rep = p.save(output).map_err(|e| e.to_string())?;
        return Ok(format!(
            "{}: {} files written, {} removed, {} unchanged",
            output.display(),
            rep.written.len(),
            rep.removed.len(),
            rep.unchanged
        ));
    }
    let rep = p.export(output).map_err(|e| e.to_string())?;
    let mut text = format!("{}: {} bytes, unsigned", output.display(), rep.bytes);
    for file in &rep.shellstyles {
        text += &format!("\n{}: Explorer bar", file.display());
    }
    if let Some(file) = &rep.logonui {
        text += &format!("\n{}: logon screen", file.display());
    }
    if let Some(other) = &rep.shell_taken_by {
        text += &format!(
            "\nExplorer bar and logon screen not written: the folder belongs to {}. \
             Give the output a folder of its own",
            other.display()
        );
    }
    Ok(text)
}

/// The Explorer bar of a color scheme, or a `shellstyle.dll` itself.
fn load_shell(path: &Path, scheme: &str) -> Result<ShellStyle, String> {
    if path
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("dll"))
    {
        let data = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        return ShellStyle::from_bytes(&data).map_err(|e| format!("{}: {e}", path.display()));
    }
    load(path)?
        .shell_of(scheme)
        .cloned()
        .ok_or_else(|| format!("no Explorer bar (shellstyle.dll) for color scheme {scheme}"))
}

fn print_parts(rep: &Recolored) {
    for (what, r) in [("Explorer bar", &rep.shell), ("Logon screen", &rep.logon)] {
        let Some(r) = r else { continue };
        println!(
            "{what}: {} bitmaps recolored, {} UIFILE values and {} strings changed",
            r.bitmaps_changed, r.ui_values_changed, r.strings_changed
        );
    }
}

/// Replaces bitmaps with RESOURCE_NAME.png files. Sizes must match; 24-bit
/// parts stay 24-bit and must not use alpha (they use a color key).
fn import_bitmaps(s: &mut VisualStyle, dir: &Path) -> Result<usize, String> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")))
        .collect();
    entries.sort();
    let mut errors = Vec::new();
    let mut n = 0;
    for p in entries {
        let name = p.file_stem().unwrap().to_string_lossy().to_uppercase();
        let old = match s.bitmap(&name) {
            Ok(d) => d,
            Err(_) => {
                errors.push(format!("{name}: no such bitmap in the style"));
                continue;
            }
        };
        let bytes = std::fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        let mut new = decode_png(&bytes).map_err(|e| format!("{}: {e}", p.display()))?;
        if (old.width, old.height) != (new.width, new.height) {
            errors.push(format!(
                "{name}: image is {}x{}, the part needs {}x{}",
                new.width, new.height, old.width, old.height
            ));
            continue;
        }
        if old.bpp == 1 {
            errors.push(format!(
                "{name}: 1-bit masks (sizing templates) are not replaced"
            ));
            continue;
        }
        // Only 32-bit parts have alpha; the rest use a transparent key color.
        if old.bpp != 32 && new.rgba.chunks_exact(4).any(|c| c[3] != 255) {
            errors.push(format!(
                "{name}: {}-bit part, paint the transparent key color instead of using alpha",
                old.bpp
            ));
            continue;
        }
        new.bpp = if old.bpp == 32 { 32 } else { 24 };
        new.palette.clear();
        new.indices.clear();
        s.set_bitmap(&name, &new);
        n += 1;
    }
    if errors.is_empty() {
        Ok(n)
    } else {
        Err(errors.join("\n"))
    }
}

/// Sets every key of an INI file in all size variants of one color scheme.
fn apply_ini(s: &mut VisualStyle, scheme: &str, file: &Path) -> Result<usize, String> {
    let text = std::fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let patch = themeloom_core::ini::IniDoc::parse(&text);
    let resources: Vec<String> = s
        .variants()
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|v| v.color.eq_ignore_ascii_case(scheme))
        .map(|v| v.resource)
        .collect();
    if resources.is_empty() {
        return Err(format!("no color scheme {scheme}"));
    }
    let mut n = 0;
    for r in &resources {
        let mut doc = s.ini(r).ok_or_else(|| format!("missing {r}"))?;
        for e in patch.entries() {
            doc.set(&e.section, &e.key, &e.value);
            n += 1;
        }
        s.set_ini(r, &doc);
    }
    Ok(n / resources.len())
}

/// Always RGBA, so scripts can read every extracted bitmap the same way.
fn write_png(path: &Path, dib: &Dib) -> Result<(), String> {
    let mut rgba = Dib::new_rgba(dib.width, dib.height);
    rgba.rgba.clone_from(&dib.rgba);
    let png = encode_png(&rgba)?;
    std::fs::write(path, png).map_err(|e| format!("{}: {e}", path.display()))
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.cmd {
        Cmd::Info { file } => {
            let p = load(&file)?;
            let s = &p.style;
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
            if !p.shell.is_empty() {
                let schemes: Vec<&str> = p.shell.keys().map(String::as_str).collect();
                println!("Explorer:  {}", schemes.join(", "));
            }
            if let Some(l) = &p.logon {
                let version = l.version_info().map(|i| i.fixed.file_version);
                println!(
                    "Logon:     logonui.exe {}",
                    format_version(version.unwrap_or_default())
                );
            }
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
            let mut p = load(&input)?;
            let source = p.style.scheme_hue(&scheme).map_err(|e| e.to_string())?;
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
            let rep = p.recolor_scheme(&scheme, &adjust)?;
            if let Some(n) = name {
                p.style.set_display_name(&n);
            }
            if let Some(n) = scheme_name {
                p.style
                    .set_color_display_name(&scheme, &n)
                    .map_err(|e| e.to_string())?;
            }
            println!("{}", store(&p, &output)?);
            println!(
                "shifted hue by {:.0} degrees, {} bitmaps recolored ({} copied), {} INI values changed",
                hue_shift,
                rep.style.bitmaps_changed,
                rep.style.bitmaps_copied,
                rep.style.ini_values_changed
            );
            print_parts(&rep);
        }
        Cmd::Unpack { file, dir } => {
            need_empty(&dir)?;
            let rep = load(&file)?.save(&dir).map_err(|e| e.to_string())?;
            println!("{}: {} files written", dir.display(), rep.written.len());
        }
        Cmd::Generate {
            dir,
            preset,
            color,
            gloss,
            radius,
            glow,
            dark,
            light,
            name,
        } => {
            need_empty(&dir)?;
            let base = Look::preset(&preset).ok_or("unknown preset")?;
            let look = Look {
                color: color.unwrap_or(base.color),
                gloss: gloss.unwrap_or(base.gloss),
                radius: radius.unwrap_or(base.radius),
                glow: glow.unwrap_or(base.glow),
                dark: (base.dark || dark) && !light,
            };
            let name = name.unwrap_or_else(|| {
                let path = std::path::absolute(&dir).unwrap_or(dir.clone());
                let folder = path.file_name().unwrap_or_default();
                folder.to_string_lossy().into_owned()
            });
            let p = Project::generate(&name, &look)?;
            let rep = p.save(&dir).map_err(|e| e.to_string())?;
            println!(
                "{}: style \"{name}\", {} files written",
                dir.display(),
                rep.written.len()
            );
        }
        Cmd::Build { dir, output } => {
            let p = Project::load(&dir).map_err(|e| e.to_string())?;
            p.check_images()?;
            if output.is_dir() {
                return Err(format!("{}: is a folder", output.display()));
            }
            println!("{}", store(&p, &output)?);
        }
        Cmd::Logon { project, logonui } => {
            let mut p = Project::load(&project).map_err(|e| e.to_string())?;
            p.read_logon_screen(&logonui).map_err(|e| e.to_string())?;
            println!("{}", store(&p, &project)?);
        }
        Cmd::Export { project, output } => {
            let p = load(&project)?;
            p.check_images()?;
            let package = p.package().map_err(|e| e.to_string())?;
            package.write(&output).map_err(|e| e.to_string())?;
            println!("{}: theme \"{}\"", output.display(), package.name);
            for (path, data) in package.files() {
                println!("  {path} ({} bytes)", data.len());
            }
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
        Cmd::Compose {
            base,
            output,
            scheme,
            hue,
            bitmaps,
            ini,
            name,
            scheme_name,
        } => {
            let mut p = load(&base)?;
            if let Some(h) = hue {
                let src = p
                    .style
                    .scheme_hue(&scheme)
                    .map_err(|e| e.to_string())?
                    .ok_or(format!("scheme {scheme} has no dominant hue"))?;
                let adjust = Adjust {
                    hue_shift: hue_delta(src, h),
                    focus_hue: Some(src),
                    ..Default::default()
                };
                let rep = p.recolor_scheme(&scheme, &adjust)?;
                println!(
                    "recolored: {} bitmaps, {} INI values",
                    rep.style.bitmaps_changed, rep.style.ini_values_changed
                );
                print_parts(&rep);
            }
            let s = &mut p.style;
            if let Some(dir) = bitmaps {
                let n = import_bitmaps(s, &dir)?;
                println!("{n} bitmaps replaced");
            }
            if let Some(file) = ini {
                let n = apply_ini(s, &scheme, &file)?;
                println!("{n} INI values set");
            }
            if let Some(n) = name {
                s.set_display_name(&n);
            }
            if let Some(n) = scheme_name {
                s.set_color_display_name(&scheme, &n)
                    .map_err(|e| e.to_string())?;
            }
            p.check_images()?;
            println!("{}", store(&p, &output)?);
        }
        Cmd::Repack {
            input,
            output,
            name,
        } => {
            let mut p = load(&input)?;
            if let Some(n) = name {
                p.style.set_display_name(&n);
            }
            println!("{}", store(&p, &output)?);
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
            use themeloom_core::render::{
                render_explorer_bar, render_scene, ExplorerLabels, Labels, SceneKind,
            };
            let kind = match scene.as_str() {
                "desktop" => Some(SceneKind::Desktop),
                "controls" => Some(SceneKind::Controls),
                "startmenu" => Some(SceneKind::StartMenu),
                "explorerbar" => None,
                other => {
                    return Err(format!(
                        "unknown scene {other}, use desktop, controls, startmenu or explorerbar"
                    ))
                }
            };
            let sc = match kind {
                Some(kind) => {
                    let s = load(&file)?.style;
                    let labels = Labels::default();
                    render_scene(&s, &scheme, &size, kind, width, height, &labels)?
                }
                None => {
                    let shell = load_shell(&file, &scheme)?;
                    render_explorer_bar(&shell, width, height, &ExplorerLabels::default())?
                }
            };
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
            let s = load(&file)?.style;
            std::fs::create_dir_all(dir.join("bitmaps")).map_err(|e| e.to_string())?;
            std::fs::create_dir_all(dir.join("ini")).map_err(|e| e.to_string())?;
            let mut n = 0;
            let mut manifest = Vec::new();
            for name in s.bitmap_names() {
                match s.bitmap(&name) {
                    Ok(d) => {
                        write_png(&dir.join("bitmaps").join(format!("{name}.png")), &d)?;
                        manifest.push(format!(
                            "  \"{name}\": {{\"width\": {}, \"height\": {}, \"bpp\": {}}}",
                            d.width, d.height, d.bpp
                        ));
                        n += 1;
                    }
                    Err(e) => eprintln!("skipped {name}: {e}"),
                }
            }
            std::fs::write(
                dir.join("bitmaps.json"),
                format!("{{\n{}\n}}\n", manifest.join(",\n")),
            )
            .map_err(|e| e.to_string())?;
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
