//! `logonui.exe`: XP's logon screen with the user pictures.
//!
//! The program draws everything from its own resources, which are of the same
//! kinds as those of a `shellstyle.dll`:
//!
//! | Resource | Content |
//! |---|---|
//! | `UIFILE/1000` | rules and element tree of the screen, see [`crate::uifile`] |
//! | `BITMAP/100` | light behind the logo |
//! | `BITMAP/102..108`, `121`, `122` | password field and round buttons |
//! | `BITMAP/109..111` | scroll bar of the user list |
//! | `BITMAP/112` | background of the selected user |
//! | `BITMAP/113`, `119` | picture frame, normal and lit |
//! | `BITMAP/114` | picture of a user without one |
//! | `BITMAP/123`, `127` | logo |
//! | `BITMAP/124..126` | dividing lines |
//! | `STRING` | texts, fonts and sizes in points |
//!
//! Unlike the other files of a theme it holds code, and that is Microsoft's.
//! So there is no logon screen without a `logonui.exe` to start from.
//! docs/logonui.md explains how XP comes to use a changed copy.

use themeloom_pe::{replace_resources, rt, ResId, ResourceSet};

use crate::color::Adjust;
use crate::msstyles::StyleError;
use crate::shellstyle::{ShellReport, ShellStyle};
use crate::version::{read_version, write_version, VersionInfo};

/// Name of the file on XP.
pub const FILE_NAME: &str = "logonui.exe";

const MADE_WITH: &str = "Themeloom";

/// A loaded `logonui.exe`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogonUi {
    /// The program with its version info as the only resource.
    program: Vec<u8>,
    /// Rules, images and texts. The type is the one of the Explorer bar,
    /// because both consist of the same kinds of resources.
    pub parts: ShellStyle,
}

impl LogonUi {
    pub fn from_bytes(data: &[u8]) -> Result<Self, StyleError> {
        let parts = ShellStyle::from_bytes(data)
            .ok()
            .filter(is_logon_screen)
            .ok_or_else(|| StyleError::Missing("logon screen, not XP's logonui.exe".into()))?;
        Self::from_parts(data, parts)
    }

    /// `parts` on top of the code in `program`, a `logonui.exe` whose own
    /// resources do not matter.
    pub fn from_parts(program: &[u8], parts: ShellStyle) -> Result<Self, StyleError> {
        if !is_logon_screen(&parts) {
            return Err(StyleError::Missing("<logonframe> in the UIFILE".into()));
        }
        let version = ResId::Id(rt::VERSION);
        let mut only_version = ResourceSet::new();
        for r in themeloom_pe::read_resources(program)?.of_kind(&version) {
            only_version.set(r.clone());
        }
        Ok(LogonUi {
            program: replace_resources(program, &only_version)?,
            parts,
        })
    }

    /// The program without the resources in [`LogonUi::parts`]. It does not
    /// run on its own.
    pub fn program(&self) -> &[u8] {
        &self.program
    }

    pub fn version_info(&self) -> Option<VersionInfo> {
        let set = themeloom_pe::read_resources(&self.program).ok()?;
        read_version(&set)?.ok()
    }

    /// The program with its logon screen. The version info stays Microsoft's,
    /// with a comment that names the theme.
    pub fn to_bytes(&self, theme: &str) -> Result<Vec<u8>, StyleError> {
        let version = ResId::Id(rt::VERSION);
        let mut set = themeloom_pe::read_resources(&self.program)?;
        if let Some(Ok(mut info)) = read_version(&set) {
            let comment = format!("Logon screen of {theme}, changed with {MADE_WITH}");
            info.set("Comments", &comment);
            write_version(&mut set, &info);
        }
        for r in self.parts.resources.iter().filter(|r| r.kind != version) {
            set.set(r.clone());
        }
        Ok(replace_resources(&self.program, &set)?)
    }

    /// Whether a file came from [`LogonUi::to_bytes`].
    pub fn is_ours(data: &[u8]) -> bool {
        let info = themeloom_pe::read_resources(data)
            .ok()
            .and_then(|set| read_version(&set)?.ok());
        info.is_some_and(|i| i.get("Comments").is_some_and(|c| c.ends_with(MADE_WITH)))
    }

    /// See [`ShellStyle::recolor`].
    pub fn recolor(&mut self, adjust: &Adjust) -> ShellReport {
        self.parts.recolor(adjust)
    }
}

fn is_logon_screen(parts: &ShellStyle) -> bool {
    let files = parts.uifile_ids();
    let mut files = files.iter().filter_map(|id| parts.uifile(id));
    files.any(|f| {
        let text = f.as_bytes().to_ascii_lowercase();
        text.windows(11).any(|w| w == b"<logonframe")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::uifile::{Selector, UiFile};
    use crate::{Dib, Rgb};
    use themeloom_pe::{write_resource_dll, WriteOptions};

    const UI: &str = "<style resid=framess>\r\nelement [id=atom(contentcontainer)]\r\n{\r\n\
        background: rgb(90,126,220);\r\n}\r\n</style>\r\n\
        <logonframe resid=main sheet=styleref(framess)>\r\n\
        <element content=rcbmp(123,3,-1,137,86,0,0) background=rgb(90,126,220)/>\r\n\
        </logonframe>\r\n";

    fn write(ui: &str) -> Vec<u8> {
        let mut s = ShellStyle {
            resources: ResourceSet::new(),
        };
        s.set_uifile(&ResId::Id(1000), &UiFile::new(ui));
        let mut logo = Dib::new_rgba(1, 1);
        logo.bpp = 24;
        logo.set_pixel(0, 0, [90, 126, 220, 255]);
        s.set_bitmap(&ResId::Id(123), &logo);
        s.set_string(7, "welcome");
        let mut info = VersionInfo::new([6, 0, 2900, 5512]);
        info.set("CompanyName", "Somebody");
        s.set_version_info(&info);
        let opts = WriteOptions {
            with_reloc: false,
            ..Default::default()
        };
        write_resource_dll(&s.resources, &opts)
    }

    #[test]
    fn only_a_logon_screen_is_accepted() {
        assert!(LogonUi::from_bytes(&write(UI)).is_ok());
        let e = LogonUi::from_bytes(&write("<style resid=taskpane></style>")).unwrap_err();
        assert!(e.to_string().contains("not XP's logonui.exe"), "{e}");
        assert!(LogonUi::from_bytes(b"MZ").is_err());
    }

    #[test]
    fn written_file_has_the_changed_parts_and_the_old_version() {
        let source = write(UI);
        let mut l = LogonUi::from_bytes(&source).unwrap();
        let program = l.program().to_vec();
        let rep = l.recolor(&Adjust::hue(60.0));
        assert_eq!((rep.ui_values_changed, rep.bitmaps_changed), (2, 1));
        let of = Selector::parse("framess.element#contentcontainer", "").unwrap();
        l.parts.set_value(&of, "background", "rgb(1,2,3)").unwrap();

        let out = l.to_bytes("Violet").unwrap();
        assert!(LogonUi::is_ours(&out) && !LogonUi::is_ours(&source));
        let back = LogonUi::from_bytes(&out).unwrap();
        assert_eq!(back.parts.properties(&of).unwrap()[0].1, "rgb(1,2,3)");
        let logo = back.parts.bitmap(&ResId::Id(123)).unwrap();
        assert_eq!(logo.pixel(0, 0)[..3], {
            let c = Adjust::hue(60.0).apply(Rgb(90, 126, 220));
            [c.0, c.1, c.2]
        });
        let info = back.version_info().unwrap();
        assert_eq!(info.fixed.file_version, [6, 0, 2900, 5512]);
        assert_eq!(info.get("CompanyName"), Some("Somebody"));
        assert!(info.get("Comments").unwrap().contains("Violet"));
        assert!(l.program() == program, "colors are not part of it");
        let again = LogonUi::from_parts(&program, l.parts.clone()).unwrap();
        assert!(again.to_bytes("Violet").unwrap() == out);
    }
}
