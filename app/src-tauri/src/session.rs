//! The open document: current style, undo/redo history and an optional
//! uncommitted preview (used while dragging recolor sliders).

use std::path::PathBuf;

use themeloom_core::VisualStyle;

/// Snapshots kept for undo. A style is a few MB, so this stays well below
/// a few hundred MB even for large themes.
const HISTORY_LIMIT: usize = 40;

#[derive(Default)]
pub struct Session {
    pub path: Option<PathBuf>,
    style: Option<VisualStyle>,
    undo: Vec<VisualStyle>,
    redo: Vec<VisualStyle>,
    pub preview: Option<VisualStyle>,
    pub dirty: bool,
    /// Bumped on every visible change, so the frontend can drop stale images.
    pub revision: u64,
}

impl Session {
    pub fn open(&mut self, path: PathBuf) -> Result<(), String> {
        let data = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let style = VisualStyle::from_bytes(&data).map_err(|e| e.to_string())?;
        let rev = self.revision + 1;
        *self = Session {
            path: Some(path),
            style: Some(style),
            revision: rev,
            ..Default::default()
        };
        Ok(())
    }

    /// Committed state.
    pub fn current(&self) -> Option<&VisualStyle> {
        self.style.as_ref()
    }

    /// What the user sees: the preview if one is active, else the committed state.
    pub fn view(&self) -> Option<&VisualStyle> {
        self.preview.as_ref().or(self.style.as_ref())
    }

    /// Applies an edit to the committed state as one undo step. A failing
    /// edit leaves everything unchanged.
    pub fn edit(
        &mut self,
        f: impl FnOnce(&mut VisualStyle) -> Result<(), String>,
    ) -> Result<(), String> {
        let cur = self.style.as_ref().ok_or("no style open")?;
        let mut next = cur.clone();
        f(&mut next)?;
        let prev = self.style.replace(next).expect("checked above");
        self.push_undo(prev);
        self.preview = None;
        self.touch();
        Ok(())
    }

    pub fn set_preview(&mut self, style: VisualStyle) {
        self.preview = Some(style);
        self.revision += 1;
    }

    pub fn commit_preview(&mut self) -> Result<(), String> {
        let p = self.preview.take().ok_or("no preview active")?;
        let prev = self.style.replace(p).ok_or("no style open")?;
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
        if let (Some(prev), Some(cur)) = (self.undo.pop(), self.style.take()) {
            self.redo.push(cur);
            self.style = Some(prev);
            self.touch();
        }
    }

    pub fn redo(&mut self) {
        self.preview = None;
        if let (Some(next), Some(cur)) = (self.redo.pop(), self.style.take()) {
            self.undo.push(cur);
            self.style = Some(next);
            self.touch();
        }
    }

    /// Writes the committed state. Any active preview is ignored on purpose:
    /// only what the user accepted gets saved.
    pub fn save_as(&mut self, path: PathBuf) -> Result<(), String> {
        let style = self.style.as_ref().ok_or("no style open")?;
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let bytes = stamped(style, &file_name).to_bytes();
        // Write next to the target first, so a failed write never leaves a
        // half-written theme behind.
        let tmp = path.with_extension("themeloom-tmp");
        std::fs::write(&tmp, &bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))?;
        self.path = Some(path);
        self.dirty = false;
        self.revision += 1;
        Ok(())
    }

    fn push_undo(&mut self, prev: VisualStyle) {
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

/// Copy of the style whose VERSION resource describes this theme instead of
/// the original (Microsoft's Luna strings otherwise end up in every export).
pub fn stamped(style: &VisualStyle, file_name: &str) -> VisualStyle {
    use themeloom_core::version::VersionInfo;
    let mut out = style.clone();
    let strings = style.strings();
    let name = style
        .display_name()
        .unwrap_or_else(|| "Visual Style".into());
    let doc = |id: u32| {
        strings
            .get(&id)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    // Documentation strings: 5002 company, 5003 author, 5004 copyright.
    let company = doc(5002)
        .or_else(|| doc(5003))
        .unwrap_or_else(|| "Themeloom".into());
    let mut info = match style.version_info() {
        Some(Ok(v)) => v,
        _ => VersionInfo::new([1, 0, 0, 0]),
    };
    info.set("CompanyName", &company);
    info.set("FileDescription", &format!("{name} Visual Style"));
    info.set("ProductName", &name);
    info.set("InternalName", &name);
    info.set("OriginalFilename", file_name);
    info.set("LegalCopyright", &doc(5004).unwrap_or_default());
    info.set("Comments", "Built with Themeloom");
    out.set_version_info(&info);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use themeloom_core::pe::ResourceSet;

    fn style() -> VisualStyle {
        VisualStyle {
            resources: ResourceSet::new(),
            was_signed: false,
        }
    }

    fn session() -> Session {
        Session {
            style: Some(style()),
            ..Default::default()
        }
    }

    fn mark(s: &mut VisualStyle, v: u8) {
        s.resources.put(10u16, 1u16, 0, vec![v]);
    }

    fn marker(s: &Session) -> Option<u8> {
        s.view()
            .and_then(|v| v.resources.get(&10u16.into(), &1u16.into()))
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
        assert!(s.current().unwrap().resources.is_empty());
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
    fn saved_files_carry_their_own_version_strings() {
        let p = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../themeloom-fixtures/RoyalNoir.msstyles");
        let Ok(data) = std::fs::read(&p) else { return };
        let mut style = VisualStyle::from_bytes(&data).unwrap();
        style.set_display_name("Royale Violet");
        let out =
            VisualStyle::from_bytes(&stamped(&style, "RoyaleViolet.msstyles").to_bytes()).unwrap();
        let v = out.version_info().unwrap().unwrap();
        assert_eq!(v.get("ProductName").as_deref(), Some("Royale Violet"));
        assert_eq!(
            v.get("OriginalFilename").as_deref(),
            Some("RoyaleViolet.msstyles")
        );
        assert_ne!(v.get("CompanyName").as_deref(), Some("Microsoft"));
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
