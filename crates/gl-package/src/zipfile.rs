//! Reading and writing the zip packages.

use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// The folders of a package besides the Markdown file.
pub const FOLDERS: [&str; 3] = ["picture", "media", "other"];

/// A package never unpacks to more than this (a guard against zip bombs).
const MAX_TOTAL: u64 = 4 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 20_000;
/// The Markdown text itself is read into memory.
const MAX_TEXT: u64 = 64 * 1024 * 1024;

/// The Markdown of a package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opened {
    /// The name of the Markdown file in the package.
    pub md_name: String,
    pub text: String,
}

fn bad(msg: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.into())
}

fn zerr(e: zip::result::ZipError) -> io::Error {
    match e {
        zip::result::ZipError::Io(e) => e,
        other => bad(other.to_string()),
    }
}

/// True when the file starts like a zip file (the new formats) rather than being plain text
/// (the old `.mdd` and `.mds` files).
pub fn is_zip_file(path: &Path) -> bool {
    let mut head = [0u8; 4];
    let Ok(mut f) = File::open(path) else { return false };
    f.read_exact(&mut head).is_ok() && (head == *b"PK\x03\x04" || head == *b"PK\x05\x06")
}

fn text_of(bytes: Vec<u8>) -> String {
    let text = String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
    text.strip_prefix('\u{feff}').map(str::to_string).unwrap_or(text)
}

/// The name of the Markdown entry: a `.md` in the root of the package (the one that carries the
/// name of the package when there are several).
fn markdown_entry(zip: &mut ZipArchive<File>, wanted: &str) -> io::Result<String> {
    let mut found: Vec<String> = Vec::new();
    for i in 0..zip.len() {
        let f = zip.by_index(i).map_err(zerr)?;
        if f.is_dir() {
            continue;
        }
        let name = f.name().to_string();
        if !name.contains('/') && !name.contains('\\') && name.to_ascii_lowercase().ends_with(".md") {
            found.push(name);
        }
    }
    found.sort();
    if let Some(n) = found.iter().find(|n| n.eq_ignore_ascii_case(wanted)) {
        return Ok(n.clone());
    }
    found.into_iter().next().ok_or_else(|| bad("this file contains no Markdown file"))
}

/// Reads the Markdown of a package without unpacking it.
pub fn read_text(package: &Path) -> io::Result<Opened> {
    let mut zip = ZipArchive::new(File::open(package)?).map_err(zerr)?;
    let name = markdown_entry(&mut zip, &crate::markdown_name(package))?;
    let f = zip.by_name(&name).map_err(zerr)?;
    if f.size() > MAX_TEXT {
        return Err(bad("the Markdown file is too large"));
    }
    let mut bytes = Vec::new();
    f.take(MAX_TEXT).read_to_end(&mut bytes)?;
    Ok(Opened { md_name: name, text: text_of(bytes) })
}

/// The folder and file parts of an entry name, when it may be unpacked: only below
/// `picture/`, `media/` and `other/`, never outside the folder.
fn safe_relative(name: &str) -> Option<PathBuf> {
    if name.contains('\\') || name.starts_with('/') || name.contains(':') {
        return None;
    }
    let mut out = PathBuf::new();
    let mut first = true;
    for part in name.split('/').filter(|p| !p.is_empty()) {
        if part == ".." || part == "." || part.contains('\0') {
            return None;
        }
        if first && !FOLDERS.contains(&part) {
            return None;
        }
        first = false;
        out.push(part);
    }
    if out.components().count() < 2 { None } else { Some(out) }
}

/// Unpacks a package into `dir` (which should be empty): the Markdown file in the root, the
/// pictures, media and linked files in their folders. Anything else in the zip is ignored.
pub fn unpack(package: &Path, dir: &Path) -> io::Result<Opened> {
    let mut zip = ZipArchive::new(File::open(package)?).map_err(zerr)?;
    if zip.len() > MAX_ENTRIES {
        return Err(bad("this file has too many parts"));
    }
    let md = markdown_entry(&mut zip, &crate::markdown_name(package))?;
    std::fs::create_dir_all(dir)?;
    let mut total = 0u64;
    let mut text = String::new();
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).map_err(zerr)?;
        if f.is_dir() {
            continue;
        }
        let name = f.name().to_string();
        if name == md {
            if f.size() > MAX_TEXT {
                return Err(bad("the Markdown file is too large"));
            }
            let mut bytes = Vec::new();
            (&mut f).take(MAX_TEXT).read_to_end(&mut bytes)?;
            text = text_of(bytes);
            std::fs::write(dir.join(&md), text.as_bytes())?;
            continue;
        }
        let Some(rel) = safe_relative(&name) else { continue };
        total = total.saturating_add(f.size());
        if total > MAX_TOTAL {
            return Err(bad("this file is too large to open"));
        }
        let target = dir.join(&rel);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = File::create(&target)?;
        io::copy(&mut (&mut f).take(MAX_TOTAL), &mut out)?;
    }
    Ok(Opened { md_name: md, text })
}

/// Files that are compressed already are stored as they are.
fn stored(name: &str) -> bool {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    matches!(
        ext.as_str(),
        "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "avif"
            | "heic"
            | "mp3"
            | "m4a"
            | "aac"
            | "ogg"
            | "opus"
            | "flac"
            | "mp4"
            | "m4v"
            | "mov"
            | "webm"
            | "mkv"
            | "zip"
            | "gz"
            | "mdp"
            | "mtp"
            | "mdd"
            | "mtd"
            | "mdt"
            | "mtt"
            | "mds"
            | "mts"
            | "pdf"
            | "docx"
            | "xlsx"
            | "pptx"
    )
}

fn collect(root: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) -> io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.filter_map(Result::ok).collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let Ok(kind) = e.file_type() else { continue };
        let path = e.path();
        if kind.is_dir() {
            collect(root, &path, out)?;
        } else if kind.is_file()
            && let Ok(rel) = path.strip_prefix(root)
        {
            let name: Vec<String> = rel.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
            out.push((name.join("/"), path));
        }
    }
    Ok(())
}

/// Writes a package: the Markdown `text` as `md_name`, and everything in the folders
/// `picture/`, `media/` and `other/` of `dir`. The file appears all at once (it is written next
/// to `dest` first), so a failure leaves the old file as it was.
pub fn pack(dir: &Path, md_name: &str, text: &str, dest: &Path) -> io::Result<()> {
    pack_with(dir, md_name, text, dest, None)
}

/// The note stored in the zip of a package (see [`pack_with`]).
pub fn comment_of(package: &Path) -> Option<String> {
    let zip = ZipArchive::new(File::open(package).ok()?).ok()?;
    let c = String::from_utf8_lossy(zip.comment()).into_owned();
    (!c.is_empty()).then_some(c)
}

/// Like [`pack`], with a short note in the zip (the templates that come with the app carry one).
/// Moves the new file over the old one. Windows may say "access denied" for a moment while a virus
/// scanner or the indexer still has the new file open: wait and try again.
fn rename_with_retry(from: &Path, to: &Path) -> io::Result<()> {
    let mut tries = 0u64;
    loop {
        match std::fs::rename(from, to) {
            Err(e) if tries < 10 && e.kind() == io::ErrorKind::PermissionDenied => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(30 * tries));
            }
            r => return r,
        }
    }
}

pub fn pack_with(dir: &Path, md_name: &str, text: &str, dest: &Path, comment: Option<&str>) -> io::Result<()> {
    let parent = dest.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent)?;
    let leaf = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "package".into());
    let tmp = parent.join(format!(".{leaf}.{}.tmp", std::process::id()));
    let written = (|| -> io::Result<()> {
        let mut zip = ZipWriter::new(File::create(&tmp)?);
        let deflate = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let store = SimpleFileOptions::default().compression_method(CompressionMethod::Stored).large_file(true);
        zip.start_file(md_name, deflate).map_err(zerr)?;
        zip.write_all(text.as_bytes())?;
        let mut files = Vec::new();
        for folder in FOLDERS {
            let d = dir.join(folder);
            if d.is_dir() {
                collect(dir, &d, &mut files)?;
            }
        }
        for (name, path) in files {
            zip.start_file(&name, if stored(&name) { store } else { deflate.large_file(true) }).map_err(zerr)?;
            io::copy(&mut File::open(&path)?, &mut zip)?;
        }
        if let Some(c) = comment {
            zip.set_comment(c);
        }
        zip.finish().map_err(zerr)?.sync_all()?;
        Ok(())
    })();
    match written.and_then(|()| rename_with_retry(&tmp, dest)) {
        Ok(()) => Ok(()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}
