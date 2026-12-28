//! Round-trip tests against real visual styles. The files are copyrighted and
//! never part of the repository, so these tests are ignored by default; see
//! `themeloom-testdata` for where the files go.

use themeloom_pe::{
    pe_checksum, read_image_info, read_resources, replace_resources, write_resource_dll,
    WriteOptions,
};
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
fn logonui_keeps_its_code_when_resources_change() {
    let orig = fixture("logonui-5512.exe");
    let set = read_resources(&orig).unwrap();
    let mut bigger = set.clone();
    bigger.put(10u16, 1u16, 1033, vec![7; 500_000]);
    for set in [&set, &bigger] {
        let new = replace_resources(&orig, set).unwrap();
        assert_eq!(read_resources(&new).unwrap().sorted(), set.sorted());
        let (a, b) = (
            read_image_info(&orig).unwrap(),
            read_image_info(&new).unwrap(),
        );
        assert_eq!((a.entry_point, a.timestamp), (b.entry_point, b.timestamp));
        assert_eq!(b.checksum, pe_checksum(&new, b.checksum_offset));
        // .text and .data, up to where .rsrc starts in the file.
        assert!(orig[0x400..0x2ce00] == new[0x400..0x2ce00]);
    }
}
