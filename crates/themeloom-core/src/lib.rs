//! Themeloom core: everything needed to read, edit and write Windows XP
//! visual styles without Windows.

pub mod color;
pub mod dib;
pub mod ini;
pub mod logonui;
pub mod msstyles;
pub mod render;
pub mod shellstyle;
pub mod uifile;
pub mod uxtheme;
pub mod version;

pub use color::{Adjust, Hsl, Rgb};
pub use dib::Dib;
pub use ini::IniDoc;
pub use logonui::LogonUi;
pub use msstyles::{RecolorReport, Variant, VisualStyle};
pub use shellstyle::{ShellReport, ShellStyle};
pub use themeloom_pe as pe;
pub use uifile::{Selector, UiFile};
