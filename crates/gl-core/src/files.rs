//! Glyphra's own files (`.mdd .mtd .mds .mts .mdp .mtp`, see `gl-package`): reading them, and the
//! folders with templates.

use gl_package as gp;
use gl_templates::Kind;
use std::path::{Path, PathBuf};

/// The extensions Glyphra opens: Markdown, its own six formats, and the `.mdt` of earlier builds.
pub const OPENABLE: [&str; 10] = ["md", "markdown", "txt", "mdd", "mtd", "mds", "mts", "mdp", "mtp", "mdt"];

/// The text of a file: the Markdown inside a package, or a plain Markdown (or older MdCraft) file.
pub fn read_text(path: &Path) -> std::io::Result<String> {
    if gp::is_package_name(path) && gp::is_zip_file(path) {
        return gp::read_text(path).map(|o| o.text);
    }
    std::fs::read_to_string(path)
}

pub fn family_of(kind: Kind) -> gp::Family {
    match kind {
        Kind::Document => gp::Family::Document,
        Kind::Spreadsheet => gp::Family::Spreadsheet,
        Kind::Presentation => gp::Family::Presentation,
    }
}

pub fn kind_of(family: gp::Family) -> Kind {
    match family {
        gp::Family::Document => Kind::Document,
        gp::Family::Spreadsheet => Kind::Spreadsheet,
        gp::Family::Presentation => Kind::Presentation,
    }
}

/// The folder with the templates of this user (language folder inside it) and the folder for
/// everyone on this computer.
pub fn template_dirs() -> (Option<PathBuf>, PathBuf) {
    let loc = gp::Locations::from_env();
    let lang = crate::i18n::language();
    let o = folders().read().map(|f| f.clone()).unwrap_or_default();
    (
        o.personal_templates.map(|b| b.join(gp::lang_folder(lang))).or_else(|| gp::user_templates_dir(gp::Os::current(), &loc, lang)),
        o.shared_templates
            .map(|b| b.join(gp::lang_folder(lang)))
            .unwrap_or_else(|| gp::system_templates_dir(gp::Os::current(), &loc, lang)),
    )
}

/// Folders the user chose in Settings › Default Folders (`None` = the standard one).
#[derive(Clone, Default)]
pub struct FolderChoices {
    pub personal_templates: Option<PathBuf>,
    pub shared_documents: Option<PathBuf>,
    pub shared_templates: Option<PathBuf>,
}

fn folders() -> &'static std::sync::RwLock<FolderChoices> {
    static F: std::sync::OnceLock<std::sync::RwLock<FolderChoices>> = std::sync::OnceLock::new();
    F.get_or_init(Default::default)
}

/// Sets the folders of the user (Settings) and reads the standard templates again.
pub fn set_folder_choices(c: FolderChoices) {
    if let Ok(mut f) = folders().write() {
        *f = c;
    }
    reload_standard_templates();
}

/// The standard folder for documents of all users of this computer, or the one that was chosen.
pub fn shared_documents_dir() -> PathBuf {
    let chosen = folders().read().ok().and_then(|f| f.shared_documents.clone());
    chosen.unwrap_or_else(|| gp::shared_documents_dir(gp::Os::current(), &gp::Locations::from_env()))
}

/// The standard folders (what applies while nothing is chosen), for the Default Folders page.
pub fn standard_folders() -> (Option<PathBuf>, PathBuf, PathBuf) {
    let loc = gp::Locations::from_env();
    (
        gp::user_templates_base(gp::Os::current(), &loc),
        gp::shared_documents_dir(gp::Os::current(), &loc),
        gp::system_templates_base(gp::Os::current(), &loc),
    )
}

/// The folders for templates without the language folder (the language of the interface adds it).
pub fn template_bases() -> (Option<PathBuf>, PathBuf) {
    let (std_user, _, std_shared) = standard_folders();
    let o = folders().read().map(|f| f.clone()).unwrap_or_default();
    (o.personal_templates.or(std_user), o.shared_templates.unwrap_or(std_shared))
}

/// Makes the shared folders (documents; templates with the folder of the language) and the
/// personal templates folder when they are not there yet, so that every user of this computer can
/// write in the shared ones. Without the right to create them (Linux: /usr/local) nothing happens.
pub fn ensure_default_folders() {
    let (user_t, shared_t) = (template_dirs().0, template_dirs().1);
    for (d, shared) in [(Some(shared_documents_dir()), true), (user_t, false), (Some(shared_t), true)] {
        let Some(d) = d else { continue };
        if d.is_dir() || std::fs::create_dir_all(&d).is_err() {
            continue;
        }
        #[cfg(unix)]
        if shared {
            use std::os::unix::fs::PermissionsExt;
            for a in d.ancestors().take(3) {
                let _ = std::fs::set_permissions(a, std::fs::Permissions::from_mode(0o777));
            }
        }
        let _ = shared;
    }
}

/// A template that is a file: one the user made, or one for all users.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileTemplate {
    pub path: PathBuf,
    pub name: String,
    pub kind: Kind,
    /// In the folder for all users of this computer.
    pub system: bool,
}

/// The template files in a folder (`.mtd .mts .mtp`); the ones that come with the app, which the
/// Templates page shows itself, are left out.
pub fn templates_in(dir: &Path, system: bool) -> Vec<FileTemplate> {
    let mut v: Vec<FileTemplate> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter_map(|p| {
                    let f = gp::format_of(&p).filter(|f| f.template)?;
                    if !p.is_file() || gp::comment_of(&p).as_deref() == Some(gp::BUILTIN_NOTE) {
                        return None;
                    }
                    let name = p.file_stem()?.to_string_lossy().into_owned();
                    Some(FileTemplate { path: p, name, kind: kind_of(f.family), system })
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by_key(|t| t.name.to_lowercase());
    v
}

/// The templates of all users of this computer that are not standard templates (the ones the
/// administrators made): the Shared templates of the New page.
pub fn shared_file_templates() -> Vec<FileTemplate> {
    let (_, shared) = template_dirs();
    templates_in(&shared, true).into_iter().filter(|t| !gl_templates::is_standard_file(&t.name)).collect()
}

/// The templates of the user. (The ones for everyone are the standard templates of the app, see
/// [`reload_standard_templates`].)
pub fn file_templates() -> Vec<FileTemplate> {
    let (user, _) = template_dirs();
    user.map(|d| templates_in(&d, false)).unwrap_or_default()
}

fn file_name_of(name: &str) -> String {
    gl_templates::file_name_of(name)
}

/// Where the templates that come with the app are installed (`glyphra --install-templates`, see
/// `scripts/install-system-templates.sh`): the shared folder of the computer, in the folder of
/// English (the templates are English).
pub fn builtin_templates_dir() -> PathBuf {
    gp::system_templates_dir(gp::Os::current(), &gp::Locations::from_env(), crate::i18n::DEFAULT_LANGUAGE)
}

/// Writes the templates that come with the app into `dir` as `.mtd`, `.mts` and `.mtp` files
/// (`scripts/install-system-templates.sh` does this for the shared folder). Those of an earlier version are
/// replaced. Returns how many were written.
pub fn install_builtin_templates(dir: &Path) -> std::io::Result<usize> {
    std::fs::create_dir_all(dir)?;
    for e in std::fs::read_dir(dir)?.flatten() {
        let p = e.path();
        if gp::is_package_name(&p) && gp::comment_of(&p).as_deref() == Some(gp::BUILTIN_NOTE) {
            let _ = std::fs::remove_file(&p);
        }
    }
    let work = dir.join(format!(".work-{}", std::process::id()));
    let mut n = 0;
    for t in gl_templates::all() {
        let name = file_name_of(t.name);
        let dest = dir.join(format!("{name}.{}", family_of(t.kind).ext(true)));
        gp::pack_with(&work.join("none"), &format!("{name}.md"), t.source, &dest, Some(gp::BUILTIN_NOTE))?;
        n += 1;
    }
    let _ = std::fs::remove_dir_all(&work);
    Ok(n)
}

/// The shared folder of the language of the interface; the English one when that has no templates.
fn shared_folder() -> PathBuf {
    let loc = gp::Locations::from_env();
    let has = |d: &Path| {
        std::fs::read_dir(d).map(|rd| rd.flatten().any(|e| gp::format_of(&e.path()).is_some_and(|f| f.template))).unwrap_or(false)
    };
    let mine = gp::system_templates_dir(gp::Os::current(), &loc, crate::i18n::language());
    if has(&mine) { mine } else { gp::system_templates_dir(gp::Os::current(), &loc, crate::i18n::DEFAULT_LANGUAGE) }
}

/// The standard templates are the template files in the shared folder of this computer
/// (`Glyphra/Templates/<language>`, see `gl-package`): the list of the app is made from them. A
/// file that is one of the templates built into the app keeps its category and purpose; other
/// files (made by an administrator) are listed without. When the folder has no templates, the ones
/// built into the app are used.
pub fn reload_standard_templates() {
    reload_standard_templates_from(&shared_folder());
}

pub fn reload_standard_templates_from(dir: &Path) {
    let leak = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let mut files: Vec<(PathBuf, String, gp::Format)> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file())
                .filter_map(|p| {
                    let f = gp::format_of(&p).filter(|f| f.template)?;
                    let stem = p.file_stem()?.to_string_lossy().into_owned();
                    // files of the administrators are listed as Shared templates, not as standard ones
                    gl_templates::is_standard_file(&stem).then_some((p, stem, f))
                })
                .collect()
        })
        .unwrap_or_default();
    if files.is_empty() {
        gl_templates::set_library(None);
        return;
    }
    files.sort_by_key(|(_, stem, _)| stem.to_lowercase());
    let built_in = gl_templates::built_in();
    let mut list: Vec<gl_templates::Template> = Vec::new();
    for (path, stem, f) in &files {
        let Ok(text) = read_text(path) else { continue };
        let known = built_in.iter().find(|t| file_name_of(t.name) == *stem);
        let mut t = match known {
            Some(t) => t.clone(),
            None => gl_templates::Template {
                id: leak(format!("shared:{stem}")),
                name: leak(stem.clone()),
                kind: kind_of(f.family),
                description: "",
                theme: "",
                keywords: "",
                category: "",
                purpose: "",
                language: "en",
                source: "",
            },
        };
        t.kind = kind_of(f.family);
        t.source = leak(text);
        list.push(t);
    }
    // the blank starting points are always there
    for t in built_in.iter().filter(|t| t.id.starts_with("blank")) {
        if !list.iter().any(|x| x.id == t.id) {
            list.push(t.clone());
        }
    }
    // the order of the catalogue first, then the others by name
    let pos = |id: &str| built_in.iter().position(|t| t.id == id).unwrap_or(usize::MAX);
    list.sort_by_key(|t| (pos(t.id), t.name.to_lowercase()));
    gl_templates::set_library(Some(list));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_apps_templates_are_installed_as_template_files_and_not_listed_twice() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("en");
        let n = install_builtin_templates(&dir).unwrap();
        assert_eq!(n, gl_templates::all().len());
        // an installed template of the user with the same kind of name is not touched by a new install
        let mine = dir.join("Mine.mtd");
        gp::pack(&d.path().join("none"), "Mine.md", "# mine\n", &mine).unwrap();
        assert_eq!(install_builtin_templates(&dir).unwrap(), n);
        assert!(mine.is_file(), "files that are not the app's own stay");
        std::fs::remove_file(&mine).unwrap();
        assert!(
            dir.join("Blank document.mtd").is_file()
                || std::fs::read_dir(&dir).unwrap().any(|e| e.unwrap().path().extension().is_some_and(|x| x == "mtd"))
        );
        assert!(std::fs::read_dir(&dir).unwrap().any(|e| e.unwrap().path().extension().is_some_and(|x| x == "mts")));
        assert!(std::fs::read_dir(&dir).unwrap().any(|e| e.unwrap().path().extension().is_some_and(|x| x == "mtp")));
        assert!(templates_in(&dir, true).is_empty(), "the ones that come with the app are listed by the app");
        // the Markdown inside is the template, placeholders and all
        let any = std::fs::read_dir(&dir).unwrap().filter_map(Result::ok).map(|e| e.path()).find(|p| gp::format_of(p).is_some()).unwrap();
        assert!(read_text(&any).unwrap().starts_with("---") || read_text(&any).unwrap().starts_with('#'));
        // a template of the user is listed, with its kind
        let own = dir.join("Mine.mts");
        gp::pack(&d.path().join("none"), "Mine.md", "# mine\n", &own).unwrap();
        let l = templates_in(&dir, false);
        assert_eq!((l.len(), l[0].name.as_str(), l[0].kind, l[0].system), (1, "Mine", Kind::Spreadsheet, false));
    }

    #[test]
    fn plain_and_packaged_files_are_read() {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join("a.md"), "# a").unwrap();
        std::fs::write(d.path().join("old.mdd"), "# old").unwrap();
        std::fs::write(d.path().join("old.mds"), "# old deck").unwrap();
        gp::pack(&d.path().join("none"), "p.md", "# p", &d.path().join("p.mdp")).unwrap();
        for (n, t) in [("a.md", "# a"), ("old.mdd", "# old"), ("old.mds", "# old deck"), ("p.mdp", "# p")] {
            assert_eq!(read_text(&d.path().join(n)).unwrap(), t, "{n}");
        }
        assert!(OPENABLE.iter().all(|e| *e == e.to_lowercase()));
    }

    #[test]
    fn the_standard_templates_come_from_the_shared_folder() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("en-US");
        install_builtin_templates(&dir).unwrap();
        // one changed by an administrator, one made by an administrator
        let letter_name = file_name_of(gl_templates::built_in().iter().find(|t| t.id == "letter").unwrap().name);
        gp::pack(&d.path().join("none"), "L.md", "# changed letter\n", &dir.join(format!("{letter_name}.mtd"))).unwrap();
        gp::pack(&d.path().join("none"), "Mine.md", "# an extra\n", &dir.join("Our policy.mtd")).unwrap();
        reload_standard_templates_from(&dir);
        let letter = gl_templates::all().iter().find(|t| t.id == "letter").unwrap();
        assert_eq!(letter.source.trim(), "# changed letter");
        assert!(!letter.category.is_empty(), "a changed template keeps its category");
        // the administrators' own file is not a standard template; it is one of the Shared templates
        assert!(gl_templates::all().iter().all(|t| t.name != "Our policy"));
        let shared: Vec<_> = templates_in(&dir, true).into_iter().filter(|t| !gl_templates::is_standard_file(&t.name)).collect();
        assert_eq!((shared.len(), shared[0].name.as_str(), shared[0].kind), (1, "Our policy", Kind::Document));
        assert!(gl_templates::get("blank").is_some());
        // no templates in the folder: the ones built into the app
        reload_standard_templates_from(&d.path().join("empty"));
        assert_eq!(gl_templates::all().len(), gl_templates::built_in().len());
    }
}
