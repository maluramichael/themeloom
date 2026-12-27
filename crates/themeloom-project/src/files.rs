//! Styles as they lie on XP: `Luna.msstyles` with the Explorer bar of each
//! color scheme in `Shell\<Scheme>\shellstyle.dll` next to it.

use std::fs;
use std::path::{Path, PathBuf};

use themeloom_core::shellstyle::FILE_NAME;
use themeloom_core::version::stamped;
use themeloom_core::{ShellStyle, VisualStyle};

use crate::{at, Project, Res};

const SHELL_DIR: &str = "Shell";

/// What [`Project::export`] wrote.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExportReport {
    /// Size of the style file.
    pub bytes: usize,
    pub shellstyles: Vec<PathBuf>,
    /// Another style in the output folder. The `Shell` folder belongs to it,
    /// so no Explorer bar was written.
    pub shell_taken_by: Option<PathBuf>,
}

impl Project {
    /// Opens a project folder, or a style file with its Explorer bars.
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

    /// Writes an unsigned style file and its Explorer bars.
    pub fn export(&self, output: &Path) -> Res<ExportReport> {
        let name = output.file_name().unwrap_or_default().to_string_lossy();
        let (style, shells) = self.stamped_files(&name);
        let bytes = style.to_bytes();
        fs::write(output, &bytes).map_err(at(output))?;
        let mut rep = ExportReport {
            bytes: bytes.len(),
            ..Default::default()
        };
        if shells.is_empty() {
            return Ok(rep);
        }
        rep.shell_taken_by = other_style(output);
        if rep.shell_taken_by.is_some() {
            return Ok(rep);
        }
        for (scheme, shell) in shells {
            let dir = folder_of(output).join(SHELL_DIR).join(scheme);
            let file = dir.join(FILE_NAME);
            fs::create_dir_all(&dir).map_err(at(&dir))?;
            fs::write(&file, shell.to_bytes()).map_err(at(&file))?;
            rep.shellstyles.push(file);
        }
        Ok(rep)
    }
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
