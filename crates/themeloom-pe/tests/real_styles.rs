//! Round-trip tests against real visual styles. The files are copyrighted and
//! never part of the repository, so these tests are ignored by default; see
//! `themeloom-testdata` for where the files go.

use themeloom_pe::{read_image_info, read_resources, write_resource_dll, WriteOptions};
use themeloom_testdata::fixture;

fn roundtrip(name: &str) {
    let orig = fixture(name);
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
#[ignore = "needs fixture luna.msstyles"]
fn luna_roundtrip() {
    roundtrip("luna.msstyles");
}

#[test]
#[ignore = "needs fixture RoyalNoir.msstyles"]
fn royale_noir_roundtrip() {
    roundtrip("RoyalNoir.msstyles");
}

#[test]
#[ignore = "needs fixture luna-normalcolor-shellstyle.dll"]
fn luna_shellstyle_roundtrip() {
    roundtrip("luna-normalcolor-shellstyle.dll");
}

#[test]
#[ignore = "needs fixture logonui-5512.exe"]
fn logonui_resources_readable() {
    let orig = fixture("logonui-5512.exe");
    let set = read_resources(&orig).unwrap();
    assert!(!set.is_empty());
}
