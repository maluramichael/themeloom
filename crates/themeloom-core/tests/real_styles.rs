//! Tests against real visual styles. The files are copyrighted and never part
//! of the repository: point THEMELOOM_FIXTURES at a folder holding them,
//! otherwise these tests are skipped.

use std::path::PathBuf;
use themeloom_core::color::{hue_delta, Adjust};
use themeloom_core::VisualStyle;

fn fixture(name: &str) -> Option<Vec<u8>> {
    let dir = std::env::var_os("THEMELOOM_FIXTURES")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../themeloom-fixtures")
        });
    std::fs::read(dir.join(name)).ok()
}

#[test]
fn luna_structure() {
    let Some(data) = fixture("luna.msstyles") else {
        return;
    };
    let s = VisualStyle::from_bytes(&data).unwrap();
    assert!(s.was_signed);
    assert_eq!(s.color_names(), ["NormalColor", "Metallic", "HomeStead"]);
    assert_eq!(
        s.size_names(),
        ["NormalSize", "LargeFonts", "ExtraLargeFonts"]
    );
    let v = s.variants().unwrap();
    assert_eq!(v.len(), 9);
    let find = |c: &str, z: &str| {
        v.iter()
            .find(|x| x.color == c && x.size == z)
            .unwrap()
            .resource
            .clone()
    };
    assert_eq!(find("NormalColor", "NormalSize"), "NORMALBLUE_INI");
    assert_eq!(find("NormalColor", "LargeFonts"), "LARGEFONTSBLUE_INI");
    assert_eq!(find("Metallic", "NormalSize"), "NORMALMETALLIC_INI");
    assert_eq!(
        find("HomeStead", "ExtraLargeFonts"),
        "EXTRALARGEHOMESTEAD_INI"
    );
    assert_eq!(s.display_name().as_deref(), Some("Windows XP style"));
    assert!(
        s.missing_images().unwrap().is_empty(),
        "{:?}",
        s.missing_images()
    );
    // every bitmap decodes
    for n in s.bitmap_names() {
        s.bitmap(&n).unwrap_or_else(|e| panic!("{n}: {e}"));
    }
    let hue = s.scheme_hue("NormalColor").unwrap().unwrap();
    assert!((hue - 215.0).abs() < 15.0, "luna blue hue {hue}");
}

#[test]
fn royale_noir_structure() {
    let Some(data) = fixture("RoyalNoir.msstyles") else {
        return;
    };
    let s = VisualStyle::from_bytes(&data).unwrap();
    assert_eq!(s.color_names(), ["NormalColor", "Metallic"]);
    let v = s.variants().unwrap();
    assert!(v.iter().any(|x| x.color == "NormalColor"
        && x.size == "NormalSize"
        && x.resource == "NORMALROYALE_INI"));
    assert!(v.iter().any(|x| x.color == "Metallic"
        && x.size == "NormalSize"
        && x.resource == "NORMALDARKROYALE_INI"));
    assert_eq!(
        s.color_display_name("NormalColor").as_deref(),
        Some("Royale")
    );
    assert!(
        s.missing_images().unwrap().is_empty(),
        "{:?}",
        s.missing_images()
    );
}

#[test]
fn royale_recolor_to_violet() {
    let Some(data) = fixture("RoyalNoir.msstyles") else {
        return;
    };
    let mut s = VisualStyle::from_bytes(&data).unwrap();
    let before_noir: Vec<_> = s
        .images_by_color()
        .unwrap()
        .get("Metallic")
        .unwrap()
        .iter()
        .map(|n| (n.clone(), s.bitmap(n).unwrap()))
        .collect();
    let src = s.scheme_hue("NormalColor").unwrap().unwrap();
    let adj = Adjust::hue(hue_delta(src, 275.0)).focused(src);
    let rep = s.recolor_scheme("NormalColor", &adj).unwrap();
    assert!(rep.bitmaps_changed > 50, "{rep:?}");
    assert!(rep.ini_values_changed > 20, "{rep:?}");
    s.set_display_name("Royale Violet");
    s.set_color_display_name("NormalColor", "Violet").unwrap();

    let bytes = s.to_bytes();
    let back = VisualStyle::from_bytes(&bytes).unwrap();
    assert!(!back.was_signed);
    assert_eq!(back.display_name().as_deref(), Some("Royale Violet"));
    assert_eq!(
        back.color_display_name("NormalColor").as_deref(),
        Some("Violet")
    );
    assert!(back.missing_images().unwrap().is_empty());
    let caption = back
        .ini("NORMALROYALE_INI")
        .unwrap()
        .get("SysMetrics", "ActiveCaption")
        .unwrap();
    let caption = themeloom_core::ini::parse_rgb(&caption).unwrap().to_hsl().h;
    assert!(
        hue_delta(caption, 275.0).abs() < 8.0,
        "caption hue {caption}"
    );
    // The green start button keeps its color.
    let start = back.bitmap("ROYALE_STARTBUTTON_BMP").unwrap();
    let orig_start = VisualStyle::from_bytes(&data)
        .unwrap()
        .bitmap("ROYALE_STARTBUTTON_BMP")
        .unwrap();
    let changed = start
        .rgba
        .chunks(4)
        .zip(orig_start.rgba.chunks(4))
        .filter(|(a, b)| a != b)
        .count();
    let share = changed as f32 / (start.width * start.height) as f32;
    assert!(
        share < 0.1,
        "{:.0}% of the start button changed",
        share * 100.0
    );
    // The other scheme is untouched.
    for (n, dib) in before_noir {
        assert_eq!(back.bitmap(&n).unwrap(), dib, "{n} changed");
    }
}

#[test]
fn royale_and_luna_render_scenes() {
    use themeloom_core::render::{render_scene, Labels, SceneKind};
    for name in ["RoyalNoir.msstyles", "luna.msstyles"] {
        let Some(data) = fixture(name) else {
            eprintln!("skip: fixture {name} missing");
            continue;
        };
        let style = VisualStyle::from_bytes(&data).unwrap();
        for kind in [SceneKind::Desktop, SceneKind::Controls] {
            let sc = render_scene(
                &style,
                "NormalColor",
                "NormalSize",
                kind,
                800,
                600,
                &Labels::default(),
            )
            .unwrap();
            let covered = sc.canvas.rgba.chunks_exact(4).filter(|p| p[3] > 0).count();
            assert_eq!(
                covered,
                800 * 600,
                "{name} {kind:?}: background covers the canvas"
            );
            for want in [
                "Window.Caption",
                "Window.CloseButton",
                "Start::Button",
                "Button.PushButton",
            ] {
                if kind == SceneKind::Controls && want.starts_with("W")
                    || kind == SceneKind::Controls && want.starts_with("S")
                {
                    continue;
                }
                assert!(
                    sc.regions.iter().any(|r| r.section == want),
                    "{name} {kind:?}: region {want}"
                );
            }
        }
        // The close button is drawn from the theme's own bitmap: its average
        // color is reddish in both Luna and Royale.
        let sc = render_scene(
            &style,
            "NormalColor",
            "NormalSize",
            SceneKind::Desktop,
            800,
            600,
            &Labels::default(),
        )
        .unwrap();
        let close = sc
            .regions
            .iter()
            .rev()
            .find(|r| r.section == "Window.CloseButton")
            .unwrap()
            .rect;
        let (mut r, mut b, mut n) = (0u64, 0u64, 0u64);
        for y in close.y..close.y + close.h {
            for x in close.x..close.x + close.w {
                let i = ((y as u32 * 800 + x as u32) * 4) as usize;
                r += sc.canvas.rgba[i] as u64;
                b += sc.canvas.rgba[i + 2] as u64;
                n += 1;
            }
        }
        assert!(
            r / n > b / n,
            "{name}: close button should be red, got r={} b={}",
            r / n,
            b / n
        );
    }
}
