//! Logon screens in projects, next to style files and in exported themes.

use std::fs;
use std::path::{Path, PathBuf};

use themeloom_core::color::Adjust;
use themeloom_core::pe::{rt, write_resource_dll, ResId, ResourceSet, WriteOptions};
use themeloom_core::version::VersionInfo;
use themeloom_core::{Dib, LogonUi, Rgb, ShellStyle, UiFile};
use themeloom_project::{Look, Package, Project};
use themeloom_testdata::fixture_path;

const UI: &str = "<style resid=framess>\r\nelement [id=atom(contentcontainer)]\r\n{\r\n\
    background: rgb(90,126,220);\r\n}\r\n</style>\r\n\
    <logonframe resid=main sheet=styleref(framess)>\r\n</logonframe>\r\n";

/// Folder below the target directory, empty at the start of each test.
fn temp(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A file with the resources of a `logonui.exe`, but without code.
fn logonui() -> Vec<u8> {
    let mut s = ShellStyle {
        resources: ResourceSet::new(),
    };
    s.set_uifile(&ResId::Id(1000), &UiFile::new(UI));
    let mut logo = Dib::new_rgba(2, 1);
    logo.bpp = 24;
    logo.set_pixel(0, 0, [90, 126, 220, 255]);
    logo.set_pixel(1, 0, [255, 255, 255, 255]);
    s.set_bitmap(&ResId::Id(123), &logo);
    s.set_string(7, "welcome");
    s.set_version_info(&VersionInfo::new([6, 0, 2900, 5512]));
    let opts = WriteOptions {
        with_reloc: false,
        ..Default::default()
    };
    write_resource_dll(&s.resources, &opts)
}

/// A generated style called `name` with a logon screen.
fn project(dir: &Path, name: &str) -> Project {
    let mut p = Project::generate(name, &Look::preset("flat").unwrap()).unwrap();
    let file = dir.join("logonui.exe");
    fs::write(&file, logonui()).unwrap();
    p.read_logon_screen(&file).unwrap();
    p
}

fn first_color(l: &LogonUi) -> Rgb {
    l.parts.uifile(&ResId::Id(1000)).unwrap().colors()[0].color
}

fn text(p: &Package, path: &str) -> String {
    let text = String::from_utf8(p.files()[path].clone()).unwrap();
    assert_eq!(text.matches('\n').count(), text.matches("\r\n").count());
    text.replace("\r\n", "\n")
}

#[test]
fn a_project_keeps_the_logon_screen() {
    let dir = temp("logon-project");
    let p = project(&dir, "Neon");
    let folder = dir.join("project");
    p.save(&folder).unwrap();
    for f in [
        "logonui.exe",
        "logonui.toml",
        "uifile/1000.txt",
        "bitmaps/123.png",
    ] {
        assert!(folder.join("logonui").join(f).is_file(), "{f}");
    }
    let back = Project::load(&folder).unwrap();
    let bytes = |p: &Project| p.logon.as_ref().unwrap().to_bytes("Neon").unwrap();
    assert!(bytes(&back) == bytes(&p));
    let rep = back.save(&folder).unwrap();
    assert!(rep.written.is_empty() && rep.removed.is_empty(), "{rep:?}");

    // An edited text file ends up in the program.
    let ui = folder.join("logonui/uifile/1000.txt");
    let edited = fs::read_to_string(&ui)
        .unwrap()
        .replace("90,126,220", "1,2,3");
    fs::write(&ui, edited).unwrap();
    let edited = Project::load(&folder).unwrap();
    let written = LogonUi::from_bytes(&bytes(&edited)).unwrap();
    assert_eq!(first_color(&written), Rgb(1, 2, 3));

    // A style without a logon screen leaves the one of the project alone.
    let mut plain = p.clone();
    plain.logon = None;
    plain.save(&folder).unwrap();
    assert!(Project::load(&folder).unwrap().logon.is_some());

    fs::remove_file(folder.join("logonui/logonui.exe")).unwrap();
    let e = Project::load(&folder).unwrap_err().to_string();
    assert!(e.contains("logonui.exe"), "{e}");
}

#[test]
fn a_style_file_has_its_logon_screen_next_to_it() {
    let dir = temp("logon-style");
    let mut p = project(&dir, "Neon");
    let rep = p.recolor_scheme("NormalColor", &Adjust::hue(60.0)).unwrap();
    assert_eq!(rep.logon.unwrap().ui_values_changed, 1);

    // The file the logon screen came from is not replaced.
    let e = p.export(&dir.join("Neon.msstyles")).unwrap_err();
    assert!(e.to_string().contains("not made by Themeloom"), "{e}");
    assert!(!dir.join("Neon.msstyles").exists());
    assert!(fs::read(dir.join("logonui.exe")).unwrap() == logonui());

    let out = dir.join("out");
    fs::create_dir_all(&out).unwrap();
    let style = out.join("Neon.msstyles");
    for _ in 0..2 {
        let rep = p.export(&style).unwrap();
        assert_eq!(rep.logonui, Some(out.join("logonui.exe")));
    }
    let back = Project::open(&style).unwrap().logon.unwrap();
    assert_eq!(first_color(&back), first_color(p.logon.as_ref().unwrap()));
    assert_ne!(first_color(&back), Rgb(90, 126, 220));

    let rep = p.export(&out.join("Other.msstyles")).unwrap();
    assert_eq!((rep.shell_taken_by, rep.logonui), (Some(style), None));
}

#[test]
fn the_package_switches_the_logon_screen_by_registry_only() {
    let dir = temp("logon-package");
    let mut p = project(&dir, "Neon Night");
    for installer in [true, false] {
        let package = p.package_with(installer).unwrap();
        LogonUi::from_bytes(&package.files()["Neon Night/logonui.exe"]).unwrap();
        assert!(text(&package, "README.txt").contains("LOGON SCREEN"));
        let script = text(&package, "Neon Night/logon.cmd");
        assert!(script.contains(r#"set "EXE=%%SystemRoot%%\Resources\Themes\%NAME%\logonui.exe""#));
        for line in script.lines().filter(|l| l.contains("goto ")) {
            let label = line.rsplit_once("goto ").unwrap().1;
            assert!(script.contains(&format!("\n:{label}\n")), "{line}");
        }
    }
    let package = p.package().unwrap();
    let install = text(&package, "install.cmd");
    assert!(install.contains(r#"call "%DST%\%NAME%\logon.cmd" ask"#));
    let inf = text(&package, "Neon Night/Neon Night.inf");
    assert!(inf.contains("\"logonui.exe\",,,1") && inf.contains("\"logon.cmd\",,,1"));
    // XP has its own program back before the files go.
    let uninstall = text(&package, "Neon Night/uninstall.cmd");
    let at = |s: &str| uninstall.find(s).unwrap_or_else(|| panic!("{s}"));
    assert!(at("logon.cmd\" off\nif errorlevel 1 goto failed") < at("Uninstall 132"));
    assert!(uninstall.contains("pause\nexit /b 1\n\n:failed\n"));

    p.logon = None;
    let package = p.package().unwrap();
    for file in ["install.cmd", "README.txt", "Neon Night/uninstall.cmd"] {
        let text = text(&package, file).to_lowercase();
        assert!(!text.contains("logon"), "{file}");
    }
    assert!(!package.files().contains_key("Neon Night/logon.cmd"));
}

/// Runs `logon.cmd` for real, but on a key of its own, and with a copy that
/// takes any Windows for XP. The original has to refuse to do anything.
#[test]
#[cfg(all(windows, feature = "install-test"))]
fn windows_switches_the_logon_screen_on_and_off() {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    const KEY: &str = r"HKCU\Software\Themeloom logon test";
    let run = |program: &str, args: &str| {
        let out = Command::new(program)
            .raw_arg(args)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        println!("{program} {args}\n{text}");
        (out.status.success(), text)
    };
    let dir = temp("logon windows");
    let package = project(&dir, "Neon Night").package().unwrap();
    let original = text(&package, "Neon Night/logon.cmd");
    let winlogon = r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon";
    assert!(original.contains(winlogon) && original.contains("find \" 5.1.\""));
    let changed = original
        .replace(winlogon, KEY)
        .replace("find \" 5.1.\"", "find \".\"");
    let write = |name: &str, text: &str| {
        let file = dir.join(name);
        fs::write(&file, text.replace('\n', "\r\n")).unwrap();
        file
    };
    let real = write("original.cmd", &original.replace(winlogon, KEY));
    let test = write("test.cmd", &changed);
    let script =
        |file: &Path, arg: &str| run("cmd.exe", &format!("/c \"\"{}\" {arg}\"", file.display()));
    let value = || run("reg.exe", &format!("query \"{KEY}\" /v UIHost")).1;
    let themes = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"Resources\Themes");
    let folder = themes.join("Neon Night");
    assert!(!folder.exists());
    run("reg.exe", &format!("delete \"{KEY}\" /f"));

    assert!(!script(&real, "on").0, "this is not XP");
    assert!(script(&real, "ask").0);
    assert!(!script(&test, "on").0, "the theme is not installed");
    assert!(!value().contains("UIHost"));

    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("logonui.exe"), "").unwrap();
    assert!(script(&test, "ask").0);
    assert!(!value().contains("UIHost"), "no answer is no");
    assert!(script(&test, "on").0);
    let on = value();
    assert!(on.contains("REG_EXPAND_SZ"), "{on}");
    let want = r#""%SystemRoot%\Resources\Themes\Neon Night\logonui.exe""#;
    assert!(on.contains(want), "{on}");
    assert!(script(&test, "off").0);
    assert!(value().trim_end().ends_with("    logonui.exe"));

    let other = r"C:\Other\logonui.exe";
    run(
        "reg.exe",
        &format!("add \"{KEY}\" /v UIHost /t REG_SZ /d {other} /f"),
    );
    assert!(script(&test, "off").0);
    assert!(value().contains(other), "another logon screen stays");
    run("reg.exe", &format!("delete \"{KEY}\" /f"));
    fs::remove_file(folder.join("logonui.exe")).unwrap();
    fs::remove_dir(&folder).unwrap();
}

#[test]
#[ignore = "needs fixture logonui-5512.exe"]
fn xp_logon_screen_survives_a_project() {
    let dir = temp("logon-xp");
    let mut p = Project::generate("Neon", &Look::preset("neon").unwrap()).unwrap();
    p.read_logon_screen(&fixture_path("logonui-5512.exe"))
        .unwrap();
    let folder = dir.join("project");
    p.save(&folder).unwrap();
    // Everything is text or PNG.
    assert!(!folder.join("logonui/resources").exists());
    let back = Project::load(&folder).unwrap().logon.unwrap();
    let all = |l: &LogonUi| -> Vec<_> {
        let set = l.parts.resources.sorted().into_iter();
        set.filter(|r| r.kind != ResId::Id(rt::VERSION))
            .map(|r| match Dib::decode(&r.data) {
                // XP stores two of them compressed.
                Ok(d) if r.kind == ResId::Id(rt::BITMAP) => (r.name.clone(), r.lang, d.rgba),
                _ => (r.name.clone(), r.lang, r.data.clone()),
            })
            .collect()
    };
    let before = p.logon.as_ref().unwrap();
    assert!(all(&back) == all(before));
    assert!(back.program() == before.program());
}
