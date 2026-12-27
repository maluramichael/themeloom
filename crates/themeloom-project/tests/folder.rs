//! Project folders without any real style: the project is written by hand.

use std::fs;
use std::path::{Path, PathBuf};

use themeloom_core::color::Adjust;
use themeloom_core::pe::{ResId, Resource};
use themeloom_core::{Dib, VisualStyle};
use themeloom_project::{encode_png, Project};

const TOML: &str = r#"
format = 1
name = "Tiny"
version = "1.2.0.0"
sizes = ["NormalSize", "LargeFonts"]

[[scheme]]
id = "NormalColor"
name = "Blue"
ini = ["NORMALBLUE_INI", "LARGEBLUE_INI"]

[[ini]]
resource = "NORMALBLUE_INI"

[[ini]]
resource = "LARGEBLUE_INI"
min_depth = 8

[bitmaps]
BLUE_BUTTON_BMP = 8
BLUE_FRAME_BMP = 24

[strings]
5001 = "A small style"
"#;

const THEMES: &str = "[documentation]\nDisplayName = Old name\n\n[ColorScheme.NormalColor]\nDisplayName = Blue ; shown in XP\n";
const INI: &str = "[Button.PushButton]\nImageFile = Blue\\Button.bmp\nFillColor = 0 84 227\nTransparentColor = 255 0 255\n\n[Window.FrameLeft]\nImageFile = Blue\\Frame.bmp\n";

/// Folder below the target directory, empty at the start of each test.
fn temp(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn button() -> Dib {
    let mut d = Dib::new_rgba(3, 1);
    d.bpp = 8;
    d.palette = vec![[255, 0, 255, 255], [0, 84, 227, 255], [255, 255, 255, 255]];
    d.indices = vec![0, 1, 2];
    d.refresh_from_palette();
    d
}

fn tiny(name: &str) -> PathBuf {
    let dir = temp(name);
    fs::create_dir_all(dir.join("ini")).unwrap();
    fs::create_dir_all(dir.join("bitmaps")).unwrap();
    fs::write(dir.join("theme.toml"), TOML).unwrap();
    fs::write(dir.join("ini/THEMES_INI.ini"), THEMES).unwrap();
    fs::write(dir.join("ini/NORMALBLUE_INI.ini"), INI).unwrap();
    fs::write(dir.join("ini/LARGEBLUE_INI.ini"), INI).unwrap();
    let mut frame = Dib::new_rgba(2, 2);
    frame.bpp = 24;
    for p in frame.rgba.chunks_exact_mut(4) {
        p.copy_from_slice(&[0, 60, 200, 255]);
    }
    let png = |d: &Dib| encode_png(d).unwrap();
    fs::write(dir.join("bitmaps/BLUE_BUTTON_BMP.png"), png(&button())).unwrap();
    fs::write(dir.join("bitmaps/BLUE_FRAME_BMP.png"), png(&frame)).unwrap();
    dir
}

fn error(dir: &Path) -> String {
    Project::load(dir).unwrap_err().to_string()
}

#[test]
fn hand_written_project_builds_a_style() {
    let s = Project::load(&tiny("build")).unwrap().style;
    let s = VisualStyle::from_bytes(&s.to_bytes()).unwrap();
    assert_eq!(s.display_name().as_deref(), Some("Tiny"));
    assert_eq!(s.strings()[&5000], "Tiny");
    assert_eq!(s.strings()[&5001], "A small style");
    assert_eq!(s.color_display_name("NormalColor").as_deref(), Some("Blue"));
    let v = s.variants().unwrap();
    assert_eq!(v.len(), 2);
    assert_eq!(
        (v[1].size.as_str(), v[1].resource.as_str()),
        ("LargeFonts", "LARGEBLUE_INI")
    );
    assert!(s.missing_images().unwrap().is_empty());
    assert_eq!(s.bitmap("BLUE_BUTTON_BMP").unwrap(), button());
    let info = s.version_info().unwrap().unwrap();
    assert_eq!(info.fixed.file_version, [1, 2, 0, 0]);
    // Windows line ends in the style, whatever the editor wrote.
    let raw = s.ini("NORMALBLUE_INI").unwrap().to_text();
    assert_eq!(raw, INI.replace('\n', "\r\n"));
}

#[test]
fn saving_touches_only_what_changed() {
    let dir = tiny("minimal-save");
    let mut p = Project::load(&dir).unwrap();
    p.save(&dir).unwrap(); // the new name moves into THEMES_INI
    let rep = p.save(&dir).unwrap();
    assert!(rep.written.is_empty() && rep.removed.is_empty(), "{rep:?}");
    let rep = Project::load(&dir).unwrap().save(&dir).unwrap();
    assert!(rep.written.is_empty(), "{rep:?}");

    let mut b = button();
    b.indices[0] = 1;
    b.refresh_from_palette();
    p.style.set_bitmap("BLUE_BUTTON_BMP", &b);
    let rep = p.save(&dir).unwrap();
    assert_eq!(rep.written, [dir.join("bitmaps/BLUE_BUTTON_BMP.png")]);
}

#[test]
fn removed_resources_leave_the_folder_but_other_files_stay() {
    let dir = tiny("remove");
    fs::write(dir.join("bitmaps/button.xcf"), "source").unwrap();
    let mut p = Project::load(&dir).unwrap();
    let bitmap = ResId::Id(2);
    p.style.resources.remove(&bitmap, &"BLUE_FRAME_BMP".into());
    let rep = p.save(&dir).unwrap();
    assert_eq!(rep.removed, [dir.join("bitmaps/BLUE_FRAME_BMP.png")]);
    assert!(dir.join("bitmaps/button.xcf").is_file());
}

#[test]
fn unknown_resources_are_kept_as_they_are() {
    let dir = temp("raw");
    let mut p = Project::load(&tiny("raw-source")).unwrap();
    let odd = [
        ("CUSTOM", "../../ESCAPE", 1033, vec![1, 2, 3]),
        ("CUSTOM", "PLAIN", 1031, vec![4]),
        ("PACKTHEM_VERSION", "OTHER", 1033, vec![9, 9]),
    ];
    for (kind, name, lang, data) in &odd {
        p.style.resources.set(Resource {
            kind: (*kind).into(),
            name: (*name).into(),
            lang: *lang,
            codepage: 1252,
            data: data.clone(),
        });
    }
    p.save(&dir).unwrap();
    let back = Project::load(&dir).unwrap().style.resources;
    for (kind, name, lang, data) in &odd {
        let r = back.get_lang(&(*kind).into(), &(*name).into(), *lang);
        let r = r.unwrap_or_else(|| panic!("{kind}/{name} is gone"));
        assert_eq!((&r.data, r.codepage), (data, 1252));
    }
}

#[test]
fn recolored_project_keeps_the_key_color() {
    let dir = tiny("recolor");
    let mut p = Project::load(&dir).unwrap();
    p.style
        .recolor_scheme("NormalColor", &Adjust::hue(60.0))
        .unwrap();
    p.save(&dir).unwrap();
    let s = Project::load(&dir).unwrap().style;
    let b = s.bitmap("BLUE_BUTTON_BMP").unwrap();
    assert_eq!(b.pixel(0, 0), [255, 0, 255, 255]);
    assert_ne!(b.pixel(1, 0), [0, 84, 227, 255]);
    let text = fs::read_to_string(dir.join("ini/NORMALBLUE_INI.ini")).unwrap();
    assert!(text.contains("TransparentColor = 255 0 255"));
    assert!(!text.contains("FillColor = 0 84 227"));
}

#[test]
fn files_from_windows_editors_load() {
    let dir = tiny("bom");
    let bom = |t: &str| format!("\u{feff}{}", t.replace('\n', "\r\n"));
    fs::write(dir.join("theme.toml"), bom(TOML)).unwrap();
    fs::write(dir.join("ini/NORMALBLUE_INI.ini"), bom(INI)).unwrap();
    let s = Project::load(&dir).unwrap().style;
    let ini = s.ini("NORMALBLUE_INI").unwrap().to_text();
    assert_eq!(ini, INI.replace('\n', "\r\n"));
}

#[test]
fn errors_name_the_file() {
    let dir = tiny("missing-png");
    fs::remove_file(dir.join("bitmaps/BLUE_FRAME_BMP.png")).unwrap();
    assert!(error(&dir).contains("BLUE_FRAME_BMP.png: file is missing"));

    let dir = tiny("missing-ini");
    fs::remove_file(dir.join("ini/LARGEBLUE_INI.ini")).unwrap();
    assert!(error(&dir).contains("LARGEBLUE_INI.ini: file is missing"));

    let dir = tiny("alpha");
    let png = encode_png(&Dib::new_rgba(2, 2)).unwrap();
    fs::write(dir.join("bitmaps/BLUE_FRAME_BMP.png"), png).unwrap();
    let e = error(&dir);
    assert!(
        e.contains("BLUE_FRAME_BMP.png") && e.contains("alpha"),
        "{e}"
    );

    let dir = tiny("latin1");
    fs::write(dir.join("ini/THEMES_INI.ini"), b"; \xa9").unwrap();
    assert!(error(&dir).contains("THEMES_INI.ini: not UTF-8"));
}

#[test]
fn manifest_mistakes_are_reported() {
    let cases = [
        ("format = 1", "format = 2", "format 2 is not supported"),
        ("min_depth = 8", "min_dept = 8", "min_dept"),
        (", \"LARGEBLUE_INI\"]", "]", "1 INI files for 2 sizes"),
        (
            "\"LARGEBLUE_INI\"]",
            "\"NOPE\"]",
            "no [[ini]] entry for NOPE",
        ),
        (
            "BLUE_FRAME_BMP = 24",
            "BLUE_FRAME_BMP = 16",
            "16 is not a bitmap depth",
        ),
        (
            "BLUE_FRAME_BMP = 24",
            "\"../X\" = 24",
            "not a valid bitmap name",
        ),
        ("1.2.0.0", "one", "not a version number"),
        ("5001 =", "title =", "not a string id"),
        (
            "[bitmaps]",
            "[[resource]]\nkind = 10\nname = 1\nlanguage = 0\nfile = \"../../secret\"\n[bitmaps]",
            "plain file name",
        ),
    ];
    let dir = tiny("mistakes");
    for (from, to, want) in cases {
        let text = TOML.replace(from, to);
        assert_ne!(text, TOML, "{from}");
        fs::write(dir.join("theme.toml"), text).unwrap();
        let e = error(&dir);
        assert!(e.contains(want), "{to}: {e}");
    }
}
