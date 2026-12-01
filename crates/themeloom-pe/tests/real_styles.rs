//! Round-trip tests against real visual styles. The files are copyrighted and
//! never part of the repository: point THEMELOOM_FIXTURES at a folder holding
//! them, otherwise these tests are skipped.

use std::path::PathBuf;
use themeloom_pe::{read_image_info, read_resources, write_resource_dll, WriteOptions};

fn fixture(name: &str) -> Option<Vec<u8>> {
    let dir = std::env::var_os("THEMELOOM_FIXTURES")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../themeloom-fixtures")
        });
    std::fs::read(dir.join(name)).ok()
}

fn roundtrip(name: &str) {
    let Some(orig) = fixture(name) else {
        eprintln!("skipping {name}: fixture not available");
        return;
    };
    let info = read_image_info(&orig).unwrap();
    let set = read_resources(&orig).unwrap();
    assert!(!set.is_empty());
    let rebuilt = write_resource_dll(&set, &WriteOptions::default());
    let back = read_resources(&rebuilt).unwrap();
    let mut a = set.sorted().into_iter().cloned().collect::<Vec<_>>();
    let mut b = back.sorted().into_iter().cloned().collect::<Vec<_>>();
    a.sort_by(|x, y| {
        format!("{}{}{}", x.kind, x.name, x.lang).cmp(&format!("{}{}{}", y.kind, y.name, y.lang))
    });
    b.sort_by(|x, y| {
        format!("{}{}{}", x.kind, x.name, x.lang).cmp(&format!("{}{}{}", y.kind, y.name, y.lang))
    });
    assert_eq!(a, b, "{name}: resource tree differs after rebuild");
    let new_info = read_image_info(&rebuilt).unwrap();
    assert_eq!(new_info.overlay_len, 0, "signature must not be copied");
    eprintln!(
        "{name}: {} resources, original overlay {} bytes, {} -> {} bytes",
        set.len(),
        info.overlay_len,
        orig.len(),
        rebuilt.len()
    );
}

#[test]
fn luna_roundtrip() {
    roundtrip("luna.msstyles");
}

#[test]
fn royale_noir_roundtrip() {
    roundtrip("RoyalNoir.msstyles");
}

#[test]
fn luna_shellstyle_roundtrip() {
    roundtrip("luna-normalcolor-shellstyle.dll");
}

#[test]
fn logonui_resources_readable() {
    let Some(orig) = fixture("logonui-5512.exe") else {
        return;
    };
    let set = read_resources(&orig).unwrap();
    assert!(!set.is_empty());
}
