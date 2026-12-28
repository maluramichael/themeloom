//! The logon screen in a project: `logonui/`, with the same kinds of files as
//! an Explorer bar and the program they belong to.

use std::fs;
use std::path::Path;

use themeloom_core::logonui::FILE_NAME;
use themeloom_core::LogonUi;

use crate::{at, put, shell, Project, Res, SaveReport};

const LOGON_DIR: &str = "logonui";
const LOGON_FILE: &str = "logonui.toml";

impl Project {
    /// Takes the logon screen from a `logonui.exe`.
    pub fn read_logon_screen(&mut self, file: &Path) -> Res<()> {
        let data = fs::read(file).map_err(at(file))?;
        self.logon = Some(LogonUi::from_bytes(&data).map_err(at(file))?);
        Ok(())
    }
}

pub(crate) fn load(dir: &Path) -> Res<Option<LogonUi>> {
    let dir = dir.join(LOGON_DIR);
    if !dir.join(LOGON_FILE).is_file() {
        return Ok(None);
    }
    let program = dir.join(FILE_NAME);
    let data = fs::read(&program).map_err(at(&program))?;
    let parts = shell::load(&dir, LOGON_FILE)?;
    let logon = LogonUi::from_parts(&data, parts).map_err(at(&dir))?;
    Ok(Some(logon))
}

pub(crate) fn save(dir: &Path, logon: &LogonUi, rep: &mut SaveReport) -> Res<()> {
    let dir = dir.join(LOGON_DIR);
    let program = dir.join(FILE_NAME);
    let same = fs::read(&program).is_ok_and(|d| d == logon.program());
    // First, because the project has a logon screen as soon as the rest is there.
    put(&program, logon.program(), same, rep)?;
    shell::save(&dir, LOGON_FILE, &logon.parts, rep)
}
