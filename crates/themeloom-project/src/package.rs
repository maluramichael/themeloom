//! A finished theme for XP: `.theme`, style, Explorer bars, wallpaper, cursors
//! and sounds in the layout of `C:\WINDOWS\Resources\Themes`, together with an
//! installer made of plain text files.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;
use std::path::Path;

use themeloom_core::version::format_version;

use crate::desktop::{sound_event, Desktop, DesktopTable, Kind, Position, CURSORS, ICONS};
use crate::files::write_file;
use crate::manifest::is_file_safe;
use crate::{at, zip, Project, Res, MANIFEST_FILE};

const THEMES_DIR: &str = r"Resources\Themes";
const WINLOGON_KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon";
const UNINSTALL_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

/// Themes that come with XP. A theme of the same name would replace them.
const XP_THEMES: [&str; 3] = ["luna", "windows classic", "classic"];

/// The files of an exported theme.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    /// Name of the `.theme` file and of the folder next to it.
    pub name: String,
    files: BTreeMap<String, Vec<u8>>,
}

impl Package {
    /// Content by path. Paths use `/`.
    pub fn files(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.files
    }

    /// The only way into the package: no path can point outside of it.
    fn add(&mut self, path: String, data: Vec<u8>) -> Result<(), String> {
        let safe = |part: &str| is_file_safe(&part.to_ascii_uppercase());
        if !path.split('/').all(safe) {
            return Err(format!("{path:?} does not work as a file name on XP"));
        }
        if self.files.keys().any(|p| p.eq_ignore_ascii_case(&path)) {
            return Err(format!("{path:?} is in the theme twice"));
        }
        self.files.insert(path, data);
        Ok(())
    }

    /// Writes the files into a new or empty folder.
    pub fn write_folder(&self, dir: &Path) -> Res<()> {
        if fs::read_dir(dir).is_ok_and(|mut d| d.next().is_some()) {
            return Err(at(dir)("folder is not empty"));
        }
        for (path, data) in &self.files {
            let path = dir.join(path);
            let parent = path.parent().unwrap_or(dir);
            fs::create_dir_all(parent).map_err(at(parent))?;
            fs::write(&path, data).map_err(at(&path))?;
        }
        Ok(())
    }

    /// Writes a ZIP if `output` ends in `.zip`, otherwise a folder.
    pub fn write(&self, output: &Path) -> Res<()> {
        let ext = output.extension();
        if !ext.is_some_and(|x| x.eq_ignore_ascii_case("zip")) {
            return self.write_folder(output);
        }
        write_file(output, &self.to_zip().map_err(at(output))?)
    }

    /// The same files as a ZIP. Equal packages give equal bytes.
    pub fn to_zip(&self) -> Result<Vec<u8>, String> {
        zip::write(&self.files)
    }
}

impl Project {
    /// Builds everything XP needs to show this project as a theme.
    pub fn package(&self) -> Res<Package> {
        self.package_with(true)
    }

    /// Like [`Project::package`], on request without the installer: then the
    /// files are copied by hand.
    pub fn package_with(&self, installer: bool) -> Res<Package> {
        self.build_package(installer)
            .map_err(at(Path::new(MANIFEST_FILE)))
    }

    fn build_package(&self, installer: bool) -> Result<Package, String> {
        let title = one_line(&self.style.display_name().unwrap_or_default());
        let title = match title.trim_start_matches('@').trim() {
            "" => "Theme".to_string(),
            t => t.to_string(),
        };
        let name = file_name(&title);
        let mut p = Package {
            name: name.clone(),
            files: BTreeMap::new(),
        };

        let (style, shells) = self.stamped_files(&format!("{name}.msstyles"));
        p.add(format!("{name}/{name}.msstyles"), style.to_bytes())?;
        for (scheme, shell) in shells {
            let path = format!("{name}/Shell/{scheme}/shellstyle.dll");
            p.add(path, shell.to_bytes())?;
        }

        let logon = self.logon_file()?;
        let has_logon = logon.is_some();
        if let Some(data) = logon {
            p.add(format!("{name}/logonui.exe"), data)?;
            p.add(format!("{name}/logon.cmd"), windows_text(&logon_cmd(&name)))?;
        }

        let none = Desktop::default();
        let desktop = self.desktop.as_ref().unwrap_or(&none);
        desktop.table.check()?;
        for (kind, file) in desktop.table.uses() {
            let path = format!("{name}/{}/{file}", kind.folder());
            // One file may serve several cursors or sounds.
            if !p.files.contains_key(&path) {
                p.add(path, desktop.file(file)?.to_vec())?;
            }
        }

        let schemes = self.style.color_names();
        let sizes = self.style.size_names();
        let (Some(scheme), Some(size)) = (schemes.first(), sizes.first()) else {
            return Err("the style has no color scheme or no size".into());
        };
        let theme = theme_file(&title, &name, scheme, size, &desktop.table);
        p.add(format!("{name}.theme"), windows_text(&theme))?;

        let readme = readme(&title, &name, installer, has_logon);
        if !installer {
            p.add("README.txt".into(), windows_text(&readme))?;
            return Ok(p);
        }
        let version = match style.version_info() {
            Some(Ok(v)) => format_version(v.fixed.file_version),
            _ => "1.0.0.0".into(),
        };
        // From here on the package knows every file that XP gets.
        let inf = inf_file(&title, &version, &p);
        let uninstall = uninstall_cmd(&p);
        p.add(format!("{name}/{name}.inf"), windows_text(&inf))?;
        p.add(format!("{name}/uninstall.cmd"), windows_text(&uninstall))?;
        p.add(
            "install.cmd".into(),
            windows_text(&install_cmd(&name, has_logon)),
        )?;
        p.add("README.txt".into(), windows_text(&readme))?;
        Ok(p)
    }
}

/// Name of the theme as file and folder name: ASCII without characters that
/// mean something in a `.cmd` or `.inf` file.
fn file_name(title: &str) -> String {
    let mut out = String::new();
    for c in title.chars() {
        let plain = c.is_ascii_alphanumeric() || " ._-".contains(c);
        let c = if plain { c } else { '-' };
        if c != '-' || !out.ends_with('-') {
            out.push(c);
        }
    }
    out.truncate(60);
    let out = out.trim_matches([' ', '.', '-']);
    let taken = XP_THEMES.iter().any(|t| t.eq_ignore_ascii_case(out));
    match out {
        "" => "Theme".into(),
        _ if taken || !is_file_safe(&out.to_ascii_uppercase()) => format!("Theme {out}"),
        _ => out.into(),
    }
}

/// Text for one line of an INI file.
fn one_line(text: &str) -> String {
    let text = text.replace(char::is_control, " ");
    text.trim().chars().take(200).collect()
}

/// CRLF, and UTF-16 only if ASCII is not enough: XP reads `.theme`, `.inf` and
/// `.txt` files in both forms, but not as UTF-8.
fn windows_text(text: &str) -> Vec<u8> {
    let text = text.replace('\n', "\r\n");
    if text.is_ascii() {
        return text.into_bytes();
    }
    let units = std::iter::once(0xfeff).chain(text.encode_utf16());
    units.flat_map(u16::to_le_bytes).collect()
}

/// The `.theme` file. Sections and their order are those of XP's own
/// `Luna.theme`; sounds (`\.Current`) and paths follow the themes Microsoft
/// made for XP. `%WinDir%` is followed by no backslash there: XP's theme
/// reader puts the Windows folder in with one at its end.
/// Format: <https://learn.microsoft.com/en-us/windows/win32/controls/themesfileformat-overview>
fn theme_file(title: &str, name: &str, scheme: &str, size: &str, d: &DesktopTable) -> String {
    let path = |rest: &str| format!(r"%WinDir%{THEMES_DIR}\{name}\{rest}");
    let file = |kind: Kind, file: &str| path(&format!(r"{}\{file}", kind.folder()));
    let mut t = format!("; Made with Themeloom\n\n[Theme]\nDisplayName={title}\n");

    let mut last = "";
    for (key, class, value) in ICONS {
        let Some(icon) = d.icons.get(key) else {
            continue;
        };
        if class != last {
            let _ = write!(t, "\n[CLSID\\{class}\\DefaultIcon]\n");
            last = class;
        }
        let _ = writeln!(t, "{value}={},0", file(Kind::Icon, icon));
    }

    t += "\n[Control Panel\\Cursors]\n";
    for role in CURSORS {
        match d.cursors.get(role) {
            Some(c) => {
                let _ = writeln!(t, "{role}={}", file(Kind::Cursor, c));
            }
            // Not in XP's own files, so only written if the theme has one.
            None if role == "Hand" => {}
            None => {
                let _ = writeln!(t, "{role}=");
            }
        }
    }
    let cursors = match d.cursors.is_empty() {
        true => "Windows default",
        false => title,
    };
    let _ = writeln!(t, "DefaultValue={cursors}");

    let wallpaper = d.wallpaper.as_ref().map(|w| file(Kind::Wallpaper, w));
    let (tile, stretch) = match d.wallpaper_position {
        Position::Center => (0, 0),
        Position::Tile => (1, 0),
        Position::Stretch => (0, 2),
    };
    let _ = write!(
        t,
        "\n[Control Panel\\Desktop]\nWallpaper={}\nTileWallpaper={tile}\n\
         WallpaperStyle={stretch}\nPattern=\n",
        wallpaper.unwrap_or_default()
    );
    if let Some(s) = &d.screen_saver {
        let _ = write!(
            t,
            "ScreenSaveActive=1\n\n[boot]\nSCRNSAVE.EXE={}\n",
            file(Kind::ScreenSaver, s)
        );
    }

    for (key, sound) in &d.sounds {
        let (app, event) = sound_event(key);
        let _ = write!(
            t,
            "\n[AppEvents\\Schemes\\Apps\\{app}\\{event}\\.Current]\nDefaultValue={}\n",
            file(Kind::Sound, sound)
        );
    }

    let _ = write!(
        t,
        "\n[VisualStyles]\nPath={}\nColorStyle={scheme}\nSize={size}\n\
         \n[MasterThemeSelector]\nMTSM=DABJDKT\n",
        path(&format!("{name}.msstyles"))
    );
    t
}

/// Folder and file name of a path in the package.
fn split_path(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

/// The `.inf`: registers the theme under "Add or Remove Programs" and takes
/// its files away again. It does not copy: `[SourceDisksFiles]` finds a file by
/// its name alone, and a theme has one `shellstyle.dll` per color scheme. So
/// `install.cmd` copies, and there is no `[DefaultInstall]` that would promise
/// a complete installation to a right click.
///
/// Checked against Microsoft's reference for setup files, all below
/// <https://learn.microsoft.com/en-us/windows-hardware/drivers/install/>:
/// - `general-syntax-rules-for-inf-files`: quoted strings, `""`, comments
/// - `inf-version-section`: `Signature` is the only entry needed without a driver
/// - `inf-destinationdirs-section`: `section = dirid,subdir`, needed for `DelFiles`
/// - `using-dirids`: 10 is the Windows folder, 11 `system32`; a number in
///   `[DestinationDirs]`, `%10%` in strings, but not inside `[Strings]`
/// - `inf-delfiles-directive`: `file,,,1` deletes a file in use at the next
///   start; file names cannot be `%tokens%`
/// - `inf-addreg-directive`, `inf-delreg-directive`: `root,key,name,flags,value`,
///   0x00010001 is a DWORD, a `DelReg` line without a name removes the key
/// - `inf-strings-section`: XP allows 511 characters per string
///
/// How it is called, and that any section name works:
/// <https://learn.microsoft.com/en-us/windows/win32/api/setupapi/nf-setupapi-installhinfsectiona>
fn inf_file(title: &str, version: &str, p: &Package) -> String {
    let name = &p.name;
    let mut folders: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for path in p.files.keys() {
        let (folder, file) = split_path(path);
        folders.entry(folder).or_default().push(file);
    }
    let sections: Vec<String> = (1..=folders.len()).map(|i| format!("Files.{i}")).collect();

    let mut t = format!(
        "; Uninstall entry and file list of an XP theme, made with Themeloom.\n\
         ; install.cmd and uninstall.cmd call this file, a right click does nothing.\n\n\
         [Version]\nSignature = \"$Windows NT$\"\n\n\
         [Install]\nAddReg = Register\n\n\
         [Uninstall]\nDelFiles = {}\nDelReg = Unregister\n\n[DestinationDirs]\n",
        sections.join(", ")
    );
    for (section, folder) in sections.iter().zip(folders.keys()) {
        let mut dir = THEMES_DIR.to_string();
        if !folder.is_empty() {
            dir = format!(r"{dir}\{}", folder.replace('/', r"\"));
        }
        let _ = writeln!(t, "{section} = 10,\"{dir}\"");
    }
    for (section, files) in sections.iter().zip(folders.values()) {
        let _ = write!(t, "\n[{section}]\n");
        for file in files {
            let _ = writeln!(t, "\"{file}\",,,1");
        }
    }
    // cmd /c strips the outer pair of quotes, the inner one keeps the path.
    let command = format!(r#"%11%\cmd.exe /c ""%10%\{THEMES_DIR}\{name}\uninstall.cmd"""#);
    let quoted = |s: &str| format!("\"{}\"", s.replace('"', "\"\""));
    let _ = write!(
        t,
        "\n[Register]\n\
         HKLM,%Key%,\"DisplayName\",,%DisplayName%\n\
         HKLM,%Key%,\"DisplayVersion\",,{}\n\
         HKLM,%Key%,\"UninstallString\",,{}\n\
         HKLM,%Key%,\"NoModify\",0x00010001,1\n\
         HKLM,%Key%,\"NoRepair\",0x00010001,1\n\
         \n[Unregister]\nHKLM,%Key%\n\
         \n[Strings]\nKey = {}\nDisplayName = {}\n",
        quoted(version),
        quoted(&command),
        quoted(&format!(r"{UNINSTALL_KEY}\Themeloom {name}")),
        // A percent sign would start a token.
        quoted(&format!("{} (Windows XP theme)", title.replace('%', "")))
    );
    t
}

fn install_cmd(name: &str, has_logon: bool) -> String {
    let logon = match has_logon {
        true => "call \"%DST%\\%NAME%\\logon.cmd\" ask\n",
        false => "",
    };
    format!(
        r#"@echo off
rem Installs an XP theme made with Themeloom. Changes no system files.
setlocal
set "NAME={name}"
set "SRC=%~dp0"
set "DST=%SystemRoot%\Resources\Themes"
set "KEY=HKLM\{UNINSTALL_KEY}\Themeloom %NAME%"

if not exist "%SRC%%NAME%\%NAME%.msstyles" goto unpack
if not exist "%SRC%%NAME%.theme" goto unpack
rem Never overwrite a theme that did not come from this installer.
if exist "%DST%\%NAME%\uninstall.cmd" goto copy
if exist "%DST%\%NAME%.theme" goto taken
if exist "%DST%\%NAME%\%NAME%.msstyles" goto taken

:copy
echo Installing %NAME% to %DST%
xcopy "%SRC%%NAME%" "%DST%\%NAME%" /E /I /R /Y /Q
if errorlevel 1 goto failed
copy /Y "%SRC%%NAME%.theme" "%DST%\%NAME%.theme" >nul
if errorlevel 1 goto failed
start /wait "" rundll32.exe setupapi.dll,InstallHinfSection Install 128 %DST%\%NAME%\%NAME%.inf
reg query "%KEY%" >nul 2>&1
if errorlevel 1 goto failed
echo.
{logon}echo Done. Display Properties opens now, choose OK there to use the theme.
echo If windows keep their old look, read the part about uxtheme.dll in README.txt.
start "" "%DST%\%NAME%.theme"
pause
exit /b 0

:unpack
echo Files are missing. Unpack the whole ZIP file first, then start install.cmd.
pause
exit /b 1

:taken
echo There already is another theme called %NAME% in %DST%.
echo Nothing was changed.
pause
exit /b 1

:failed
echo.
echo The installation failed. You need to be an administrator. If an older version
echo of this theme is in use, switch to another theme first.
pause
exit /b 1
"#
    )
}

/// Switches the logon screen by the registry value `UIHost`, which names the
/// program XP starts for it. `logonui.exe` in `system32` stays as it is, so
/// Windows File Protection has nothing to object to. See docs/logonui.md.
///
/// The path is quoted, because `msgina.dll` puts ` /status` behind it and
/// starts the result as a command line: a space in the name of the theme would
/// end the path otherwise.
fn logon_cmd(name: &str) -> String {
    format!(
        r#"@echo off
rem Switches the logon screen of an XP theme made with Themeloom.
rem   logon.cmd on    use it
rem   logon.cmd off   back to the one of Windows XP
rem Only the registry value UIHost changes, no system file.
setlocal
set "NAME={name}"
set "KEY=HKLM\{WINLOGON_KEY}"
set "EXE=%%SystemRoot%%\{THEMES_DIR}\%NAME%\logonui.exe"
rem With its path, because Cygwin and Git bring another find.
set "FIND=%SystemRoot%\system32\find.exe"
if /i "%~1"=="on" goto on
if /i "%~1"=="off" goto off
if /i "%~1"=="ask" goto ask
echo Logon screen of %NAME%
goto choose

:ask
ver | "%FIND%" " 5.1." >nul
if errorlevel 1 exit /b 0
echo.
echo This theme brings its own logon screen, for the welcome screen with the user
echo pictures. logon.cmd in the folder of the theme switches it on and off later.
:choose
set "ANSWER="
set /p ANSWER=Use it on this computer? [y/n] 
if /i "%ANSWER%"=="y" call "%~f0" on
if /i "%ANSWER%"=="n" call "%~f0" off
rem Started with a double click: keep the window open.
if "%~1"=="" pause
exit /b 0

:on
ver | "%FIND%" " 5.1." >nul
if errorlevel 1 goto version
if not exist "%SystemRoot%\{THEMES_DIR}\%NAME%\logonui.exe" goto missing
reg add "%KEY%" /v UIHost /t REG_EXPAND_SZ /d "\"%EXE%\"" /f >nul
if errorlevel 1 goto failed
echo The logon screen of %NAME% is on.
exit /b 0

:off
rem Another logon screen stays.
reg query "%KEY%" /v UIHost 2>nul | "%FIND%" /i "\Themes\%NAME%\logonui.exe" >nul
if errorlevel 1 exit /b 0
reg add "%KEY%" /v UIHost /t REG_EXPAND_SZ /d logonui.exe /f >nul
if errorlevel 1 goto failed
echo The logon screen of Windows XP is back.
exit /b 0

:version
echo The logon screen only works on Windows XP. Nothing was changed.
exit /b 1

:missing
echo Install the theme %NAME% first. Nothing was changed.
exit /b 1

:failed
echo The logon screen could not be changed. You need to be an administrator.
exit /b 1
"#
    )
}

/// Runs the `[Uninstall]` section, then removes folders that are empty. Files
/// somebody added stay.
fn uninstall_cmd(p: &Package) -> String {
    let name = &p.name;
    // Before the files go: XP must not be left with a program that is missing.
    let (logon, failed) = match p.files.contains_key(&format!("{name}/logonui.exe")) {
        true => (
            "call \"%DST%\\%NAME%\\logon.cmd\" off\nif errorlevel 1 goto failed\n",
            "exit /b 1\n\n:failed\necho Nothing was removed.\npause\nexit /b 1\n",
        ),
        false => ("", ""),
    };
    let mut t = format!(
        r#"@echo off
rem Removes an XP theme made with Themeloom.
setlocal
set "NAME={name}"
set "DST=%SystemRoot%\Resources\Themes"
if not exist "%DST%\%NAME%\%NAME%.inf" goto missing
echo This removes the theme %NAME%.
echo If you are using it, switch to another theme first.
echo To keep it, close this window.
pause
cd /d "%SystemRoot%"
{logon}start /wait "" rundll32.exe setupapi.dll,InstallHinfSection Uninstall 132 %DST%\%NAME%\%NAME%.inf
del "%DST%\%NAME%\%NAME%.inf"
rem rd without /s only removes empty folders.
"#
    );
    let mut folders = std::collections::BTreeSet::new();
    for path in p.files.keys() {
        let mut folder = split_path(path).0;
        while folder.contains('/') {
            folders.insert(folder);
            folder = split_path(folder).0;
        }
    }
    // Backwards, so that a folder comes after the ones inside it.
    for folder in folders.into_iter().rev() {
        let folder = folder.replace('/', r"\");
        let _ = writeln!(t, r#"rd "%DST%\{folder}" 2>nul"#);
    }
    // One line, because the file is gone after its first half.
    t += r#"del "%DST%\%NAME%\uninstall.cmd" & rd "%DST%\%NAME%" 2>nul & exit

:missing
echo %NAME% is not installed.
pause
"#;
    t += failed;
    t
}

fn readme(title: &str, name: &str, installer: bool, has_logon: bool) -> String {
    let (patch, steps, remove) = match installer {
        true => (
            "The installer does not do that\nand does not touch any system file. Themeloom",
            format!(
                r#"1. Unpack the whole ZIP file.
2. Start install.cmd as an administrator.
3. Choose OK in Display Properties.

To install by hand, copy "{name}.theme" and the folder "{name}" to
C:\WINDOWS\Resources\Themes and double-click "{name}.theme" there."#
            ),
            format!(
                r#"Switch to another theme, then remove "{title}" under Add or Remove Programs in
the Control Panel, or start uninstall.cmd in
C:\WINDOWS\Resources\Themes\{name}."#
            ),
        ),
        false => (
            "Themeloom",
            format!(
                r#"1. Copy "{name}.theme" and the folder "{name}" to
   C:\WINDOWS\Resources\Themes.
2. Double-click "{name}.theme" there.
3. Choose OK in Display Properties."#
            ),
            format!(
                r#"Switch to another theme, then delete "{name}.theme" and the folder "{name}"
in C:\WINDOWS\Resources\Themes."#
            ),
        ),
    };
    let logon = match has_logon {
        true => format!(
            r#"

LOGON SCREEN

This theme has its own logon screen, for the welcome screen with the user
pictures. To switch it on or off, start logon.cmd in
C:\WINDOWS\Resources\Themes\{name} as an administrator. It only changes one
registry value, logonui.exe in system32 stays as it is. Switch it off before you
delete the theme by hand.

If the logon screen makes trouble, start XP in safe mode and enter this in a
command prompt:

reg add "HKLM\{WINLOGON_KEY}" /v UIHost /t REG_EXPAND_SZ /d logonui.exe /f
"#
        ),
        false => String::new(),
    };
    format!(
        r#"{title}
A theme for Windows XP, made with Themeloom
https://github.com/maluramichael/themeloom


BEFORE YOU INSTALL

Windows XP only shows visual styles that Microsoft signed. This one is not
signed, so uxtheme.dll has to be patched once. {patch} writes a patched copy
("Prepare XP" in the app), and its page explains how to put it in place:
https://github.com/maluramichael/themeloom#using-the-result-on-xp

Without the patch, wallpaper, cursors and sounds may change, but the windows
keep their old look.


INSTALL

{steps}
{logon}

REMOVE

{remove}
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_names_are_harmless_file_names() {
        for (title, want) in [
            ("Neonloom 2.0", "Neonloom 2.0"),
            ("Größe & Glanz", "Gr-e - Glanz"),
            (r"..\..\system32\x", "system32-x"),
            ("%PATH%", "PATH"),
            ("LUNA", "Theme LUNA"),
            ("con.fig", "Theme con.fig"),
            ("夜", "Theme"),
        ] {
            let name = file_name(title);
            assert_eq!(name, want);
            assert!(is_file_safe(&name.to_ascii_uppercase()), "{name}");
        }
        let long = file_name(&"ab ".repeat(100));
        assert!(long.len() <= 60 && !long.ends_with(' '));
    }

    #[test]
    fn no_path_leaves_the_package() {
        let mut p = Package {
            name: "X".into(),
            files: BTreeMap::new(),
        };
        for path in [
            "../a",
            "a/../b",
            "/a",
            "a//b",
            r"a\b",
            "C:/a",
            "",
            "a/nul.txt",
            "ß",
        ] {
            assert!(p.add(path.into(), vec![]).is_err(), "{path}");
        }
        p.add("X/a.bmp".into(), vec![]).unwrap();
        assert!(p.add("x/A.BMP".into(), vec![]).is_err());
    }
}
