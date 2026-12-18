//! Where templates live, and the names of the hidden recovery copies.

use crate::Family;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    MacOs,
    Linux,
    Windows,
}

impl Os {
    pub fn current() -> Os {
        if cfg!(target_os = "macos") {
            Os::MacOs
        } else if cfg!(windows) {
            Os::Windows
        } else {
            Os::Linux
        }
    }
}

/// The folders of the account and the machine that the template folders are made from.
#[derive(Clone, Debug, Default)]
pub struct Locations {
    pub home: Option<PathBuf>,
    /// `XDG_DATA_HOME` (Linux).
    pub xdg_data: Option<PathBuf>,
    /// `PUBLIC` (Windows): the folder of all users, `C:\Users\Public`.
    pub public: Option<PathBuf>,
    /// `APPDATA` (Windows).
    pub app_data: Option<PathBuf>,
}

impl Locations {
    pub fn from_env() -> Locations {
        let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        Locations {
            home: var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).or_else(|| var("HOME")),
            xdg_data: var("XDG_DATA_HOME").filter(|p| p.is_absolute()),
            public: var("PUBLIC"),
            app_data: var("APPDATA"),
        }
    }
}

/// A language code is a folder name: letters, digits and `-`/`_` only.
pub fn lang_folder(lang: &str) -> String {
    let l: String = lang.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
    if l.is_empty() { "en".into() } else { l }
}

/// The templates for everyone on this computer, in the folder that all users share and can write in
/// (no administrator is needed to change them):
/// - macOS `/Users/Shared/Glyphra/Templates/<language>`
/// - Linux `/usr/local/share/glyphra/templates/<language>`
/// - Windows `%PUBLIC%\Glyphra\Templates\<language>` (`C:\Users\Public`)
pub fn system_templates_dir(os: Os, loc: &Locations, lang: &str) -> PathBuf {
    system_templates_base(os, loc).join(lang_folder(lang))
}

/// The same without the language folder (what Settings › Default Folders shows).
pub fn system_templates_base(os: Os, loc: &Locations) -> PathBuf {
    match os {
        Os::MacOs => PathBuf::from("/Users/Shared/Glyphra/Templates"),
        Os::Linux => PathBuf::from("/usr/local/share/glyphra/templates"),
        Os::Windows => loc.public.clone().unwrap_or_else(|| PathBuf::from(r"C:\Users\Public")).join("Glyphra").join("Templates"),
    }
}

/// Where documents are shared with the other users of this computer:
/// - macOS `/Users/Shared/Glyphra/Documents`
/// - Linux `/usr/local/share/glyphra/documents`
/// - Windows `%PUBLIC%\Glyphra\Documents` (`C:\Users\Public`)
pub fn shared_documents_dir(os: Os, loc: &Locations) -> PathBuf {
    match os {
        Os::MacOs => PathBuf::from("/Users/Shared/Glyphra/Documents"),
        Os::Linux => PathBuf::from("/usr/local/share/glyphra/documents"),
        Os::Windows => loc.public.clone().unwrap_or_else(|| PathBuf::from(r"C:\Users\Public")).join("Glyphra").join("Documents"),
    }
}

/// The templates of this user:
/// - macOS `~/Library/Application Support/Glyphra/Templates/<language>`
/// - Linux `~/.local/share/glyphra/templates/<language>` (`$XDG_DATA_HOME` when set)
/// - Windows `%APPDATA%\Glyphra\Templates\<language>`
pub fn user_templates_dir(os: Os, loc: &Locations, lang: &str) -> Option<PathBuf> {
    Some(user_templates_base(os, loc)?.join(lang_folder(lang)))
}

/// The same without the language folder.
pub fn user_templates_base(os: Os, loc: &Locations) -> Option<PathBuf> {
    Some(match os {
        Os::MacOs => loc.home.as_ref()?.join("Library/Application Support/Glyphra/Templates"),
        Os::Linux => loc.xdg_data.clone().or_else(|| loc.home.as_ref().map(|h| h.join(".local/share")))?.join("glyphra").join("templates"),
        Os::Windows => {
            loc.app_data.clone().or_else(|| loc.home.as_ref().map(|h| h.join("AppData").join("Roaming")))?.join("Glyphra").join("Templates")
        }
    })
}

/// The hidden recovery copy of a new document: `<folder>/.Untitled Document 01.mdd` (01 to 99,
/// the first that is not taken); `None` when all 99 are.
pub fn recovery_new(folder: &Path, family: Family, taken: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    (1..=99).map(|n| folder.join(format!(".{} {n:02}.{}", family.untitled(), family.ext(false)))).find(|p| !taken(p))
}

/// The hidden recovery copy of a document that exists: `<folder>/.<name>.mdd` (`.mds`, `.mdp`).
/// A package keeps its own extension; a plain Markdown file gets the one of its family.
pub fn recovery_for(path: &Path, family: Family) -> PathBuf {
    let folder = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "document".into());
    let stem = stem.trim_start_matches('.');
    let ext = match crate::format_of(path) {
        Some(f) => f.family.ext(f.template),
        None => family.ext(false),
    };
    folder.join(format!(".{stem}.{ext}"))
}
