//! Generated styles, without any base style or fixture.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use themeloom_core::color::Rgb;
use themeloom_core::ini::image_resource_name;
use themeloom_core::pe::{rt, ResId, ResourceSet};
use themeloom_core::render::{
    render_explorer_bar, render_scene, Align, ExplorerLabels, Labels, Scene, SceneKind,
};
use themeloom_core::shellstyle::Resource;
use themeloom_core::{IniDoc, Selector, ShellStyle, VisualStyle};
use themeloom_project::{Look, Project};

const SCHEME: &str = "NormalColor";
const SIZES: [&str; 3] = ["NormalSize", "LargeFonts", "ExtraLargeFonts"];
const INIS: [&str; 3] = ["NORMAL_INI", "LARGE_INI", "EXTRALARGE_INI"];
const SCENES: [SceneKind; 3] = [
    SceneKind::Desktop,
    SceneKind::Controls,
    SceneKind::StartMenu,
];

fn preset(name: &str) -> Look {
    Look::preset(name).unwrap()
}

fn project(look: &Look) -> Project {
    Project::generate("Loom", look).unwrap()
}

fn generate(look: &Look) -> VisualStyle {
    project(look).style
}

/// The presets and the corners of the parameter space in difficult colors.
fn looks() -> Vec<Look> {
    let mut all: Vec<Look> = Look::PRESETS.iter().map(|n| preset(n)).collect();
    for color in [
        Rgb(255, 220, 0),
        Rgb(0, 0, 0),
        Rgb(255, 255, 255),
        Rgb(128, 128, 128),
        Rgb(0, 255, 120),
    ] {
        for dark in [false, true] {
            for (gloss, radius, glow) in [(1.0, 12.0, 1.0), (0.0, 0.0, 0.0), (0.5, 3.3, 0.5)] {
                all.push(Look {
                    color,
                    gloss,
                    radius,
                    glow,
                    dark,
                });
            }
        }
    }
    all
}

/// Runs a check for every look, spread over the processor's cores.
fn for_all_looks(check: impl Fn(&Look, &Project) + Sync) {
    let looks = looks();
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    std::thread::scope(|s| {
        for part in looks.chunks(looks.len().div_ceil(threads)) {
            let check = &check;
            s.spawn(move || part.iter().for_each(|look| check(look, &project(look))));
        }
    });
}

fn scene(style: &VisualStyle, size: &str, kind: SceneKind) -> Scene {
    render_scene(style, SCHEME, size, kind, 900, 620, &Labels::default()).unwrap()
}

fn luminance(c: Rgb) -> f64 {
    let lin = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(c.0) + 0.7152 * lin(c.1) + 0.0722 * lin(c.2)
}

fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn numbers(text: &str) -> Vec<i32> {
    text.split(|c: char| c != '-' && !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().unwrap())
        .collect()
}

fn system_color(ini: &IniDoc, name: &str) -> Rgb {
    let n = numbers(&ini.get("SysMetrics", name).unwrap());
    Rgb(n[0] as u8, n[1] as u8, n[2] as u8)
}

#[test]
fn every_image_exists_and_fits_its_section() {
    for_all_looks(|_, project| {
        let style = &project.style;
        assert_eq!(style.missing_images().unwrap(), Vec::<String>::new());
        let mut used = BTreeMap::new();
        for name in INIS {
            let ini = style.ini(name).unwrap();
            for section in ini.sections() {
                let get = |key: &str| ini.get(&section, key);
                let count = get("ImageCount").map_or(1, |c| c.parse::<u32>().unwrap());
                for key in ["ImageFile", "GlyphImageFile"] {
                    let Some(file) = get(key) else { continue };
                    let resource = image_resource_name(&file);
                    let &mut (width, height) = used.entry(resource.clone()).or_insert_with(|| {
                        let dib = style.bitmap(&resource).unwrap();
                        (dib.width, dib.height)
                    });
                    assert_eq!(height % count, 0, "{name} [{section}] {key}");
                    if let (Some(m), "ImageFile") = (get("SizingMargins"), key) {
                        let m = numbers(&m);
                        let (w, h) = (width as i32, (height / count) as i32);
                        assert!(m[0] + m[1] < w, "{name} [{section}] {m:?} in {w}");
                        assert!(m[2] + m[3] < h, "{name} [{section}] {m:?} in {h}");
                    }
                }
            }
        }
        let there: BTreeSet<String> = style.bitmap_names().into_iter().collect();
        let used: BTreeSet<String> = used.into_keys().collect();
        assert_eq!(there, used, "bitmaps nobody uses");
    });
}

#[test]
fn everything_the_preview_draws_has_a_bitmap_or_a_fill() {
    for name in Look::PRESETS {
        let style = generate(&preset(name));
        for (size, ini) in SIZES.iter().zip(INIS) {
            let ini = style.ini(ini).unwrap();
            let mut seen = BTreeSet::new();
            for kind in SCENES {
                for r in scene(&style, size, kind).regions {
                    seen.insert(r.section);
                }
            }
            assert!(seen.len() > 30, "{seen:?}");
            for section in seen {
                // The start panel is the sum of its panes, SysMetrics gives
                // the desktop its color.
                if ["StartPanel", "SysMetrics"].contains(&section.as_str()) {
                    continue;
                }
                let has = ["ImageFile", "GlyphImageFile", "FillColor"]
                    .iter()
                    .any(|key| ini.get(&section, key).is_some());
                assert!(has, "{name}, {size}: nothing to draw [{section}] with");
            }
        }
    }
}

/// Parts of the card that no preview shows.
#[test]
fn parts_outside_the_preview_are_there_too() {
    let style = generate(&preset("glass"));
    for name in INIS {
        let ini = style.ini(name).unwrap();
        for section in [
            "Window.SmallCaption",
            "Window.SmallCloseButton",
            "Window.RestoreButton",
            "Window.HelpButton",
            "Window.MDICloseButton",
            "Edit",
            "ListView",
            "TreeView.Glyph",
            "Header.HeaderItem",
            "Tooltip.Close",
            "Spin.Up",
            "Spin.DownHorz",
            "Status",
            "Status.Gripper",
            "Rebar",
            "Rebar.Gripper",
            "Rebar.Chevron",
            "Toolbar.Button",
            "Toolbar.SplitButtonDropDown",
            "Progress.ChunkVert",
            "TrackBar.ThumbLeft",
            "ScrollBar.SizeBox",
            "TaskBar.BackgroundLeft",
            "TaskBand.FlashButton",
            "TrayNotifyHoriz::Button",
            "TrayNotifyVert::TrayNotify.Background",
            "ExplorerBar.HeaderClose",
            "ExplorerBar.NormalGroupHead",
            "ExplorerBar.SpecialGroupCollapse",
        ] {
            let has = ["ImageFile", "FillColor"]
                .iter()
                .any(|key| ini.get(section, key).is_some());
            assert!(has, "{name}: [{section}]");
        }
    }
}

/// Checks the texts of a scene against the pixels they stand on, except the
/// ones in `faint`. Returns how many it checked.
fn assert_readable(s: &Scene, faint: Option<Rgb>, what: &str) -> usize {
    let mut checked = 0;
    for t in &s.texts {
        if Some(t.color) == faint || t.rect.w <= 0 || t.rect.h <= 0 {
            continue;
        }
        checked += 1;
        // Where the letters are, a little less than they take.
        let em = t.font.size * 96.0 / 72.0;
        let w = (t.text.chars().count() as f32 * em * 0.42) as i32;
        let w = w.min(t.rect.w);
        let h = ((em * 0.72) as i32).min(t.rect.h);
        let x = match t.align {
            Align::Left => t.rect.x,
            Align::Center => t.rect.x + (t.rect.w - w) / 2,
            Align::Right => t.rect.x + t.rect.w - w,
        };
        let y = t.rect.y + (t.rect.h - h) / 2;
        let canvas = &s.canvas;
        for y in y.max(0)..(y + h).min(canvas.height as i32) {
            for x in x.max(0)..(x + w).min(canvas.width as i32) {
                let i = (y as usize * canvas.width as usize + x as usize) * 4;
                let p = &canvas.rgba[i..i + 3];
                let ratio = contrast(t.color, Rgb(p[0], p[1], p[2]));
                assert!(
                    ratio >= 4.5,
                    "{what}: {:?} at {x},{y} has {ratio:.2}",
                    t.text
                );
            }
        }
    }
    checked
}

/// Every text of every scene against the pixels it stands on.
#[test]
fn text_is_readable() {
    for_all_looks(|look, project| {
        let style = &project.style;
        for (size, ini) in SIZES.iter().zip(INIS) {
            let ini = style.ini(ini).unwrap();
            // Disabled text is meant to be faint.
            let gray = system_color(&ini, "GrayText");
            let mut checked = 0;
            for kind in SCENES {
                let s = scene(style, size, kind);
                checked += assert_readable(&s, Some(gray), &format!("{look:?}, {size}, {kind:?}"));
            }
            assert!(checked > 30, "only {checked} texts");
            for (text, ground) in [
                ("CaptionText", "ActiveCaption"),
                ("InactiveCaptionText", "InactiveCaption"),
                ("MenuText", "Menu"),
                ("MenuText", "MenuBar"),
                ("HighlightText", "Highlight"),
                ("HighlightText", "MenuHilight"),
                ("WindowText", "Window"),
                ("BtnText", "BtnFace"),
                ("InfoText", "InfoBk"),
                ("HotTracking", "Window"),
            ] {
                let ratio = contrast(system_color(&ini, text), system_color(&ini, ground));
                assert!(ratio >= 4.5, "{look:?}: {text} on {ground} has {ratio:.2}");
            }
        }
    });
}

fn shell(p: &Project) -> &ShellStyle {
    assert_eq!(p.shell.keys().collect::<Vec<_>>(), [SCHEME]);
    &p.shell[SCHEME]
}

fn value(s: &ShellStyle, part: &str, states: &str, property: &str) -> String {
    let of = Selector::parse(part, states).unwrap();
    let all = s.properties(&of).unwrap_or_default();
    let found = all.into_iter().find(|(p, _)| p == property);
    found
        .unwrap_or_else(|| panic!("{part} [{states}] has no {property}"))
        .1
}

/// Colors of a `rgb()` or `gradient()`.
fn colors(value: &str) -> Vec<Rgb> {
    let file = themeloom_core::UiFile::new(value);
    let found: Vec<Rgb> = file.colors().iter().map(|c| c.color).collect();
    assert!(!found.is_empty(), "{value}");
    found
}

fn picture(s: &ShellStyle, value: &str) -> themeloom_core::Dib {
    match s.resource(value) {
        Some(Resource::Image(d)) => d,
        other => panic!("{value}: {other:?}"),
    }
}

#[test]
fn the_explorer_bar_is_readable() {
    for_all_looks(|look, project| {
        let s = shell(project);
        let scene = render_explorer_bar(s, 900, 620, &ExplorerLabels::default()).unwrap();
        let checked = assert_readable(&scene, None, &format!("{look:?}, Explorer bar"));
        assert!(checked >= 15, "only {checked} texts");

        let ink = |part: &str, states: &str| colors(&value(s, part, states, "foreground"))[0];
        // Headers and tasks in the states the scene does not show, and pages
        // of the Control Panel, which have no scene.
        for (head, tasks, mark) in [
            ("mainsectionss", "mainsectiontaskss", 14),
            ("sectionss", "sectiontaskss", 0),
        ] {
            let bitmap = value(s, &format!("{head}.button#header"), "", "background");
            let bitmap = picture(s, &bitmap);
            for states in ["", "mousefocused"] {
                let text = ink(&format!("{head}.element#title"), states);
                for y in 6..19 {
                    for x in 12..160 {
                        let p = bitmap.pixel(x, y);
                        let ratio = contrast(text, Rgb(p[0], p[1], p[2]));
                        assert!(ratio >= 4.5, "{look:?}: {head} at {x},{y}: {ratio:.2}");
                    }
                }
                let title = Selector::parse(&format!("{tasks}.element#title"), states).unwrap();
                let own = s.properties(&title).unwrap();
                let own = own.iter().find(|(p, _)| p == "foreground");
                let text = match own {
                    Some((_, v)) => colors(v)[0],
                    None => ink(&format!("{tasks}.button#"), states),
                };
                let grounds: BTreeSet<[u8; 3]> = if mark == 0 {
                    let list = format!("{head}.tasklist#tasklist");
                    let all = colors(&value(s, &list, "", "background"));
                    all.iter().map(|c| [c.0, c.1, c.2]).collect()
                } else {
                    let d = s.bitmap(&ResId::Id(mark)).unwrap();
                    let pixels = d.rgba.chunks_exact(4);
                    pixels.map(|p| [p[0], p[1], p[2]]).collect()
                };
                for [r, g, b] in grounds {
                    let ground = Rgb(r, g, b);
                    let ratio = contrast(text, ground);
                    assert!(ratio >= 4.5, "{look:?}: {tasks} on {ground:?}: {ratio:.2}");
                }
            }
        }
        for (text, ground) in [
            ("BannerSS.element#title", "BannerSS.element#header"),
            ("DirectiveSS.element#", "CategoryListSS.element#view"),
            (
                "CategoryListItemSS.linkelement#",
                "CategoryListSS.element#view",
            ),
            (
                "CategoryTaskListItemSS.linkelement#",
                "CategoryViewSS.element#view",
            ),
            (
                "BarricadeSS.element#barricadetitle",
                "main.element#blockade",
            ),
            ("BarricadeSS.element#barricademsg", "main.element#blockade"),
        ] {
            for ground in colors(&value(s, ground, "", "background")) {
                let ratio = contrast(ink(text, ""), ground);
                assert!(ratio >= 4.5, "{look:?}: {text} on {ground:?}: {ratio:.2}");
            }
        }
    });
}

/// Rules only name bitmaps and strings that exist, and headers have room for
/// their corners.
#[test]
fn the_explorer_bar_is_complete() {
    for_all_looks(|look, project| {
        let s = shell(project);
        assert_eq!(s.uifile_ids(), [ResId::Id(1), ResId::Id(2)]);
        let (strings, bitmaps) = (s.strings(), s.bitmap_ids());
        for id in s.uifile_ids() {
            let file = s.uifile(&id).unwrap();
            assert!(file.as_bytes().is_ascii());
            let text = String::from_utf8_lossy(file.as_bytes()).into_owned();
            assert_eq!(text.matches('{').count(), text.matches('}').count());
            for name in ["rcbmp(", "rcstr(", "rcint("] {
                for call in text.split(name).skip(1) {
                    let id = numbers(call.split([',', ')']).next().unwrap())[0];
                    let there = match name {
                        "rcbmp(" => bitmaps.contains(&ResId::Id(id as u16)),
                        _ => strings.contains_key(&(id as u32)),
                    };
                    assert!(there, "{name}{id}) does not exist");
                }
            }
        }
        // The ones Explorer loads by number, without a rule.
        for id in (10..=22).chain([25, 26]) {
            s.bitmap(&ResId::Id(id)).unwrap();
        }
        for sheet in ["mainsectionss", "sectionss"] {
            let part = format!("{sheet}.button#header");
            let edge = numbers(&value(s, &part, "", "borderthickness"));
            assert!(edge[0] as f32 >= look.radius.min(6.0), "{edge:?}");
            let head = picture(s, &value(s, &part, "", "background"));
            let arrow = value(s, &format!("{sheet}.element#arrow"), "", "content");
            assert_eq!(head.height, picture(s, &arrow).height + edge[1] as u32);
        }
        // The four arrows of a header differ.
        for first in [100, 104] {
            let arrow = |i: u16| s.bitmap(&ResId::Id(first + i)).unwrap().rgba;
            assert_ne!(arrow(0), arrow(1), "{look:?}: hot");
            assert_ne!(arrow(0), arrow(2), "{look:?}: closed");
        }
    });
}

/// FNV-1a over everything in the style.
fn checksum(style: &VisualStyle) -> u64 {
    checksum_of(&style.resources)
}

fn checksum_of(set: &ResourceSet) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for r in &set.resources {
        for b in format!("{:?}{:?}", r.kind, r.name)
            .bytes()
            .chain(r.data.iter().copied())
        {
            hash = (hash ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}

/// The same numbers on every platform. A change to the drawing changes them.
#[test]
fn the_same_look_gives_the_same_bytes() {
    let sums = || -> Vec<String> {
        let sum = |name: &&str| {
            let p = project(&preset(name));
            let bar = checksum_of(&shell(&p).resources);
            format!("{name} {:016x} {bar:016x}", checksum(&p.style))
        };
        Look::PRESETS.iter().map(sum).collect()
    };
    assert_eq!(sums(), sums());
    assert_eq!(
        sums(),
        [
            "glass a557686eddfde7f1 7e92f7a87561c0a3",
            "flat 6e6fe546a7353716 699a4b0a8446dea6",
            "neon 82aa1163ab52e5fe 3e306aa95153a437"
        ]
    );
}

#[test]
fn out_of_range_is_an_error() {
    let ok = preset("glass");
    for look in [
        Look {
            gloss: 1.1,
            ..ok.clone()
        },
        Look {
            gloss: f32::NAN,
            ..ok.clone()
        },
        Look {
            radius: 13.0,
            ..ok.clone()
        },
        Look {
            glow: -0.1,
            ..ok.clone()
        },
    ] {
        assert!(Project::generate("Loom", &look).is_err(), "{look:?}");
    }
    assert!(Project::generate(" ", &ok).is_err());
    assert!(Project::generate("a;b", &ok).is_err());
}

#[test]
fn survives_the_folder_and_the_file() {
    let dir: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join("generate-folder");
    let _ = fs::remove_dir_all(&dir);
    let p = Project::generate("Loom", &preset("neon")).unwrap();
    p.save(&dir).unwrap();
    let loaded = Project::load(&dir).unwrap();
    assert_eq!(checksum(&p.style), checksum(&loaded.style));
    let bar = |p: &Project| {
        let mut set = shell(p).resources.clone();
        set.resources.retain(|r| r.kind != ResId::Id(rt::VERSION));
        set.resources
            .sort_by_key(|r| format!("{:?}{:?}", r.kind, r.name));
        checksum_of(&set)
    };
    assert_eq!(bar(&p), bar(&loaded));

    let file = dir.join("Loom.msstyles");
    let rep = p.export(&file).unwrap();
    assert_eq!(rep.shellstyles.len(), 1);
    assert_eq!(bar(&p), bar(&Project::open(&file).unwrap()));
    let style = VisualStyle::from_bytes(&fs::read(&file).unwrap()).unwrap();
    assert!(!style.was_signed);
    // A PE file has its own order of resources, and the version info names
    // the file.
    let sorted = |s: &VisualStyle| {
        let mut s = s.clone();
        s.resources
            .resources
            .retain(|r| r.kind != ResId::Id(rt::VERSION));
        s.resources
            .resources
            .sort_by_key(|r| format!("{:?}{:?}", r.kind, r.name));
        checksum(&s)
    };
    assert_eq!(sorted(&p.style), sorted(&style));
}
