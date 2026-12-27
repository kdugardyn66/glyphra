//! Small helpers: paths/URIs, UTF-16 columns, PATH lookup, browser launching.
#![allow(dead_code)]

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => {{
        eprintln!("[mdcraft] {}", format!($($arg)*));
    }};
}

/// 128 bits of randomness without extra crates (RandomState is seeded from the OS).
pub fn random_token() -> String {
    let mut out = String::new();
    for i in 0..2u64 {
        let mut h = RandomState::new().build_hasher();
        h.write_u64(i ^ std::process::id() as u64);
        h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
        out.push_str(&format!("{:016x}", h.finish()));
    }
    out
}

pub fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")).map(PathBuf::from)
}

static CONFIG_DIR: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Keeps the editor's settings, recent files and recovery copies in this folder (Glyphra puts
/// them inside its own settings folder). Call once, before the first editor starts.
pub fn set_config_dir(dir: PathBuf) {
    let _ = CONFIG_DIR.set(dir);
}

/// For tests: one settings folder for the whole test program. (A test that changes the folder
/// while another one runs would move the work folders of that one away.)
#[cfg(test)]
pub fn test_config_dir() {
    set_config_dir(std::env::temp_dir().join(format!("glyphra-test-config-{}", std::process::id())));
}

static TEMPLATE_DIRS: std::sync::RwLock<Option<(PathBuf, PathBuf)>> = std::sync::RwLock::new(None);

/// Where templates are kept: the user's own folder and the folder for everyone on this computer
/// (both per language). Glyphra sets them at start and when the language changes.
pub fn set_template_dirs(user: PathBuf, system: PathBuf) {
    if let Ok(mut d) = TEMPLATE_DIRS.write() {
        *d = Some((user, system));
    }
}

static TEMPLATES_CHANGED: std::sync::OnceLock<fn()> = std::sync::OnceLock::new();

/// What to do after a file was saved in the shared templates folder (the app reads its standard
/// templates again).
pub fn on_shared_templates_changed(f: fn()) {
    let _ = TEMPLATES_CHANGED.set(f);
}

/// A file was saved in the shared templates folder: every user may change it, and the list of
/// standard templates is read again.
pub fn shared_template_saved(p: &Path) {
    #[cfg(not(unix))]
    let _ = p;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o666));
        let shared = template_dirs().1;
        for d in shared.ancestors().take(3).chain(p.parent()) {
            let _ = std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o777));
        }
    }
    if let Some(f) = TEMPLATES_CHANGED.get() {
        f();
    }
}

/// The user's template folder and the one for all users.
pub fn template_dirs() -> (PathBuf, PathBuf) {
    if let Some(d) = TEMPLATE_DIRS.read().ok().and_then(|d| d.clone()) {
        return d;
    }
    (config_dir().join("templates"), config_dir().join("templates-system"))
}

/// Per-user cache directory for this tool.
pub fn cache_dir() -> PathBuf {
    let base = if cfg!(target_os = "macos") {
        home_dir().map(|h| h.join("Library").join("Caches"))
    } else {
        std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).or_else(|| home_dir().map(|h| h.join(".cache")))
    };
    base.unwrap_or_else(std::env::temp_dir).join("mdcraft")
}

pub fn instances_dir() -> PathBuf {
    cache_dir().join("instances")
}

/// Per-user settings directory: preferences and recent files.
pub fn config_dir() -> PathBuf {
    if let Some(d) = CONFIG_DIR.get() {
        return d.clone();
    }
    if let Some(d) = std::env::var_os("MDCRAFT_CONFIG_DIR") {
        return PathBuf::from(d);
    }
    let base = if cfg!(target_os = "macos") {
        home_dir().map(|h| h.join("Library").join("Application Support"))
    } else if cfg!(windows) {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| home_dir().map(|h| h.join(".config")))
    };
    base.unwrap_or_else(std::env::temp_dir).join("mdcraft")
}

static SHARED_DOCUMENTS_DIR: std::sync::RwLock<Option<PathBuf>> = std::sync::RwLock::new(None);

/// The folder for documents shared with the other users of this computer.
pub fn set_shared_documents_dir(dir: PathBuf) {
    if let Ok(mut d) = SHARED_DOCUMENTS_DIR.write() {
        *d = Some(dir);
    }
}

pub fn shared_documents_dir() -> Option<PathBuf> {
    SHARED_DOCUMENTS_DIR.read().ok().and_then(|d| d.clone())
}

static DOCUMENTS_DIR: std::sync::RwLock<Option<PathBuf>> = std::sync::RwLock::new(None);

type DateFormatter = Box<dyn Fn() -> Vec<String> + Send + Sync>;
static DATE_FORMATTER: std::sync::RwLock<Option<DateFormatter>> = std::sync::RwLock::new(None);

/// The host's way to write the current date and time (Insert › Date & time), by the region chosen in its
/// settings: the list of texts to choose from, the first being the usual one.
pub fn set_date_formatter(f: impl Fn() -> Vec<String> + Send + Sync + 'static) {
    if let Ok(mut d) = DATE_FORMATTER.write() {
        *d = Some(Box::new(f));
    }
}

/// The date and time texts of the host, or none when it has no region settings.
pub fn date_formats() -> Vec<String> {
    DATE_FORMATTER.read().ok().and_then(|g| g.as_ref().map(|f| f())).unwrap_or_default()
}

/// The folder for new documents and their hidden recovery copies, when the program that hosts the
/// editor has its own (Glyphra: the `Glyphra` folder inside Documents).
pub fn set_documents_dir(dir: PathBuf) {
    if let Ok(mut d) = DOCUMENTS_DIR.write() {
        *d = Some(dir);
    }
}

/// Where new documents are saved by default: the folder the host set, else ~/Documents when it
/// exists, else home.
pub fn documents_dir() -> PathBuf {
    if let Some(d) = DOCUMENTS_DIR.read().ok().and_then(|d| d.clone()) {
        return d;
    }
    let home = home_dir().unwrap_or_else(std::env::temp_dir);
    let docs = home.join("Documents");
    if docs.is_dir() {
        docs
    } else {
        home
    }
}

fn hex_val(c: u8) -> Option<u8> {
    match c {
        b'0'..=b'9' => Some(c - b'0'),
        b'a'..=b'f' => Some(c - b'a' + 10),
        b'A'..=b'F' => Some(c - b'A' + 10),
        _ => None,
    }
}

pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let (Some(h), Some(l)) = (hex_val(b[i + 1]), hex_val(b[i + 2])) {
                out.push(h * 16 + l);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

pub fn percent_encode_path(s: &str) -> String {
    let mut out = String::new();
    for &c in s.as_bytes() {
        let keep = c.is_ascii_alphanumeric() || b"/-_.~:".contains(&c);
        if keep {
            out.push(c as char);
        } else {
            out.push_str(&format!("%{:02X}", c));
        }
    }
    out
}

/// `file:///Users/x/a%20b.puml` -> `/Users/x/a b.puml`.
pub fn uri_to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.split(['?', '#']).next().unwrap_or(rest);
    let decoded = percent_decode(rest);
    Some(PathBuf::from(decoded))
}

pub fn path_to_uri(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    if s.starts_with('/') {
        format!("file://{}", percent_encode_path(&s))
    } else {
        format!("file:///{}", percent_encode_path(&s))
    }
}

/// Normalises a path for use as a map key (absolute, canonical when possible).
pub fn norm_path(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| {
        let abs =
            if p.is_absolute() { p.to_path_buf() } else { std::env::current_dir().map(|d| d.join(p)).unwrap_or_else(|_| p.to_path_buf()) };
        // a file that is not there yet gets the same name as it will have once it is (links such
        // as /var -> /private/var on macOS, short names on Windows): the folder is resolved
        match (abs.parent().and_then(|d| std::fs::canonicalize(d).ok()), abs.file_name()) {
            (Some(dir), Some(name)) => dir.join(name),
            _ => abs,
        }
    })
}

/// Byte offset in `line` for a UTF-16 column (LSP default position encoding).
pub fn utf16_to_byte(line: &str, col16: usize) -> usize {
    let mut n = 0;
    for (i, ch) in line.char_indices() {
        if n >= col16 {
            return i;
        }
        n += ch.len_utf16();
    }
    line.len()
}

pub fn byte_to_utf16(line: &str, byte: usize) -> usize {
    line[..byte.min(line.len())].chars().map(|c| c.len_utf16()).sum()
}

/// Looks a program up on PATH.
/// Like [`which`], but asks the user's login shell, which has the PATH of a terminal (Homebrew, pyenv, …) that a
/// program started from the Dock or Finder lacks. Unix only.
/// The PATH of the user's login shell (what a terminal has), found once. Unix only.
pub fn login_path() -> Option<std::ffi::OsString> {
    static PATH: std::sync::OnceLock<Option<std::ffi::OsString>> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        if cfg!(windows) {
            return None;
        }
        let shell = std::env::var("SHELL").ok().filter(|s| Path::new(s).is_file()).unwrap_or_else(|| "/bin/zsh".into());
        let out = std::process::Command::new(shell)
            .arg("-l")
            .arg("-c")
            .arg("printf %s \"$PATH\"")
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        let p = String::from_utf8_lossy(&out.stdout).lines().last()?.trim().to_string();
        (!p.is_empty()).then(|| p.into())
    })
    .clone()
}

pub fn login_which(name: &str) -> Option<PathBuf> {
    if let Some(p) = which(name) {
        return Some(p);
    }
    if cfg!(windows) || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.') {
        return None;
    }
    let shell = std::env::var("SHELL").ok().filter(|s| Path::new(s).is_file()).unwrap_or_else(|| "/bin/zsh".into());
    let out = std::process::Command::new(shell)
        .arg("-l")
        .arg("-c")
        .arg(format!("command -v {name}"))
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    let line = String::from_utf8_lossy(&out.stdout).lines().last()?.trim().to_string();
    let p = PathBuf::from(line);
    (p.is_absolute() && p.is_file()).then_some(p)
}

pub fn which(name: &str) -> Option<PathBuf> {
    let p = Path::new(name);
    if p.is_absolute() || name.contains('/') {
        return if p.is_file() { Some(p.to_path_buf()) } else { None };
    }
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let cand = dir.join(name);
        if cand.is_file() {
            return Some(cand);
        }
    }
    None
}

/// Finds a Chromium-based browser (Chromium, Chrome, Brave, Edge). Used for the
/// default chromeless preview window.
pub fn find_chromium() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("MDCRAFT_CHROME").map(PathBuf::from).filter(|p| p.is_file()) {
        return Some(p);
    }
    let mut cands: Vec<PathBuf> = Vec::new();
    if cfg!(target_os = "macos") {
        for app in ["Chromium", "Google Chrome", "Brave Browser", "Microsoft Edge", "Google Chrome Canary"] {
            let rel = format!("{app}.app/Contents/MacOS/{app}");
            cands.push(PathBuf::from("/Applications").join(&rel));
            if let Some(h) = home_dir() {
                cands.push(h.join("Applications").join(&rel));
            }
        }
    }
    if let Some(p) = cands.into_iter().find(|p| p.is_file()) {
        return Some(p);
    }
    ["chromium", "chromium-browser", "google-chrome", "google-chrome-stable", "brave-browser", "microsoft-edge", "chrome"]
        .iter()
        .find_map(|n| which(n))
}

fn spawn_detached(argv: &[String]) -> std::io::Result<()> {
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        unsafe {
            cmd.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // DETACHED_PROCESS | CREATE_NO_WINDOW
        cmd.creation_flags(0x0000_0008 | 0x0800_0000);
    }
    cmd.spawn().map(|_| ())
}

/// Opens `url` in a browser. `browser` may be empty (Chromium in app mode when
/// installed, else the system default), `"default"` (system default), a command
/// line (`"firefox"`, `"chromium --app={url}"`) or an argv array.
pub fn open_url(url: &str, browser: &[String]) {
    let mut argv: Vec<String> = if browser.is_empty() {
        match find_chromium() {
            Some(c) => vec![c.to_string_lossy().to_string(), "--app={url}".into()],
            None => Vec::new(),
        }
    } else if browser.len() == 1 && browser[0].trim().eq_ignore_ascii_case("default") {
        Vec::new()
    } else if browser.len() == 1 {
        shell_split(&browser[0])
    } else {
        browser.to_vec()
    };
    let result = if argv.is_empty() {
        let argv: Vec<String> = if cfg!(target_os = "macos") {
            vec!["open".into(), url.into()]
        } else if cfg!(windows) {
            vec!["cmd".into(), "/c".into(), "start".into(), "".into(), url.into()]
        } else {
            vec!["xdg-open".into(), url.into()]
        };
        spawn_detached(&argv)
    } else {
        if !argv.iter().any(|a| a.contains("{url}")) {
            // macOS app names: "Safari", "Google Chrome" -> open -a <app> <url>
            if cfg!(target_os = "macos") && argv.len() == 1 && which(&argv[0]).is_none() {
                argv = vec!["open".into(), "-a".into(), argv[0].clone()];
            }
            argv.push(url.to_string());
        }
        let argv: Vec<String> = argv.iter().map(|a| a.replace("{url}", url)).collect();
        spawn_detached(&argv)
    };
    if let Err(e) = result {
        crate::log!("could not open browser: {e}");
    }
}

/// Minimal shell-like splitting with "double" and 'single' quotes.
pub fn shell_split(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote: Option<char> = None;
    let mut has = false;
    for c in s.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => cur.push(c),
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                has = true;
            }
            None if c.is_whitespace() => {
                if has || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    has = false;
                }
            }
            None => cur.push(c),
        }
    }
    if has || !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub fn html_unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&#160;", " ")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
}

/// JSON with comments (`//`, `/* */`) and trailing commas → plain JSON (Zed's settings files).
pub fn jsonc_to_json(text: &str) -> String {
    let c: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let mut in_str = false;
    while i < c.len() {
        let ch = c[i];
        if in_str {
            out.push(ch);
            if ch == '\\' && i + 1 < c.len() {
                out.push(c[i + 1]);
                i += 2;
                continue;
            }
            if ch == '"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        match ch {
            '"' => {
                in_str = true;
                out.push(ch);
                i += 1;
            }
            '/' if c.get(i + 1) == Some(&'/') => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
            }
            '/' if c.get(i + 1) == Some(&'*') => {
                i += 2;
                while i + 1 < c.len() && !(c[i] == '*' && c[i + 1] == '/') {
                    i += 1;
                }
                i += 2;
            }
            ',' => {
                // drop a trailing comma before } or ]
                let mut j = i + 1;
                loop {
                    while j < c.len() && c[j].is_whitespace() {
                        j += 1;
                    }
                    if c.get(j) == Some(&'/') && c.get(j + 1) == Some(&'/') {
                        while j < c.len() && c[j] != '\n' {
                            j += 1;
                        }
                        continue;
                    }
                    if c.get(j) == Some(&'/') && c.get(j + 1) == Some(&'*') {
                        j += 2;
                        while j + 1 < c.len() && !(c[j] == '*' && c[j + 1] == '/') {
                            j += 1;
                        }
                        j += 2;
                        continue;
                    }
                    break;
                }
                if !matches!(c.get(j), Some('}') | Some(']')) {
                    out.push(',');
                }
                i += 1;
            }
            _ => {
                out.push(ch);
                i += 1;
            }
        }
    }
    out
}

/// Turns `diagram name.puml` + extension into a file name that doesn't contain separators.
pub fn sanitize_file_name(name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if "/\\:*?\"<>|\0".contains(c) || c.is_control() { '_' } else { c }).collect();
    let cleaned = cleaned.trim().trim_start_matches('.').to_string();
    if cleaned.is_empty() {
        "diagram".into()
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jsonc() {
        let t = "{\n  // comment\n  \"a\": \"x // not a comment\", /* c */\n  \"b\": [1, 2,],\n  \"c\": {\"d\": true, // x\n },\n}";
        let v: serde_json::Value = serde_json::from_str(&jsonc_to_json(t)).unwrap();
        assert_eq!(v["a"], "x // not a comment");
        assert_eq!(v["b"][1], 2);
        assert_eq!(v["c"]["d"], true);
    }
    #[test]
    fn uri_roundtrip() {
        let p = PathBuf::from("/tmp/a b/c#d.puml");
        let u = path_to_uri(&p);
        assert_eq!(u, "file:///tmp/a%20b/c%23d.puml");
        assert_eq!(uri_to_path(&u).unwrap(), p);
    }
    #[test]
    fn split() {
        assert_eq!(shell_split("chromium --app={url}"), vec!["chromium", "--app={url}"]);
        assert_eq!(shell_split("\"Google Chrome\" x"), vec!["Google Chrome", "x"]);
    }
    #[test]
    fn utf16() {
        let l = "a😀b";
        assert_eq!(utf16_to_byte(l, 3), 5);
        assert_eq!(byte_to_utf16(l, 5), 3);
    }
}

const B64: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub fn base64(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = ((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32;
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(B64[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

pub fn base64_decode(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0;
    for c in s.bytes() {
        if c == b'=' || c.is_ascii_whitespace() {
            continue;
        }
        let v = B64.iter().position(|&x| x == c)? as u32;
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod b64_tests {
    #[test]
    fn roundtrip() {
        for s in ["", "a", "ab", "abc", "abcd", "héllo wörld"] {
            let e = super::base64(s.as_bytes());
            assert_eq!(super::base64_decode(&e).unwrap(), s.as_bytes(), "{e}");
        }
        assert_eq!(super::base64(b"ab"), "YWI=");
    }
}
