//! The open document: a project with undo/redo history and an optional
//! uncommitted preview (used while dragging sliders). A style file with its
//! Explorer bars is edited the same way as a project folder.

use std::path::{Path, PathBuf};

use themeloom_project::{Project, MANIFEST_FILE};

/// Snapshots kept for undo. A style is a few MB, so this stays well below
/// a few hundred MB even for large themes.
const HISTORY_LIMIT: usize = 40;

/// What the document is on disk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// A project folder, or not saved yet.
    #[default]
    Project,
    /// A `.msstyles` file.
    Style,
}

/// Result of [`Session::save_style`].
#[derive(Debug, Default, PartialEq, Eq)]
pub struct StyleSaved {
    /// The document is still the project it was opened from.
    pub copy: bool,
    /// The folder belongs to another style, so no Explorer bar was written.
    pub without_explorer_bar: bool,
    /// Wallpaper, cursors or sounds, which a style file cannot hold.
    pub without_desktop: bool,
}

#[derive(Default)]
pub struct Session {
    pub path: Option<PathBuf>,
    pub kind: Kind,
    doc: Option<Project>,
    undo: Vec<Project>,
    redo: Vec<Project>,
    pub preview: Option<Project>,
    pub dirty: bool,
    /// Bumped on every visible change, so the frontend can drop stale images.
    pub revision: u64,
}

impl Session {
    /// Opens a style file, a project folder or its `theme.toml`.
    pub fn open(&mut self, path: PathBuf) -> Result<(), String> {
        let path = match path.parent() {
            Some(dir) if path.ends_with(MANIFEST_FILE) => dir.to_path_buf(),
            _ => path,
        };
        let doc = Project::open(&path).map_err(|e| e.to_string())?;
        let kind = match path.is_dir() {
            true => Kind::Project,
            false => Kind::Style,
        };
        self.replace(Session {
            path: Some(path),
            kind,
            doc: Some(doc),
            ..Default::default()
        });
        Ok(())
    }

    /// Starts a new document that is not saved anywhere yet.
    pub fn start(&mut self, doc: Project) {
        self.replace(Session {
            doc: Some(doc),
            dirty: true,
            ..Default::default()
        });
    }

    pub fn close(&mut self) {
        self.replace(Session::default());
    }

    fn replace(&mut self, next: Session) {
        let revision = self.revision + 1;
        *self = Session { revision, ..next };
    }

    /// Committed state.
    pub fn current(&self) -> Option<&Project> {
        self.doc.as_ref()
    }

    /// What the user sees: the preview if one is active, else the committed state.
    pub fn view(&self) -> Option<&Project> {
        self.preview.as_ref().or(self.doc.as_ref())
    }

    /// Applies an edit to the committed state as one undo step. A failing
    /// edit leaves everything unchanged.
    pub fn edit(
        &mut self,
        f: impl FnOnce(&mut Project) -> Result<(), String>,
    ) -> Result<(), String> {
        let cur = self.doc.as_ref().ok_or("no style open")?;
        let mut next = cur.clone();
        f(&mut next)?;
        let prev = self.doc.replace(next).expect("checked above");
        self.push_undo(prev);
        self.preview = None;
        self.touch();
        Ok(())
    }

    pub fn set_preview(&mut self, doc: Project) {
        self.preview = Some(doc);
        self.revision += 1;
    }

    pub fn commit_preview(&mut self) -> Result<(), String> {
        let p = self.preview.take().ok_or("no preview active")?;
        let prev = self.doc.replace(p).ok_or("no style open")?;
        self.push_undo(prev);
        self.touch();
        Ok(())
    }

    pub fn cancel_preview(&mut self) {
        if self.preview.take().is_some() {
            self.revision += 1;
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        self.preview = None;
        if let (Some(prev), Some(cur)) = (self.undo.pop(), self.doc.take()) {
            self.redo.push(cur);
            self.doc = Some(prev);
            self.touch();
        }
    }

    pub fn redo(&mut self) {
        self.preview = None;
        if let (Some(next), Some(cur)) = (self.redo.pop(), self.doc.take()) {
            self.undo.push(cur);
            self.doc = Some(next);
            self.touch();
        }
    }

    /// Writes the committed state as a project folder. Any active preview is
    /// ignored on purpose: only what the user accepted gets saved. Only the
    /// document's own folder may already have something in it.
    pub fn save_project(&mut self, dir: PathBuf) -> Result<(), String> {
        let doc = self.doc.as_ref().ok_or("no style open")?;
        let own = self.kind == Kind::Project && self.path.as_ref() == Some(&dir);
        if !own && has_entries(&dir) {
            return Err(format!("{}: folder is not empty", dir.display()));
        }
        doc.save(&dir).map_err(|e| e.to_string())?;
        self.saved(dir, Kind::Project, false);
        Ok(())
    }

    /// Writes the committed state as a style file with its Explorer bars.
    pub fn save_style(&mut self, file: PathBuf) -> Result<StyleSaved, String> {
        let doc = self.doc.as_ref().ok_or("no style open")?;
        let rep = doc.export(&file).map_err(|e| e.to_string())?;
        let desktop = doc.desktop.as_ref();
        let saved = StyleSaved {
            copy: self.kind == Kind::Project && self.path.is_some(),
            without_explorer_bar: rep.shell_taken_by.is_some(),
            without_desktop: desktop.is_some_and(|d| !d.files.is_empty()),
        };
        if !saved.copy {
            // What is not in the file would be lost without a question.
            let lost = saved.without_explorer_bar || saved.without_desktop;
            self.saved(file, Kind::Style, lost);
        }
        Ok(saved)
    }

    fn saved(&mut self, path: PathBuf, kind: Kind, dirty: bool) {
        self.path = Some(path);
        self.kind = kind;
        self.dirty = dirty;
        self.revision += 1;
    }

    fn push_undo(&mut self, prev: Project) {
        self.undo.push(prev);
        if self.undo.len() > HISTORY_LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn touch(&mut self) {
        self.dirty = true;
        self.revision += 1;
    }
}

fn has_entries(dir: &Path) -> bool {
    std::fs::read_dir(dir).is_ok_and(|mut d| d.next().is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use themeloom_core::pe::ResourceSet;
    use themeloom_core::VisualStyle;

    fn style() -> Project {
        Project::new(VisualStyle {
            resources: ResourceSet::new(),
            was_signed: false,
        })
    }

    fn session() -> Session {
        Session {
            doc: Some(style()),
            ..Default::default()
        }
    }

    fn mark(s: &mut Project, v: u8) {
        s.style.resources.put(10u16, 1u16, 0, vec![v]);
    }

    fn marker(s: &Session) -> Option<u8> {
        s.view()
            .and_then(|v| v.style.resources.get(&10u16.into(), &1u16.into()))
            .map(|r| r.data[0])
    }

    #[test]
    fn undo_redo_roundtrip() {
        let mut s = session();
        s.edit(|st| {
            mark(st, 1);
            Ok(())
        })
        .unwrap();
        s.edit(|st| {
            mark(st, 2);
            Ok(())
        })
        .unwrap();
        assert_eq!(marker(&s), Some(2));
        s.undo();
        assert_eq!(marker(&s), Some(1));
        s.undo();
        assert_eq!(marker(&s), None);
        assert!(!s.can_undo());
        s.redo();
        assert_eq!(marker(&s), Some(1));
        s.edit(|st| {
            mark(st, 3);
            Ok(())
        })
        .unwrap();
        assert!(!s.can_redo(), "a new edit clears redo");
    }

    #[test]
    fn failed_edit_changes_nothing() {
        let mut s = session();
        let rev = s.revision;
        assert!(s
            .edit(|st| {
                mark(st, 9);
                Err("nope".into())
            })
            .is_err());
        assert_eq!(marker(&s), None);
        assert_eq!(s.revision, rev);
        assert!(!s.dirty);
    }

    #[test]
    fn preview_is_separate_until_committed() {
        let mut s = session();
        let mut p = style();
        mark(&mut p, 7);
        s.set_preview(p);
        assert_eq!(marker(&s), Some(7));
        assert!(s.current().unwrap().style.resources.is_empty());
        s.cancel_preview();
        assert_eq!(marker(&s), None);

        let mut p = style();
        mark(&mut p, 8);
        s.set_preview(p);
        s.commit_preview().unwrap();
        assert_eq!(marker(&s), Some(8));
        s.undo();
        assert_eq!(marker(&s), None);
    }

    #[test]
    #[ignore = "needs fixture RoyalNoir.msstyles"]
    fn saved_files_carry_their_own_version_strings() {
        let data = themeloom_testdata::fixture("RoyalNoir.msstyles");
        let mut style = VisualStyle::from_bytes(&data).unwrap();
        style.set_display_name("Royale Violet");
        let out = VisualStyle::from_bytes(
            &themeloom_core::version::stamped(&style, "RoyaleViolet.msstyles").to_bytes(),
        )
        .unwrap();
        let v = out.version_info().unwrap().unwrap();
        assert_eq!(v.get("ProductName"), Some("Royale Violet"));
        assert_eq!(v.get("OriginalFilename"), Some("RoyaleViolet.msstyles"));
        assert!(!v
            .get("CompanyName")
            .unwrap_or_default()
            .contains("Microsoft"));
        assert!(!v
            .get("FileDescription")
            .unwrap_or_default()
            .contains("luna"));
    }

    #[test]
    fn history_is_capped() {
        let mut s = session();
        for i in 0..(HISTORY_LIMIT + 10) {
            s.edit(|st| {
                mark(st, i as u8);
                Ok(())
            })
            .unwrap();
        }
        let mut n = 0;
        while s.can_undo() {
            s.undo();
            n += 1;
        }
        assert_eq!(n, HISTORY_LIMIT);
    }
}
