//! From nothing to a style on the command line, without any fixture.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_themeloom"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap()
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = run(dir, args);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{args:?}: {err}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn generate_build_info_preview() {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("generate");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    ok(&dir, &["generate", "plain"]);
    let args = "generate mine --color #c02040 --gloss 0.6 --radius 5 --glow 0.2 --dark";
    ok(&dir, &args.split(' ').collect::<Vec<_>>());
    ok(&dir, &["build", "mine", "Mine.msstyles"]);
    assert!(dir.join("Shell/NormalColor/shellstyle.dll").is_file());
    for path in ["mine", "Mine.msstyles"] {
        let info = ok(&dir, &["info", path]);
        assert!(info.contains("mine"), "{info}");
        assert!(info.contains("ExtraLargeFonts"), "{info}");
        assert!(!info.to_lowercase().contains("missing"), "{info}");
        for scene in ["desktop", "controls", "startmenu", "explorerbar"] {
            ok(&dir, &["preview", path, "shot.png", "--scene", scene]);
            let png = fs::read(dir.join("shot.png")).unwrap();
            assert!(png.starts_with(b"\x89PNG"));
            fs::remove_file(dir.join("shot.png")).unwrap();
        }
    }

    // Never into a folder with something in it.
    let out = run(&dir, &["generate", "mine"]);
    assert!(!out.status.success());
    let out = run(&dir, &["generate", "new", "--radius", "40"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("radius"));
    assert!(!dir.join("new").exists());
}
