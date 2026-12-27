//! Unpack and build of real visual styles, see `themeloom-testdata`.

use std::fs;
use std::path::Path;

use themeloom_core::pe::{rt, ResId};
use themeloom_core::VisualStyle;
use themeloom_project::Project;
use themeloom_testdata::fixture;

fn roundtrip(file: &str) {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("unpack-{file}"));
    let _ = fs::remove_dir_all(&dir);
    let before = VisualStyle::from_bytes(&fixture(file)).unwrap();
    Project::new(before.clone()).save(&dir).unwrap();
    let built = Project::load(&dir).unwrap().style.to_bytes();
    let after = VisualStyle::from_bytes(&built).unwrap();

    assert_eq!(after.variants().unwrap(), before.variants().unwrap());
    assert_eq!(after.strings(), before.strings());
    assert_eq!(after.resources.len(), before.resources.len());
    for r in before.resources.iter() {
        let id = format!("{file} {}/{}", r.kind, r.name);
        let new = after
            .resources
            .get_lang(&r.kind, &r.name, r.lang)
            .unwrap_or_else(|| panic!("{id} is gone"));
        match r.kind {
            ResId::Id(rt::VERSION) => {}
            ResId::Id(rt::BITMAP) => {
                let name = r.name.as_name().unwrap();
                let (a, b) = (after.bitmap(name).unwrap(), before.bitmap(name).unwrap());
                assert_eq!(a.bpp, b.bpp, "{id}");
                assert!(a.rgba == b.rgba, "{id}: pixels differ");
            }
            _ => assert!(new.data == r.data, "{id}: data differs"),
        }
    }

    let rep = Project::load(&dir).unwrap().save(&dir).unwrap();
    assert!(rep.written.is_empty() && rep.removed.is_empty(), "{rep:?}");
}

#[test]
#[ignore = "needs fixture luna.msstyles"]
fn luna_survives_unpack_and_build() {
    roundtrip("luna.msstyles");
}

#[test]
#[ignore = "needs fixture RoyalNoir.msstyles"]
fn royale_survives_unpack_and_build() {
    roundtrip("RoyalNoir.msstyles");
}
