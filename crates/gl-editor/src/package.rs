//! Glyphra's file packages (`.mdd .mtd .mds .mts .mdp .mtp`: renamed zip files) in the engine.
//!
//! A package that is open is unpacked into a work folder (in the settings folder); the document
//! then lives there like any folder with pictures: `picture/x.png`, `media/x.mp4` and
//! `other/x.pdf` are relative to the work folder. Saving writes the package again from the
//! Markdown and the work folder. A picture, a media file or a linked file that is somewhere else
//! on the computer is copied into the package when the document is saved, and the link in the
//! text is changed to point to the copy.

use crate::util;
use gl_package as gp;
use std::path::{Path, PathBuf};

const MEDIA_EXT: [&str; 17] =
    ["mp3", "m4a", "aac", "wav", "ogg", "opus", "flac", "mp4", "m4v", "mov", "webm", "mkv", "ogv", "avi", "mdp", "mtp", "pdf"];
const MAX_FILE: u64 = 2 * 1024 * 1024 * 1024;

/// True when the name is one of the six (an old `.mds` slide deck has the name too).
pub fn is_package_ext(p: &Path) -> bool {
    gp::is_package_name(p)
}

/// True for a package that exists (a zip file with one of the six extensions).
pub fn is_package(p: &Path) -> bool {
    is_package_ext(p) && gp::is_zip_file(p)
}

/// Where the open packages are unpacked.
pub fn work_root() -> PathBuf {
    util::config_dir().join("work")
}

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// The work folder of a package (one per program run, so two windows with the same file do not
/// share one).
pub fn work_dir(p: &Path) -> PathBuf {
    let key = util::norm_path(p).to_string_lossy().to_string();
    work_root().join(format!("{:016x}-{}", fnv(&key), std::process::id()))
}

/// The folder a document's relative links are relative to.
pub fn doc_dir(p: &Path) -> Option<PathBuf> {
    if is_package_ext(p) {
        Some(work_dir(p))
    } else {
        p.parent().map(Path::to_path_buf)
    }
}

/// True when the path is inside a work folder (such files may be shown even though the settings
/// folder can be a hidden one).
pub fn in_work(canon: &Path) -> bool {
    std::fs::canonicalize(work_root()).map(|w| canon.starts_with(w)).unwrap_or(false)
}

/// Removes the work folders of earlier runs (older than two days).
pub fn clean_old() {
    let Ok(rd) = std::fs::read_dir(work_root()) else { return };
    let limit = std::time::Duration::from_secs(2 * 24 * 3600);
    for e in rd.flatten() {
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|a| a > limit).unwrap_or(false);
        if old {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// The text of a file that is a package or plain text, without unpacking anything.
pub fn read_text_any(p: &Path) -> Option<String> {
    if is_package(p) {
        gp::read_text(p).ok().map(|o| o.text)
    } else {
        std::fs::read_to_string(p).ok()
    }
}

/// Opens a package: unpacks it into its work folder (when `unpack`) and returns the Markdown.
pub fn open(p: &Path, unpack: bool) -> Result<String, String> {
    if !unpack {
        return gp::read_text(p).map(|o| o.text).map_err(|e| format!("cannot open {}: {e}", p.display()));
    }
    let work = work_dir(p);
    let _ = std::fs::remove_dir_all(&work);
    // Windows lets a folder that was just removed (or a file that a virus scanner is looking at)
    // be "not found" or "denied" for a moment: try again a few times before giving up
    let mut tries = 0;
    loop {
        match gp::unpack(p, &work) {
            Ok(o) => return Ok(o.text),
            Err(e)
                if tries < 8 && p.is_file() && matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::PermissionDenied) =>
            {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(40 * tries));
            }
            Err(e) => return Err(format!("cannot open {}: {e} (work folder {})", p.display(), work.display())),
        }
    }
}

/// Saves `text` as the package `target`. `from` is the file the document was last saved as (or
/// the place a new document is made in): links that point outside the package are copied in.
/// Returns the text when the links had to be changed.
pub fn save(target: &Path, text: &str, from: Option<&Path>) -> Result<Option<String>, String> {
    save_with(target, text, from, None, true)
}

/// [`save`] with a note in the zip; without `files` only the Markdown is written (the pictures
/// and the other files are left out).
pub fn save_with(target: &Path, text: &str, from: Option<&Path>, note: Option<&str>, files: bool) -> Result<Option<String>, String> {
    let work = work_dir(target);
    let fail = |e: std::io::Error| format!("cannot save {}: {e}", target.display());
    let md = gp::markdown_name(target);
    if !files {
        let none = work.join("none");
        return gp::pack_with(&none, &md, text, target, note).map(|()| None).map_err(fail);
    }
    std::fs::create_dir_all(&work).map_err(fail)?;
    let base = from.and_then(doc_dir);
    // a document opened from another package brings its files along
    let changed = localize(text, base.as_deref(), &work);
    let out = changed.as_deref().unwrap_or(text);
    gp::pack_with(&work, &md, out, target, note).map_err(fail)?;
    Ok(changed)
}

/// Saving as a plain Markdown file: files that live in a work folder (those of a package, of a
/// template or of a recovered document) are copied next to the file, into `images/`, and the
/// links changed to point there; a plain file has no package to carry them.
pub fn localize_plain(text: &str, target: &Path, from: Option<&Path>) -> Option<String> {
    let dir = target.parent()?;
    let base = from.and_then(doc_dir);
    rewrite(text, &mut |dest, _| {
        if is_remote(dest) {
            return None;
        }
        let src = resolve(dest, base.as_deref())?;
        if !in_work(&std::fs::canonicalize(&src).ok()?) {
            return None;
        }
        let suffix = dest.find(['#', '?']).map(|i| &dest[i..]).unwrap_or("");
        let folder = dir.join("images");
        std::fs::create_dir_all(&folder).ok()?;
        let name = src.file_name()?.to_string_lossy().into_owned();
        let (stem, ext) = match name.rsplit_once('.') {
            Some((s, e)) => (s.to_string(), format!(".{e}")),
            None => (name.clone(), String::new()),
        };
        let mut to = folder.join(&name);
        let mut n = 2;
        while to.exists() && std::fs::read(&to).ok() != std::fs::read(&src).ok() {
            to = folder.join(format!("{stem}-{n}{ext}"));
            n += 1;
        }
        if !to.exists() {
            std::fs::copy(&src, &to).ok()?;
        }
        Some(format!("images/{}{suffix}", encode(&to.file_name()?.to_string_lossy())))
    })
}

/// How many bytes of local files the text links to (outside `work` they would be copied).
pub fn linked_bytes(text: &str, base: Option<&Path>) -> u64 {
    let mut total = 0u64;
    let _ = rewrite(text, &mut |dest, _| {
        if !is_remote(dest) {
            if let Some(p) = resolve(dest, base) {
                total += std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
            }
        }
        None
    });
    total
}

/// What the work folder of a package holds, in bytes.
pub fn work_bytes(p: &Path) -> u64 {
    fn walk(d: &Path) -> u64 {
        std::fs::read_dir(d)
            .map(|rd| {
                rd.flatten()
                    .map(|e| match e.metadata() {
                        Ok(m) if m.is_dir() => walk(&e.path()),
                        Ok(m) => m.len(),
                        Err(_) => 0,
                    })
                    .sum()
            })
            .unwrap_or(0)
    }
    walk(&work_dir(p))
}

// ---------------------------------------------------------------- recovery copies

/// More than this and a recovery copy keeps only the text.
const RECOVERY_FILES_MAX: u64 = 64 * 1024 * 1024;
const NOTE: &str = "glyphra-recovery ";

fn recovery_keys() -> &'static std::sync::Mutex<std::collections::HashMap<String, PathBuf>> {
    static M: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, PathBuf>>> = std::sync::OnceLock::new();
    M.get_or_init(Default::default)
}

pub fn family_of(name: &str) -> gp::Family {
    match name {
        "spreadsheet" => gp::Family::Spreadsheet,
        "presentation" => gp::Family::Presentation,
        _ => gp::Family::Document,
    }
}

/// True when the file is a hidden recovery copy: `.name.mdd`, `.name.mds`, `.name.mdp`.
fn is_recovery_name(p: &Path) -> bool {
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    name.starts_with('.') && gp::format_of(p).map(|f| !f.template).unwrap_or(false)
}

fn note_of(p: &Path) -> Option<serde_json::Value> {
    let c = gp::comment_of(p)?;
    serde_json::from_str(c.strip_prefix(NOTE)?).ok()
}

/// Writes (or refreshes) the recovery copy of the document `key`: a hidden package next to the
/// document, `.<name>.mdd`; a document that has no file yet gets `.Untitled Document 01.mdd`
/// (also `Spreadsheet`/`.mds`, `Presentation`/`.mdp`) in `documents`.
pub fn recovery_save(key: &str, doc: &Path, name: &str, text: &str, family: gp::Family, documents: &Path) -> Result<PathBuf, String> {
    recovery_save_with(key, doc, name, text, family, documents, false)
}

/// The same; `pristine` says the text is what the document started with (nothing to recover).
pub fn recovery_save_with(
    key: &str,
    doc: &Path,
    name: &str,
    text: &str,
    family: gp::Family,
    documents: &Path,
    pristine: bool,
) -> Result<PathBuf, String> {
    let known = recovery_keys().lock().ok().and_then(|m| m.get(key).cloned());
    let target = match known {
        Some(t) => t,
        None => {
            let t = if doc.is_file() {
                gp::recovery_for(doc, family)
            } else {
                std::fs::create_dir_all(documents).map_err(|e| e.to_string())?;
                // the copy carries the name of its document (`.Untitled Document 07.mdd`); another
                // number only when that name is taken
                let same = doc
                    .file_name()
                    .filter(|_| is_package_ext(doc))
                    .map(|n| documents.join(format!(".{}", n.to_string_lossy())))
                    .filter(|p| !p.exists());
                match same {
                    Some(p) => p,
                    None => gp::recovery_new(documents, family, |p| p.exists()).ok_or("too many unsaved documents")?,
                }
            };
            if let Ok(mut m) = recovery_keys().lock() {
                m.insert(key.to_string(), t.clone());
            }
            t
        }
    };
    let note = format!(
        "{NOTE}{}",
        serde_json::json!({"pid": std::process::id(), "path": doc.to_string_lossy(), "name": name, "family": format!("{family:?}").to_lowercase(), "pristine": pristine})
    );
    let base = doc_dir(doc);
    let files = linked_bytes(text, base.as_deref()) + if is_package_ext(doc) { work_bytes(doc) } else { 0 } <= RECOVERY_FILES_MAX;
    save_with(&target, text, Some(doc), Some(&note), files)?;
    Ok(target)
}

/// Removes the recovery copy of the document `key` (it was saved, or closed on purpose).
pub fn recovery_remove(key: &str) {
    let t = recovery_keys().lock().ok().and_then(|mut m| m.remove(key));
    if let Some(t) = t {
        let _ = std::fs::remove_file(&t);
        let _ = std::fs::remove_dir_all(work_dir(&t));
    }
}

fn record(p: &Path) -> Option<serde_json::Value> {
    if !is_recovery_name(p) || !gp::is_zip_file(p) {
        return None;
    }
    let n = note_of(p)?;
    let pid = n["pid"].as_u64().unwrap_or(0) as u32;
    let mine = recovery_keys().lock().map(|m| m.values().any(|v| v == p)).unwrap_or(false);
    if mine || (pid != 0 && pid == std::process::id()) || n["pristine"].as_bool().unwrap_or(false) {
        return None;
    }
    let text = gp::read_text(p).ok()?.text;
    let saved = std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let path = n["path"].as_str().filter(|s| !s.is_empty()).map(String::from);
    Some(serde_json::json!({
        "key": p.to_string_lossy(), "path": path, "name": n["name"], "saved": saved, "chars": text.chars().count(),
        "pid": pid,
    }))
}

/// The recovery copies that no running editor owns, in these folders.
pub fn recovery_list(dirs: &[PathBuf], alive: &dyn Fn(u32) -> bool) -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if !seen.insert(p.clone()) {
                continue;
            }
            if let Some(r) = record(&p) {
                if !alive(r["pid"].as_u64().unwrap_or(0) as u32) {
                    out.push(r);
                }
            }
        }
    }
    out.sort_by_key(|r| std::cmp::Reverse(r["saved"].as_u64().unwrap_or(0)));
    out
}

/// The recovery copy of a document that exists, when one was left by an editor that is gone and
/// it is newer than the document.
pub fn recovery_of(doc: &Path, alive: &dyn Fn(u32) -> bool) -> Option<serde_json::Value> {
    let newer = |r: &Path| {
        let m = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
        match (m(r), m(doc)) {
            (Some(a), Some(b)) => a > b,
            (Some(_), None) => true,
            _ => false,
        }
    };
    gp::Family::ALL
        .iter()
        .map(|f| gp::recovery_for(doc, *f))
        .filter(|r| newer(r))
        // a copy that says what the file says holds nothing to recover
        .filter(|r| match (read_text_any(r), read_text_any(doc)) {
            (Some(a), Some(b)) => a != b,
            _ => true,
        })
        .filter_map(|r| record(&r))
        .find(|r| !alive(r["pid"].as_u64().unwrap_or(0) as u32))
}

/// The text of a recovery copy, its files unpacked and linked by absolute path (saving copies
/// them into the document).
pub fn recovery_get(key: &str, into: Option<&Path>) -> Result<serde_json::Value, String> {
    let p = PathBuf::from(key);
    let r = record(&p).or_else(|| {
        // a copy that this very process wrote is not offered, but may be read back
        is_recovery_name(&p).then(|| serde_json::json!({"key": key, "path": note_of(&p).map(|n| n["path"].clone()), "name": note_of(&p).map(|n| n["name"].clone())}))
    });
    let Some(r) = r else { return Err("no such recovery copy".into()) };
    let stage = work_root().join(format!("recover-{}-{}", std::process::id(), fnv(key)));
    let _ = std::fs::remove_dir_all(&stage);
    let opened = gp::unpack(&p, &stage).map_err(|e| e.to_string())?;
    // into a document that is open: its files come back into its own folder and the text keeps
    // its relative links; a document without a place gets links to the unpacked files
    let home = into.and_then(doc_dir).filter(|d| d.is_dir());
    let text = match home {
        Some(dir) => {
            for folder in gp::FOLDERS_IN_PACKAGE {
                copy_tree(&stage.join(folder), &dir.join(folder));
            }
            opened.text.clone()
        }
        None => instantiate_text(&opened.text, &stage),
    };
    Ok(serde_json::json!({"key": key, "path": r["path"], "name": r["name"], "text": text, "saved": r["saved"]}))
}

fn copy_tree(from: &Path, to: &Path) {
    let Ok(rd) = std::fs::read_dir(from) else { return };
    for e in rd.flatten() {
        let (src, dst) = (e.path(), to.join(e.file_name()));
        if src.is_dir() {
            copy_tree(&src, &dst);
        } else if std::fs::create_dir_all(to).is_ok() {
            let _ = std::fs::copy(&src, &dst);
        }
    }
}

/// This program is closing a document: its recovery copies (in `dirs`) go when the document has
/// no unsaved changes (`clean`) or the copy says the text is what it started with. A copy with
/// changes stays, to be offered the next time.
pub fn recovery_forget(doc: &Path, name: &str, dirs: &[PathBuf], clean: bool) {
    let me = std::process::id() as u64;
    let doc = doc.to_string_lossy();
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            if !is_recovery_name(&p) || !gp::is_zip_file(&p) {
                continue;
            }
            let Some(n) = note_of(&p) else { continue };
            if n["pid"].as_u64() != Some(me) || !(n["path"].as_str() == Some(doc.as_ref()) || n["name"].as_str() == Some(name)) {
                continue;
            }
            if clean || n["pristine"].as_bool().unwrap_or(false) {
                let _ = std::fs::remove_file(&p);
                let _ = std::fs::remove_dir_all(work_dir(&p));
            }
        }
    }
}

/// Deletes a recovery copy of an editor that is gone.
pub fn recovery_discard(key: &str) {
    let p = PathBuf::from(key);
    if is_recovery_name(&p) && note_of(&p).is_some() {
        let _ = std::fs::remove_file(&p);
    }
}

fn is_remote(dest: &str) -> bool {
    let d = dest.trim();
    d.is_empty()
        || d.starts_with('#')
        || d.starts_with("//")
        || d.contains("://")
        || ["data:", "mailto:", "tel:", "javascript:", "about:", "blob:"].iter().any(|s| d.to_ascii_lowercase().starts_with(s))
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8(out).unwrap_or_else(|_| s.to_string())
}

fn encode(s: &str) -> String {
    s.replace('%', "%25").replace(' ', "%20").replace('(', "%28").replace(')', "%29")
}

/// What a link in the text stands for.
#[derive(Clone, Copy, PartialEq)]
enum Use {
    /// `![..](x)`, `<img src>`
    Embedded,
    /// `[..](x)`
    Link,
}

fn folder_for(use_: Use, name: &str) -> &'static str {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match use_ {
        Use::Embedded if MEDIA_EXT.contains(&ext.as_str()) => "media",
        Use::Embedded => "picture",
        Use::Link => "other",
    }
}

/// Finds the file a link points to: relative to `base`, or absolute, or `~/`.
fn resolve(dest: &str, base: Option<&Path>) -> Option<PathBuf> {
    let clean = decode(dest.split(['#', '?']).next().unwrap_or(""));
    if clean.is_empty() {
        return None;
    }
    let p = if let Some(rest) = clean.strip_prefix("~/") {
        util::home_dir()?.join(rest)
    } else {
        let p = PathBuf::from(&clean);
        if p.is_absolute() {
            p
        } else {
            base?.join(p)
        }
    };
    let m = std::fs::metadata(&p).ok()?;
    (m.is_file() && m.len() <= MAX_FILE).then_some(p)
}

/// Copies `src` into `work/<folder>/…` and returns the link to it, relative to the work folder.
fn bring_in(src: &Path, folder: &str, base: Option<&Path>, work: &Path) -> Option<String> {
    let canon = std::fs::canonicalize(src).ok()?;
    if let Ok(w) = std::fs::canonicalize(work) {
        if let Ok(rel) = canon.strip_prefix(&w) {
            return Some(rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/"));
        }
    }
    // a file that came from another package keeps its place in the folder
    let kept =
        base.and_then(|b| std::fs::canonicalize(b).ok()).and_then(|b| canon.strip_prefix(b).ok().map(Path::to_path_buf)).filter(|rel| {
            rel.components().count() >= 2
                && matches!(rel.components().next().and_then(|c| c.as_os_str().to_str()), Some("picture" | "media" | "other"))
        });
    let same = |a: &Path, b: &Path| {
        let (Ok(ma), Ok(mb)) = (std::fs::metadata(a), std::fs::metadata(b)) else { return false };
        ma.len() == mb.len() && (ma.len() > 1024 * 1024 || std::fs::read(a).ok() == std::fs::read(b).ok())
    };
    let (rel_dir, name): (PathBuf, String) = match &kept {
        Some(rel) => (
            rel.parent().map(Path::to_path_buf).unwrap_or_default(),
            rel.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        ),
        None => (PathBuf::from(folder), src.file_name()?.to_string_lossy().into_owned()),
    };
    let dir = work.join(&rel_dir);
    std::fs::create_dir_all(&dir).ok()?;
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) => (s.to_string(), format!(".{e}")),
        None => (name.clone(), String::new()),
    };
    let mut target = dir.join(&name);
    let mut n = 2;
    while target.exists() && !same(&target, src) {
        target = dir.join(format!("{stem}-{n}{ext}"));
        n += 1;
    }
    if !target.exists() {
        std::fs::copy(src, &target).ok()?;
    }
    let leaf = target.file_name()?.to_string_lossy().into_owned();
    let parts: Vec<String> = rel_dir.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    Some(if parts.is_empty() { leaf } else { format!("{}/{leaf}", parts.join("/")) })
}

/// Changes every link to a local file outside `work` into a link to a copy inside it.
fn localize(text: &str, base: Option<&Path>, work: &Path) -> Option<String> {
    rewrite(text, &mut |dest, use_| {
        if is_remote(dest) {
            return None;
        }
        let suffix = dest.find(['#', '?']).map(|i| &dest[i..]).unwrap_or("");
        let src = resolve(dest, base).or_else(|| resolve(dest, Some(work)))?;
        let folder = folder_for(use_, &src.to_string_lossy());
        let rel = bring_in(&src, folder, base, work)?;
        let new = format!("{}{suffix}", encode(&rel));
        (new != dest).then_some(new)
    })
}

/// A new document made from a template package: unpacks it into `stage` and makes the links to
/// its files absolute, so the new document shows them before it is saved (saving copies them in).
pub fn instantiate_text(text: &str, stage: &Path) -> String {
    rewrite(text, &mut |dest, _| {
        if is_remote(dest) || PathBuf::from(decode(dest)).is_absolute() {
            return None;
        }
        let (head, suffix) = dest.split_at(dest.find(['#', '?']).unwrap_or(dest.len()));
        let rel = decode(head);
        let first = rel.split('/').next().unwrap_or("");
        if !matches!(first, "picture" | "media" | "other") {
            return None;
        }
        let abs = stage.join(&rel);
        abs.is_file().then(|| format!("{}{suffix}", encode(&abs.to_string_lossy().replace('\\', "/"))))
    })
    .unwrap_or_else(|| text.to_string())
}

/// Calls `f` for the destination of every link and picture outside code, and puts back what it
/// returns. `None` when nothing changed.
fn rewrite(text: &str, f: &mut dyn FnMut(&str, Use) -> Option<String>) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut changed = false;
    let mut fence: Option<(char, usize)> = None;
    for line in text.split_inclusive('\n') {
        let t = line.trim_start();
        let marker = t.chars().next().filter(|c| *c == '`' || *c == '~');
        if let Some(m) = marker {
            let n = t.chars().take_while(|c| *c == m).count();
            if n >= 3 {
                match fence {
                    None => {
                        fence = Some((m, n));
                        out.push_str(line);
                        continue;
                    }
                    Some((fm, fnn)) if fm == m && n >= fnn && t[n..].trim().is_empty() => {
                        fence = None;
                        out.push_str(line);
                        continue;
                    }
                    _ => {}
                }
            }
        }
        if fence.is_some() {
            out.push_str(line);
            continue;
        }
        let new = rewrite_line(line, f);
        if new != line {
            changed = true;
        }
        out.push_str(&new);
    }
    changed.then_some(out)
}

fn rewrite_line(line: &str, f: &mut dyn FnMut(&str, Use) -> Option<String>) -> String {
    let b: Vec<char> = line.chars().collect();
    // inline code is left alone
    let mut code = vec![false; b.len()];
    let mut i = 0;
    while i < b.len() {
        if b[i] == '`' {
            let n = b[i..].iter().take_while(|c| **c == '`').count();
            let mut j = i + n;
            let mut found = None;
            while j < b.len() {
                if b[j] == '`' {
                    let m = b[j..].iter().take_while(|c| **c == '`').count();
                    if m == n {
                        found = Some(j + m);
                        break;
                    }
                    j += m;
                } else {
                    j += 1;
                }
            }
            if let Some(end) = found {
                for c in &mut code[i..end] {
                    *c = true;
                }
                i = end;
                continue;
            }
            i += n;
        } else {
            i += 1;
        }
    }
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < b.len() {
        // [text](destination "title")  and  ![alt](destination)
        if !code[i] && b[i] == ']' && b.get(i + 1) == Some(&'(') {
            let mut depth = 0i32;
            let mut open = None;
            let mut k = i;
            while k > 0 {
                k -= 1;
                match b[k] {
                    ']' => depth += 1,
                    '[' if depth == 0 => {
                        open = Some(k);
                        break;
                    }
                    '[' => depth -= 1,
                    _ => {}
                }
            }
            if let Some(o) = open {
                let image = o > 0 && b[o - 1] == '!';
                let mut s = i + 2;
                while s < b.len() && b[s] == ' ' {
                    s += 1;
                }
                let angle = b.get(s) == Some(&'<');
                let ds = if angle { s + 1 } else { s };
                let mut e = ds;
                let mut paren = 0;
                while e < b.len() {
                    let c = b[e];
                    if angle {
                        if c == '>' {
                            break;
                        }
                    } else if c == '(' {
                        paren += 1;
                    } else if c == ')' {
                        if paren == 0 {
                            break;
                        }
                        paren -= 1;
                    } else if c.is_whitespace() {
                        break;
                    }
                    e += 1;
                }
                let dest: String = b[ds..e].iter().collect();
                out.extend(b[i..ds].iter());
                match f(&dest, if image { Use::Embedded } else { Use::Link }) {
                    Some(new) => out.push_str(&new),
                    None => out.push_str(&dest),
                }
                i = e;
                continue;
            }
        }
        // <img src="x">, <video src="x">, <source src="x">, <audio src="x">
        if !code[i] && b[i] == '<' {
            let tag: String = b[i + 1..].iter().take_while(|c| c.is_ascii_alphabetic()).collect::<String>().to_ascii_lowercase();
            if matches!(tag.as_str(), "img" | "video" | "audio" | "source") {
                let end = b[i..].iter().position(|c| *c == '>').map(|p| i + p).unwrap_or(b.len());
                let seg: String = b[i..end].iter().collect();
                let lower = seg.to_ascii_lowercase();
                if let Some(p) = lower.find("src=") {
                    let rest = &seg[p + 4..];
                    if let Some(q) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') {
                        if let Some(close) = rest[1..].find(q) {
                            let dest = &rest[1..1 + close];
                            if let Some(new) = f(dest, Use::Embedded) {
                                out.push_str(&seg[..p + 4]);
                                out.push(q);
                                out.push_str(&new);
                                out.push_str(&rest[1 + close..]);
                                i = end;
                                continue;
                            }
                        }
                    }
                }
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rewrites_links_outside_code_only() {
        let text = "# T\n\n![a](/x/one.png) and [doc](two.pdf \"t\") `![c](/x/code.png)`\n\n```\n![d](/x/fenced.png)\n```\n<img src=\"/x/three.png\" width=\"4\">\n[web](https://e.com/a.png) ![u](#x)\n";
        let mut seen = Vec::new();
        let r = rewrite(text, &mut |d, u| {
            seen.push((d.to_string(), u == Use::Embedded));
            Some(format!("NEW/{}", d.rsplit('/').next().unwrap_or("")))
        })
        .unwrap();
        let dests: Vec<&str> = seen.iter().map(|(d, _)| d.as_str()).collect();
        assert_eq!(dests, ["/x/one.png", "two.pdf", "/x/three.png", "https://e.com/a.png", "#x"]);
        assert!(r.contains("![a](NEW/one.png)") && r.contains("[doc](NEW/two.pdf \"t\")"), "{r}");
        assert!(r.contains("`![c](/x/code.png)`") && r.contains("![d](/x/fenced.png)"), "{r}");
        assert!(r.contains("<img src=\"NEW/three.png\" width=\"4\">"), "{r}");
    }

    #[test]
    fn save_copies_outside_files_into_the_package() {
        crate::util::test_config_dir();
        let t = std::env::temp_dir().join(format!("glyphra-pkg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(t.join("src")).unwrap();
        std::fs::write(t.join("src/pic one.png"), [1u8, 2, 3]).unwrap();
        std::fs::write(t.join("src/clip.mp4"), [4u8; 9]).unwrap();
        std::fs::write(t.join("src/data.csv"), "a\n").unwrap();
        let doc = t.join("src/Old.md");
        let target = t.join("New.mdd");
        let text = format!("![p]({}/src/pic%20one.png)\n![v](clip.mp4)\n[d](data.csv#top)\n![w](https://e.com/x.png)\n", t.display());
        let changed = save(&target, &text, Some(&doc)).unwrap().unwrap();
        assert!(changed.contains("![p](picture/pic%20one.png)"), "{changed}");
        assert!(changed.contains("![v](media/clip.mp4)"), "{changed}");
        assert!(changed.contains("[d](other/data.csv#top)"), "{changed}");
        assert!(changed.contains("https://e.com/x.png"));
        let back = open(&target, true).unwrap();
        assert_eq!(back, changed);
        let w = work_dir(&target);
        assert_eq!(std::fs::read(w.join("picture/pic one.png")).unwrap(), vec![1, 2, 3]);
        assert_eq!(std::fs::read(w.join("media/clip.mp4")).unwrap().len(), 9);
        // saving again changes nothing
        assert!(save(&target, &back, Some(&target)).unwrap().is_none());
        // a copy of it brings its files along
        let copy = t.join("Copy.mdd");
        assert!(save(&copy, &back, Some(&target)).unwrap().is_none());
        assert!(work_dir(&copy).join("picture/pic one.png").is_file());
        assert!(gp::read_text(&copy).unwrap().text.contains("picture/pic%20one.png"));
        let _ = std::fs::remove_dir_all(&t);
        let _ = std::fs::remove_dir_all(work_dir(&target));
        let _ = std::fs::remove_dir_all(work_dir(&copy));
    }

    #[test]
    fn template_files_are_shown_before_the_document_is_saved() {
        crate::util::test_config_dir();
        let stage = std::env::temp_dir().join("glyphra-stage-test");
        let _ = std::fs::remove_dir_all(&stage);
        std::fs::create_dir_all(stage.join("picture")).unwrap();
        std::fs::write(stage.join("picture/logo.png"), [1u8]).unwrap();
        let t = instantiate_text("![l](picture/logo.png) ![m](picture/none.png)", &stage);
        // the file that is there gets its full path (with / on every system); the missing one stays
        assert!(t.contains("![l](") && t.contains("/picture/logo.png)") && !t.contains("![l](picture/"), "{t}");
        assert!(t.contains("![m](picture/none.png)"));
        let _ = std::fs::remove_dir_all(&stage);
    }

    #[test]
    fn closing_removes_the_copies_that_hold_nothing() {
        crate::util::test_config_dir();
        let t = std::env::temp_dir().join(format!("glyphra-forget-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let docs = t.join("Glyphra");
        std::fs::create_dir_all(&t).unwrap();
        let (a, b, c) =
            (docs.join("Untitled Document 01.mdd"), docs.join("Untitled Document 02.mdd"), docs.join("Untitled Document 03.mdd"));
        for (k, p, pristine) in [("f1", &a, true), ("f2", &b, false), ("f3", &c, false)] {
            let name = p.file_name().unwrap().to_string_lossy().into_owned();
            recovery_save_with(k, p, &name, "# x\n", gp::Family::Document, &docs, pristine).unwrap();
        }
        let dirs = [docs.clone()];
        // nothing was changed in the first, something in the second, the third was saved
        recovery_forget(&a, "Untitled Document 01.mdd", &dirs, false);
        recovery_forget(&b, "Untitled Document 02.mdd", &dirs, false);
        recovery_forget(&c, "Untitled Document 03.mdd", &dirs, true);
        assert!(!docs.join(".Untitled Document 01.mdd").exists());
        assert!(docs.join(".Untitled Document 02.mdd").exists(), "unsaved changes stay");
        assert!(!docs.join(".Untitled Document 03.mdd").exists());
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn recovery_copies() {
        crate::util::test_config_dir();
        let t = std::env::temp_dir().join(format!("glyphra-rec-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        let docs = t.join("Glyphra");
        std::fs::create_dir_all(&t).unwrap();
        // a new document: .Untitled Document 01.mdd, then 02 for the next one
        let a = recovery_save("k1", &docs.join("Document 1.md"), "Document 1.md", "# one\n", gp::Family::Document, &docs).unwrap();
        let b = recovery_save("k2", &docs.join("Document 2.md"), "Document 2.md", "# two\n", gp::Family::Document, &docs).unwrap();
        let c = recovery_save("k3", &docs.join("Sheet.md"), "Sheet.md", "# s\n", gp::Family::Spreadsheet, &docs).unwrap();
        let d = recovery_save("k4", &docs.join("Deck.md"), "Deck.md", "# d\n", gp::Family::Presentation, &docs).unwrap();
        assert_eq!(a.file_name().unwrap(), ".Untitled Document 01.mdd");
        assert_eq!(b.file_name().unwrap(), ".Untitled Document 02.mdd");
        assert_eq!(c.file_name().unwrap(), ".Untitled Spreadsheet 01.mds");
        assert_eq!(d.file_name().unwrap(), ".Untitled Presentation 01.mdp");
        // refreshing keeps the name
        assert_eq!(
            recovery_save("k1", &docs.join("Document 1.md"), "Document 1.md", "# one more\n", gp::Family::Document, &docs).unwrap(),
            a
        );
        // a document that exists: .<name>.mdd next to it
        let plain = t.join("Plan.md");
        std::fs::write(&plain, "x").unwrap();
        let e = recovery_save("k5", &plain, "Plan.md", "# plan\n", gp::Family::Document, &docs).unwrap();
        assert_eq!(e, t.join(".Plan.mdd"));
        // this process owns them: nothing to offer
        assert!(recovery_list(&[docs.clone(), t.clone()], &|_| false).is_empty());
        // a copy of an editor that is gone is offered, read back and discarded
        let old = docs.join(".Untitled Document 07.mdd");
        let none = t.join("none");
        let note = format!("{NOTE}{}", serde_json::json!({"pid": 4000000, "path": "/x/Lost.md", "name": "Lost.md"}));
        gp::pack_with(&none, "Lost.md", "# lost\n", &old, Some(&note)).unwrap();
        let l = recovery_list(std::slice::from_ref(&docs), &|_| false);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0]["path"], "/x/Lost.md");
        assert!(recovery_list(std::slice::from_ref(&docs), &|_| true).is_empty(), "a running editor keeps its copy");
        let got = recovery_get(&old.to_string_lossy(), None).unwrap();
        assert_eq!(got["text"], "# lost\n");
        recovery_discard(&old.to_string_lossy());
        assert!(!old.exists());
        // a file that is not a recovery copy is never read or deleted
        assert!(recovery_get(&plain.to_string_lossy(), None).is_err());
        recovery_discard(&plain.to_string_lossy());
        assert!(plain.exists());
        // saving removes the copy
        recovery_remove("k1");
        assert!(!a.exists());
        for p in [&b, &c, &d, &e] {
            recovery_remove(&p.to_string_lossy());
        }
        for k in ["k2", "k3", "k4", "k5"] {
            recovery_remove(k);
        }
        let _ = std::fs::remove_dir_all(&t);
    }
}
