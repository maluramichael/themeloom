//! Exported themes, built from a project written by hand.

use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use themeloom_core::pe::{ResId, ResourceSet};
use themeloom_core::{ShellStyle, UiFile, VisualStyle};
use themeloom_project::Project;

const TOML: &str = r#"
format = 1
name = "Größe 100%"
version = "1.2.0.0"
sizes = ["NormalSize"]

[[scheme]]
id = "NormalColor"
name = "Blue"
ini = ["A_INI"]

[[scheme]]
id = "Metallic"
name = "Silver"
ini = ["A_INI"]

[[ini]]
resource = "A_INI"

[desktop]
wallpaper = "hills.jpg"
wallpaper_position = "tile"
screen_saver = "stars.scr"

[desktop.cursors]
Arrow = "arrow.cur"
Hand = "arrow.cur"
Wait = "Busy one.ani"

[desktop.sounds]
SystemStart = "hello.wav"
"Explorer/EmptyRecycleBin" = "empty.wav"

[desktop.icons]
my_computer = "pc.ico"
recycle_bin_full = "full.ico"
recycle_bin_empty = "empty.ico"
"#;

/// Folder below the target directory, empty at the start of each test.
fn temp(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_project(dir: &Path) {
    for d in ["ini", "desktop"] {
        fs::create_dir_all(dir.join(d)).unwrap();
    }
    let files: [(&str, &[u8]); 11] = [
        ("theme.toml", TOML.as_bytes()),
        ("ini/THEMES_INI.ini", b"[documentation]\n"),
        ("ini/A_INI.ini", b"[Button]\nFillColor = 0 84 227\n"),
        ("desktop/hills.jpg", b"\xff\xd8\xff\xe0 picture"),
        ("desktop/stars.scr", b"MZ stars"),
        ("desktop/arrow.cur", &[0, 0, 2, 0, 1, 0]),
        ("desktop/Busy one.ani", b"RIFF\x04\0\0\0ACON"),
        ("desktop/hello.wav", b"RIFF\x04\0\0\0WAVEhello"),
        ("desktop/empty.wav", b"RIFF\x04\0\0\0WAVE"),
        ("desktop/pc.ico", &[0, 0, 1, 0, 1]),
        ("desktop/full.ico", &[0, 0, 1, 0, 2]),
    ];
    for (path, data) in files {
        fs::write(dir.join(path), data).unwrap();
    }
    fs::write(dir.join("desktop/empty.ico"), [0, 0, 1, 0, 3]).unwrap();
}

fn project(name: &str) -> (PathBuf, Project) {
    let dir = temp(name);
    write_project(&dir);
    let mut p = Project::load(&dir).unwrap();
    for scheme in ["NormalColor", "Metallic"] {
        let mut s = ShellStyle {
            resources: ResourceSet::new(),
        };
        s.set_uifile(&ResId::Id(1), &UiFile::new("<style></style>\r\n"));
        p.shell.insert(scheme.into(), s);
    }
    (dir, p)
}

/// All files below a folder, by path with `/`.
fn read_folder(root: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut todo = vec![root.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for e in fs::read_dir(dir).unwrap() {
            let path = e.unwrap().path();
            if path.is_dir() {
                todo.push(path);
                continue;
            }
            let parts = path.strip_prefix(root).unwrap().components();
            let parts: Vec<_> = parts.map(|c| c.as_os_str().to_str().unwrap()).collect();
            out.insert(parts.join("/"), fs::read(&path).unwrap());
        }
    }
    out
}

/// Reads a ZIP through its directory, and compares that with the headers in
/// front of the files.
fn read_zip(z: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let u16_at = |at: usize| u16::from_le_bytes([z[at], z[at + 1]]) as usize;
    let u32_at = |at: usize| u16_at(at) | u16_at(at + 2) << 16;
    let end = z.len() - 22;
    assert_eq!(&z[end..end + 4], b"PK\x05\x06");
    let mut at = u32_at(end + 16);
    assert_eq!(at + u32_at(end + 12), end);
    let mut out = BTreeMap::new();
    for _ in 0..u16_at(end + 10) {
        assert_eq!(&z[at..at + 4], b"PK\x01\x02");
        let name_len = u16_at(at + 28);
        let name = &z[at + 46..at + 46 + name_len];
        let local = u32_at(at + 42);
        assert_eq!(&z[local..local + 4], b"PK\x03\x04");
        assert_eq!(z[local + 4..local + 30], z[at + 6..at + 32]);
        assert_eq!(&z[local + 30..local + 30 + name_len], name);
        let body = &z[local + 30 + name_len..][..u32_at(at + 20)];
        let mut data = Vec::new();
        match u16_at(at + 10) {
            0 => data.extend(body),
            8 => {
                let mut d = flate2::read::DeflateDecoder::new(body);
                d.read_to_end(&mut data).unwrap();
            }
            m => panic!("method {m}"),
        }
        let mut crc = flate2::Crc::new();
        crc.update(&data);
        assert_eq!(crc.sum() as usize, u32_at(at + 16));
        assert_eq!(data.len(), u32_at(at + 24));
        out.insert(String::from_utf8(name.to_vec()).unwrap(), data);
        at += 46 + name_len;
    }
    assert_eq!(at, end);
    out
}

/// ASCII or UTF-16 with a byte order mark, always CRLF.
fn text(data: &[u8]) -> String {
    let text = match data.strip_prefix(&[0xff, 0xfe]) {
        Some(d) => {
            let units: Vec<u16> = d
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            String::from_utf16(&units).unwrap()
        }
        None => {
            assert!(data.is_ascii());
            String::from_utf8(data.to_vec()).unwrap()
        }
    };
    assert_eq!(text.matches('\n').count(), text.matches("\r\n").count());
    text.replace("\r\n", "\n")
}

/// Lines of a section without comments.
fn section<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    let head = format!("[{name}]");
    let lines = text.lines().skip_while(|l| *l != head).skip(1);
    lines
        .take_while(|l| !l.starts_with('['))
        .filter(|l| !l.is_empty() && !l.starts_with(';'))
        .collect()
}

#[test]
fn folder_and_zip_hold_the_same_files() {
    let (dir, p) = project("package-same");
    let package = p.package().unwrap();
    let out = dir.join("out");
    package.write_folder(&out).unwrap();
    let folder = read_folder(&out);
    assert_eq!(folder, read_zip(&package.to_zip().unwrap()));
    assert_eq!(&folder, package.files());
    let names: Vec<&str> = folder.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "Gr-e 100.theme",
            "Gr-e 100/Cursors/Busy one.ani",
            "Gr-e 100/Cursors/arrow.cur",
            "Gr-e 100/Gr-e 100.inf",
            "Gr-e 100/Gr-e 100.msstyles",
            "Gr-e 100/Icons/empty.ico",
            "Gr-e 100/Icons/full.ico",
            "Gr-e 100/Icons/pc.ico",
            "Gr-e 100/ScreenSaver/stars.scr",
            "Gr-e 100/Shell/Metallic/shellstyle.dll",
            "Gr-e 100/Shell/NormalColor/shellstyle.dll",
            "Gr-e 100/Sounds/empty.wav",
            "Gr-e 100/Sounds/hello.wav",
            "Gr-e 100/Wallpaper/hills.jpg",
            "Gr-e 100/uninstall.cmd",
            "README.txt",
            "install.cmd",
        ]
    );
    VisualStyle::from_bytes(&folder["Gr-e 100/Gr-e 100.msstyles"]).unwrap();
    ShellStyle::from_bytes(&folder["Gr-e 100/Shell/Metallic/shellstyle.dll"]).unwrap();

    let error = package.write_folder(&out).unwrap_err().to_string();
    assert!(error.contains("not empty"), "{error}");
}

#[test]
fn two_exports_are_byte_identical() {
    let (_, a) = project("package-repro-a");
    let (_, b) = project("package-repro-b");
    let zip = |p: &Project| p.package().unwrap().to_zip().unwrap();
    assert!(zip(&a) == zip(&b));
}

#[test]
fn the_theme_file_only_refers_to_exported_files() {
    let (_, p) = project("package-theme");
    let package = p.package().unwrap();
    let theme = text(&package.files()["Gr-e 100.theme"]);
    let mut found = 0;
    for line in theme
        .lines()
        .filter(|l| l.contains('%') || l.contains('\\'))
    {
        if line.starts_with('[') || line.starts_with("DisplayName=") {
            continue;
        }
        if line == "DefaultValue=Größe 100%" {
            continue;
        }
        let (_, path) = line.split_once('=').unwrap();
        let path = path.strip_prefix(r"%WinDir%Resources\Themes\");
        let path = path.unwrap_or_else(|| panic!("{line}"));
        let path = path.strip_suffix(",0").unwrap_or(path).replace('\\', "/");
        assert!(package.files().contains_key(&path), "{line}");
        found += 1;
    }
    assert_eq!(found, 11);

    assert_eq!(section(&theme, "Theme"), ["DisplayName=Größe 100%"]);
    let base = r"%WinDir%Resources\Themes\Gr-e 100";
    assert_eq!(
        section(&theme, r"Control Panel\Desktop"),
        [
            format!(r"Wallpaper={base}\Wallpaper\hills.jpg").as_str(),
            "TileWallpaper=1",
            "WallpaperStyle=0",
            "Pattern=",
            "ScreenSaveActive=1"
        ]
    );
    assert_eq!(
        section(
            &theme,
            r"CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\DefaultIcon"
        ),
        [
            format!(r"full={base}\Icons\full.ico,0"),
            format!(r"empty={base}\Icons\empty.ico,0")
        ]
    );
    assert_eq!(
        section(
            &theme,
            r"AppEvents\Schemes\Apps\Explorer\EmptyRecycleBin\.Current"
        ),
        [format!(r"DefaultValue={base}\Sounds\empty.wav")]
    );
    assert_eq!(
        section(&theme, "VisualStyles"),
        [
            format!(r"Path={base}\Gr-e 100.msstyles").as_str(),
            "ColorStyle=NormalColor",
            "Size=NormalSize"
        ]
    );
    assert_eq!(section(&theme, "MasterThemeSelector"), ["MTSM=DABJDKT"]);
}

#[test]
fn a_project_without_desktop_files_exports_too() {
    let (_, mut p) = project("package-plain");
    p.desktop = None;
    let package = p.package().unwrap();
    let theme = text(&package.files()["Gr-e 100.theme"]);
    assert!(theme.contains("\nWallpaper=\n") && theme.contains("\nArrow=\n"));
    assert!(!theme.contains("[boot]") && !theme.contains("AppEvents"));
    assert_eq!(theme.matches("%WinDir%").count(), 1);
}

#[test]
fn the_inf_is_complete_and_removes_what_was_copied() {
    let (_, p) = project("package-inf");
    let package = p.package().unwrap();
    let inf = text(&package.files()["Gr-e 100/Gr-e 100.inf"]);
    assert_eq!(section(&inf, "Version"), ["Signature = \"$Windows NT$\""]);

    let mut removed = Vec::new();
    let uninstall = section(&inf, "Uninstall");
    let list = uninstall[0].strip_prefix("DelFiles = ").unwrap();
    let dirs = section(&inf, "DestinationDirs");
    assert_eq!(dirs.len(), list.split(", ").count());
    for (name, dir) in list.split(", ").zip(dirs) {
        let dir = dir.strip_prefix(&format!("{name} = 10,\"")).unwrap();
        let dir = dir.strip_suffix('"').unwrap();
        for line in section(&inf, name) {
            let file = line.strip_prefix('"').unwrap();
            let file = file.strip_suffix("\",,,1").unwrap();
            removed.push(format!("{dir}\\{file}"));
        }
    }
    removed.sort();
    // The .cmd removes itself and the .inf; the other two are never copied.
    let own = ["README.txt", "install.cmd"];
    let mut want: Vec<String> = package
        .files()
        .keys()
        .filter(|f| !own.contains(&f.as_str()))
        .filter(|f| !f.ends_with(".inf") && !f.ends_with(".cmd"))
        .map(|f| format!(r"Resources\Themes\{}", f.replace('/', r"\")))
        .collect();
    want.sort();
    assert_eq!(removed, want);

    // Quotes are balanced, and every %token% is a folder id or defined.
    let strings = section(&inf, "Strings");
    for line in inf.lines().filter(|l| !l.starts_with(';')) {
        assert_eq!(line.matches('"').count() % 2, 0, "{line}");
        let parts: Vec<&str> = line.split('%').collect();
        assert_eq!(parts.len() % 2, 1, "{line}");
        for token in parts.iter().skip(1).step_by(2) {
            let known = strings
                .iter()
                .any(|s| s.starts_with(&format!("{token} = ")));
            assert!(known || ["10", "11"].contains(token), "{line}");
        }
    }
    assert!(strings.iter().all(|s| !s.contains('%') && s.len() < 512));
    assert!(strings.contains(&"DisplayName = \"Größe 100 (Windows XP theme)\""));
    let command = section(&inf, "Register")
        .into_iter()
        .find_map(|l| l.strip_prefix("HKLM,%Key%,\"UninstallString\",,"));
    assert_eq!(
        command.unwrap(),
        r#""%11%\cmd.exe /c """"%10%\Resources\Themes\Gr-e 100\uninstall.cmd""""""#
    );
}

#[test]
fn the_scripts_leave_uxtheme_alone_and_remove_folders_inside_out() {
    let (_, p) = project("package-cmd");
    let package = p.package().unwrap();
    let uninstall = text(&package.files()["Gr-e 100/uninstall.cmd"]);
    let rd: Vec<&str> = uninstall.lines().filter(|l| l.starts_with("rd ")).collect();
    assert_eq!(rd.len(), 8);
    let at = |s: &str| rd.iter().position(|l| l.contains(s)).unwrap();
    assert!(at(r"\Shell\Metallic") < at("\\Shell\""));
    let install = text(&package.files()["install.cmd"]);
    for script in [&uninstall, &install] {
        let mut commands = script.lines().filter(|l| !l.starts_with("echo "));
        assert!(commands.all(|l| !l.contains("uxtheme")));
        assert!(!script.contains("rd /s") && !script.contains("rmdir"));
        for line in script.lines().filter(|l| l.contains("goto ")) {
            let label = line.rsplit_once("goto ").unwrap().1;
            assert!(script.contains(&format!("\n:{label}\n")), "{line}");
        }
    }
}

#[test]
fn desktop_files_survive_save_and_load() {
    let (dir, mut p) = project("package-save");
    let rep = Project::load(&dir).unwrap().save(&dir).unwrap();
    assert!(rep.removed.is_empty());
    let copy = dir.join("copy");
    p.save(&copy).unwrap();
    assert_eq!(Project::load(&copy).unwrap().desktop, p.desktop);
    assert!(p.save(&copy).unwrap().written.is_empty());

    // A style file knows nothing about wallpapers, so they stay.
    let style = Project::new(p.style.clone());
    let rep = style.save(&copy).unwrap();
    assert_eq!(Project::load(&copy).unwrap().desktop, p.desktop);
    assert!(rep
        .removed
        .iter()
        .all(|f| !f.starts_with(copy.join("desktop"))));

    fs::write(copy.join("desktop/notes.md"), "mine").unwrap();
    p.desktop.as_mut().unwrap().table.sounds.clear();
    let rep = p.save(&copy).unwrap();
    assert_eq!(
        rep.removed,
        ["empty.wav", "hello.wav"].map(|f| copy.join("desktop").join(f))
    );
    assert!(copy.join("desktop/notes.md").is_file());
}

#[test]
fn mistakes_in_the_desktop_table_are_named() {
    let dir = temp("package-mistakes");
    write_project(&dir);
    for (from, to, want) in [
        ("hills.jpg", "../hills.jpg", "plain file name"),
        ("hills.jpg", "..\\\\hills.jpg", "plain file name"),
        ("hills.jpg", "C:hills.jpg", "plain file name"),
        ("hills.jpg", "/etc/hills.jpg", "plain file name"),
        ("hills.jpg", "hills.png", ".bmp or .jpg"),
        ("hills.jpg", "gone.jpg", "gone.jpg: "),
        ("hello.wav", "Empty.wav", "different case"),
        ("Arrow =", "Arow =", "unknown cursor"),
        ("my_computer", "computer", "unknown icon"),
        ("SystemStart", "\"a\\\\b\"", "not an event"),
        ("\"tile\"", "\"fill\"", "wallpaper_position"),
    ] {
        assert!(TOML.contains(from), "{from}");
        fs::write(dir.join("theme.toml"), TOML.replace(from, to)).unwrap();
        let error = Project::load(&dir).unwrap_err().to_string();
        assert!(error.contains(want), "{to}: {error}");
    }
    fs::write(dir.join("theme.toml"), TOML).unwrap();
    fs::write(dir.join("desktop/hills.jpg"), b"\x89PNG").unwrap();
    let error = Project::load(&dir).unwrap_err().to_string();
    assert!(error.contains("not a .jpg file"), "{error}");
}

/// Runs both scripts for real: writes to the Windows folder and the registry,
/// so it is only compiled with `--features install-test`, as in CI.
#[test]
#[cfg(all(windows, feature = "install-test"))]
fn windows_installs_and_uninstalls_the_theme() {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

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
    let (dir, p) = project("package install"); // a path with a space
    let package = p.package().unwrap();
    package.write_folder(&dir.join("out")).unwrap();
    let themes = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join(r"Resources\Themes");
    let (theme, folder) = (themes.join("Gr-e 100.theme"), themes.join("Gr-e 100"));
    assert!(!theme.exists() && !folder.exists());

    let script = dir.join(r"out\install.cmd");
    let (ok, _) = run("cmd.exe", &format!("/c \"\"{}\"\"", script.display()));
    assert!(ok);
    let mut installed = read_folder(&folder);
    for (path, data) in package.files() {
        if let Some(path) = path.strip_prefix("Gr-e 100/") {
            assert!(installed.remove(path).as_ref() == Some(data), "{path}");
        }
    }
    assert!(installed.is_empty());
    assert_eq!(fs::read(&theme).unwrap(), package.files()["Gr-e 100.theme"]);

    let key =
        r#"query "HKLM\Software\Microsoft\Windows\CurrentVersion\Uninstall\Themeloom Gr-e 100""#;
    let (ok, values) = run("reg.exe", key);
    assert!(ok && values.contains("100 (Windows XP theme)") && values.contains("1.2.0.0"));
    // The command as Windows runs it from the list of programs.
    let command = values
        .lines()
        .find(|l| l.contains("UninstallString"))
        .and_then(|l| l.split_once("REG_SZ"))
        .unwrap()
        .1
        .trim();
    let (program, args) = command.split_once(" /c ").unwrap();
    run(program, &format!("/c {args}"));
    assert!(!theme.exists() && !folder.exists());
    assert!(!run("reg.exe", key).0);
}

#[test]
fn the_installer_can_be_left_out() {
    let look = themeloom_project::Look::preset("flat").unwrap();
    let p = themeloom_project::Project::generate("Plain", &look).unwrap();
    let with = p.package().unwrap();
    let without = p.package_with(false).unwrap();
    let names: Vec<&str> = without.files().keys().map(String::as_str).collect();
    let shell = "Plain/Shell/NormalColor/shellstyle.dll";
    let style = "Plain/Plain.msstyles";
    assert_eq!(names, ["Plain.theme", style, shell, "README.txt"]);
    for name in &names[..3] {
        assert_eq!(with.files()[*name], without.files()[*name], "{name}");
    }
    let text = |p: &themeloom_project::Package| {
        String::from_utf8(p.files()["README.txt"].clone()).unwrap()
    };
    assert!(text(&with).contains("install.cmd") && text(&with).contains("uninstall.cmd"));
    assert!(!text(&without).to_lowercase().contains("install.cmd"));
    assert!(!text(&without).contains("installer"));
}
