//! Tests against Luna's `shellstyle.dll`, see `themeloom-testdata`.

use themeloom_core::color::{hue_delta, Adjust, Rgb};
use themeloom_core::pe::{rt, ResId};
use themeloom_core::render::{render_explorer_bar, ExplorerLabels};
use themeloom_core::shellstyle::parse_colorref;
use themeloom_core::version::VersionInfo;
use themeloom_core::ShellStyle;
use themeloom_testdata::fixture;

fn luna() -> ShellStyle {
    ShellStyle::from_bytes(&fixture("luna-normalcolor-shellstyle.dll")).unwrap()
}

fn violet(s: &ShellStyle) -> ShellStyle {
    let src = s.hue().unwrap();
    let mut out = s.clone();
    let rep = out.recolor(&Adjust::hue(hue_delta(src, 275.0)).focused(src));
    assert!(rep.bitmaps_changed > 10, "{rep:?}");
    assert!(rep.ui_values_changed > 20, "{rep:?}");
    out
}

fn hue(c: Rgb) -> f32 {
    c.to_hsl().h
}

#[test]
#[ignore = "needs fixture luna-normalcolor-shellstyle.dll"]
fn write_and_load_keeps_every_resource() {
    let s = luna();
    let back = ShellStyle::from_bytes(&s.to_bytes()).unwrap();
    assert_eq!(back.resources.len(), s.resources.len());
    assert_eq!(back.resources.sorted(), s.resources.sorted());
    assert_eq!(s.uifile_ids(), [ResId::Id(1), ResId::Id(2)]);
    assert_eq!(s.bitmap_ids().len(), 25);
    for id in s.bitmap_ids() {
        s.bitmap(&id).unwrap();
    }
    assert_eq!(parse_colorref(&s.strings()[&100]), Some(Rgb(238, 242, 251)));
}

#[test]
#[ignore = "needs fixture luna-normalcolor-shellstyle.dll"]
fn recolor_to_violet_changes_headers_and_gradient_only() {
    let before = luna();
    let after = violet(&before);
    let after = ShellStyle::from_bytes(&after.to_bytes()).unwrap();

    for id in [110, 112] {
        let id = ResId::Id(id);
        let (a, b) = (before.bitmap(&id).unwrap(), after.bitmap(&id).unwrap());
        assert_eq!((a.bpp, &a.indices), (b.bpp, &b.indices), "{id}");
        let mut keys = 0;
        for (p, q) in a.rgba.chunks_exact(4).zip(b.rgba.chunks_exact(4)) {
            let magenta = |p: &[u8]| p[..3] == [255, 0, 255];
            assert_eq!(magenta(p), magenta(q), "{id}: key color");
            keys += magenta(p) as usize;
        }
        assert!(keys > 0, "{id}: no key color");
        let p = b.pixel(180, 10);
        let h = hue(Rgb(p[0], p[1], p[2]));
        assert!(hue_delta(h, 275.0).abs() < 25.0, "{id}: hue {h}");
    }

    let list = |s: &ShellStyle| {
        let f = s.uifile(&ResId::Id(1)).unwrap();
        let sheet = f.sheet("taskpane").unwrap();
        let v = sheet.get("element", "sectionlist", &[], "background");
        v.unwrap().to_string()
    };
    assert_eq!(
        list(&before),
        "gradient(argb(0,123,162,231), argb(0,99,117,214), 1)"
    );
    assert_ne!(list(&before), list(&after));
    // Pale tints follow, or the headers get a blue band in the middle.
    let pale = parse_colorref(&after.strings()[&100]).unwrap();
    assert!(hue_delta(hue(pale), 275.0).abs() < 25.0, "{pale:?}");

    let files = [ResId::Id(1), ResId::Id(2)];
    for id in &files {
        let (a, b) = (before.uifile(id).unwrap(), after.uifile(id).unwrap());
        let lines = |f: &themeloom_core::UiFile| f.as_bytes().split(|c| *c == b'\n').count();
        assert_eq!(lines(&a), lines(&b));
        assert_eq!(a.image_keys(), b.image_keys());
        for c in b.colors().iter().filter(|c| c.in_gradient) {
            let h = hue(c.color);
            assert!(hue_delta(h, 275.0).abs() < 25.0, "gradient hue {h}");
        }
        let hidden = |f: &themeloom_core::UiFile| {
            let c = f.colors();
            c.iter().filter(|c| !c.is_visible()).count()
        };
        assert_eq!(hidden(&a), hidden(&b));
    }

    for r in before.resources.iter() {
        let same = !matches!(r.kind, ResId::Id(rt::BITMAP | rt::STRING))
            && r.kind != ResId::name("UIFILE");
        if same {
            assert_eq!(after.resources.get(&r.kind, &r.name), Some(r));
        }
    }
}

#[test]
#[ignore = "needs fixture luna-normalcolor-shellstyle.dll"]
fn a_modified_file_does_not_claim_to_be_microsofts() {
    let mut style = VersionInfo::new([1, 0, 0, 0]);
    style.set("CompanyName", "Themeloom");
    style.set("ProductName", "Violet");
    let s = luna();
    let old = s.version_info().unwrap().unwrap();
    assert!(old.get("CompanyName").unwrap().contains("Microsoft"));
    let back = ShellStyle::from_bytes(&s.stamped(&style).to_bytes()).unwrap();
    let new = back.version_info().unwrap().unwrap();
    assert_eq!(new.get("FileDescription"), Some("Violet Explorer Bar"));
    assert_eq!(new.get("OriginalFilename"), Some("shellstyle.dll"));
    assert_eq!(new.fixed.file_version, old.fixed.file_version);
    for t in &new.string_tables {
        for (key, value) in &t.strings {
            assert!(!value.contains("Microsoft"), "{key}: {value}");
        }
    }
}

#[test]
#[ignore = "needs fixture luna-normalcolor-shellstyle.dll"]
fn the_scene_shows_the_files_own_colors() {
    let s = luna();
    let labels = ExplorerLabels::default();
    let scene = |s: &ShellStyle| render_explorer_bar(s, 800, 600, &labels).unwrap();
    let blue = scene(&s);
    let px = |sc: &themeloom_core::render::Scene, x: i32, y: i32| {
        let i = (y as usize * 800 + x as usize) * 4;
        Rgb(
            sc.canvas.rgba[i],
            sc.canvas.rgba[i + 1],
            sc.canvas.rgba[i + 2],
        )
    };
    assert!(blue.canvas.rgba.chunks_exact(4).all(|p| p[3] == 255));
    assert_eq!(px(&blue, 5, 0), Rgb(123, 162, 231), "top of the gradient");
    assert_eq!(
        px(&blue, 5, 598),
        Rgb(99, 117, 214),
        "bottom of the gradient"
    );
    assert_eq!(px(&blue, 400, 5), Rgb(99, 117, 214), "system folder page");
    for want in [
        "taskpane.element#sectionlist",
        "mainsectionss.button#header",
        "sectionss.button#header",
        "sectionss.element#arrow",
        "main.element#blockade",
    ] {
        assert!(blue.regions.iter().any(|r| r.section == want), "{want}");
    }
    let head = blue.regions.iter();
    let head = head
        .filter(|r| r.section == "sectionss.button#header")
        .map(|r| r.rect)
        .next()
        .unwrap();
    // The corner is the key color: the pane shows through.
    assert_ne!(px(&blue, head.x, head.y), Rgb::MAGENTA);
    let title = &blue.texts[0];
    assert_eq!((title.color, title.font.bold), (Rgb(255, 255, 255), true));
    assert_eq!(
        (title.font.family.as_str(), title.font.size),
        ("Tahoma", 8.0)
    );

    let violet = scene(&violet(&s));
    assert_eq!(violet.regions, blue.regions);
    for (x, y) in [(5, 0), (5, 598), (400, 5)] {
        assert!(hue_delta(hue(px(&violet, x, y)), 275.0).abs() < 25.0);
    }
}
