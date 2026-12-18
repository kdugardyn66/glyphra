//! Export of a Markdown document to other file formats. [`export`] takes the Markdown text and
//! the name of the format and returns the bytes of the file:
//!
//! | Format | Kinds | Module |
//! |---|---|---|
//! | `docx` | documents | [`crate::docx`] |
//! | `odt`, `txt`, `rtf` | documents | here and [`crate::odf`] |
//! | `xlsx`, `ods`, `csv` | spreadsheets (the Markdown tables) | [`crate::sheets`] |
//! | `pptx`, `odp` | presentations (one slide per `<!-- slide -->`) | [`crate::slides`] |
//! | `epub`, `md` | all | here |
//!
//! Diagrams, charts and equations are written as their source text.

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;

use comrak::nodes::{AstNode, ListType, NodeValue, TableAlignment};
use comrak::{Arena, Options};

use crate::docx::{esc, options};

/// A piece of text with its look.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Run {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub code: bool,
    pub sup: bool,
    pub sub: bool,
    pub link: Option<String>,
}

#[derive(Clone, Debug)]
pub(crate) enum Block {
    Heading(u8, Vec<Run>),
    Para(Vec<Run>),
    List { ordered: bool, start: usize, items: Vec<(Option<bool>, Vec<Block>)> },
    Quote(Vec<Block>),
    Code(String),
    Table { rows: Vec<Vec<Vec<Run>>>, aligns: Vec<TableAlignment> },
    Rule,
    PageBreak,
}

pub(crate) fn plain(runs: &[Run]) -> String {
    runs.iter().map(|r| r.text.as_str()).collect()
}

fn runs_of<'n>(node: &'n AstNode<'n>, base: &Run, out: &mut Vec<Run>) {
    for c in node.children() {
        let v = c.data().value.clone();
        let mut r = base.clone();
        match v {
            NodeValue::Text(t) => out.push(Run { text: t.to_string(), ..r }),
            NodeValue::SoftBreak => out.push(Run { text: " ".into(), ..r }),
            NodeValue::LineBreak => out.push(Run { text: "\n".into(), ..r }),
            NodeValue::Code(cd) => {
                r.code = true;
                out.push(Run { text: cd.literal, ..r });
            }
            NodeValue::Math(m) => {
                r.code = true;
                out.push(Run { text: m.literal, ..r });
            }
            NodeValue::Emph => {
                r.italic = true;
                runs_of(c, &r, out);
            }
            NodeValue::Strong => {
                r.bold = true;
                runs_of(c, &r, out);
            }
            NodeValue::Strikethrough => {
                r.strike = true;
                runs_of(c, &r, out);
            }
            NodeValue::Superscript => {
                r.sup = true;
                runs_of(c, &r, out);
            }
            NodeValue::Subscript => {
                r.sub = true;
                runs_of(c, &r, out);
            }
            NodeValue::Link(l) => {
                if !l.url.is_empty() && !l.url.starts_with('#') {
                    r.link = Some(l.url.clone());
                }
                runs_of(c, &r, out);
            }
            NodeValue::Image(l) => {
                let mut alt = Vec::new();
                runs_of(c, &Run::default(), &mut alt);
                let a = plain(&alt);
                r.italic = true;
                out.push(Run { text: format!("[{}]", if a.is_empty() { l.url.clone() } else { a }), ..r });
            }
            NodeValue::FootnoteReference(f) => {
                r.sup = true;
                out.push(Run { text: format!("[{}]", f.name), ..r });
            }
            NodeValue::HtmlInline(_) | NodeValue::Raw(_) => {}
            _ => runs_of(c, &r, out),
        }
    }
}

fn inline_runs<'n>(node: &'n AstNode<'n>) -> Vec<Run> {
    let mut v = Vec::new();
    runs_of(node, &Run::default(), &mut v);
    v
}

fn blocks_of<'n>(node: &'n AstNode<'n>, out: &mut Vec<Block>, notes: &mut Vec<Block>) {
    for c in node.children() {
        let v = c.data().value.clone();
        match v {
            NodeValue::FrontMatter(_) => {}
            NodeValue::Paragraph => out.push(Block::Para(inline_runs(c))),
            NodeValue::Heading(h) => out.push(Block::Heading(h.level.clamp(1, 6), inline_runs(c))),
            NodeValue::BlockQuote => {
                let mut inner = Vec::new();
                blocks_of(c, &mut inner, notes);
                out.push(Block::Quote(inner));
            }
            NodeValue::Alert(a) => {
                let title = a.title.clone().unwrap_or_else(|| format!("{:?}", a.alert_type));
                let mut inner = vec![Block::Para(vec![Run { text: title, bold: true, ..Run::default() }])];
                blocks_of(c, &mut inner, notes);
                out.push(Block::Quote(inner));
            }
            NodeValue::CodeBlock(cb) => out.push(Block::Code(cb.literal.trim_end_matches('\n').to_string())),
            NodeValue::ThematicBreak => out.push(Block::Rule),
            NodeValue::HtmlBlock(hb) => {
                if hb.literal.contains("<!--") && hb.literal.contains("slide") {
                    out.push(Block::PageBreak);
                }
            }
            NodeValue::List(l) => {
                let mut items = Vec::new();
                for item in c.children() {
                    let task = match item.data().value {
                        NodeValue::TaskItem(t) => Some(t.symbol.is_some()),
                        _ => None,
                    };
                    let mut inner = Vec::new();
                    blocks_of(item, &mut inner, notes);
                    items.push((task, inner));
                }
                out.push(Block::List { ordered: l.list_type == ListType::Ordered, start: l.start, items });
            }
            NodeValue::Table(t) => {
                let rows = c.children().map(|row| row.children().map(inline_runs).collect()).collect();
                out.push(Block::Table { rows, aligns: t.alignments.clone() });
            }
            NodeValue::DescriptionTerm => {
                for p in c.children() {
                    let mut r = inline_runs(p);
                    for x in &mut r {
                        x.bold = true;
                    }
                    out.push(Block::Para(r));
                }
            }
            NodeValue::FootnoteDefinition(d) => {
                let mut runs = vec![Run { text: format!("[{}] ", d.name), sup: true, ..Run::default() }];
                for p in c.children() {
                    runs.extend(inline_runs(p));
                }
                notes.push(Block::Para(runs));
            }
            _ => blocks_of(c, out, notes),
        }
    }
}

/// The blocks of a Markdown text (the front matter is left out).
pub(crate) fn parse_blocks(text: &str, opts: &Options<'_>) -> Vec<Block> {
    let arena = Arena::new();
    let root = comrak::parse_document(&arena, text, opts);
    let mut out = Vec::new();
    let mut notes = Vec::new();
    blocks_of(root, &mut out, &mut notes);
    if !notes.is_empty() {
        out.push(Block::Rule);
        out.extend(notes);
    }
    out
}

pub(crate) fn blocks(text: &str) -> Vec<Block> {
    parse_blocks(text, &options())
}

// ------------------------------------------------------------------------------------- txt

fn txt_blocks(bs: &[Block], indent: &str, out: &mut String) {
    for (i, b) in bs.iter().enumerate() {
        if i > 0 && !matches!(b, Block::List { .. }) || (i > 0 && !matches!(bs[i - 1], Block::List { .. })) {
            out.push('\n');
        }
        let runs_text = |runs: &[Run]| -> String {
            let mut s = String::new();
            for r in runs {
                s.push_str(&r.text);
                if let Some(u) = &r.link {
                    if u != &r.text {
                        let _ = write!(s, " ({u})");
                    }
                }
            }
            s
        };
        match b {
            Block::Heading(l, r) => {
                let t = runs_text(r);
                let _ = writeln!(out, "{indent}{t}");
                if *l <= 2 {
                    let ch = if *l == 1 { '=' } else { '-' };
                    let _ = writeln!(out, "{indent}{}", ch.to_string().repeat(t.chars().count().max(3)));
                }
            }
            Block::Para(r) => {
                for l in runs_text(r).split('\n') {
                    let _ = writeln!(out, "{indent}{l}");
                }
            }
            Block::Code(c) => {
                for l in c.split('\n') {
                    let _ = writeln!(out, "{indent}    {l}");
                }
            }
            Block::Quote(inner) => {
                let mut s = String::new();
                txt_blocks(inner, "", &mut s);
                for l in s.trim_end().split('\n') {
                    let _ = writeln!(out, "{indent}> {l}");
                }
            }
            Block::Rule => {
                let _ = writeln!(out, "{indent}{}", "-".repeat(40));
            }
            Block::PageBreak => {
                let _ = writeln!(out, "{indent}\x0c");
            }
            Block::List { ordered, start, items } => {
                for (n, (task, inner)) in items.iter().enumerate() {
                    let mark = if *ordered { format!("{}.", start + n) } else { "-".into() };
                    let task = match task {
                        Some(true) => "[x] ",
                        Some(false) => "[ ] ",
                        None => "",
                    };
                    let mut s = String::new();
                    txt_blocks(inner, "", &mut s);
                    let pad = " ".repeat(mark.chars().count() + 1);
                    for (k, l) in s.trim_end().split('\n').enumerate() {
                        if k == 0 {
                            let _ = writeln!(out, "{indent}{mark} {task}{l}");
                        } else {
                            let _ = writeln!(out, "{indent}{pad}{l}");
                        }
                    }
                }
            }
            Block::Table { rows, .. } => {
                let cells: Vec<Vec<String>> = rows.iter().map(|r| r.iter().map(|c| plain(c).replace('\n', " ")).collect()).collect();
                let cols = cells.iter().map(Vec::len).max().unwrap_or(0);
                let widths: Vec<usize> =
                    (0..cols).map(|c| cells.iter().filter_map(|r| r.get(c)).map(|s| s.chars().count()).max().unwrap_or(0)).collect();
                for (ri, r) in cells.iter().enumerate() {
                    let line: Vec<String> =
                        (0..cols).map(|c| format!("{:<w$}", r.get(c).map_or("", String::as_str), w = widths[c])).collect();
                    let _ = writeln!(out, "{indent}{}", line.join("  ").trim_end());
                    if ri == 0 {
                        let _ = writeln!(out, "{indent}{}", widths.iter().map(|w| "-".repeat(*w)).collect::<Vec<_>>().join("  "));
                    }
                }
            }
        }
    }
}

pub fn to_txt(text: &str) -> String {
    let mut out = String::new();
    txt_blocks(&blocks(text), "", &mut out);
    out.trim_end().to_string() + "\n"
}

// ------------------------------------------------------------------------------------- rtf

fn rtf_text(s: &str) -> String {
    let mut o = String::new();
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '{' => o.push_str("\\{"),
            '}' => o.push_str("\\}"),
            '\n' => o.push_str("\\line "),
            '\t' => o.push_str("\\tab "),
            c if (c as u32) < 128 => o.push(c),
            c => {
                let mut b = [0u16; 2];
                for u in c.encode_utf16(&mut b) {
                    let _ = write!(o, "\\u{}?", *u as i16);
                }
            }
        }
    }
    o
}

fn rtf_runs(runs: &[Run]) -> String {
    let mut o = String::new();
    for r in runs {
        let mut s = String::from("{");
        if r.code {
            s.push_str("\\f1 ");
        }
        if r.bold {
            s.push_str("\\b ");
        }
        if r.italic {
            s.push_str("\\i ");
        }
        if r.strike {
            s.push_str("\\strike ");
        }
        if r.sup {
            s.push_str("\\super ");
        }
        if r.sub {
            s.push_str("\\sub ");
        }
        let body = rtf_text(&r.text);
        match &r.link {
            Some(u) => {
                let _ = write!(
                    s,
                    "{{\\field{{\\*\\fldinst HYPERLINK \"{}\"}}{{\\fldrslt {{\\ul\\cf1 {body}}}}}}}",
                    u.replace(['\\', '"', '{', '}'], "")
                );
            }
            None => s.push_str(&body),
        }
        s.push('}');
        o.push_str(&s);
    }
    o
}

fn rtf_blocks(bs: &[Block], level: usize, quote: bool, out: &mut String) {
    let left = level * 360 + if quote { 360 } else { 0 };
    let pard = format!("\\pard\\sa120\\li{left}{} ", if quote { "\\i" } else { "" });
    for b in bs {
        match b {
            Block::Heading(l, r) => {
                let size = [40, 32, 28, 26, 24, 22][usize::from(*l - 1)];
                let _ = writeln!(out, "\\pard\\sb240\\sa100\\keepn\\b\\fs{size} {}\\b0\\fs22\\par", rtf_runs(r));
            }
            Block::Para(r) => {
                let _ = writeln!(out, "{pard}{}\\par", rtf_runs(r));
            }
            Block::Code(c) => {
                for l in c.split('\n') {
                    let _ = writeln!(out, "\\pard\\sa0\\li{left}\\f1\\fs20 {}\\f0\\fs22\\par", rtf_text(l));
                }
                out.push_str("\\pard\\sa60\\par\n");
            }
            Block::Quote(inner) => rtf_blocks(inner, level, true, out),
            Block::Rule => out.push_str("\\pard\\brdrb\\brdrs\\brdrw10\\brsp20 \\par\n"),
            Block::PageBreak => out.push_str("\\page\n"),
            Block::List { ordered, start, items } => {
                for (n, (task, inner)) in items.iter().enumerate() {
                    let mark = if *ordered { format!("{}.", start + n) } else { "\u{2022}".to_string() };
                    let task = match task {
                        Some(true) => "\u{2612} ",
                        Some(false) => "\u{2610} ",
                        None => "",
                    };
                    let li = left + 720;
                    let mut first = true;
                    for ib in inner {
                        match ib {
                            Block::Para(r) if first => {
                                let _ = writeln!(
                                    out,
                                    "\\pard\\sa60\\li{li}\\fi-360 {}\\tab {}{}\\par",
                                    rtf_text(&mark),
                                    rtf_text(task),
                                    rtf_runs(r)
                                );
                                first = false;
                            }
                            other => rtf_blocks(std::slice::from_ref(other), level + 2, quote, out),
                        }
                    }
                }
            }
            Block::Table { rows, aligns } => {
                let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
                let cw = 9000 / cols;
                for (ri, row) in rows.iter().enumerate() {
                    out.push_str("\\trowd\\trgaph108");
                    if ri == 0 {
                        out.push_str("\\trhdr");
                    }
                    for c in 0..cols {
                        let _ = write!(out, "\\clbrdrt\\brdrs\\brdrw10\\clbrdrl\\brdrs\\brdrw10\\clbrdrb\\brdrs\\brdrw10\\clbrdrr\\brdrs\\brdrw10{}\\cellx{}", if ri == 0 { "\\clcbpat2" } else { "" }, cw * (c + 1));
                    }
                    for c in 0..cols {
                        let jc = match aligns.get(c) {
                            Some(TableAlignment::Center) => "\\qc",
                            Some(TableAlignment::Right) => "\\qr",
                            _ => "\\ql",
                        };
                        let runs = row.get(c).cloned().unwrap_or_default();
                        let runs: Vec<Run> = runs.into_iter().map(|r| Run { bold: r.bold || ri == 0, ..r }).collect();
                        let _ = write!(out, "\\pard\\intbl{jc} {}\\cell", rtf_runs(&runs));
                    }
                    out.push_str("\\row\n");
                }
                out.push_str("\\pard\\par\n");
            }
        }
    }
}

pub fn to_rtf(text: &str) -> String {
    let mut out = String::from("{\\rtf1\\ansi\\ansicpg1252\\deff0\\uc1{\\fonttbl{\\f0\\fswiss Calibri;}{\\f1\\fmodern Consolas;}}{\\colortbl;\\red5\\green99\\blue193;\\red237\\green237\\blue237;}\\paperw11906\\paperh16838\\margl1418\\margr1418\\margt1418\\margb1418\\fs22\n");
    rtf_blocks(&blocks(text), 0, false, &mut out);
    out.push('}');
    out
}

// ------------------------------------------------------------------------------------- md

/// Standard Markdown: the text as it is, with the slide markers turned into rules and the front
/// matter kept (it is YAML, which most Markdown programs know).
pub fn to_md(text: &str) -> String {
    let mut out = String::new();
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with("<!--") && t.contains("slide") && t.ends_with("-->") {
            out.push_str("---\n");
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

// ------------------------------------------------------------------------------------- zip

/// One file of a package; `stored` files are not compressed (the `mimetype` of ODF and EPUB).
pub(crate) struct Entry {
    pub name: String,
    pub data: Vec<u8>,
    pub stored: bool,
}

pub(crate) fn entry(name: &str, data: impl Into<Vec<u8>>) -> Entry {
    Entry { name: name.to_string(), data: data.into(), stored: false }
}

pub(crate) fn stored(name: &str, data: impl Into<Vec<u8>>) -> Entry {
    Entry { name: name.to_string(), data: data.into(), stored: true }
}

pub(crate) fn zip_entries(entries: Vec<Entry>) -> Result<Vec<u8>, String> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        for e in entries {
            let method = if e.stored { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated };
            z.start_file(&e.name, zip::write::SimpleFileOptions::default().compression_method(method)).map_err(|x| x.to_string())?;
            z.write_all(&e.data).map_err(|x| x.to_string())?;
        }
        z.finish().map_err(|x| x.to_string())?;
    }
    Ok(buf.into_inner())
}

// ------------------------------------------------------------------------------------- epub

pub fn to_epub(text: &str, title: &str, base: Option<&Path>) -> Result<Vec<u8>, String> {
    let arena = Arena::new();
    let opts = options();
    let root = comrak::parse_document(&arena, text, &opts);
    // pictures next to the document go into the book
    let mut media: Vec<(String, Vec<u8>, &'static str)> = Vec::new();
    for n in root.descendants() {
        let mut d = n.data.borrow_mut();
        if let NodeValue::Image(l) = &mut d.value {
            let url = l.url.split(['?', '#']).next().unwrap_or("").replace("%20", " ");
            if url.contains("://") || url.starts_with("data:") || url.is_empty() {
                continue;
            }
            let p = Path::new(&url);
            let full = if p.is_absolute() {
                p.to_path_buf()
            } else if let Some(b) = base {
                b.join(p)
            } else {
                continue;
            };
            let mt = match full.extension().and_then(|e| e.to_str()).map(str::to_lowercase).as_deref() {
                Some("png") => "image/png",
                Some("jpg" | "jpeg") => "image/jpeg",
                Some("gif") => "image/gif",
                Some("svg") => "image/svg+xml",
                _ => continue,
            };
            if let Ok(bytes) = std::fs::read(&full) {
                let ext = mt.rsplit('/').next().unwrap_or("png").replace("svg+xml", "svg");
                let name = format!("images/img{}.{ext}", media.len() + 1);
                l.url = name.clone();
                media.push((name, bytes, mt));
            }
        }
    }
    let mut html = String::new();
    comrak::format_html(root, &opts, &mut html).map_err(|e| e.to_string())?;
    let body = html.replace("<br>", "<br />").replace("<hr>", "<hr />");
    let title = if title.is_empty() { "Document" } else { title };
    let chapter = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<html xmlns=\"http://www.w3.org/1999/xhtml\"><head><meta charset=\"utf-8\"/><title>{}</title><style>body{{font-family:serif;line-height:1.5}}pre,code{{font-family:monospace}}pre{{background:#f2f2f2;padding:.5em;white-space:pre-wrap}}table{{border-collapse:collapse}}td,th{{border:1px solid #bbb;padding:.2em .5em}}img{{max-width:100%}}blockquote{{border-left:3px solid #aaa;margin-left:0;padding-left:1em;color:#555}}</style></head><body>{body}</body></html>",
        esc(title)
    );
    let nav = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<html xmlns=\"http://www.w3.org/1999/xhtml\" xmlns:epub=\"http://www.idpf.org/2007/ops\"><head><meta charset=\"utf-8\"/><title>{}</title></head><body><nav epub:type=\"toc\"><h1>{}</h1><ol><li><a href=\"chapter.xhtml\">{}</a></li></ol></nav></body></html>",
        esc(title),
        esc(title),
        esc(title)
    );
    let mut manifest = String::new();
    for (i, (name, _, mt)) in media.iter().enumerate() {
        let _ = write!(manifest, "<item id=\"img{i}\" href=\"{name}\" media-type=\"{mt}\"/>");
    }
    let opf = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<package xmlns=\"http://www.idpf.org/2007/opf\" version=\"3.0\" unique-identifier=\"id\"><metadata xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:identifier id=\"id\">urn:uuid:{}</dc:identifier><dc:title>{}</dc:title><dc:language>en</dc:language><dc:creator>Glyphra</dc:creator><meta property=\"dcterms:modified\">2000-01-01T00:00:00Z</meta></metadata><manifest><item id=\"nav\" href=\"nav.xhtml\" media-type=\"application/xhtml+xml\" properties=\"nav\"/><item id=\"c1\" href=\"chapter.xhtml\" media-type=\"application/xhtml+xml\"/>{manifest}</manifest><spine><itemref idref=\"c1\"/></spine></package>",
        crate::util::random_token(),
        esc(title)
    );
    let mut entries = vec![
        stored("mimetype", "application/epub+zip"),
        entry("META-INF/container.xml", "<?xml version=\"1.0\"?><container version=\"1.0\" xmlns=\"urn:oasis:names:tc:opendocument:xmlns:container\"><rootfiles><rootfile full-path=\"OEBPS/content.opf\" media-type=\"application/oebps-package+xml\"/></rootfiles></container>"),
        entry("OEBPS/content.opf", opf),
        entry("OEBPS/nav.xhtml", nav),
        entry("OEBPS/chapter.xhtml", chapter),
    ];
    for (name, bytes, _) in media {
        entries.push(entry(&format!("OEBPS/{name}"), bytes));
    }
    zip_entries(entries)
}

/// The bytes of the file for `format`. `base` is the folder that relative picture paths start from.
pub fn export(format: &str, text: &str, title: &str, base: Option<&Path>) -> Result<Vec<u8>, String> {
    match format {
        "docx" => crate::docx::markdown_to_docx(text, title, base),
        "odt" => crate::odf::to_odt(text, title),
        "txt" => Ok(to_txt(text).into_bytes()),
        "rtf" => Ok(to_rtf(text).into_bytes()),
        "xlsx" => crate::sheets::to_xlsx(text, title),
        "ods" => crate::sheets::to_ods(text, title),
        "csv" => Ok(crate::sheets::to_csv(text).into_bytes()),
        "pptx" => crate::slides::to_pptx(text, title),
        "odp" => crate::slides::to_odp(text, title),
        "epub" => to_epub(text, title, base),
        "md" => Ok(to_md(text).into_bytes()),
        other => Err(format!("unknown export format “{other}”")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    const DOC: &str = "---\ntitle: T\n---\n# Title\n\nSome **bold**, *italic*, `code` and a [link](https://example.com) with café ünï.\n\n- one\n- two\n  1. nested\n\n3. three\n\n> quote\n\n```rust\nfn main() {}\n```\n\n| a | b |\n|---|--:|\n| 1,234.5 | 12% |\n| x | **y** |\n\n- [x] done\n";
    const DECK: &str = "---\ntitle: D\n---\n<!-- slide class=\"title\" -->\n\n# Deck\n\nSubtitle\n\nNote: say hi\n\n<!-- slide -->\n\n## Points\n\n- first\n- second\n  - deeper\n\n1. one\n2. two\n\n| k | v |\n|---|--:|\n| a | 1 |\n";

    fn names(b: &[u8]) -> Vec<String> {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).expect("zip");
        (0..z.len()).map(|i| z.by_index(i).expect("entry").name().to_string()).collect()
    }

    fn part(b: &[u8], name: &str) -> String {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).expect("zip");
        let mut s = String::new();
        z.by_name(name).expect("part").read_to_string(&mut s).expect("read");
        s
    }

    #[test]
    fn every_format_is_written() {
        let dir = std::env::var("EXPORT_OUT").ok();
        for (fmt, text) in [
            ("docx", DOC),
            ("odt", DOC),
            ("txt", DOC),
            ("rtf", DOC),
            ("xlsx", DOC),
            ("ods", DOC),
            ("csv", DOC),
            ("pptx", DECK),
            ("odp", DECK),
            ("epub", DOC),
            ("md", DECK),
        ] {
            let b = export(fmt, text, "T & Co", None).unwrap_or_else(|e| panic!("{fmt}: {e}"));
            assert!(!b.is_empty(), "{fmt}");
            if let Some(d) = &dir {
                std::fs::write(format!("{d}/out.{fmt}"), &b).expect("write");
            }
        }
        assert!(export("zzz", "x", "", None).is_err());
    }

    #[test]
    fn odf_and_epub_start_with_an_uncompressed_mimetype() {
        for (fmt, text, mime) in [
            ("odt", DOC, "application/vnd.oasis.opendocument.text"),
            ("ods", DOC, "application/vnd.oasis.opendocument.spreadsheet"),
            ("odp", DECK, "application/vnd.oasis.opendocument.presentation"),
            ("epub", DOC, "application/epub+zip"),
        ] {
            let b = export(fmt, text, "t", None).expect("export");
            assert_eq!(names(&b).first().map(String::as_str), Some("mimetype"), "{fmt}");
            assert_eq!(part(&b, "mimetype"), mime);
            // stored: the text is readable in the raw bytes right after the file name
            assert!(b.windows(mime.len()).any(|w| w == mime.as_bytes()), "{fmt} mimetype is compressed");
        }
    }

    #[test]
    fn text_formats_keep_the_content() {
        let t = to_txt(DOC);
        assert!(t.contains("Title\n=====") && t.contains("- one") && t.contains("3. three") && t.contains("[x] done"));
        assert!(t.contains("link (https://example.com)"));
        let r = to_rtf(DOC);
        assert!(r.starts_with("{\\rtf1") && r.contains("\\b ") && r.contains("caf\\u233?") && r.contains("HYPERLINK"));
        assert_eq!(r.matches('{').count() - r.matches("\\{").count(), r.matches('}').count() - r.matches("\\}").count());
        assert!(to_md(DECK).contains("\n---\n"));
    }

    #[test]
    fn sheets_and_slides_are_found() {
        let x = export("xlsx", DOC, "t", None).expect("xlsx");
        assert!(part(&x, "xl/worksheets/sheet1.xml").contains("<v>1234.5</v>"));
        assert!(part(&x, "xl/worksheets/sheet1.xml").contains("<v>0.12</v>"));
        let c = String::from_utf8(export("csv", DOC, "t", None).expect("csv")).expect("utf8");
        assert!(c.contains("a,b\r\n1234.5,12%\r\n"));
        assert!(export("xlsx", "# no table", "t", None).is_err());
        let p = export("pptx", DECK, "t", None).expect("pptx");
        assert_eq!(names(&p).iter().filter(|n| n.starts_with("ppt/slides/slide") && n.ends_with(".xml")).count(), 2);
        assert!(!part(&p, "ppt/slides/slide1.xml").contains("say hi"));
    }
}
