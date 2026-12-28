//! XP SP3's logonui.exe. The file belongs to Microsoft and is not part of the
//! repository, see `themeloom-testdata`.

use themeloom_core::pe::{rt, ResId};
use themeloom_core::uifile::Selector;
use themeloom_core::{Adjust, LogonUi, Rgb};
use themeloom_testdata::fixture;

#[test]
#[ignore = "needs fixture logonui-5512.exe"]
fn xp_logon_screen_can_be_read_and_written() {
    let data = fixture("logonui-5512.exe");
    let l = LogonUi::from_bytes(&data).unwrap();
    assert_eq!(l.parts.bitmap_ids().len(), 22);
    for id in l.parts.bitmap_ids() {
        l.parts.bitmap(&id).unwrap();
    }
    assert_eq!(l.parts.strings()[&7], "welcome");
    let of = |s: &str, states: &str| Selector::parse(s, states).unwrap();
    let get = |s: &Selector, key: &str| {
        let all = l.parts.properties(s).unwrap();
        all.into_iter().find(|(k, _)| k == key).unwrap().1
    };
    let user = of("accountlistss.element#userpane", "selected");
    assert_eq!(get(&user, "background"), "rcbmp(112,6,#FF00FF,0,0,1,0)");
    let help = of("leftpanelss.element#help", "");
    assert_eq!(get(&help, "contentalign"), "wrapright");

    let out = l.to_bytes("Test").unwrap();
    let back = LogonUi::from_bytes(&out).unwrap();
    let all = |l: &LogonUi| -> Vec<_> {
        let set = l.parts.resources.sorted().into_iter().cloned();
        set.filter(|r| r.kind != ResId::Id(rt::VERSION)).collect()
    };
    assert!(all(&back) == all(&l));
    // Code and data, up to where .rsrc starts in the file.
    assert!(out[0x400..0x2ce00] == data[0x400..0x2ce00]);
}

#[test]
#[ignore = "needs fixture logonui-5512.exe"]
fn recolor_reaches_the_whole_screen() {
    let mut l = LogonUi::from_bytes(&fixture("logonui-5512.exe")).unwrap();
    let rep = l.recolor(&Adjust::hue(60.0));
    println!("{rep:?}");
    let id = ResId::Id(1000);
    let blue: Vec<Rgb> = l
        .parts
        .uifile(&id)
        .unwrap()
        .colors()
        .iter()
        .map(|c| c.color)
        .collect();
    for old in [Rgb(90, 126, 220), Rgb(0, 48, 156), Rgb(57, 52, 173)] {
        assert!(!blue.contains(&old), "{old:?}");
    }
    assert!(rep.bitmaps_changed >= 15, "{rep:?}");
}
