//! Styles as they lie on XP: `Luna.msstyles` with the Explorer bar of each
//! color scheme in `Shell\<Scheme>\shellstyle.dll` next to it. A logon screen
//! lies there as `logonui.exe`.

use std::fs;
use std::path::{Path, PathBuf};

use themeloom_core::shellstyle::FILE_NAME;
use themeloom_core::version::stamped;
use themeloom_core::{logonui, LogonUi, ShellStyle, VisualStyle};

use crate::{at, Project, Res};

const SHELL_DIR: &str = "Shell";

/// What [`Project::export`] wrote.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExportReport {
    /// Size of the style file.
    pub bytes: usize,
    pub shellstyles: Vec<PathBuf>,
    pub logonui: Option<PathBuf>,
    /// Another style in the output folder. The `Shell` folder and the logon
    /// screen belong to it, so neither was written.
    pub shell_taken_by: Option<PathBuf>,
}

impl Project {
    /// Opens a project folder, or a style file with its Explorer bars and
    /// logon screen.
    pub fn open(path: &Path) -> Res<Self> {
        if path.is_dir() {
            return Self::load(path);
        }
        let data = fs::read(path).map_err(at(path))?;
        let mut p = Project::new(VisualStyle::from_bytes(&data).map_err(at(path))?);
        let shell = entry(&folder_of(path), SHELL_DIR);
        for scheme in p.style.color_names() {
            let file = shell
                .as_ref()
                .and_then(|d| entry(d, &scheme))
                .and_then(|d| entry(&d, FILE_NAME));
            if let Some(file) = file {
                let data = fs::read(&file).map_err(at(&file))?;
                let s = ShellStyle::from_bytes(&data).map_err(at(&file))?;
                p.shell.insert(scheme, s);
            }
        }
        if let Some(file) = entry(&folder_of(path), logonui::FILE_NAME) {
            p.read_logon_screen(&file)?;
        }
        Ok(p)
    }

    /// The style and its Explorer bars as they go into files. The VERSION
    /// strings of all of them name this theme.
    pub(crate) fn stamped_files(&self, file_name: &str) -> (VisualStyle, Vec<(&str, ShellStyle)>) {
        let style = stamped(&self.style, file_name);
        let info = style.version_info().and_then(Result::ok);
        let shells = self.shell.iter().map(|(scheme, shell)| {
            let shell = match &info {
                Some(i) => shell.stamped(i),
                None => shell.clone(),
            };
            (scheme.as_str(), shell)
        });
        let shells = shells.collect();
        (style, shells)
    }

    /// The logon screen as it goes into a file.
    pub(crate) fn logon_file(&self) -> Result<Option<Vec<u8>>, String> {
        let name = self.style.display_name().unwrap_or_default();
        let data = self.logon.as_ref().map(|l| l.to_bytes(&name));
        data.transpose().map_err(|e| e.to_string())
    }

    /// A style whose INI names an image it does not have fails to load on XP.
    pub fn check_images(&self) -> Result<(), String> {
        let missing = self.style.missing_images().map_err(|e| e.to_string())?;
        if missing.is_empty() {
            return Ok(());
        }
        Err(format!(
            "INI refers to missing images: {}",
            missing.join(", ")
        ))
    }

    /// Writes an unsigned style file, its Explorer bars and its logon screen.
    /// Somebody's own `logonui.exe` in the folder is never replaced.
    pub fn export(&self, output: &Path) -> Res<ExportReport> {
        let name = output.file_name().unwrap_or_default().to_string_lossy();
        let (style, shells) = self.stamped_files(&name);
        let logon = self.logon_file().map_err(at(output))?;
        let shell_taken_by = match shells.is_empty() && logon.is_none() {
            true => None,
            false => other_style(output),
        };
        let logon_file = folder_of(output).join(logonui::FILE_NAME);
        let logon = logon.filter(|_| shell_taken_by.is_none());
        if logon.is_some() && fs::read(&logon_file).is_ok_and(|d| !LogonUi::is_ours(&d)) {
            return Err(at(&logon_file)(
                "not made by Themeloom, choose another folder for the output",
            ));
        }
        let bytes = style.to_bytes();
        write_file(output, &bytes)?;
        let mut rep = ExportReport {
            bytes: bytes.len(),
            shell_taken_by,
            ..Default::default()
        };
        if rep.shell_taken_by.is_some() {
            return Ok(rep);
        }
        for (scheme, shell) in shells {
            let dir = folder_of(output).join(SHELL_DIR).join(scheme);
            let file = dir.join(FILE_NAME);
            fs::create_dir_all(&dir).map_err(at(&dir))?;
            write_file(&file, &shell.to_bytes())?;
            rep.shellstyles.push(file);
        }
        if let Some(data) = logon {
            write_file(&logon_file, &data)?;
            rep.logonui = Some(logon_file);
        }
        Ok(rep)
    }
}

/// Writes next to the target first, so a failed write never leaves half a
/// file behind.
pub(crate) fn write_file(path: &Path, data: &[u8]) -> Res<()> {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".themeloom-tmp");
    let tmp = path.with_file_name(name);
    let done = fs::write(&tmp, data).and_then(|()| fs::rename(&tmp, path));
    done.map_err(|e| {
        let _ = fs::remove_file(&tmp);
        at(path)(e)
    })
}

fn folder_of(file: &Path) -> PathBuf {
    match file.parent() {
        Some(p) if p != Path::new("") => p.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

/// Entry of a folder by name in any case, as on Windows.
fn entry(dir: &Path, name: &str) -> Option<PathBuf> {
    fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .find(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(name))
        })
}

/// Another style file in the folder of `output`.
fn other_style(output: &Path) -> Option<PathBuf> {
    let own = output.file_name()?.to_string_lossy().into_owned();
    let mut others: Vec<PathBuf> = fs::read_dir(folder_of(output))
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            !name.starts_with('.')
                && !name.eq_ignore_ascii_case(&own)
                && name.to_ascii_lowercase().ends_with(".msstyles")
        })
        .collect();
    others.sort();
    others.into_iter().next()
}
