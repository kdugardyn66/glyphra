//! Glyphra's own file formats. Six extensions, all of them a renamed zip file:
//!
//! | extension | what it holds |
//! |-----------|----------------------------|
//! | `.mdd` / `.mtd` | document / document template |
//! | `.mds` / `.mts` | spreadsheet / spreadsheet template |
//! | `.mdp` / `.mtp` | presentation / presentation template |
//!
//! Inside the zip: the Markdown file (`<name>.md`) in the root, and the folders `picture/` (the
//! pictures the Markdown uses), `media/` (audio, video, embedded presentations) and `other/`
//! (linked files; links through URLs are not stored).
//!
//! Older files are still read: an old `.mdd` that is only Markdown and an old `.mds` that is a plain
//! Markdown slide deck, and the `.mdt` / `.mtt` of earlier builds. [`is_zip_file`] tells them apart from the new packages.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

mod locations;
mod zipfile;

pub use locations::{
    Locations, Os, lang_folder, recovery_for, recovery_new, shared_documents_dir, system_templates_base, system_templates_dir,
    user_templates_base, user_templates_dir,
};
pub use zipfile::{FOLDERS as FOLDERS_IN_PACKAGE, Opened, comment_of, is_zip_file, pack, pack_with, read_text, unpack};

/// The note in the zip of a template that is delivered with the app (it is listed with the
/// app's own templates, not twice).
pub const BUILTIN_NOTE: &str = "glyphra-builtin";

use std::path::Path;

/// What a file is: a document, a spreadsheet or a presentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Family {
    Document,
    Spreadsheet,
    Presentation,
}

impl Family {
    pub const ALL: [Family; 3] = [Family::Document, Family::Spreadsheet, Family::Presentation];

    /// The extension of a file of this family (`template`: of a template).
    pub fn ext(self, template: bool) -> &'static str {
        match (self, template) {
            (Family::Document, false) => "mdd",
            (Family::Document, true) => "mtd",
            (Family::Spreadsheet, false) => "mds",
            (Family::Spreadsheet, true) => "mts",
            (Family::Presentation, false) => "mdp",
            (Family::Presentation, true) => "mtp",
        }
    }

    /// The name of the folder of the untitled files: “Untitled Document 01”.
    pub fn untitled(self) -> &'static str {
        match self {
            Family::Document => "Untitled Document",
            Family::Spreadsheet => "Untitled Spreadsheet",
            Family::Presentation => "Untitled Presentation",
        }
    }
}

/// The format of a file name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    pub family: Family,
    pub template: bool,
}

/// The format an extension stands for (`mdd`, `.MTD` …); `None` for anything else.
pub fn format_of_ext(ext: &str) -> Option<Format> {
    let (family, template) = match ext.trim_start_matches('.').to_ascii_lowercase().as_str() {
        // `.mdt` and `.mtt` are what versions of 0.2.4 before this one wrote
        "mdd" | "mdt" => (Family::Document, false),
        "mtd" | "mtt" => (Family::Document, true),
        "mds" => (Family::Spreadsheet, false),
        "mts" => (Family::Spreadsheet, true),
        "mdp" => (Family::Presentation, false),
        "mtp" => (Family::Presentation, true),
        _ => return None,
    };
    Some(Format { family, template })
}

/// The format of a path, by its extension.
pub fn format_of(path: &Path) -> Option<Format> {
    format_of_ext(path.extension()?.to_str()?)
}

/// The six extensions (`.mdt` and `.mtt`, written by earlier builds, are read as well).
pub const EXTENSIONS: [&str; 6] = ["mdd", "mtd", "mds", "mts", "mdp", "mtp"];

/// The older MdCraft extension of a document that is only Markdown (`.mdd`).
pub const LEGACY_DOCUMENT: &str = "mdd";

/// True when the path has one of the six extensions. (An old `.mds` slide deck has one too:
/// use [`is_zip_file`] to find out whether it is a package.)
pub fn is_package_name(path: &Path) -> bool {
    format_of(path).is_some()
}

/// The name of the Markdown file inside the package `<stem>.<ext>`: `<stem>.md`.
pub fn markdown_name(package: &Path) -> String {
    let stem = package.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = stem.trim_start_matches('.');
    format!("{}.md", if stem.is_empty() { "document" } else { stem })
}

#[cfg(test)]
mod tests;
