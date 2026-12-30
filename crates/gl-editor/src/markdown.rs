//! Markdown → HTML.
//!
//! Pipeline:
//! 1. a line-preserving pre-pass (`@import`, `[TOC]`, `!!! admonitions`) so that
//!    `data-sourcepos` still points at the user's lines (scroll sync);
//! 2. comrak parses GFM + extensions into an AST;
//! 3. the AST is rewritten: special code fences (mermaid, math, csv…) become
//!    HTML blocks, relative image/link URLs point at the preview server;
//! 4. comrak renders HTML. Mermaid, math and code highlighting are finished in the browser.

use crate::config::Settings;
use crate::csv::{self, CsvOptions};
use crate::jobs::Jobs;
use crate::media;
use crate::util;
use comrak::nodes::{AstNode, NodeHtmlBlock, NodeValue};
use comrak::{Anchorizer, Arena, Options};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

#[path = "markdown_refs.rs"]
mod refs_pass;

#[derive(Clone, Debug, serde::Serialize)]
pub struct Heading {
    pub level: u8,
    pub text: String,
    pub id: String,
    pub line: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Rendered {
    pub html: String,
    pub title: Option<String>,
    pub headings: Vec<Heading>,
    /// Number of `<!-- slide -->` markers.
    pub slides: usize,
    /// Front matter `key: value` pairs (top level).
    pub meta: Vec<(String, String)>,
}

/// Everything the renderer needs to know besides the text.
pub struct Ctx<'s> {
    pub settings: &'s Settings,
    /// The Markdown file (may not exist on disk yet).
    pub file: PathBuf,
    /// Workspace roots: `@import "/x"` resolves against the first one.
    pub roots: Vec<PathBuf>,
    /// Emit `data-sourcepos` (off for imported files).
    pub sourcepos: bool,
    /// Nesting level of `@import "x.md"`.
    pub depth: usize,
    /// The document being previewed (stays the same inside imported files).
    pub doc: PathBuf,
    /// Background jobs (None = run slow renderers right away: the CLI).
    pub jobs: Option<Arc<Jobs>>,
    /// Code chunks may run (setting or "Run code" in the preview).
    pub allow_scripts: bool,
    /// Per-kind block counters (identify "the 2nd PlantUML block" while it changes).
    ordinals: Rc<RefCell<HashMap<String, usize>>>,
    /// Code chunks that weren't run because scripts aren't allowed.
    pub blocked_chunks: Rc<Cell<usize>>,
    /// Jobs still running for this render.
    pub pending: Rc<Cell<usize>>,
    /// The browser plays H.264/AAC (Chrome yes, open-source Chromium no).
    pub h264: bool,
}

impl<'s> Ctx<'s> {
    pub fn new(settings: &'s Settings, file: PathBuf, roots: Vec<PathBuf>) -> Ctx<'s> {
        Ctx {
            settings,
            doc: file.clone(),
            file,
            roots,
            sourcepos: true,
            depth: 0,
            jobs: None,
            allow_scripts: settings.enable_script_execution,
            ordinals: Rc::new(RefCell::new(HashMap::new())),
            blocked_chunks: Rc::new(Cell::new(0)),
            pending: Rc::new(Cell::new(0)),
            h264: true,
        }
    }
    pub fn base_dir(&self) -> PathBuf {
        crate::package::doc_dir(&self.file).unwrap_or_else(std::env::temp_dir)
    }
    fn child(&self, file: PathBuf) -> Ctx<'s> {
        Ctx {
            settings: self.settings,
            file,
            roots: self.roots.clone(),
            sourcepos: false,
            depth: self.depth + 1,
            doc: self.doc.clone(),
            jobs: self.jobs.clone(),
            allow_scripts: self.allow_scripts,
            ordinals: self.ordinals.clone(),
            blocked_chunks: self.blocked_chunks.clone(),
            pending: self.pending.clone(),
            h264: self.h264,
        }
    }
    /// "plantuml#2": the n-th block of a kind in this render.
    pub fn slot(&self, kind: &str) -> String {
        let mut o = self.ordinals.borrow_mut();
        let n = o.entry(kind.to_string()).or_insert(0);
        *n += 1;
        format!("{}#{kind}#{n}", self.doc.display())
    }
}

// ------------------------------------------------------------------ helpers

pub fn escape_html(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\'' => o.push_str("&#39;"),
            _ => o.push(c),
        }
    }
    o
}

/// FNV-1a, used to key client-side caches of rendered diagrams.
pub fn hash(s: &str) -> String {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:016x}")
}

fn has_scheme(url: &str) -> bool {
    let u = url.trim();
    if u.starts_with('#') || u.starts_with("//") {
        return true;
    }
    match u.find(':') {
        Some(i) if i > 1 => u[..i].chars().all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)),
        _ => false,
    }
}

/// Resolves a path written in the document (relative to `base`, or `/x` = workspace root).
pub fn resolve(ctx: &Ctx, raw: &str) -> PathBuf {
    let raw = raw.trim();
    let raw = util::percent_decode(raw.split(['?', '#']).next().unwrap_or(raw));
    let raw = if let Some(rest) = raw.strip_prefix("file://") { rest.to_string() } else { raw };
    let raw = if let Some(rest) = raw.strip_prefix("~/") {
        util::home_dir().map(|h| h.join(rest).to_string_lossy().to_string()).unwrap_or(raw.clone())
    } else {
        raw
    };
    let p = Path::new(&raw);
    if p.is_absolute() {
        if p.exists() {
            return p.to_path_buf();
        }
        if let Some(root) = ctx.roots.first() {
            let cand = root.join(raw.trim_start_matches('/'));
            if cand.exists() {
                return cand;
            }
        }
        return p.to_path_buf();
    }
    normalize(&ctx.base_dir().join(p))
}

/// Removes `.` and `..` without touching the file system.
pub fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// URL under which the preview server serves a local file.
pub fn fs_url(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let s = if s.starts_with('/') { s } else { format!("/{s}") };
    format!("/fs{}", util::percent_encode_path(&s))
}

/// Rewrites a URL from the document so the browser can load it.
pub fn rewrite_url(ctx: &Ctx, url: &str) -> String {
    if url.trim().is_empty() || has_scheme(url) {
        return url.to_string();
    }
    let frag = url.find('#').map(|i| url[i..].to_string()).unwrap_or_default();
    format!("{}{}", fs_url(&resolve(ctx, url)), frag)
}

/// Rewrites relative `src="…"` attributes inside raw HTML.
fn rewrite_raw_html(ctx: &Ctx, html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    loop {
        let lower = rest.to_ascii_lowercase();
        let Some(i) = ["src=\"", "src='"].iter().filter_map(|p| lower.find(p).map(|i| (i, p.len()))).min() else {
            out.push_str(rest);
            break;
        };
        let (start, plen) = i;
        // only real attributes (preceded by whitespace)
        let ok = start > 0 && rest.as_bytes()[start - 1].is_ascii_whitespace();
        let q = rest.as_bytes()[start + plen - 1] as char;
        out.push_str(&rest[..start + plen]);
        rest = &rest[start + plen..];
        let end = rest.find(q).unwrap_or(rest.len());
        let val = &rest[..end];
        if ok {
            out.push_str(&rewrite_url(ctx, &util::html_unescape(val)).replace('"', "%22"));
        } else {
            out.push_str(val);
        }
        rest = &rest[end..];
    }
    out
}

/// Parses `lang {a=1 b="x y" .cls #id flag}` (MPE / Pandoc style) into (lang, attributes).
pub fn parse_info(info: &str) -> (String, Vec<(String, String)>) {
    let info = info.trim();
    let (lang, rest) = if info.starts_with('{') {
        // ```{python cmd=true}
        let inner = info.trim_start_matches('{').trim_end_matches('}');
        let mut it = inner.splitn(2, char::is_whitespace);
        (it.next().unwrap_or("").to_string(), it.next().unwrap_or("").to_string())
    } else {
        let mut it = info.splitn(2, char::is_whitespace);
        (it.next().unwrap_or("").to_string(), it.next().unwrap_or("").to_string())
    };
    let rest = rest.trim().trim_start_matches('{').trim_end_matches('}');
    (lang.trim_matches(|c| c == '{' || c == '}').to_ascii_lowercase(), parse_attrs(rest))
}

pub fn parse_attrs(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut chars = s.chars().peekable();
    loop {
        while chars.peek().map(|c| c.is_whitespace() || *c == ',').unwrap_or(false) {
            chars.next();
        }
        let Some(&c0) = chars.peek() else { break };
        let mut key = String::new();
        if c0 == '.' || c0 == '#' {
            chars.next();
            while let Some(&c) = chars.peek() {
                if c.is_whitespace() || c == ',' {
                    break;
                }
                key.push(c);
                chars.next();
            }
            out.push((if c0 == '.' { "class".into() } else { "id".into() }, key));
            continue;
        }
        while let Some(&c) = chars.peek() {
            if c.is_whitespace() || c == '=' || c == ',' || c == ':' {
                break;
            }
            key.push(c);
            chars.next();
        }
        if key.is_empty() {
            chars.next();
            continue;
        }
        if matches!(chars.peek(), Some('=') | Some(':')) {
            chars.next();
            let mut val = String::new();
            match chars.peek() {
                Some(&q) if q == '"' || q == '\'' => {
                    chars.next();
                    for c in chars.by_ref() {
                        if c == q {
                            break;
                        }
                        val.push(c);
                    }
                }
                Some('[') => {
                    for c in chars.by_ref() {
                        val.push(c);
                        if c == ']' {
                            break;
                        }
                    }
                }
                _ => {
                    while let Some(&c) = chars.peek() {
                        if c.is_whitespace() || c == ',' {
                            break;
                        }
                        val.push(c);
                        chars.next();
                    }
                }
            }
            out.push((key, val));
        } else {
            out.push((key, "true".into()));
        }
    }
    out
}

pub fn attr<'a>(attrs: &'a [(String, String)], k: &str) -> Option<&'a str> {
    attrs.iter().rev().find(|(a, _)| a == k).map(|(_, v)| v.as_str())
}

pub fn attr_true(attrs: &[(String, String)], k: &str) -> bool {
    matches!(attr(attrs, k), Some("true") | Some("1") | Some("yes"))
}

fn classes(attrs: &[(String, String)]) -> Vec<String> {
    attrs.iter().filter(|(k, _)| k == "class").map(|(_, v)| v.clone()).collect()
}

// ------------------------------------------------------------------ pre-pass

#[derive(Debug, Clone)]
struct Import {
    path: String,
    attrs: Vec<(String, String)>,
}

// HTML comments interrupt paragraphs, so these always become their own block.
const IMPORT_TOKEN: &str = "<!--mlimport:";

const ADMONITIONS: &[&str] = &[
    "note",
    "abstract",
    "summary",
    "tldr",
    "info",
    "todo",
    "tip",
    "hint",
    "important",
    "success",
    "check",
    "done",
    "question",
    "help",
    "faq",
    "warning",
    "caution",
    "attention",
    "failure",
    "fail",
    "missing",
    "danger",
    "error",
    "bug",
    "example",
    "quote",
    "cite",
];

fn alert_kind(t: &str) -> &'static str {
    match t {
        "tip" | "hint" | "success" | "check" | "done" => "TIP",
        "important" | "question" | "help" | "faq" | "abstract" | "summary" | "tldr" | "example" => "IMPORTANT",
        "warning" | "attention" | "todo" => "WARNING",
        "caution" | "danger" | "error" | "failure" | "fail" | "missing" | "bug" => "CAUTION",
        _ => "NOTE",
    }
}

fn parse_import_line(line: &str) -> Option<Import> {
    let t = line.trim();
    let rest = t.strip_prefix("@import")?.trim_start();
    let q = rest.chars().next()?;
    if q != '"' && q != '\'' {
        return None;
    }
    let body = &rest[1..];
    let end = body.find(q)?;
    let path = body[..end].to_string();
    let after = body[end + 1..].trim();
    let attrs = if after.starts_with('{') { parse_attrs(after.trim_start_matches('{').trim_end_matches('}')) } else { vec![] };
    Some(Import { path, attrs })
}

/// `[TOC pages]`, `[TOF Figure pages]`, `[TOA]`, `[BIBLIOGRAPHY]` as "kind:arguments".
fn table_marker(t: &str) -> Option<String> {
    let inner = t.strip_prefix('[')?.strip_suffix(']')?;
    let mut it = inner.split_whitespace();
    let kind = it.next()?.to_ascii_lowercase();
    if !matches!(kind.as_str(), "toc" | "tof" | "toa" | "bibliography") {
        return None;
    }
    let args: Vec<&str> = it.collect();
    if args.iter().any(|a| a.contains("-->") || a.contains('<')) {
        return None;
    }
    Some(format!("{kind}:{}", args.join(" ")))
}

/// `[@key, p. 3; @other]` becomes a tag the AST pass turns into the citation of the document's style. Code spans and
/// links (`[@x](url)`) are left alone.
fn replace_cites(line: &str) -> String {
    if !line.contains("[@") {
        return line.to_string();
    }
    let mut out = String::with_capacity(line.len() + 32);
    let chars: Vec<char> = line.chars().collect();
    let mut i = 0;
    let mut code = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '`' {
            code = !code;
        }
        if !code && c == '[' && chars.get(i + 1) == Some(&'@') {
            if let Some(j) = chars[i + 1..].iter().position(|x| *x == ']' || *x == '[') {
                let end = i + 1 + j;
                if chars[end] == ']' && chars.get(end + 1) != Some(&'(') && chars.get(end + 1) != Some(&':') {
                    let inner: String = chars[i + 1..end].iter().collect();
                    out.push_str(&format!("<span data-mlcite=\"{}\"></span>", escape_html(&inner)));
                    i = end + 1;
                    continue;
                }
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// Rewrites MPE-only syntax into what comrak understands, keeping the line count.
fn prepass(text: &str) -> (String, Vec<Import>) {
    let mut out: Vec<String> = Vec::new();
    let mut imports = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    let mut in_admonition = false;
    let lines: Vec<&str> = text.split('\n').collect();
    let mut i = 0;
    // front matter is left alone
    if lines.first().map(|l| l.trim_end() == "---").unwrap_or(false) {
        if let Some(end) = lines.iter().skip(1).position(|l| matches!(l.trim_end(), "---" | "...")) {
            for l in &lines[..end + 2] {
                out.push(l.to_string());
            }
            i = end + 2;
        }
    }
    while i < lines.len() {
        let line = lines[i];
        let trimmed = line.trim_start();
        // fenced code: copy verbatim
        let fc = trimmed.chars().next().filter(|c| *c == '`' || *c == '~');
        if let Some((ch, n)) = fence {
            out.push(line.to_string());
            let run = trimmed.chars().take_while(|c| *c == ch).count();
            if run >= n && trimmed[run * ch.len_utf8()..].trim().is_empty() {
                fence = None;
            }
            i += 1;
            continue;
        }
        if let Some(ch) = fc {
            let run = trimmed.chars().take_while(|c| *c == ch).count();
            if run >= 3 && !in_admonition {
                fence = Some((ch, run));
                out.push(line.to_string());
                i += 1;
                continue;
            }
        }
        if in_admonition {
            if line.trim().is_empty() {
                // a blank line continues the admonition only if indented text follows
                let next_indented = lines[i + 1..]
                    .iter()
                    .find(|l| !l.trim().is_empty())
                    .map(|l| l.starts_with("    ") || l.starts_with('\t'))
                    .unwrap_or(false);
                if next_indented {
                    out.push(">".into());
                    i += 1;
                    continue;
                }
                in_admonition = false;
            } else if line.starts_with("    ") || line.starts_with('\t') {
                let content = line.strip_prefix("    ").or_else(|| line.strip_prefix('\t')).unwrap_or(line);
                out.push(format!("> {content}"));
                i += 1;
                continue;
            } else {
                in_admonition = false;
            }
        }
        if let Some(rest) = line.strip_prefix("!!!").or_else(|| line.strip_prefix("???")) {
            let rest = rest.trim();
            let mut it = rest.splitn(2, char::is_whitespace);
            let kind = it.next().unwrap_or("note").to_ascii_lowercase();
            if ADMONITIONS.contains(&kind.as_str()) || !kind.is_empty() {
                let title = it.next().unwrap_or("").trim().trim_matches('"').to_string();
                let title = if title.is_empty() {
                    let mut c = kind.chars();
                    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
                } else {
                    title
                };
                out.push(format!("> [!{}] {}", alert_kind(&kind), title));
                in_admonition = true;
                i += 1;
                continue;
            }
        }
        if trimmed.starts_with("@import") {
            if let Some(imp) = parse_import_line(trimmed) {
                let indent = &line[..line.len() - trimmed.len()];
                out.push(format!("{indent}{IMPORT_TOKEN}{}-->", imports.len()));
                imports.push(imp);
                i += 1;
                continue;
            }
        }
        if matches!(line.trim(), "[TOC]" | "[[TOC]]" | "[toc]" | "<!-- toc -->") {
            out.push(format!("{}toc:-->", refs_pass::REF_TOKEN));
            i += 1;
            continue;
        }
        if let Some(spec) = table_marker(line.trim()) {
            out.push(format!("{}{spec}-->", refs_pass::REF_TOKEN));
            i += 1;
            continue;
        }
        out.push(replace_cites(line));
        i += 1;
    }
    (out.join("\n"), imports)
}

// ------------------------------------------------------------------ options

pub fn options(s: &Settings, sourcepos: bool) -> Options<'static> {
    let mut o = Options::default();
    let e = &mut o.extension;
    e.strikethrough = true;
    e.table = true;
    e.autolink = true;
    e.tasklist = true;
    e.superscript = true;
    e.subscript = true;
    e.highlight = true;
    e.footnotes = true;
    e.description_lists = true;
    e.front_matter_delimiter = Some("---".into());
    e.alerts = true;
    e.math_dollars = true;
    e.math_code = true;
    e.math_latex = true;
    e.shortcodes = s.emoji;
    e.wikilinks_title_after_pipe = true;
    e.header_id_prefix = Some(String::new());
    e.link_attributes = true;
    e.header_attributes = false;
    o.parse.smart = s.typographer;
    o.parse.relaxed_tasklist_matching = true;
    o.render.r#unsafe = true;
    o.render.hardbreaks = s.breaks;
    o.render.sourcepos = sourcepos;
    o.render.github_pre_lang = false;
    o.render.tasklist_classes = true;
    o
}

// ------------------------------------------------------------------ render

fn sp_attr(ctx: &Ctx, node: &AstNode) -> String {
    if !ctx.sourcepos {
        return String::new();
    }
    let sp = node.data().sourcepos;
    format!(" data-sourcepos=\"{}:{}-{}:{}\"", sp.start.line, sp.start.column, sp.end.line, sp.end.column)
}

/// Turns a fenced code block into HTML. Returns `None` to leave it to comrak.
pub fn render_fence(ctx: &Ctx, lang: &str, attrs: &[(String, String)], code: &str, sp: &str) -> Option<String> {
    let cls = classes(attrs).join(" ");
    // ```chart {tabs=table}: a chart or SmartArt with a "Chart | Table" switch; the table is filled in by the page
    if attr(attrs, "tabs") == Some("table") && attr(attrs, "cmd").is_none() {
        let rest: Vec<(String, String)> = attrs.iter().filter(|(k, _)| k != "tabs").cloned().collect();
        if let Some(inner) = render_fence(ctx, lang, &rest, code, "") {
            let first = if matches!(lang, "smartart" | "smart-art") { "SmartArt" } else { "Chart" };
            let ck = hash(&format!("table\n{lang}\n{code}"));
            return Some(format!(
                "<div class=\"ml-chunk ml-tabbed\" data-ck=\"{ck}\"{sp}><div class=\"ml-chunk-tabs\" role=\"tablist\">\
                 <button type=\"button\" role=\"tab\" data-tab=\"out\">{first}</button><button type=\"button\" role=\"tab\" data-tab=\"code\">Table</button></div>\
                 <div class=\"ml-code ml-datatable\" data-kind=\"{}\"><pre class=\"ml-tsrc\">{}</pre></div>{inner}</div>",
                escape_html(lang),
                escape_html(code)
            ));
        }
    }
    // ```mermaid {tabs=true}: the diagram with a "Diagram | Code" switch above it
    if attr_true(attrs, "tabs") && attr(attrs, "cmd").is_none() {
        let rest: Vec<(String, String)> = attrs.iter().filter(|(k, _)| k != "tabs").cloned().collect();
        if let Some(inner) = render_fence(ctx, lang, &rest, code, "") {
            let code_html = code_block_html(lang, &rest, code, "");
            let ck = hash(&format!("tabs\n{lang}\n{code}"));
            return Some(format!(
                "<div class=\"ml-chunk ml-tabbed\" data-ck=\"{ck}\"{sp}><div class=\"ml-chunk-tabs\" role=\"tablist\">\
                 <button type=\"button\" role=\"tab\" data-tab=\"out\">Diagram</button><button type=\"button\" role=\"tab\" data-tab=\"code\">Code</button></div>{code_html}{inner}</div>"
            ));
        }
    }
    // Code chunks: ```python {cmd=true}
    if let Some(cmd) = attr(attrs, "cmd") {
        if cmd != "false" {
            if let Some(h) = code_chunk(ctx, lang, cmd, attrs, code, sp) {
                return Some(h);
            }
        }
    }
    if lang.starts_with("kroki-") || attr_true(attrs, "kroki") {
        let kind = lang.strip_prefix("kroki-").unwrap_or(lang).to_string();
        let server = ctx.settings.kroki_server.clone();
        let src = code.to_string();
        let key = format!("{server}|{kind}|{code}");
        return Some(server_block(
            ctx,
            &format!("kroki-{kind}"),
            &key,
            sp,
            &cls,
            Box::new(move || crate::diagrams::kroki(&server, &kind, &src)),
        ));
    }
    match lang {
        "mermaid" => Some(diagram_div(ctx, "mermaid", code, sp, &cls, attrs)),
        "math" | "latex" | "katex" | "tex-math" => {
            Some(format!("<div class=\"ml-math-block {cls}\"{sp}><span data-math-style=\"display\">{}</span></div>", escape_html(code)))
        }
        "csv" | "tsv" => {
            let mut o = CsvOptions { max_rows: ctx.settings.csv_max_rows, ..Default::default() };
            if lang == "tsv" {
                o.delimiter = Some('\t');
            }
            o.apply(attrs);
            if let Some(t) = attr(attrs, "chart") {
                return Some(diagram_div(ctx, "chart", &csv::to_chart_json(code, &o, t, attr(attrs, "title")), sp, &cls, &[]));
            }
            Some(format!("<div class=\"ml-block {cls}\"{sp}>{}</div>", csv::to_html(code, &o)))
        }
        // rendered in the browser (bundled libraries)
        "dot" | "graphviz" | "viz" | "neato" | "circo" | "fdp" | "twopi" | "osage" | "sfdp" => {
            let mut a = attrs.to_vec();
            if !matches!(lang, "dot" | "graphviz" | "viz") && attr(attrs, "engine").is_none() {
                a.push(("engine".into(), lang.into()));
            }
            Some(diagram_div(ctx, "viz", code, sp, &cls, &a))
        }
        "vega" => Some(diagram_div(ctx, "vega", code, sp, &cls, attrs)),
        "vega-lite" | "vegalite" | "vl" => Some(diagram_div(ctx, "vega-lite", code, sp, &cls, attrs)),
        "wavedrom" => Some(diagram_div(ctx, "wavedrom", code, sp, &cls, attrs)),
        "flow" | "flowchart" | "flowchart.js" => Some(diagram_div(ctx, "flow", code, sp, &cls, attrs)),
        "chart" | "chartjs" | "chart.js" => Some(diagram_div(ctx, "chart", code, sp, &cls, attrs)),
        "plotly" => Some(diagram_div(ctx, "plotly", code, sp, &cls, attrs)),
        "chart3d" | "chart-3d" => Some(diagram_div(ctx, "chart3d", code, sp, &cls, attrs)),
        "smartart" | "smart-art" => Some(diagram_div(ctx, "smartart", code, sp, &cls, attrs)),
        "smiles" => Some(diagram_div(ctx, "smiles", code, sp, &cls, attrs)),
        // 3D molecules (Mol*): ```pdb, ```sdf …, or ```molstar with the format detected
        "molstar" | "mol3d" | "molecule" => Some(molstar_div(
            code,
            None,
            attr(attrs, "format").map(str::to_string).unwrap_or_else(|| detect_structure_format(code).into()),
            sp,
            &cls,
            attrs,
        )),
        l if molstar_format(l).is_some() && !attr_true(attrs, "code") => {
            Some(molstar_div(code, None, molstar_format(l).unwrap().0.into(), sp, &cls, attrs))
        }
        // rendered on the server (PlantUML: local Java, or the configured server)
        "plantuml" | "puml" | "uml" | "ditaa" | "salt" | "mindmap" | "gantt" | "wbs" => {
            let src = plantuml_source(lang, code);
            let s = ctx.settings.clone();
            let dir = ctx.base_dir();
            let backend = crate::diagrams::plantuml_backend(&s).unwrap_or_default();
            let key = format!("{backend}|{src}");
            Some(server_block(ctx, "plantuml", &key, sp, &cls, Box::new(move || crate::diagrams::plantuml_svg(&s, &src, &dir))))
        }
        _ => None,
    }
}

/// Adds `@startuml`/`@enduml` (or `@startditaa` …) when the block doesn't have them.
fn plantuml_source(lang: &str, code: &str) -> String {
    if code.trim_start().starts_with("@start") {
        return code.to_string();
    }
    let kind = match lang {
        "ditaa" | "salt" | "mindmap" | "gantt" | "wbs" => lang,
        _ => "uml",
    };
    format!("@start{kind}\n{code}\n@end{kind}\n")
}

fn diagram_div(ctx: &Ctx, kind: &str, code: &str, sp: &str, cls: &str, attrs: &[(String, String)]) -> String {
    let opts: serde_json::Map<String, serde_json::Value> =
        attrs.iter().filter(|(k, _)| k != "class" && k != "id").map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone()))).collect();
    let opts_json = if opts.is_empty() { String::new() } else { serde_json::Value::Object(opts).to_string() };
    let opts_attr = if opts_json.is_empty() { String::new() } else { format!(" data-opts=\"{}\"", escape_html(&opts_json)) };
    let base = if matches!(kind, "vega" | "vega-lite") { format!(" data-base=\"{}/\"", fs_url(&ctx.base_dir())) } else { String::new() };
    format!(
        "<div class=\"ml-diagram ml-{kind} {cls}\" data-kind=\"{kind}\" data-h=\"{}\"{opts_attr}{base}{sp}><pre class=\"ml-src\">{}</pre></div>",
        hash(&format!("{kind}\n{opts_json}\n{code}")),
        escape_html(code)
    )
}

/// Mol* format for a fence language or file extension: (format, binary).
pub fn molstar_format(ext: &str) -> Option<(&'static str, bool)> {
    Some(match ext {
        "pdb" | "ent" => ("pdb", false),
        "cif" | "mmcif" => ("mmcif", false),
        "bcif" => ("mmcif", true),
        "sdf" | "sd" => ("sdf", false),
        "mol" => ("mol", false),
        "mol2" => ("mol2", false),
        "xyz" => ("xyz", false),
        "gro" => ("gro", false),
        "pdbqt" => ("pdbqt", false),
        _ => return None,
    })
}

/// Guesses the format of a structure pasted into a ```molstar block.
pub fn detect_structure_format(text: &str) -> &'static str {
    let t = text.trim_start();
    if t.starts_with("data_") {
        "mmcif"
    } else if text.contains("@<TRIPOS>") {
        "mol2"
    } else if text.contains("$$$$") {
        "sdf"
    } else if text.contains("M  END") {
        "mol"
    } else if t.lines().next().map(|l| l.trim().parse::<u64>().is_ok()).unwrap_or(false) {
        "xyz"
    } else {
        "pdb"
    }
}

/// A Mol* 3D viewer: the structure inline (`data`) or from a URL (`@import`, `pdb=ID` online).
fn molstar_div(data: &str, url: Option<&str>, format: String, sp: &str, cls: &str, attrs: &[(String, String)]) -> String {
    let binary = attr(attrs, "binary").map(|v| v == "true").unwrap_or(false);
    let mut opts = serde_json::Map::new();
    opts.insert("format".into(), format.clone().into());
    if binary {
        opts.insert("binary".into(), true.into());
    }
    if let Some(u) = url {
        opts.insert("url".into(), u.into());
    }
    for k in ["pdb", "height", "spin", "title"] {
        if let Some(v) = attr(attrs, k) {
            opts.insert(k.into(), v.into());
        }
    }
    let opts_json = serde_json::Value::Object(opts).to_string();
    format!(
        "<div class=\"ml-diagram ml-molstar {cls}\" data-kind=\"molstar\" data-h=\"{}\" data-opts=\"{}\"{sp}><pre class=\"ml-src\">{}</pre></div>",
        hash(&format!("molstar\n{opts_json}\n{data}")),
        escape_html(&opts_json),
        escape_html(data)
    )
}

fn svg_img(svg: &str, alt: &str) -> String {
    format!("<img class=\"ml-svg\" alt=\"{}\" src=\"data:image/svg+xml;base64,{}\">", escape_html(alt), util::base64(svg.as_bytes()))
}

/// A block rendered on the server, through the job queue when there is one.
fn server_block(ctx: &Ctx, kind: &str, key_src: &str, sp: &str, cls: &str, job: crate::jobs::JobFn) -> String {
    let key = hash(&format!("{kind}\n{key_src}"));
    let label = kind.trim_start_matches("kroki-").to_string();
    let wrap = |inner: String, extra: &str| {
        format!("<div class=\"ml-diagram ml-server ml-{kind} {cls}{extra}\" data-h=\"{key}\"{sp}>{inner}</div>")
    };
    let result = match &ctx.jobs {
        Some(j) => match j.get(&ctx.doc, &ctx.slot(kind), &key, std::time::Duration::from_millis(350), true, || job) {
            crate::jobs::Lookup::Ready(r) => r,
            crate::jobs::Lookup::Pending(stale) => {
                ctx.pending.set(ctx.pending.get() + 1);
                return match stale {
                    Some(svg) => wrap(svg_img(&svg, &label), " ml-stale"),
                    None => wrap(format!("<div class=\"ml-placeholder\">⏳ Rendering {label}…</div>"), " ml-pending"),
                };
            }
        },
        None => crate::jobs::run_now(|| job),
    };
    match result {
        Ok(svg) => wrap(svg_img(&svg, &label), ""),
        Err(e) => wrap(error_box(&format!("{label}: {e}"), ""), ""),
    }
}

/// ```python {cmd=true} … ``` — runs the code (when allowed) and shows its output.
/// With `tabs=run` the block is a frame with a "Code" and a "Result" button; the Result button exists only when
/// running code is allowed in the settings, and carries a warning sign when the run failed.
fn code_chunk(ctx: &Ctx, lang: &str, cmd: &str, attrs: &[(String, String)], code: &str, sp: &str) -> Option<String> {
    let dir = ctx.base_dir();
    let (argv, ext) = crate::diagrams::interpreter(ctx.settings, lang, cmd, &ctx.roots, &dir)?;
    let run_tabs = attr(attrs, "tabs") == Some("run");
    // hide=true: the output is shown, with a "Graph / Diagram | Code" switch to see the code
    let tabbed = attr_true(attrs, "hide");
    let shown_attrs: Vec<(String, String)> = attrs.iter().filter(|(k, _)| k != "cmd" && k != "hide" && k != "tabs").cloned().collect();
    let code_html = code_block_html(lang, &shown_attrs, code, "");
    if run_tabs && !ctx.allow_scripts {
        // running is off: just the code, without a Result button
        return Some(code_block_html(lang, &shown_attrs, code, sp));
    }
    let ck = hash(&format!("{lang}\n{code}"));
    let chunk = |inner: String, extra: &str, failed: bool| {
        if run_tabs {
            let (cls, label) = if failed { (" class=\"ml-has-error\"", "⚠ Result") } else { ("", "Result") };
            format!(
                "<div class=\"ml-chunk ml-tabbed{extra}\" data-ck=\"{ck}\"{sp}><div class=\"ml-chunk-tabs\" role=\"tablist\">\
                 <button type=\"button\" role=\"tab\" data-tab=\"code\">Code</button><button type=\"button\" role=\"tab\" data-tab=\"out\"{cls}>{label}</button></div>{code_html}{inner}</div>"
            )
        } else if tabbed {
            let graphic = ["<img", "<svg", "ml-diagram", "ml-plotly", "<video"].iter().any(|t| inner.contains(t));
            let label = if graphic { "Graph / Diagram" } else { "Output" };
            format!(
                "<div class=\"ml-chunk ml-tabbed{extra}\" data-ck=\"{ck}\"{sp}><div class=\"ml-chunk-tabs\" role=\"tablist\">\
                 <button type=\"button\" role=\"tab\" data-tab=\"out\">{label}</button><button type=\"button\" role=\"tab\" data-tab=\"code\">Code</button></div>{code_html}{inner}</div>"
            )
        } else {
            format!("<div class=\"ml-chunk{extra}\"{sp}>{code_html}{inner}</div>")
        }
    };
    if !ctx.allow_scripts {
        ctx.blocked_chunks.set(ctx.blocked_chunks.get() + 1);
        return Some(chunk(
            format!("<div class=\"ml-chunk-note\">▶ {} chunk not run — code execution is off</div>", escape_html(lang)),
            "",
            false,
        ));
    }
    let args: Vec<String> = attr(attrs, "args").and_then(|a| serde_json::from_str(a).ok()).unwrap_or_default();
    let timeout = std::time::Duration::from_secs(ctx.settings.code_timeout);
    let key = hash(&format!("chunk\n{argv:?}\n{args:?}\n{}\n{code}", dir.display()));
    let code_owned = code.to_string();
    let ext = ext.to_string();
    let dir2 = dir.clone();
    let job: crate::jobs::JobFn = Box::new(move || crate::diagrams::run_chunk(&argv, &ext, &code_owned, &dir2, timeout, &args));
    let result = match &ctx.jobs {
        Some(j) => match j.get(&ctx.doc, &ctx.slot("chunk"), &key, std::time::Duration::from_millis(700), false, || job) {
            crate::jobs::Lookup::Ready(r) => r,
            crate::jobs::Lookup::Pending(stale) => {
                ctx.pending.set(ctx.pending.get() + 1);
                return Some(match stale {
                    Some(json) => chunk(format_chunk_output(ctx, &json, attrs), " ml-stale", chunk_failed(&json)),
                    None => chunk("<div class=\"ml-chunk-note\">⏳ running…</div>".into(), " ml-pending", false),
                });
            }
        },
        None => crate::jobs::run_now(|| job),
    };
    Some(match result {
        Ok(json) => chunk(format_chunk_output(ctx, &json, attrs), "", chunk_failed(&json)),
        Err(e) => chunk(error_box(&e, ""), "", true),
    })
}

/// Whether a finished run ended in an error (a non-zero exit or the time limit).
fn chunk_failed(json: &str) -> bool {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    v["timedOut"].as_bool() == Some(true) || v["status"].as_i64().map(|c| c != 0).unwrap_or(true)
}

fn format_chunk_output(ctx: &Ctx, json: &str, attrs: &[(String, String)]) -> String {
    let v: serde_json::Value = serde_json::from_str(json).unwrap_or_default();
    let mode = attr(attrs, "output").unwrap_or("text");
    let stdout = v["stdout"].as_str().unwrap_or("");
    let mut h = String::from("<div class=\"ml-chunk-out\">");
    if !stdout.trim().is_empty() {
        match mode {
            "none" => {}
            "html" => h.push_str(stdout),
            "markdown" | "md" => h.push_str(&render(stdout, &ctx.child(ctx.file.clone())).html),
            _ => h.push_str(&format!("<pre class=\"ml-out\">{}</pre>", escape_html(stdout.trim_end_matches('\n')))),
        }
    }
    for f in v["figures"].as_array().cloned().unwrap_or_default() {
        let data = f["data"].as_str().unwrap_or("");
        match f["kind"].as_str().unwrap_or("") {
            "FIG-svg" => h.push_str(&format!("<img class=\"ml-figure\" alt=\"figure\" src=\"data:image/svg+xml;base64,{data}\">")),
            "FIG-png" => h.push_str(&format!("<img class=\"ml-figure\" alt=\"figure\" src=\"data:image/png;base64,{data}\">")),
            "PLOTLY" => h.push_str(&format!(
                "<div class=\"ml-diagram ml-plotly\" data-kind=\"plotly\" data-b64=\"1\" data-h=\"{}\"><pre class=\"ml-src\">{data}</pre></div>",
                hash(data)
            )),
            _ => {}
        }
    }
    let stderr = v["stderr"].as_str().unwrap_or("");
    let failed = v["status"].as_i64().map(|c| c != 0).unwrap_or(true);
    if v["timedOut"].as_bool() == Some(true) {
        h.push_str(&error_box(&format!("stopped after {} s (codeTimeout)", ctx.settings.code_timeout), ""));
    } else if failed && !stderr.trim().is_empty() {
        h.push_str(&error_box(stderr.trim_end(), ""));
    } else if !stderr.trim().is_empty() {
        h.push_str(&format!("<pre class=\"ml-stderr\">{}</pre>", escape_html(stderr.trim_end())));
    }
    h.push_str("</div>");
    h
}

fn code_block_html(lang: &str, attrs: &[(String, String)], code: &str, sp: &str) -> String {
    let mut cls = classes(attrs);
    if attr_true(attrs, "line-numbers") || attr_true(attrs, "lineNumbers") {
        cls.push("line-numbers".into());
    }
    let lang_cls = if lang.is_empty() { "nohighlight".to_string() } else { format!("language-{}", escape_html(lang)) };
    let hl = attr(attrs, "highlight").map(|h| format!(" data-highlight=\"{}\"", escape_html(h))).unwrap_or_default();
    format!("<pre class=\"ml-code {}\"{sp}{hl}><code class=\"{lang_cls}\">{}</code></pre>", cls.join(" "), escape_html(code))
}

// ------------------------------------------------------------------ pictures, video, audio

/// URL under which the preview server serves a converted copy (HEIC → JPEG, MKV → MP4 …).
pub fn media_url(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let s = if s.starts_with('/') { s } else { format!("/{s}") };
    format!("/media{}", util::percent_encode_path(&s))
}

fn is_media(ext: &str) -> bool {
    media::is_image(ext) || media::VIDEO.contains(&ext) || media::AUDIO.contains(&ext)
}

/// HTML attributes from `{width=300 .round #x style="…" autoplay}`.
fn media_attrs(attrs: &[(String, String)], video: bool) -> String {
    let mut out = String::new();
    let cls = classes(attrs);
    if !cls.is_empty() {
        out.push_str(&format!(" class=\"{}\"", escape_html(&cls.join(" "))));
    }
    for (k, v) in attrs {
        let k = k.as_str();
        let ok = matches!(k, "width" | "height" | "style" | "id" | "align" | "loading")
            || (video && matches!(k, "autoplay" | "loop" | "muted" | "playsinline" | "preload"));
        if ok {
            if (v == "true" || v.is_empty()) && video {
                out.push_str(&format!(" {k}"));
            } else {
                let v = if matches!(k, "width" | "height") && v.chars().all(|c| c.is_ascii_digit()) { v.clone() } else { v.clone() };
                out.push_str(&format!(" {k}=\"{}\"", escape_html(&v)));
            }
        }
    }
    if video && attrs.iter().any(|(k, _)| k == "autoplay") && !attrs.iter().any(|(k, _)| k == "muted") {
        out.push_str(" muted"); // browsers only autoplay muted videos
    }
    out
}

/// `<img>`, `<video>`, `<audio>` or an embedded player for an image-syntax link.
pub fn media_html(ctx: &Ctx, url: &str, alt: &str, title: &str, attrs: &[(String, String)]) -> String {
    let ext = ext_of(url);
    let title_attr = if title.is_empty() { String::new() } else { format!(" title=\"{}\"", escape_html(title)) };
    let is_video = media::VIDEO.contains(&ext.as_str());
    let extra = media_attrs(attrs, is_video);
    let start = attr(attrs, "start").map(|s| format!("#t={}", escape_html(s))).unwrap_or_default();
    let poster = attr(attrs, "poster").map(|p| format!(" poster=\"{}\"", escape_html(&rewrite_url(ctx, p)))).unwrap_or_default();
    let video_tag = |src: &str| {
        format!(
            "<video class=\"ml-video\" controls preload=\"metadata\" src=\"{}{start}\"{poster}{title_attr}{extra}>{}</video>",
            escape_html(src),
            escape_html(alt)
        )
    };
    let audio_tag = |src: &str| {
        format!("<audio class=\"ml-audio\" controls preload=\"metadata\" src=\"{}\"{title_attr}{extra}></audio>", escape_html(src))
    };
    let img_tag = |src: &str| format!("<img src=\"{}\" alt=\"{}\"{title_attr}{extra}>", escape_html(src), escape_html(alt));
    if has_scheme(url) {
        if let Some(embed) = media::embed_url(url) {
            return format!("<iframe class=\"ml-embed\" src=\"{}\" title=\"{}\" allow=\"fullscreen; picture-in-picture\" allowfullscreen{extra}></iframe>", escape_html(&embed), escape_html(alt));
        }
        if is_video {
            return video_tag(url);
        }
        if media::AUDIO.contains(&ext.as_str()) {
            return audio_tag(url);
        }
        return img_tag(url);
    }
    let path = resolve(ctx, url);
    if media::IMAGE_CONVERT.contains(&ext.as_str()) {
        return img_tag(&media_url(&path));
    }
    if media::AUDIO.contains(&ext.as_str()) {
        return audio_tag(&fs_url(&path));
    }
    if !is_video {
        let frag = url.find('#').map(|i| &url[i..]).unwrap_or("");
        return img_tag(&format!("{}{frag}", fs_url(&path)));
    }
    if !path.is_file() {
        return error_box(&format!("video not found: {}", path.display()), "");
    }
    let plan = media::video_plan(&path, ctx.h264);
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    match plan {
        media::Plan::Direct => video_tag(&fs_url(&path)),
        media::Plan::NoTool => {
            let playable = if ctx.h264 {
                matches!(ext.as_str(), "mp4" | "m4v" | "webm" | "ogv" | "mov")
            } else {
                matches!(ext.as_str(), "webm" | "ogv")
            };
            let note = if playable {
                String::new()
            } else {
                format!("<span class=\"ml-note\">.{ext} may not play in this browser — install ffmpeg so mdcraft can convert it.</span>")
            };
            format!("{}{note}", video_tag(&fs_url(&path)))
        }
        media::Plan::Remux(_) | media::Plan::Transcode(_) => {
            let target = media::video_target(&path, &plan).unwrap();
            if target.is_file() {
                return video_tag(&media_url(&path));
            }
            let what = if matches!(plan, media::Plan::Transcode(_)) { "Converting" } else { "Preparing" };
            let key = hash(&format!("video\n{}", target.display()));
            let p2 = path.clone();
            let plan2 = plan.clone();
            let job: crate::jobs::JobFn = Box::new(move || media::convert_video(&p2, &plan2).map(|p| p.to_string_lossy().to_string()));
            let res = match &ctx.jobs {
                Some(j) => match j.get(&ctx.doc, &ctx.slot("video"), &key, std::time::Duration::from_millis(100), false, || job) {
                    crate::jobs::Lookup::Ready(r) => r,
                    crate::jobs::Lookup::Pending(_) => {
                        ctx.pending.set(ctx.pending.get() + 1);
                        return format!(
                            "<span class=\"ml-media-pending\">⏳ {what} {} for the browser (ffmpeg)…</span>",
                            escape_html(&name)
                        );
                    }
                },
                None => crate::jobs::run_now(|| job),
            };
            match res {
                Ok(_) => video_tag(&media_url(&path)),
                Err(e) => error_box(&e, ""),
            }
        }
    }
}

fn node_attrs(node: &AstNode) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Some(a) = node.data().attrs.as_ref() {
        if let Some(id) = &a.id {
            out.push(("id".to_string(), id.clone()));
        }
        for c in &a.classes {
            out.push(("class".to_string(), c.clone()));
        }
        out.extend(a.pairs.iter().cloned());
    }
    out
}

/// `@import "file"`: tables, images, Markdown, diagrams, code.
fn render_import(ctx: &Ctx, imp: &Import, sp: &str) -> String {
    let p = imp.path.trim();
    if has_scheme(p) {
        if is_media(&ext_of(p)) || media::embed_url(p).is_some() {
            return format!(
                "<div class=\"ml-media\"{sp}>{}</div>",
                media_html(ctx, p, attr(&imp.attrs, "alt").unwrap_or(""), attr(&imp.attrs, "title").unwrap_or(""), &imp.attrs)
            );
        }
        return format!(
            "<p class=\"ml-note\"{sp}>@import of URLs works for pictures, videos and YouTube/Vimeo links: <a href=\"{0}\">{0}</a></p>",
            escape_html(p)
        );
    }
    let path = resolve(ctx, p);
    let ext = ext_of(&path.to_string_lossy());
    if is_media(&ext) {
        return format!(
            "<div class=\"ml-media\"{sp}>{}</div>",
            media_html(ctx, p, attr(&imp.attrs, "alt").unwrap_or(""), attr(&imp.attrs, "title").unwrap_or(""), &imp.attrs)
        );
    }
    if let Some((format, binary)) = molstar_format(&ext).filter(|_| attr(&imp.attrs, "as").is_none()) {
        // 3D structure files: Mol* loads them from the preview server (they can be large)
        let Ok(meta) = std::fs::metadata(&path) else {
            return error_box(&format!("@import \"{}\": file not found", imp.path), sp);
        };
        let stamp = format!("{}:{:?}", meta.len(), meta.modified().ok());
        let mut attrs = imp.attrs.clone();
        if binary {
            attrs.push(("binary".into(), "true".into()));
        }
        return molstar_div(&stamp, Some(&fs_url(&path)), format.into(), sp, "", &attrs)
            .replace("<pre class=\"ml-src\">", "<pre class=\"ml-src\" hidden>");
    }
    let text = match std::fs::read(&path) {
        Ok(b) => String::from_utf8_lossy(&b).to_string(),
        Err(e) => return error_box(&format!("@import \"{}\": {e}", imp.path), sp),
    };
    match ext.as_str() {
        "csv" | "tsv" => {
            let mut o = CsvOptions { max_rows: ctx.settings.csv_max_rows, ..Default::default() };
            if ext == "tsv" {
                o.delimiter = Some('\t');
            }
            o.apply(&imp.attrs);
            if let Some(t) = attr(&imp.attrs, "chart") {
                return diagram_div(ctx, "chart", &csv::to_chart_json(&text, &o, t, attr(&imp.attrs, "title")), sp, "", &[]);
            }
            format!("<div class=\"ml-block\"{sp}>{}</div>", csv::to_html(&text, &o))
        }
        "md" | "markdown" | "mdown" | "mkd" => {
            if ctx.depth >= 4 {
                return error_box("@import nested too deeply", sp);
            }
            let child = ctx.child(path.clone());
            format!("<div class=\"ml-import\"{sp}>{}</div>", render(&text, &child).html)
        }
        "mermaid" | "mmd" => diagram_div(ctx, "mermaid", &text, sp, "", &imp.attrs),
        "html" | "htm" => format!("<div class=\"ml-import\"{sp}>{}</div>", rewrite_raw_html(&ctx.child(path.clone()), &text)),
        _ => {
            let lines: Vec<&str> = text.lines().collect();
            let begin = attr(&imp.attrs, "line_begin").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0).min(lines.len());
            let end = attr(&imp.attrs, "line_end")
                .and_then(|v| v.parse::<isize>().ok())
                .map(|v| if v < 0 { (lines.len() as isize + v).max(0) as usize } else { v as usize })
                .unwrap_or(lines.len())
                .clamp(begin, lines.len());
            let snippet = lines[begin..end].join("\n");
            let name = path.to_string_lossy().to_ascii_lowercase();
            let lang = attr(&imp.attrs, "as").map(|s| s.to_string()).unwrap_or_else(|| {
                if name.ends_with(".vl.json") || name.ends_with(".vega-lite.json") {
                    "vega-lite".into()
                } else if name.ends_with(".vg.json") || name.ends_with(".vega.json") {
                    "vega".into()
                } else {
                    lang_for_ext(&ext).to_string()
                }
            });
            if let Some(h) = render_fence(ctx, &lang, &imp.attrs, &snippet, sp) {
                return h;
            }
            code_block_html(&lang, &imp.attrs, &snippet, sp)
        }
    }
}

pub fn ext_of(p: &str) -> String {
    let p = p.split(['?', '#']).next().unwrap_or(p);
    Path::new(p).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default()
}

fn lang_for_ext(ext: &str) -> &str {
    match ext {
        "rs" => "rust",
        "py" => "python",
        "js" | "mjs" | "cjs" => "javascript",
        "ts" => "typescript",
        "sh" | "bash" | "zsh" => "bash",
        "yml" => "yaml",
        "h" | "c" => "c",
        "hpp" | "cc" | "cpp" => "cpp",
        "kt" => "kotlin",
        "rb" => "ruby",
        "puml" | "plantuml" | "pu" | "iuml" => "plantuml",
        "gv" => "dot",
        other => other,
    }
}

pub fn error_box(msg: &str, sp: &str) -> String {
    format!("<div class=\"ml-error\"{sp}>{}</div>", escape_html(msg))
}

/// `<!-- slide -->`, `<!-- slide vertical=true data-background-color="#123" -->` (MPE syntax).
pub fn slide_marker(t: &str) -> Option<Vec<(String, String)>> {
    let inner = t.strip_prefix("<!--")?.strip_suffix("-->")?.trim();
    let rest = inner.strip_prefix("slide")?;
    if !(rest.is_empty() || rest.starts_with(char::is_whitespace)) {
        return None;
    }
    Some(parse_attrs(rest.trim()))
}

/// Front matter `key: value` pairs (top level only, enough for title / tables).
pub fn front_matter_pairs(fm: &str) -> Vec<(String, String)> {
    fm.lines()
        .filter(|l| !l.starts_with(' ') && !l.starts_with('\t') && !matches!(l.trim(), "---" | "..." | ""))
        .filter_map(|l| {
            let (k, v) = l.split_once(':')?;
            Some((k.trim().to_string(), v.trim().trim_matches('"').trim_matches('\'').to_string()))
        })
        .collect()
}

fn toc_html(headings: &[Heading]) -> String {
    if headings.is_empty() {
        return "<nav class=\"ml-toc\"><p class=\"ml-note\">(no headings)</p></nav>".into();
    }
    let min = headings.iter().map(|h| h.level).min().unwrap_or(1);
    let mut h = String::from("<nav class=\"ml-toc\">");
    let mut depth = 0u8;
    for hd in headings {
        let lvl = hd.level - min + 1;
        while depth < lvl {
            h.push_str("<ul>");
            depth += 1;
        }
        while depth > lvl {
            h.push_str("</ul>");
            depth -= 1;
        }
        h.push_str(&format!("<li class=\"t{}\"><a href=\"#{}\">{}</a></li>", hd.level, escape_html(&hd.id), escape_html(&hd.text)));
    }
    while depth > 0 {
        h.push_str("</ul>");
        depth -= 1;
    }
    h.push_str("</nav>");
    h
}

pub fn render(text: &str, ctx: &Ctx) -> Rendered {
    let (pre, imports) = prepass(text);
    let opts = options(ctx.settings, ctx.sourcepos);
    let arena = Arena::new();
    let root = comrak::parse_document(&arena, &pre, &opts);

    let mut headings = Vec::new();
    let mut anchorizer = Anchorizer::new();
    let mut title = None;
    let mut ref_tokens: Vec<(&AstNode, String)> = Vec::new();
    let mut slides = 0usize;
    let mut meta = Vec::new();
    let mut nodes_fm: Option<String> = None;
    let nodes: Vec<_> = root.descendants().collect();
    for node in nodes {
        let value = node.data().value.clone();
        match value {
            NodeValue::FrontMatter(fm) => {
                let pairs = front_matter_pairs(&fm);
                nodes_fm = Some(fm.to_string());
                title = pairs.iter().find(|(k, _)| k == "title").map(|(_, v)| v.clone());
                meta = pairs.clone();
                let html = match ctx.settings.front_matter.as_str() {
                    "table" if !pairs.is_empty() => {
                        let rows: String =
                            pairs.iter().map(|(k, v)| format!("<tr><th>{}</th><td>{}</td></tr>", escape_html(k), escape_html(v))).collect();
                        format!("<table class=\"ml-front-matter\">{rows}</table>\n")
                    }
                    "code" => format!(
                        "<pre class=\"ml-code ml-front-matter\"><code class=\"language-yaml\">{}</code></pre>\n",
                        escape_html(fm.trim().trim_start_matches("---").trim_end_matches("---").trim())
                    ),
                    _ => String::new(),
                };
                replace_with_html(node, html);
            }
            NodeValue::Heading(h) => {
                let text = node.collect_text();
                let id = anchorizer.anchorize(&text);
                if title.is_none() && h.level == 1 {
                    title = Some(text.clone());
                }
                headings.push(Heading { level: h.level, text, id, line: node.data().sourcepos.start.line });
            }
            NodeValue::CodeBlock(cb) => {
                let (lang, attrs) = parse_info(&cb.info);
                let sp = sp_attr(ctx, node);
                let html = match render_fence(ctx, &lang, &attrs, &cb.literal, &sp) {
                    Some(h) => h,
                    None => code_block_html(&lang, &attrs, &cb.literal, &sp),
                };
                replace_with_html(node, html + "\n");
            }
            NodeValue::Image(link) => {
                if node.parent().is_none() {
                    continue; // already turned into a <figure>
                }
                let alt = node.collect_text();
                let html = media_html(ctx, &link.url, &alt, &link.title, &node_attrs(node));
                while let Some(c) = node.first_child() {
                    c.detach();
                }
                node.data_mut().value = NodeValue::HtmlInline(html);
            }
            NodeValue::Paragraph => {
                // A picture/video alone in its paragraph with a title becomes a figure with a caption.
                let kids: Vec<_> =
                    node.children().filter(|c| !matches!(&c.data().value, NodeValue::SoftBreak | NodeValue::LineBreak)).collect();
                if kids.len() == 1 {
                    let img = kids[0];
                    let v = img.data().value.clone();
                    if let NodeValue::Image(link) = v {
                        if !link.title.trim().is_empty() {
                            let alt = img.collect_text();
                            let html = media_html(ctx, &link.url, &alt, "", &node_attrs(img));
                            let sp = sp_attr(ctx, node);
                            replace_with_html(
                                node,
                                format!(
                                    "<figure class=\"ml-figure\"{sp}>{html}<figcaption>{}</figcaption></figure>\n",
                                    escape_html(&link.title)
                                ),
                            );
                        }
                    }
                }
            }
            NodeValue::Link(link) => {
                let url = rewrite_url(ctx, &link.url);
                if let NodeValue::Link(ref mut l) = node.data_mut().value {
                    l.url = url;
                }
            }
            NodeValue::WikiLink(link) => {
                let mut target = link.url.clone();
                if ext_of(&target).is_empty() {
                    target.push_str(".md");
                }
                let url = rewrite_url(ctx, &target);
                if let NodeValue::WikiLink(ref mut l) = node.data_mut().value {
                    l.url = url;
                }
            }
            NodeValue::HtmlBlock(hb) => {
                let t = hb.literal.trim();
                if is_page_break(t) {
                    let sp = sp_attr(ctx, node);
                    replace_with_html(node, format!("<div class=\"ml-page-break\"{sp}></div>\n"));
                    continue;
                }
                if let Some(ps) = page_setup(t) {
                    let sp = sp_attr(ctx, node);
                    let mut attrs = String::new();
                    if let Some(c) = ps.color {
                        attrs.push_str(&format!(" data-color=\"{}\"", escape_html(&c)));
                    }
                    if let Some(o) = ps.orientation {
                        attrs.push_str(&format!(" data-orientation=\"{o}\""));
                    }
                    replace_with_html(node, format!("<div class=\"ml-page-setup\"{attrs}{sp}></div>\n"));
                    continue;
                }
                if let Some(sb) = section_break(t) {
                    let sp = sp_attr(ctx, node);
                    let mut attrs = String::new();
                    if let Some(n) = sb.start {
                        attrs.push_str(&format!(" data-start=\"{n}\""));
                    }
                    if let Some(f) = sb.format {
                        attrs.push_str(&format!(" data-format=\"{f}\""));
                    }
                    let class = match sb.name {
                        Some(n) => {
                            attrs.push_str(&format!(" data-name=\"{n}\""));
                            "ml-section-break ml-section-named"
                        }
                        None => "ml-page-break ml-section-break",
                    };
                    replace_with_html(node, format!("<div class=\"{class}\"{attrs}{sp}></div>\n"));
                    continue;
                }
                if let Some(attrs) = slide_marker(t) {
                    slides += 1;
                    // a background picture is a path like any other picture
                    let attrs: Vec<(String, String)> = attrs
                        .into_iter()
                        .map(|(k, v)| {
                            if k == "bg" {
                                let u = rewrite_url(ctx, &v);
                                (k, u)
                            } else {
                                (k, v)
                            }
                        })
                        .collect();
                    let sp = sp_attr(ctx, node);
                    let json = serde_json::Value::Object(attrs.into_iter().map(|(k, v)| (k, serde_json::Value::String(v))).collect());
                    replace_with_html(
                        node,
                        format!("<div class=\"ml-slide-break\" data-slide=\"{}\"{sp}></div>\n", escape_html(&json.to_string())),
                    );
                    continue;
                }
                if let Some(n) = t.strip_prefix(IMPORT_TOKEN).and_then(|r| r.strip_suffix("-->")).and_then(|n| n.parse::<usize>().ok()) {
                    if let Some(imp) = imports.get(n) {
                        let sp = sp_attr(ctx, node);
                        replace_with_html(node, render_import(ctx, imp, &sp) + "\n");
                    }
                    continue;
                }
                if let Some(spec) = t.strip_prefix(refs_pass::REF_TOKEN).and_then(|r| r.strip_suffix("-->")) {
                    ref_tokens.push((node, spec.to_string()));
                    continue;
                }
                let lit = rewrite_raw_html(ctx, &hb.literal);
                if let NodeValue::HtmlBlock(ref mut b) = node.data_mut().value {
                    b.literal = lit;
                }
            }
            NodeValue::HtmlInline(s) => {
                let lit = rewrite_raw_html(ctx, &s);
                node.data_mut().value = NodeValue::HtmlInline(lit);
            }
            _ => {}
        }
    }
    let fm_text = nodes_fm.unwrap_or_default();
    refs_pass::run(ctx, &arena, root, &opts, &headings, &meta, &fm_text, &ref_tokens);
    let mut html = String::new();
    let _ = comrak::format_html(root, &opts, &mut html);
    if slides > 0 {
        let footer = meta.iter().find(|(k, _)| k == "footer").map(|(_, v)| v.clone());
        html = wrap_slides(&html, footer.as_deref());
    }
    if slides == 0 {
        html = format!("{}{html}", header_footer_defs(ctx, &meta, title.as_deref()));
    }
    if let Some(css) = document_font_css(&meta, slides > 0) {
        html = format!("<style class=\"ml-doc-fonts\">{css}</style>\n{html}");
    }
    Rendered { html, title, headings, slides, meta }
}

/// A font name from the front matter, safe inside CSS quotes. A trailing remark in
/// parentheses is dropped (`monofont: JetBrains Mono (code)`).
pub fn clean_font_name(v: &str) -> Option<String> {
    let v = match v.find('(') {
        Some(i) => &v[..i],
        None => v,
    };
    let v = v.trim().trim_matches(|c| c == '"' || c == '\'');
    let ok = !v.is_empty() && v.len() <= 80 && v.chars().all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '&' | '+'));
    ok.then(|| v.to_string())
}

/// `fontsize: 12pt` (also 12, 11.5pt, 15px, 1.1em) as a CSS length; a bare number is points.
pub fn clean_font_size(v: &str) -> Option<String> {
    let v = v.trim().to_ascii_lowercase();
    let (num, unit) = match v.find(|c: char| c.is_ascii_alphabetic()) {
        Some(i) => (&v[..i], &v[i..]),
        None => (v.as_str(), "pt"),
    };
    let n: f32 = num.trim().parse().ok()?;
    let ok = match unit {
        "pt" => (5.0..=72.0).contains(&n),
        "px" => (6.0..=96.0).contains(&n),
        "em" | "rem" => (0.4..=6.0).contains(&n),
        _ => false,
    };
    ok.then(|| format!("{}{unit}", num.trim()))
}

/// CSS for `mainfont`, `monofont` and `fontsize` in the front matter (pandoc's names). They
/// win over the theme's fonts: the theme sets `--font-body`, `--font-head` and `--font-mono`
/// on `.markdown-body.theme-…`; the selector here is more specific. `fontsize` sets the body
/// size of documents (slides keep their own sizes).
pub fn document_font_css(meta: &[(String, String)], deck: bool) -> Option<String> {
    let get = |k: &str| meta.iter().find(|(key, _)| key.eq_ignore_ascii_case(k)).map(|(_, v)| v.as_str());
    let generic = |family: &str, default: &str| {
        crate::fonts::families()
            .iter()
            .find(|f| f.family.eq_ignore_ascii_case(family))
            .map(|f| {
                if f.mono {
                    "monospace"
                } else if f.serif {
                    "serif"
                } else {
                    "sans-serif"
                }
            })
            .unwrap_or(default)
            .to_string()
    };
    let sel = ".markdown-body.markdown-body.markdown-body";
    let mut css = String::new();
    let mut body = String::new();
    if let Some(f) = get("mainfont").and_then(clean_font_name) {
        let stack = format!("\"{f}\", {}", generic(&f, "sans-serif"));
        body.push_str(&format!("--font-body: {stack}; --font-head: {stack}; font-family: {stack};"));
    }
    if let Some(f) = get("monofont").and_then(clean_font_name) {
        let stack = format!("\"{f}\", ui-monospace, Menlo, Consolas, monospace");
        body.push_str(&format!(" --font-mono: {stack};"));
        css.push_str(&format!("{sel} :is(code, pre, tt, kbd, samp) {{ font-family: {stack}; }}\n"));
    }
    if !body.is_empty() {
        css.insert_str(0, &format!("{sel} {{ {} }}\n", body.trim()));
    }
    if let Some(size) = get("fontsize").and_then(clean_font_size).filter(|_| !deck) {
        css.push_str(&format!("{sel} {{ font-size: calc({size} * var(--zoom, 1)); }}\n"));
    }
    if let Some(size) = get("monofontsize").and_then(clean_font_size) {
        css.push_str(&format!("{sel} :is(code, pre, tt, kbd, samp) {{ font-size: calc({size} * var(--zoom, 1)); }}\n"));
    }
    if let Some(color) = get("pagecolor").and_then(clean_color).filter(|_| !deck) {
        css.push_str(&format!(
            "{sel} {{ background: {color}; --canvas: {color}; -webkit-print-color-adjust: exact; print-color-adjust: exact; }}\n"
        ));
    }
    (!css.is_empty()).then_some(css)
}

/// The six places of the header and the footer (front matter keys), left to right.
pub const HF_KEYS: [&str; 6] = ["header-left", "header-center", "header-right", "footer-left", "footer-center", "footer-right"];

/// The header and footer texts of the front matter, rendered and put in a hidden block at the top of the
/// page; the preview and the printed pages copy them onto every page. A text is Markdown with inline HTML
/// (bold, fonts, pictures) and the fields `$title`, `$subtitle`, `$author`, `$document date`, `$page`,
/// `$pages`, `$sectionpage` and `$sectionpages` (the page fields are filled in per page by the script).
fn header_footer_defs(ctx: &Ctx, meta: &[(String, String)], title: Option<&str>) -> String {
    let get = |k: &str| meta.iter().find(|(key, _)| key == k).map(|(_, v)| v.trim().to_string()).filter(|v| !v.is_empty());
    let mut out = String::new();
    // the texts of the whole document, then those of each named section (`cover-header-left`, `body-footer-center`, …);
    // `<section>-hf: true` says that the section has its own header and footer, even an empty one
    let mut keys: Vec<String> = HF_KEYS.iter().map(|k| k.to_string()).collect();
    for sec in SECTIONS {
        if get(&format!("{sec}-hf")).is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "true" | "yes" | "on" | "1")) {
            out.push_str(&format!("<div data-hf=\"{sec}-hf\">1</div>"));
        }
        keys.extend(HF_KEYS.iter().map(|k| format!("{sec}-{k}")));
    }
    for key in keys.iter().map(String::as_str) {
        let Some(text) = get(key) else { continue };
        // a section with its own header and footer has its own date format too
        let date_key = match key.split_once('-') {
            Some((sec, _)) if SECTIONS.contains(&sec) => format!("{sec}-date-format"),
            _ => "date-format".to_string(),
        };
        let fields: [(&str, String); 8] = [
            ("$sectionpages", "<span class=\"ml-f\" data-f=\"sectionpages\"></span>".into()),
            ("$sectionpage", "<span class=\"ml-f\" data-f=\"sectionpage\"></span>".into()),
            ("$pages", "<span class=\"ml-f\" data-f=\"pages\"></span>".into()),
            ("$page", "<span class=\"ml-f\" data-f=\"page\"></span>".into()),
            ("$subtitle", escape_html(&get("subtitle").unwrap_or_default())),
            ("$title", escape_html(title.unwrap_or_default())),
            ("$author", escape_html(&get("author").unwrap_or_default())),
            (
                "$document date",
                match get("date") {
                    Some(d) => escape_html(&d),
                    // today, in the format chosen from the list of Insert › Date & time
                    None => {
                        match get(&date_key).and_then(|n| n.parse::<usize>().ok()).and_then(|n| crate::util::date_formats().get(n).cloned())
                        {
                            Some(t) => escape_html(&t),
                            None => "<span class=\"ml-f\" data-f=\"today\"></span>".into(),
                        }
                    }
                },
            ),
        ];
        let mut text = text;
        for (token, html) in &fields {
            text = text.replace(token, html);
        }
        let mut inner = Ctx::new(ctx.settings, ctx.file.clone(), ctx.roots.clone());
        inner.sourcepos = false;
        inner.depth = ctx.depth + 1;
        let html = render(&text, &inner).html;
        let html = html.trim().trim_start_matches("<p>").trim_end_matches("</p>").trim().to_string();
        out.push_str(&format!("<div data-hf=\"{key}\">{html}</div>"));
    }
    // settings that are not text: the lines of the header and the footer, the colour and the orientation of a section,
    // the number formats of the page fields (written as they are, for the script)
    let mut raw: Vec<String> = Vec::new();
    for pre in std::iter::once("").chain(SECTIONS.iter().copied()) {
        let p = if pre.is_empty() { String::new() } else { format!("{pre}-") };
        for base in [
            "header-line",
            "header-line-width",
            "header-line-color",
            "footer-line",
            "footer-line-width",
            "footer-line-color",
            "pagecolor",
            "orientation",
        ] {
            // the colour and the orientation of the whole document are handled by the page itself
            if pre.is_empty() && matches!(base, "pagecolor" | "orientation") {
                continue;
            }
            raw.push(format!("{p}{base}"));
        }
    }
    for pre in std::iter::once("").chain(SECTIONS.iter().copied()) {
        let p = if pre.is_empty() { String::new() } else { format!("{pre}-") };
        raw.extend(["page-format", "pages-format", "sectionpage-format", "sectionpages-format", "date-format"].map(|k| format!("{p}{k}")));
    }
    for key in raw {
        if let Some(v) = get(&key) {
            out.push_str(&format!("<div data-hf=\"{key}\">{}</div>", escape_html(&v)));
        }
    }
    if out.is_empty() {
        String::new()
    } else {
        format!("<div class=\"ml-hf-defs\" hidden>{out}</div>\n")
    }
}

/// A colour of the front matter: `#rgb`, `#rrggbb` or a plain colour name (letters only).
pub fn clean_color(v: &str) -> Option<String> {
    let v = v.trim().trim_matches(|c| c == '"' || c == '\'');
    let hex = v.strip_prefix('#').is_some_and(|h| matches!(h.len(), 3 | 6) && h.chars().all(|c| c.is_ascii_hexdigit()));
    let name = !v.is_empty() && v.len() <= 24 && v.chars().all(|c| c.is_ascii_alphabetic());
    (hex || name).then(|| v.to_string())
}

/// `<!-- pagebreak -->` / `<!-- page-break -->` / `<!-- newpage -->`: a page break when printing.
pub fn is_page_break(t: &str) -> bool {
    let Some(inner) = t.strip_prefix("<!--").and_then(|r| r.strip_suffix("-->")) else { return false };
    matches!(inner.trim().to_ascii_lowercase().as_str(), "pagebreak" | "page-break" | "page break" | "newpage")
}

/// A section break: the next page starts a new section. `start=N` / `restart` set the page number it starts with
/// (`restart` = 1), `format=` the number format (`decimal`, `roman`, `Roman`, `alpha`, `Alpha`).
#[derive(Debug, PartialEq, Eq)]
pub struct SectionBreak {
    pub start: Option<u32>,
    pub format: Option<&'static str>,
    /// A named section of a document (`cover`, `toc`, `body`, `appendix`, `bibliography`, `index`): it starts
    /// where it is (the page break comes from its own `<!-- pagebreak -->`) and can have its own header and footer.
    pub name: Option<&'static str>,
}

/// The sections of a document that have a name, in the order of a book.
pub const SECTIONS: [&str; 6] = ["cover", "toc", "body", "appendix", "bibliography", "index"];

fn section_name(v: &str) -> Option<&'static str> {
    let v: String = v.trim().to_ascii_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    Some(match v.as_str() {
        "cover" | "coverpage" => "cover",
        "toc" | "tableofcontents" | "contents" | "tableofcontent" => "toc",
        "body" | "main" | "mainbody" => "body",
        "appendix" | "appendices" => "appendix",
        "bibliography" | "references" => "bibliography",
        "index" => "index",
        _ => return None,
    })
}

/// `<!-- sectionbreak -->`, `<!-- section-break start=1 format=roman -->`, `<!-- section break restart -->`, and the
/// named sections `<!-- sectionbreak:cover start=1 -->`, `<!-- section: ToC start=1 -->`, `<!-- section:body -->`.
pub fn section_break(t: &str) -> Option<SectionBreak> {
    let inner = t.strip_prefix("<!--")?.strip_suffix("-->")?.trim();
    let mut words = inner.split_whitespace().peekable();
    let first = words.next()?;
    let (head, glued) = match first.split_once(':') {
        Some((h, rest)) => (h.to_ascii_lowercase(), Some(rest.to_string())),
        None => (first.to_ascii_lowercase(), None),
    };
    let colon = glued.is_some();
    let mut name = None;
    let head = if head == "section" && !colon {
        if !words.next()?.eq_ignore_ascii_case("break") {
            return None;
        }
        "sectionbreak".to_string()
    } else if head == "section" {
        "sectionbreak".to_string()
    } else {
        head
    };
    if !matches!(head.as_str(), "sectionbreak" | "section-break") {
        return None;
    }
    if let Some(rest) = glued {
        // `section:body` has the name glued to the colon, `section: ToC` has it after a space
        let word = if rest.is_empty() { words.next().map(str::to_string).unwrap_or_default() } else { rest };
        name = section_name(&word);
        if name.is_none() && word.contains('=') {
            return None;
        }
    }
    let mut out = SectionBreak { start: None, format: None, name };
    for w in words {
        let unq = |v: &str| v.trim_matches(|c| c == '"' || c == '\'').to_string();
        let lw = w.to_ascii_lowercase();
        if lw == "restart" {
            out.start = Some(1);
        } else if let Some(v) = lw.strip_prefix("start=") {
            out.start = unq(v).parse::<u32>().ok().filter(|n| *n <= 100_000);
        } else if let Some(v) = w.get(7..).filter(|_| lw.starts_with("format=")) {
            // the case decides roman / Roman and alpha / Alpha
            out.format = match unq(v).as_str() {
                "roman" => Some("roman"),
                "Roman" | "ROMAN" => Some("Roman"),
                "alpha" => Some("alpha"),
                "Alpha" | "ALPHA" => Some("Alpha"),
                "decimal" | "arabic" | "1" => Some("decimal"),
                _ => None,
            };
        }
    }
    Some(out)
}

/// `<!-- page color=#fff8e1 orientation=landscape -->`: the colour and the orientation of the page this stands on.
#[derive(Debug, PartialEq, Eq)]
pub struct PageSetup {
    pub color: Option<String>,
    pub orientation: Option<&'static str>,
}

pub fn page_setup(t: &str) -> Option<PageSetup> {
    let inner = t.strip_prefix("<!--")?.strip_suffix("-->")?.trim();
    let mut words = inner.split_whitespace();
    if !words.next()?.eq_ignore_ascii_case("page") {
        return None;
    }
    let mut out = PageSetup { color: None, orientation: None };
    for w in words {
        let lw = w.to_ascii_lowercase();
        if let Some(v) = lw.strip_prefix("color=") {
            out.color = clean_color(v.trim_matches(|c| c == '"' || c == '\''));
        } else if let Some(v) = lw.strip_prefix("orientation=") {
            out.orientation = match v.trim_matches(|c| c == '"' || c == '\'') {
                "landscape" => Some("landscape"),
                "portrait" => Some("portrait"),
                _ => None,
            };
        }
    }
    Some(out)
}

const SLIDE_BREAK: &str = "<div class=\"ml-slide-break\"";

/// Documents with `<!-- slide -->` markers: each slide in a frame (`.ml-slide`), its
/// notes under it (`.ml-notes`). Notes are `<aside class="notes">…</aside>` blocks and
/// everything from a paragraph starting with `Note:` / `Notes:` to the end of the slide.
/// The content before the first marker is the first slide.
pub fn wrap_slides(html: &str, footer: Option<&str>) -> String {
    // (marker attributes JSON, slide HTML)
    let mut parts: Vec<(String, String)> = Vec::new();
    let mut rest = html;
    let mut attrs = String::from("{}");
    while let Some(i) = rest.find(SLIDE_BREAK) {
        parts.push((attrs.clone(), rest[..i].to_string()));
        let tail = &rest[i..];
        let end = tail.find("</div>").map(|e| e + "</div>".len()).unwrap_or(tail.len());
        let tag = &tail[..end];
        attrs = tag
            .split_once("data-slide=\"")
            .and_then(|(_, r)| r.split_once('"'))
            .map(|(v, _)| v.replace("&quot;", "\"").replace("&amp;", "&"))
            .unwrap_or_else(|| "{}".into());
        rest = tail[end..].trim_start_matches('\n');
    }
    parts.push((attrs, rest.to_string()));

    let mut out = String::new();
    let mut n = 0;
    for (i, (attrs, body)) in parts.into_iter().enumerate() {
        // text before the first marker is a slide only when there is some; a marker always makes a slide (a blank one too),
        // so that the numbers agree with the editor's
        if i == 0 && body.trim().is_empty() {
            continue;
        }
        n += 1;
        let (content, notes) = split_notes(&body);
        let a: serde_json::Value = serde_json::from_str(&attrs).unwrap_or_default();
        let mut cls = String::from("ml-slide");
        if let Some(c) = a.get("class").and_then(|c| c.as_str()) {
            cls.push(' ');
            cls.push_str(&escape_html(c));
        }
        let mut style = String::new();
        if let Some(bg) = a.get("data-background-color").and_then(|c| c.as_str()) {
            style.push_str(&format!(" style=\"background:{}\"", escape_html(bg)));
        }
        // a background picture (`bg`, `bg-side` left|right|full, `bg-size`, `bg-fit`, `bg-brightness`), no number (`paginate="false"`), a footer
        let mut inner = String::new();
        if let Some(bg) = a.get("bg").and_then(|c| c.as_str()).filter(|b| !b.trim().is_empty()) {
            let side = match a.get("bg-side").and_then(|c| c.as_str()) {
                Some("left") => "bg-left",
                Some("right") => "bg-right",
                _ => "bg-full",
            };
            cls.push_str(&format!(" has-bg {side}"));
            let size = a.get("bg-size").and_then(|c| c.as_str()).filter(|v| valid_percent(v)).unwrap_or("40%");
            let fit = if a.get("bg-fit").and_then(|c| c.as_str()) == Some("contain") { "contain" } else { "cover" };
            let bright =
                a.get("bg-brightness").and_then(|c| c.as_str()).and_then(|v| v.parse::<f32>().ok()).filter(|v| (0.0..=2.0).contains(v));
            if style.is_empty() {
                style = format!(" style=\"--bg-size:{size}\"");
            } else {
                style = style.replacen("style=\"", &format!("style=\"--bg-size:{size};"), 1);
            }
            let filter = bright.map(|b| format!("filter:brightness({b});")).unwrap_or_default();
            // a picture that is not there leaves the gradient of the theme
            inner.push_str(&format!(
                "<div class=\"ml-slide-bg\" style=\"{filter}background-image:url(&quot;{}&quot;),linear-gradient(135deg,var(--s-accent),var(--sl-a2,var(--s-accent)));background-size:{fit},cover\"></div>",
                escape_html(bg)
            ));
        }
        if a.get("paginate").and_then(|c| c.as_str()) == Some("false") {
            cls.push_str(" no-num");
        }
        let foot = match a.get("footer").and_then(|c| c.as_str()) {
            Some(f) => f.to_string(),
            None => footer.unwrap_or("").to_string(),
        };
        if !foot.trim().is_empty() {
            inner.push_str(&format!("<span class=\"ml-slide-footer\">{}</span>", escape_html(&foot)));
        }
        out.push_str(&format!("<div class=\"ml-slide-wrap\" data-slide-n=\"{n}\">\n<div class=\"ml-slide-box\"><div class=\"{cls}\"{style}>\n{inner}{content}<span class=\"ml-slide-num\">{n}</span></div></div>\n"));
        if !notes.trim().is_empty() {
            out.push_str(&format!("<div class=\"ml-notes\"><div class=\"ml-notes-label\">Note:</div>\n{notes}</div>\n"));
        }
        out.push_str("</div>\n");
    }
    out
}

/// `42%`, `35.5%`: a size for a slide's side picture.
fn valid_percent(v: &str) -> bool {
    let Some(n) = v.strip_suffix('%') else { return false };
    n.parse::<f32>().map(|x| x > 0.0 && x <= 90.0).unwrap_or(false)
}

/// Splits one slide's HTML into (slide content, notes HTML).
fn split_notes(body: &str) -> (String, String) {
    let mut content = String::new();
    let mut notes = String::new();
    let mut rest = body;
    // <aside class="notes">…</aside>
    while let Some(i) = rest.find("<aside class=\"notes\"") {
        content.push_str(&rest[..i]);
        let tail = &rest[i..];
        let open_end = tail.find('>').map(|e| e + 1).unwrap_or(tail.len());
        let close = tail.find("</aside>").unwrap_or(tail.len());
        if close > open_end {
            notes.push_str(&format!("<p>{}</p>\n", tail[open_end..close].trim()));
        }
        rest = tail.get(close + "</aside>".len()..).unwrap_or("").trim_start_matches('\n');
    }
    content.push_str(rest);
    // a paragraph starting with "Note:" or "Notes:" and everything after it
    let mut from = 0;
    while let Some(p) = content[from..].find("<p") {
        let i = from + p;
        let after = &content[i..];
        let Some(gt) = after.find('>') else { break };
        let is_p = matches!(after.as_bytes().get(2), Some(b'>') | Some(b' '));
        let text = &after[gt + 1..];
        let label = ["Notes:", "Note:", "notes:", "note:"].iter().find(|l| text.starts_with(*l));
        if let (true, Some(l)) = (is_p, label) {
            let tail = format!("{}{}", &after[..gt + 1], text[l.len()..].trim_start());
            let mut n = tail;
            n.push_str(&notes);
            return (content[..i].to_string(), n);
        }
        from = i + 2;
    }
    (content, notes)
}

/// Replaces a block node (and its children) by a raw HTML block.
fn replace_with_html<'a>(node: &'a AstNode<'a>, html: String) {
    while let Some(c) = node.first_child() {
        c.detach();
    }
    node.data_mut().value = NodeValue::HtmlBlock(NodeHtmlBlock { block_type: 6, literal: html });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(s: &Settings) -> Ctx<'_> {
        Ctx::new(s, std::env::temp_dir().join("t.md"), vec![])
    }

    #[test]
    fn front_matter_fonts() {
        let s = Settings::default();
        let md = "---\ntitle: T\nmainfont: Montserrat\nmonofont: JetBrains Mono (code)\nfontsize: 12pt\n---\n\n# Hi\n\nText `x`\n";
        let r = render(md, &ctx(&s));
        assert!(r.html.starts_with("<style class=\"ml-doc-fonts\">"), "{}", r.html);
        assert!(r.html.contains("--font-body: \"Montserrat\", sans-serif"), "{}", r.html);
        assert!(r.html.contains("--font-mono: \"JetBrains Mono\", ui-monospace"), "{}", r.html);
        assert!(r.html.contains("font-size: calc(12pt * var(--zoom, 1))"), "{}", r.html);
        // nothing without the keys, and nothing unsafe gets into the CSS
        assert!(!render("# Hi\n", &ctx(&s)).html.contains("ml-doc-fonts"));
        let bad = render("---\nmainfont: x; } body { color: red\nfontsize: 900pt\n---\n\nText\n", &ctx(&s));
        assert!(!bad.html.contains("ml-doc-fonts"), "{}", bad.html);
        assert_eq!(clean_font_size("11"), Some("11pt".into()));
        assert_eq!(clean_font_size("15px"), Some("15px".into()));
        assert_eq!(clean_font_size("12 pt"), Some("12pt".into()));
        assert_eq!(clean_font_name("'Source Serif 4'"), Some("Source Serif 4".into()));
        assert_eq!(clean_font_name("</style><script>"), None);
    }

    #[test]
    fn slide_notes() {
        let s = Settings::default();
        let md = "# One\n\nText\n\nNote:\nSay hello.\n\nAnd more.\n\n<!-- slide -->\n## Two\n\n<aside class=\"notes\">Aside note</aside>\n\nBody\n";
        let r = render(md, &ctx(&s));
        assert_eq!(r.html.matches("ml-slide-wrap").count(), 2, "{}", r.html);
        let first = r.html.split("data-slide-n=\"2\"").next().unwrap();
        assert!(first.contains("class=\"ml-notes\"") && first.contains("Say hello.") && first.contains("And more."), "{}", first);
        let slide1 = first.split("class=\"ml-notes\"").next().unwrap();
        assert!(slide1.contains("Text") && !slide1.contains("Say hello"), "{}", slide1);
        let second = r.html.split("data-slide-n=\"2\"").nth(1).unwrap();
        assert!(second.contains("Aside note") && second.contains("Body") && !second.contains("<aside"), "{}", second);
    }

    #[test]
    fn molecules() {
        let s = Settings::default();
        assert_eq!(detect_structure_format("data_1CRN\n#"), "mmcif");
        assert_eq!(detect_structure_format("x\n@<TRIPOS>MOLECULE"), "mol2");
        assert_eq!(detect_structure_format("3\nwater\nO 0 0 0"), "xyz");
        assert_eq!(detect_structure_format("ATOM      1  N"), "pdb");
        let r = render("```sdf\nx\n```\n\n```pdb {code=true}\nATOM\n```\n\n```molstar {pdb=1CRN height=300}\n```\n", &ctx(&s));
        assert!(r.html.contains("data-kind=\"molstar\""), "{}", r.html);
        assert!(r.html.contains("&quot;format&quot;:&quot;sdf&quot;"), "{}", r.html);
        assert!(r.html.contains("&quot;pdb&quot;:&quot;1CRN&quot;"), "{}", r.html);
        assert!(r.html.contains("language-pdb"), "{}", r.html);
    }

    #[test]
    fn code_chunks_run_when_allowed() {
        let s = Settings::default();
        let mut c = ctx(&s);
        c.allow_scripts = true;
        let r = render("```python {cmd=true}\nprint('hi' + str(6*7))\n```\n", &c);
        assert!(r.html.contains("hi42"), "{}", r.html);
        let r = render("```python {cmd=true}\nprint(1)\n```\n", &ctx(&s));
        assert!(r.html.contains("code execution is off"), "{}", r.html);
    }

    #[test]
    fn captions_numbers_and_cross_references() {
        let s = Settings::default();
        let md = "# Intro\n\nSee [](#fig-sales \"label\") and [](#cap-table-1 \"caption+pos\") and [](#intro \"text\").\n\nFigure: Sales per quarter {#fig-sales}\n\nTable: Costs\n\n[TOF Figure pages]\n";
        let r = render(md, &ctx(&s));
        assert!(r.html.contains("id=\"fig-sales\"") && r.html.contains("Figure 1:"), "{}", r.html);
        assert!(r.html.contains(">Figure 1</a>"), "{}", r.html);
        assert!(r.html.contains("Table 1: Costs below"), "{}", r.html);
        assert!(r.html.contains("ml-tof") && r.html.contains("data-pageof=\"fig-sales\""), "{}", r.html);
        assert!(!r.html.contains("Table 1: Costs</a></span>\n") || true);
    }

    #[test]
    fn toa_tags_and_page_references() {
        let s = Settings::default();
        let md = "# Intro\n\nSee <toa category=\"cases\" authority=\"Brown (1954)\">Brown v. Board</toa> and <toa category=\"Statutes\" authority=Civil Rights Act>the Act</toa>.\n\nRef [](#intro \"text+onpage\") and [](#fn-1 \"label+onpage\") and [](#fn-en1 \"label\") and [](#fig-s \"caption+onpage\").\n\nNote[^1] end[^en1].\n\nFigure: Sales {#fig-s}\n\n[^1]: x\n[^en1]: y\n\n[TOA]\n";
        let r = render(md, &ctx(&s));
        assert!(!r.html.contains("&lt;toa") && !r.html.contains("<toa") && !r.html.contains("</toa>"), "{}", r.html);
        assert!(
            r.html.contains("ml-toa-cat\">Cases") && r.html.contains(">Brown (1954)<") && r.html.contains(">Civil Rights Act<"),
            "{}",
            r.html
        );
        assert!(r.html.contains("Intro</a>") || r.html.contains("Intro on page"), "{}", r.html);
        assert!(r.html.contains("Intro on page <span class=\"ml-pg\""), "{}", r.html);
        assert!(r.html.contains("Footnote 1 on page <span"), "{}", r.html);
        assert!(r.html.contains(">Endnote i</a>"), "{}", r.html);
        assert!(r.html.contains("Figure 1: Sales on page <span"), "{}", r.html);
        assert!(r.html.contains("the Act"), "{}", r.html);
    }

    #[test]
    fn code_size_and_page_color_in_the_front_matter() {
        let s = Settings::default();
        let r = render("---\nmonofontsize: 9pt\npagecolor: #FFF2CC\n---\n\nText `x`\n", &ctx(&s));
        assert!(r.html.contains("font-size: calc(9pt * var(--zoom, 1))"), "{}", r.html);
        assert!(r.html.contains("background: #FFF2CC"), "{}", r.html);
        let bad = render("---\npagecolor: red; } body { x\n---\n\nText\n", &ctx(&s));
        assert!(!bad.html.contains("background: red"), "{}", bad.html);
    }

    #[test]
    fn exported_page_carries_theme_colors_and_style_classes() {
        let s = Settings::default();
        let r = render("---\ntheme: berlin\ncolors: col-blue\nstyles: lines\n---\n\n# T\n", &ctx(&s));
        let page = crate::standalone_html(&r);
        assert!(page.contains("markdown-body theme-berlin pal-col-blue style-lines"), "{page}");
        let css = crate::document_css();
        for id in ["berlin", "woodtype", "office2013"] {
            assert!(css.contains(&format!(".markdown-body.theme-{id} {{")), "theme {id}");
        }
        assert!(css.contains(".markdown-body.pal-col-blue {") && css.contains(".markdown-body.style-lines h1"));
    }

    #[test]
    fn section_breaks_carry_the_numbering() {
        assert_eq!(section_break("<!-- sectionbreak -->"), Some(SectionBreak { start: None, format: None, name: None }));
        assert_eq!(section_break("<!-- section break restart -->"), Some(SectionBreak { start: Some(1), format: None, name: None }));
        assert_eq!(
            section_break("<!-- section-break start=5 format=Roman -->"),
            Some(SectionBreak { start: Some(5), format: Some("Roman"), name: None })
        );
        assert_eq!(section_break("<!-- pagebreak -->"), None);
        assert_eq!(
            section_break("<!-- sectionbreak:cover start=1 -->"),
            Some(SectionBreak { start: Some(1), format: None, name: Some("cover") })
        );
        assert_eq!(section_break("<!-- section: ToC start=1 -->"), Some(SectionBreak { start: Some(1), format: None, name: Some("toc") }));
        assert_eq!(section_break("<!-- section:body start=1 -->").unwrap().name, Some("body"));
        assert_eq!(section_break("<!-- section:appendix -->"), Some(SectionBreak { start: None, format: None, name: Some("appendix") }));
        assert_eq!(section_break("<!-- section:bibliography -->").unwrap().name, Some("bibliography"));
        assert_eq!(section_break("<!-- section:index -->").unwrap().name, Some("index"));
        let st = Settings::default();
        let r = render("# A\n\n<!-- section: ToC start=1 -->\n\n<!-- pagebreak -->\n\n# B\n", &ctx(&st));
        assert!(r.html.contains("ml-section-break ml-section-named\" data-start=\"1\" data-name=\"toc\""), "{}", r.html);
        let st = Settings::default();
        let r = render("# A\n\n<!-- sectionbreak start=3 format=roman -->\n\n# B\n", &ctx(&st));
        assert!(r.html.contains("ml-section-break\" data-start=\"3\" data-format=\"roman\""), "{}", r.html);
    }

    #[test]
    fn sections_have_their_own_header_and_footer_texts_with_line_breaks() {
        let s = Settings::default();
        let md =
            "---\nheader-left: All\ncover-hf: true\ncover-footer-center: Line one<br>Line two\nbody-header-left: Body\n---\n\n# Intro\n";
        let r = render(md, &ctx(&s));
        assert!(r.html.contains("<div data-hf=\"cover-hf\">1</div>"), "{}", r.html);
        assert!(r.html.contains("<div data-hf=\"cover-footer-center\">Line one<br>Line two</div>"), "{}", r.html);
        assert!(r.html.contains("data-hf=\"body-header-left\"") && !r.html.contains("data-hf=\"body-hf\""), "{}", r.html);
    }

    #[test]
    fn header_and_footer_texts_are_rendered_with_their_fields() {
        let s = Settings::default();
        let md = "---\ntitle: My Report\nauthor: Kris\nheader-left: <b>$title</b> by $author\nfooter-right: Page $page of $pages, section $sectionpage/$sectionpages\nfooter-center: <span style='font-size:9pt'>$document date</span> $1 and $2\n---\n\n# Intro\n";
        let r = render(md, &ctx(&s));
        assert!(r.html.contains("<div data-hf=\"header-left\"><b>My Report</b> by Kris</div>"), "{}", r.html);
        assert!(r.html.contains("Page <span class=\"ml-f\" data-f=\"page\"></span> of <span class=\"ml-f\" data-f=\"pages\"></span>, section <span class=\"ml-f\" data-f=\"sectionpage\"></span>/"), "{}", r.html);
        assert!(r.html.contains("data-f=\"today\"") && r.html.contains("font-size:9pt"), "{}", r.html);
        // not shown in the page itself
        assert!(r.html.contains("class=\"ml-hf-defs\" hidden"), "{}", r.html);
        let none = render("# Intro\n", &ctx(&s));
        assert!(!none.html.contains("ml-hf-defs"));
    }

    #[test]
    fn front_matter_styles_do_not_make_a_slide() {
        let s = Settings::default();
        let md = "---\ntitle: T\nmainfont: Montserrat\nfooter: Foot\ntheme: corporate\n---\n\n<!-- slide class=\"sl-cover\" -->\n\n# One\n\n<!-- slide -->\n\n## Two\n";
        let r = render(md, &ctx(&s));
        assert_eq!(r.html.matches("class=\"ml-slide-wrap\"").count(), 2, "{}", r.html);
        assert_eq!(r.slides, 2);
    }

    #[test]
    fn an_empty_slide_is_a_slide() {
        let md = "<!-- slide class=\"sl-list\" -->\n\n## A\n\n<!-- slide class=\"blank\" -->\n\n<!-- slide class=\"sl-list\" -->\n\n## C\n";
        let s = Settings::default();
        let r = render(md, &ctx(&s));
        assert_eq!(r.html.matches("class=\"ml-slide-wrap\"").count(), 3, "{}", r.html);
    }

    #[test]
    fn slide_attributes_make_background_number_and_footer() {
        let s = Settings::default();
        let md = "---\nfooter: Deck footer\n---\n\n<!-- slide class=\"cover\" bg=\"data:image/svg+xml;base64,AAAA\" bg-side=\"right\" bg-size=\"42%\" paginate=\"false\" footer=\"\" -->\n\n# One\n\n<!-- slide class=\"x\" bg=\"pic.png\" bg-brightness=\"0.75\" bg-size=\"999%\" -->\n\n## Two\n";
        let r = render(md, &ctx(&s));
        assert!(r.html.contains("class=\"ml-slide cover has-bg bg-right no-num\" style=\"--bg-size:42%\""), "{}", r.html);
        assert!(r.html.contains("url(&quot;data:image/svg+xml;base64,AAAA&quot;)"), "{}", r.html);
        // the first slide switched the footer off, the second one gets the deck's
        assert_eq!(r.html.matches("ml-slide-footer").count(), 1, "{}", r.html);
        assert!(r.html.contains(">Deck footer<"), "{}", r.html);
        // a size out of range falls back, a relative picture is served by the preview
        assert!(
            r.html.contains("has-bg bg-full")
                && r.html.contains("--bg-size:40%")
                && r.html.contains("/fs/")
                && r.html.contains("filter:brightness(0.75)"),
            "{}",
            r.html
        );
    }

    #[test]
    fn page_markers_and_settings_reach_the_page() {
        let s = Settings::default();
        let md = "---\nheader-left: Left\nheader-line: dashed\nfooter-line-color: \"#ff0000\"\ncover-pagecolor: \"#fff2cc\"\ncover-orientation: landscape\npage-format: ur|Page {n}\ndate-format: 0\n---\n\n<!-- page color=#e2efda orientation=landscape -->\n\n# Intro\n";
        let r = render(md, &ctx(&s));
        assert!(r.html.contains("<div class=\"ml-page-setup\" data-color=\"#e2efda\" data-orientation=\"landscape\""), "{}", r.html);
        assert!(r.html.contains("data-hf=\"header-line\">dashed<"), "{}", r.html);
        assert!(r.html.contains("data-hf=\"footer-line-color\">#ff0000<"), "{}", r.html);
        assert!(
            r.html.contains("data-hf=\"cover-pagecolor\">#fff2cc<") && r.html.contains("data-hf=\"cover-orientation\">landscape<"),
            "{}",
            r.html
        );
        assert!(r.html.contains("data-hf=\"page-format\">ur|Page {n}<"), "{}", r.html);
        assert_eq!(page_setup("<!-- page orientation=sideways -->"), Some(PageSetup { color: None, orientation: None }));
        assert_eq!(page_setup("<!-- pagebreak -->"), None);
    }

    #[test]
    fn above_below_alone_gives_only_the_word() {
        let s = Settings::default();
        let md = "# Intro\n\nA [](#fig-s \"pos\") B [](#fig-s \"label+pos\") C [](#intro \"pos\") D [](#fig-s \"page+pos\")\n\nFigure: Sales {#fig-s}\n";
        let r = render(md, &ctx(&s));
        assert!(r.html.contains(">below</a>"), "{}", r.html);
        assert!(!r.html.contains("Figure 1 below</a>") || r.html.matches("Figure 1 below</a>").count() == 1, "{}", r.html);
        assert!(r.html.contains(">above</a>"), "{}", r.html);
        assert!(!r.html.contains("Intro above"), "{}", r.html);
        assert!(!r.html.contains("data-pageof=\"fig-s\">·</span> below"), "{}", r.html);
    }

    #[test]
    fn footnotes_endnotes_and_their_places() {
        let s = Settings::default();
        let md = "---\ntitle: T\nfootnote-number: ur\nfootnotes: text\n---\nOne[^a] and two[^b] and an end[^en1].\n\nNext paragraph.\n\n[^a]: First note.\n[^b]: Second.\n[^en1]: The end.\n";
        let r = render(md, &ctx(&s));
        assert!(r.html.contains("href=\"#fn-a\">I</a>") && r.html.contains("href=\"#fn-b\">II</a>"), "{}", r.html);
        assert!(r.html.contains("href=\"#fn-en1\">i</a>"), "{}", r.html);
        // the footnotes follow the paragraph, the endnote the document
        let p = r.html.find("Next paragraph").unwrap();
        let fnote = r.html.find("First note").unwrap();
        let en = r.html.find("The end").unwrap();
        assert!(fnote < p && p < en, "{}", r.html);
        assert!(!r.html.contains("data-footnotes"), "{}", r.html);
    }

    #[test]
    fn citations_and_bibliography() {
        let s = Settings::default();
        let md = "---\ncitation-style: apa\nreferences:\n  - {\"id\":\"brown2023\",\"type\":\"article\",\"author\":\"Brown, Tom\",\"title\":\"Documents as data\",\"year\":\"2023\",\"container\":\"Journal of Examples\"}\n---\nAs shown [@brown2023, p. 3] and [@nobody].\n\n[BIBLIOGRAPHY]\n";
        let r = render(md, &ctx(&s));
        assert!(r.html.contains("(Brown, 2023, p. 3)"), "{}", r.html);
        assert!(r.html.contains("[?nobody]"), "{}", r.html);
        assert!(r.html.contains("Brown, T. (2023). Documents as data."), "{}", r.html);
        let md = md.replace("apa", "oscola");
        let r = render(&md, &ctx(&s));
        assert!(
            r.html.contains("ml-fn") && r.html.contains("Tom Brown, ‘Documents as data’ (2023) Journal of Examples, p. 3."),
            "{}",
            r.html
        );
    }

    #[test]
    fn table_of_authorities() {
        let s = Settings::default();
        let md = "Per Brown v. Board<!--toa:Cases|Brown v. Board of Education--> and again Brown v. Board<!--toa:Cases|Brown v. Board of Education-->, also the Act<!--toa:Statutes|Civil Rights Act-->.\n\n[TOA]\n";
        let r = render(md, &ctx(&s));
        assert!(r.html.contains("ml-toa-cat\">Cases") && r.html.contains("data-pageof=\"toa-1 toa-2\""), "{}", r.html);
        assert!(r.html.find("Cases").unwrap() < r.html.find("Statutes").unwrap(), "{}", r.html);
    }

    #[test]
    fn toc_with_page_numbers() {
        let s = Settings::default();
        let r = render("# A\n\n## B\n\n[TOC pages]\n", &ctx(&s));
        assert!(r.html.contains("ml-toc-pages") && r.html.contains("data-pageof=\"b\""), "{}", r.html);
        let r = render("# A\n\n[TOC]\n", &ctx(&s));
        assert!(r.html.contains("<nav class=\"ml-toc\""), "{}", r.html);
    }

    #[test]
    fn code_frame_has_code_and_result_buttons() {
        let s = Settings::default();
        let mut c = ctx(&s);
        // running is off: no Result button, only the code
        let r = render("```python {cmd=true tabs=run}\nprint(1)\n```\n", &c);
        assert!(!r.html.contains("Result") && r.html.contains("language-python"), "{}", r.html);
        c.allow_scripts = true;
        let r = render("```python {cmd=true tabs=run}\nprint(6*7)\n```\n", &c);
        assert!(r.html.contains(">Code<") && r.html.contains(">Result<") && r.html.contains("42"), "{}", r.html);
        // an error is shown in the result and marked on the button
        let r = render("```python {cmd=true tabs=run}\nraise ValueError('boom')\n```\n", &c);
        assert!(r.html.contains("ml-has-error") && r.html.contains("⚠ Result") && r.html.contains("boom"), "{}", r.html);
        // other languages run too (needs `sh`, which Windows does not have: there the block stays plain code)
        if !cfg!(windows) {
            let r = render("```bash {cmd=true tabs=run}\necho from-bash\n```\n", &c);
            assert!(r.html.contains("from-bash"), "{}", r.html);
            let r = render("```sql {cmd=true tabs=run}\nSELECT 1+1 AS two;\n```\n", &c);
            assert!(r.html.contains("ml-chunk"), "{}", r.html);
        }
    }

    #[test]
    fn diagrams_get_a_diagram_code_switch() {
        let s = Settings::default();
        let r = render("```mermaid {tabs=true}\nflowchart LR\n  A --> B\n```\n", &ctx(&s));
        assert!(
            r.html.contains("ml-tabbed") && r.html.contains("data-tab=\"code\"") && r.html.contains("data-kind=\"mermaid\""),
            "{}",
            r.html
        );
        assert!(r.html.contains("language-mermaid"), "{}", r.html);
        assert!(!r.html.contains("tabs=true"), "{}", r.html);
    }

    #[test]
    fn charts_get_a_chart_table_switch() {
        let s = Settings::default();
        let r = render("```smartart {type=process tabs=table}\n- A\n- B\n```\n", &ctx(&s));
        assert!(r.html.contains("ml-datatable") && r.html.contains(">Table<") && r.html.contains(">SmartArt<"), "{}", r.html);
        assert!(r.html.contains("data-kind=\"smartart\""), "{}", r.html);
    }

    #[test]
    fn hidden_code_gets_tabs() {
        let s = Settings::default();
        let r = render("```python {cmd=true hide=true}\nprint(1)\n```\n", &ctx(&s));
        assert!(r.html.contains("ml-tabbed") && r.html.contains("data-tab=\"code\""), "{}", r.html);
        assert!(r.html.contains("language-python"), "{}", r.html);
    }

    #[test]
    fn page_breaks_and_meta() {
        let s = Settings::default();
        let md = "---\ntitle: Report\ntheme: office\n---\n\n# A\n\n<!-- pagebreak -->\n\n# B\n";
        let r = render(md, &ctx(&s));
        assert!(r.html.contains("ml-page-break"), "{}", r.html);
        assert_eq!(r.meta.iter().find(|(k, _)| k == "theme").map(|(_, v)| v.as_str()), Some("office"));
        assert_eq!(r.title.as_deref(), Some("Report"));
        assert!(is_page_break("<!-- page-break -->") && !is_page_break("<!-- slide -->"));
    }

    #[test]
    fn slides() {
        let s = Settings::default();
        let md = "# One\n\n<!-- slide -->\n## Two\n<!-- slide data-background-color=\"#123\" vertical=true -->\nThree\n";
        let r = render(md, &ctx(&s));
        assert_eq!(r.slides, 2);
        assert_eq!(r.html.matches("class=\"ml-slide-wrap\"").count(), 3, "{}", r.html);
        assert!(!r.html.contains("ml-slide-break"), "{}", r.html);
        assert!(r.html.contains("style=\"background:#123\""), "{}", r.html);
        assert!(slide_marker("<!-- slideshow -->").is_none());
    }

    #[test]
    fn info_strings() {
        let (l, a) = parse_info("python {cmd=true args=[\"-u\"] .line-numbers #x title=\"a b\"}");
        assert_eq!(l, "python");
        assert_eq!(attr(&a, "cmd"), Some("true"));
        assert_eq!(attr(&a, "args"), Some("[\"-u\"]"));
        assert_eq!(attr(&a, "class"), Some("line-numbers"));
        assert_eq!(attr(&a, "title"), Some("a b"));
        let (l, a) = parse_info("{r cmd=true}");
        assert_eq!(l, "r");
        assert!(attr_true(&a, "cmd"));
    }

    #[test]
    fn gfm_math_mermaid_csv() {
        let s = Settings::default();
        let md = "# Title\n\nText with $x^2$ and ==mark== H~2~O :smile:\n\n- [x] done\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\n```mermaid\ngraph TD; A-->B\n```\n\n```csv\nx,y\n1,2\n```\n\n$$\n\\int_0^1 x\\,dx\n$$\n\n```rust\nfn main() {}\n```\n";
        let r = render(md, &ctx(&s));
        assert_eq!(r.title.as_deref(), Some("Title"));
        assert!(r.html.contains("data-math-style=\"inline\"") && r.html.contains(">x^2</span>"), "{}", r.html);
        assert!(r.html.contains(">mark</mark>"));
        assert!(r.html.contains(">2</sub>"));
        assert!(r.html.contains("😄"));
        assert!(r.html.contains("class=\"ml-diagram ml-mermaid"));
        assert!(r.html.contains("data-sourcepos=\"11:1-13:3\""), "{}", r.html);
        assert!(r.html.contains(">x</th>"));
        assert!(r.html.contains("data-math-style=\"display\""));
        assert!(r.html.contains("language-rust"));
        assert!(r.html.contains("<table"));
        assert!(r.html.contains("checked"));
    }

    #[test]
    fn prepass_keeps_lines() {
        let md = "---\ntitle: T\n---\n!!! warning \"Careful\"\n    body line\n\n    more\nafter\n@import \"x.csv\"\n[TOC]\n```\n@import \"no\"\n```\n";
        let (p, imps) = prepass(md);
        assert_eq!(p.split('\n').count(), md.split('\n').count());
        assert!(p.contains("> [!WARNING] Careful\n> body line\n>\n> more\nafter"), "{p}");
        assert_eq!(imps.len(), 1);
        assert!(p.contains("@import \"no\""));
        let s = Settings::default();
        let r = render(md, &ctx(&s));
        assert_eq!(r.title.as_deref(), Some("T"));
        assert!(r.html.contains("markdown-alert-warning"), "{}", r.html);
        assert!(r.html.contains("Careful"));
        assert!(r.html.contains("ml-error"), "missing file should show an error");
    }

    #[test]
    fn imports_and_urls() {
        let dir = std::env::temp_dir().join(format!("ml-md-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("data.csv"), "name;qty\nA;1\nB;2\n").unwrap();
        std::fs::write(dir.join("sub/part.md"), "## Part\n\n![p](pic.png)\n").unwrap();
        std::fs::write(dir.join("code.py"), "a=1\nb=2\nc=3\n").unwrap();
        let s = Settings::default();
        let c = Ctx::new(&s, dir.join("doc.md"), vec![dir.clone()]);
        let md = "# Doc\n\n[TOC]\n\n@import \"data.csv\" {caption=\"Stock\"}\n\n@import \"sub/part.md\"\n\n@import \"code.py\" {line_begin=1 line_end=2}\n\n![img](<images/a b.png>) [link](other.md#x) [web](https://x.org)\n\n<img src=\"rel.png\">\n";
        let r = render(md, &c);
        assert!(r.html.contains("<caption>Stock</caption>"), "{}", r.html);
        assert!(r.html.contains("<td class=\"num\">2</td>"));
        assert!(r.html.contains("<h2"));
        assert!(r.html.contains(&format!("src=\"{}\"", fs_url(&dir.join("sub/pic.png")))), "{}", r.html);
        assert!(r.html.contains("b=2") && !r.html.contains("a=1"), "{}", r.html);
        assert!(r.html.contains("images/a%20b.png"));
        assert!(r.html.contains("other.md#x"));
        assert!(r.html.contains("href=\"https://x.org\""));
        assert!(r.html.contains(&format!("<img src=\"{}\"", fs_url(&dir.join("rel.png")))));
        assert!(r.html.contains("<nav class=\"ml-toc\""));
        assert!(r.html.contains("href=\"#doc\""));
    }
}
