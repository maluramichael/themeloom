//! Explorer bars in projects and next to style files.

use std::fs;
use std::path::{Path, PathBuf};

use themeloom_core::color::Adjust;
use themeloom_core::pe::{rt, ResId, Resource, ResourceSet};
use themeloom_core::{Dib, ShellStyle, UiFile, VisualStyle};
use themeloom_project::Project;
use themeloom_testdata::{fixture, fixture_path};

const UI: &str = "<style resid=taskpane>\r\nelement [id=atom(sectionlist)]\r\n{\r\n\
    background: gradient(argb(0,123,162,231), argb(0,99,117,214), 1);\r\n}\r\n</style>\r\n";

/// Folder below the target directory, empty at the start of each test.
fn temp(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn head() -> Dib {
    let mut d = Dib::new_rgba(2, 1);
    d.bpp = 8;
    d.palette = vec![[255, 0, 255, 255], [0, 84, 227, 255]];
    d.indices = vec![0, 1];
    d.refresh_from_palette();
    d
}

fn shell() -> ShellStyle {
    let mut s = ShellStyle {
        resources: ResourceSet::new(),
    };
    s.set_uifile(&ResId::Id(1), &UiFile::new(UI));
    s.set_bitmap(&ResId::Id(110), &head());
    s.set_bitmap(&"LOGO".into(), &head());
    s.set_string(1, "Tahoma");
    let raw = [
        (rt::HTML.into(), "A.CSS".into(), 1033, b"a { }".to_vec()),
        (
            "UIFILE".into(),
            7.into(),
            1033,
            b"unix\nlines \xe4".to_vec(),
        ),
        (rt::BITMAP.into(), 9.into(), 1033, vec![1, 2, 3]),
        (rt::BITMAP.into(), 110.into(), 1031, head().encode()),
    ];
    for (kind, name, lang, data) in raw {
        s.resources.set(Resource {
            kind,
            name,
            lang,
            codepage: 0,
            data,
        });
    }
    s
}

/// A style with the schemes `NormalColor` and `Metallic`, without images.
fn style() -> VisualStyle {
    let dir = temp("shell-style-source");
    let toml = "format = 1\nname = \"Tiny\"\nversion = \"1.0\"\nsizes = [\"NormalSize\"]\n\
        [[scheme]]\nid = \"NormalColor\"\nname = \"Blue\"\nini = [\"A_INI\"]\n\
        [[scheme]]\nid = \"Metallic\"\nname = \"Silver\"\nini = [\"A_INI\"]\n\
        [[ini]]\nresource = \"A_INI\"\n";
    fs::create_dir_all(dir.join("ini")).unwrap();
    fs::write(dir.join("theme.toml"), toml).unwrap();
    fs::write(dir.join("ini/THEMES_INI.ini"), "[documentation]\n").unwrap();
    fs::write(
        dir.join("ini/A_INI.ini"),
        "[Button]\nFillColor = 0 84 227\n",
    )
    .unwrap();
    Project::load(&dir).unwrap().style
}

fn project() -> Project {
    // One style for all tests of this file, they run in parallel.
    static STYLE: std::sync::OnceLock<VisualStyle> = std::sync::OnceLock::new();
    let mut p = Project::new(STYLE.get_or_init(style).clone());
    p.shell.insert("NormalColor".into(), shell());
    p
}

/// Every resource but VERSION, bitmaps by their pixels.
fn assert_same(a: &ShellStyle, b: &ShellStyle) {
    let list = |s: &ShellStyle| -> Vec<Resource> {
        let all = s.resources.sorted().into_iter();
        all.filter(|r| r.kind != ResId::Id(rt::VERSION))
            .cloned()
            .collect()
    };
    let (a, b) = (list(a), list(b));
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(&b) {
        let id = format!("{}/{}/{}", x.kind, x.name, x.lang);
        assert_eq!(id, format!("{}/{}/{}", y.kind, y.name, y.lang));
        match (Dib::decode(&x.data), Dib::decode(&y.data)) {
            (Ok(p), Ok(q)) if x.kind == ResId::Id(rt::BITMAP) => {
                assert!(p.bpp == q.bpp && p.rgba == q.rgba, "{id}");
            }
            _ => assert!(x.data == y.data, "{id}: data differs"),
        }
    }
}

#[test]
fn unpack_and_build_keep_the_explorer_bar() {
    let dir = temp("shell-roundtrip");
    project().save(&dir).unwrap();
    let base = dir.join("shellstyle/NormalColor");
    for f in [
        "shellstyle.toml",
        "uifile/1.txt",
        "bitmaps/110.png",
        "bitmaps/LOGO.png",
    ] {
        assert!(base.join(f).is_file(), "{f}");
    }
    assert!(!base.join("uifile/7.txt").exists(), "not storable as text");
    let text = fs::read_to_string(base.join("uifile/1.txt")).unwrap();
    assert_eq!(text, UI.replace("\r\n", "\n"));

    let back = Project::load(&dir).unwrap();
    assert_eq!(back.shell.len(), 1);
    assert_same(&back.shell["NormalColor"], &shell());
    let rep = back.save(&dir).unwrap();
    assert!(rep.written.is_empty() && rep.removed.is_empty(), "{rep:?}");
}

#[test]
fn saving_touches_only_what_changed_and_removes_what_is_gone() {
    let dir = temp("shell-save");
    let mut p = project();
    p.save(&dir).unwrap();
    let base = dir.join("shellstyle/NormalColor");
    let s = p.shell.get_mut("NormalColor").unwrap();
    s.resources.remove(&rt::BITMAP.into(), &"LOGO".into());
    let mut ui = s.uifile(&ResId::Id(1)).unwrap();
    ui.set_color(0, themeloom_core::Rgb(1, 2, 3));
    s.set_uifile(&ResId::Id(1), &ui);
    let rep = p.save(&dir).unwrap();
    assert_eq!(
        rep.written,
        [base.join("uifile/1.txt"), base.join("shellstyle.toml")]
    );
    assert_eq!(rep.removed, [base.join("bitmaps/LOGO.png")]);

    fs::write(base.join("notes.md"), "mine").unwrap();
    p.shell.clear();
    p.save(&dir).unwrap();
    let left: Vec<_> = fs::read_dir(&base).unwrap().flatten().collect();
    assert_eq!(left.len(), 1, "{left:?}");
    assert!(base.join("notes.md").is_file());
}

#[test]
fn mistakes_name_the_file() {
    let dir = temp("shell-mistakes");
    let base = dir.join("shellstyle/NormalColor");
    let error = || Project::load(&dir).unwrap_err().to_string();
    project().save(&dir).unwrap();
    fs::write(base.join("uifile/1.txt"), "/* ü */").unwrap();
    assert!(error().contains("1.txt: only ASCII"), "{}", error());
    fs::remove_file(base.join("uifile/1.txt")).unwrap();
    assert!(error().contains("1.txt: file is missing"), "{}", error());
    fs::rename(&base, dir.join("shellstyle/NormalColour")).unwrap();
    assert!(error().contains("no color scheme"), "{}", error());
}

#[test]
fn style_files_bring_their_shell_folder() {
    let dir = temp("shell-files");
    let (one, two) = (dir.join("one"), dir.join("two"));
    fs::create_dir_all(&one).unwrap();
    fs::create_dir_all(&two).unwrap();
    let rep = project().export(&one.join("Tiny.msstyles")).unwrap();
    assert_eq!(
        rep.shellstyles,
        [one.join("Shell/NormalColor/shellstyle.dll")]
    );

    // Windows does not care about the case of the names.
    fs::rename(one.join("Shell"), one.join("shell-")).unwrap();
    fs::rename(one.join("shell-"), one.join("SHELL")).unwrap();
    let mut p = Project::open(&one.join("Tiny.msstyles")).unwrap();
    assert_same(&p.shell["NormalColor"], &shell());
    let info = p.shell["NormalColor"].version_info().unwrap().unwrap();
    assert_eq!(info.get("ProductName"), Some("Tiny"));

    let (rep, shell_rep) = p.recolor_scheme("normalcolor", &Adjust::hue(60.0)).unwrap();
    assert_eq!(rep.ini_values_changed, 1);
    assert_eq!(shell_rep.unwrap().ui_values_changed, 2);
    p.export(&two.join("Violet.msstyles")).unwrap();
    let back = Project::open(&two.join("Violet.msstyles")).unwrap();
    let d = back.shell["NormalColor"].bitmap(&ResId::Id(110)).unwrap();
    assert_eq!(d.pixel(0, 0), [255, 0, 255, 255]);
    assert_ne!(d.pixel(1, 0), [0, 84, 227, 255]);
}

#[test]
fn the_shell_folder_of_another_style_is_not_overwritten() {
    let dir = temp("shell-guard");
    let mut p = project();
    p.export(&dir.join("Tiny.msstyles")).unwrap();
    let file = dir.join("Shell/NormalColor/shellstyle.dll");
    let before = fs::read(&file).unwrap();
    p.recolor_scheme("NormalColor", &Adjust::hue(60.0)).unwrap();
    let rep = p.export(&dir.join("Violet.msstyles")).unwrap();
    assert_eq!(rep.shell_taken_by, Some(dir.join("Tiny.msstyles")));
    assert!(rep.shellstyles.is_empty());
    assert_eq!(fs::read(&file).unwrap(), before);
    assert!(dir.join("Violet.msstyles").is_file());
}

#[test]
#[ignore = "needs fixture luna.msstyles and luna-normalcolor-shellstyle.dll"]
fn luna_with_explorer_bar_survives_unpack_and_build() {
    let dir = temp("shell-luna");
    let shell_dir = dir.join("in/Shell/NormalColor");
    fs::create_dir_all(&shell_dir).unwrap();
    fs::create_dir_all(dir.join("out")).unwrap();
    let copy = |from: &str, to: PathBuf| fs::copy(fixture_path(from), to).unwrap();
    copy("luna.msstyles", dir.join("in/luna.msstyles"));
    copy(
        "luna-normalcolor-shellstyle.dll",
        shell_dir.join("shellstyle.dll"),
    );
    let project = dir.join("project");
    Project::open(&dir.join("in/luna.msstyles"))
        .unwrap()
        .save(&project)
        .unwrap();
    // Nothing of Luna's Explorer bar has to be stored as an opaque file
    // except the three web resources.
    let raw = project.join("shellstyle/NormalColor/resources");
    assert_eq!(fs::read_dir(raw).unwrap().count(), 3);
    let p = Project::load(&project).unwrap();
    p.export(&dir.join("out/Luna.msstyles")).unwrap();
    let built = fs::read(dir.join("out/Shell/NormalColor/shellstyle.dll")).unwrap();
    let built = ShellStyle::from_bytes(&built).unwrap();
    let luna = ShellStyle::from_bytes(&fixture("luna-normalcolor-shellstyle.dll")).unwrap();
    assert_same(&built, &luna);
    let info = |s: &ShellStyle| s.version_info().unwrap().unwrap();
    assert_eq!(
        info(&built).fixed.file_version,
        info(&luna).fixed.file_version
    );
    assert_ne!(
        info(&built).get("CompanyName"),
        info(&luna).get("CompanyName")
    );
    let rep = p.save(&project).unwrap();
    assert!(rep.written.is_empty(), "{rep:?}");
}
