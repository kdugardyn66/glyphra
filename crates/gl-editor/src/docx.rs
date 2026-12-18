//! Markdown to a Word file (.docx): headings, paragraphs, emphasis, links, lists, quotes, code,
//! tables, local PNG/JPEG pictures and page breaks for slide markers. Diagrams, charts and
//! equations are written as their source text.

use std::fmt::Write as _;
use std::io::Write as _;
use std::path::Path;

use comrak::nodes::{AstNode, ListType, NodeValue, TableAlignment};
use comrak::{Arena, Options};

const W_NS: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:pic=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"";

pub(crate) fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            c if (c as u32) < 32 && c != '\t' && c != '\n' => {}
            c => o.push(c),
        }
    }
    o
}

#[derive(Clone, Copy, Default)]
struct Fmt {
    bold: bool,
    italic: bool,
    strike: bool,
    code: bool,
    sup: bool,
    sub: bool,
    mark: bool,
    link: bool,
}

impl Fmt {
    fn rpr(self) -> String {
        let mut s = String::new();
        if self.link {
            s.push_str("<w:rStyle w:val=\"Hyperlink\"/>");
        }
        if self.code {
            s.push_str("<w:rStyle w:val=\"CodeChar\"/>");
        }
        if self.bold {
            s.push_str("<w:b/>");
        }
        if self.italic {
            s.push_str("<w:i/>");
        }
        if self.strike {
            s.push_str("<w:strike/>");
        }
        if self.mark {
            s.push_str("<w:highlight w:val=\"yellow\"/>");
        }
        if self.sup {
            s.push_str("<w:vertAlign w:val=\"superscript\"/>");
        } else if self.sub {
            s.push_str("<w:vertAlign w:val=\"subscript\"/>");
        }
        if s.is_empty() {
            s
        } else {
            format!("<w:rPr>{s}</w:rPr>")
        }
    }
}

struct Image {
    rid: String,
    name: String,
    bytes: Vec<u8>,
}

struct Builder<'a> {
    base: Option<&'a Path>,
    body: String,
    links: Vec<(String, String)>,
    images: Vec<Image>,
    nums: Vec<u32>, // start values of ordered lists; numId = 2 + index
    footnotes: Vec<String>,
}

fn png_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() > 24 && b.starts_with(&[0x89, b'P', b'N', b'G']) {
        let w = u32::from_be_bytes(b[16..20].try_into().ok()?);
        let h = u32::from_be_bytes(b[20..24].try_into().ok()?);
        return Some((w, h));
    }
    None
}

fn jpeg_size(b: &[u8]) -> Option<(u32, u32)> {
    if !b.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut i = 2;
    while i + 9 < b.len() {
        if b[i] != 0xFF {
            i += 1;
            continue;
        }
        let m = b[i + 1];
        if (0xC0..=0xCF).contains(&m) && !matches!(m, 0xC4 | 0xC8 | 0xCC) {
            let h = u32::from(u16::from_be_bytes([b[i + 5], b[i + 6]]));
            let w = u32::from(u16::from_be_bytes([b[i + 7], b[i + 8]]));
            return Some((w, h));
        }
        let len = usize::from(u16::from_be_bytes([b[i + 2], b[i + 3]]));
        i += 2 + len.max(2);
    }
    None
}

impl Builder<'_> {
    fn run(&self, text: &str, f: Fmt) -> String {
        let mut out = String::new();
        for (n, line) in text.split('\n').enumerate() {
            if n > 0 {
                out.push_str("<w:r><w:br/></w:r>");
            }
            if !line.is_empty() {
                let _ = write!(out, "<w:r>{}<w:t xml:space=\"preserve\">{}</w:t></w:r>", f.rpr(), esc(line));
            }
        }
        out
    }

    fn picture(&mut self, url: &str, alt: &str) -> Option<String> {
        let rel = url.strip_prefix("file://").unwrap_or(url);
        if rel.contains("://") || rel.starts_with("data:") {
            return None;
        }
        let rel = rel.split(['?', '#']).next().unwrap_or(rel);
        let decoded = rel.replace("%20", " ");
        let p = Path::new(&decoded);
        let full = if p.is_absolute() { p.to_path_buf() } else { self.base?.join(p) };
        let bytes = std::fs::read(&full).ok()?;
        let (w, h) = png_size(&bytes).or_else(|| jpeg_size(&bytes))?;
        let ext = if bytes.starts_with(&[0x89]) { "png" } else { "jpeg" };
        let idx = self.images.len() + 1;
        let rid = format!("rIdImg{idx}");
        // pixels at 96 dpi to EMU, at most 6 inches wide
        let (mut cx, mut cy) = (i64::from(w.max(1)) * 9525, i64::from(h.max(1)) * 9525);
        let max = 6 * 914_400;
        if cx > max {
            cy = cy * max / cx;
            cx = max;
        }
        self.images.push(Image { rid: rid.clone(), name: format!("image{idx}.{ext}"), bytes });
        Some(format!(
            "<w:r><w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\"><wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{idx}\" name=\"Picture {idx}\" descr=\"{}\"/><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\"><pic:pic><pic:nvPicPr><pic:cNvPr id=\"{idx}\" name=\"image{idx}\"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed=\"{rid}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm><a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>",
            esc(alt)
        ))
    }

    /// Runs for the inline children of `node`.
    fn inlines<'n>(&mut self, node: &'n AstNode<'n>, f: Fmt) -> String {
        let mut out = String::new();
        for c in node.children() {
            let v = c.data().value.clone();
            match v {
                NodeValue::Text(t) => out.push_str(&self.run(&t, f)),
                NodeValue::SoftBreak => out.push_str(&self.run(" ", f)),
                NodeValue::LineBreak => out.push_str("<w:r><w:br/></w:r>"),
                NodeValue::Code(cd) => out.push_str(&self.run(&cd.literal, Fmt { code: true, ..f })),
                NodeValue::Math(m) => out.push_str(&self.run(&m.literal, Fmt { code: true, ..f })),
                NodeValue::Emph => out.push_str(&self.inlines(c, Fmt { italic: true, ..f })),
                NodeValue::Strong => out.push_str(&self.inlines(c, Fmt { bold: true, ..f })),
                NodeValue::Strikethrough => out.push_str(&self.inlines(c, Fmt { strike: true, ..f })),
                NodeValue::Superscript => out.push_str(&self.inlines(c, Fmt { sup: true, ..f })),
                NodeValue::Subscript => out.push_str(&self.inlines(c, Fmt { sub: true, ..f })),
                NodeValue::Highlight => out.push_str(&self.inlines(c, Fmt { mark: true, ..f })),
                NodeValue::Link(l) => {
                    let inner = self.inlines(c, Fmt { link: true, ..f });
                    if l.url.starts_with('#') || l.url.is_empty() {
                        out.push_str(&inner);
                    } else {
                        let rid = format!("rIdLnk{}", self.links.len() + 1);
                        self.links.push((rid.clone(), l.url.clone()));
                        let _ = write!(out, "<w:hyperlink r:id=\"{rid}\">{inner}</w:hyperlink>");
                    }
                }
                NodeValue::Image(l) => {
                    let mut alt = String::new();
                    text_of(c, &mut alt);
                    match self.picture(&l.url, &alt) {
                        Some(p) => out.push_str(&p),
                        None => {
                            out.push_str(&self.run(&format!("[{}]", if alt.is_empty() { &l.url } else { &alt }), Fmt { italic: true, ..f }))
                        }
                    }
                }
                NodeValue::FootnoteReference(r) => out.push_str(&self.run(&format!("[{}]", r.name), Fmt { sup: true, ..f })),
                NodeValue::ShortCode(s) => out.push_str(&self.run(&s.emoji, f)),
                NodeValue::HtmlInline(_) | NodeValue::Raw(_) => {}
                _ => out.push_str(&self.inlines(c, f)),
            }
        }
        out
    }

    fn para(&mut self, style: &str, ppr_extra: &str, runs: &str) {
        let _ = write!(self.body, "<w:p><w:pPr><w:pStyle w:val=\"{style}\"/>{ppr_extra}</w:pPr>{runs}</w:p>");
    }

    fn blocks<'n>(&mut self, node: &'n AstNode<'n>, quote: bool, indent: u32) {
        for c in node.children() {
            self.block(c, quote, indent);
        }
    }

    fn block<'n>(&mut self, c: &'n AstNode<'n>, quote: bool, indent: u32) {
        let v = c.data().value.clone();
        let ind = if indent > 0 { format!("<w:ind w:left=\"{}\"/>", indent * 360) } else { String::new() };
        let normal = if quote { "Quote" } else { "Normal" };
        match v {
            NodeValue::FrontMatter(_) => {}
            NodeValue::Paragraph => {
                let r = self.inlines(c, Fmt::default());
                self.para(normal, &ind, &r);
            }
            NodeValue::Heading(h) => {
                let r = self.inlines(c, Fmt::default());
                self.para(&format!("Heading{}", h.level.clamp(1, 6)), "", &r);
            }
            NodeValue::BlockQuote => self.blocks(c, true, indent),
            NodeValue::Alert(a) => {
                let title = a.title.clone().unwrap_or_else(|| format!("{:?}", a.alert_type));
                let r = self.run(&title, Fmt { bold: true, ..Fmt::default() });
                self.para("Quote", &ind, &r);
                self.blocks(c, true, indent);
            }
            NodeValue::CodeBlock(cb) => {
                let lit = cb.literal.trim_end_matches('\n');
                for line in lit.split('\n') {
                    let r = self.run(line, Fmt::default());
                    self.para("Code", &ind, &r);
                }
            }
            NodeValue::ThematicBreak => {
                self.body.push_str(
                    "<w:p><w:pPr><w:pBdr><w:bottom w:val=\"single\" w:sz=\"6\" w:space=\"1\" w:color=\"999999\"/></w:pBdr></w:pPr></w:p>",
                );
            }
            NodeValue::HtmlBlock(hb) => {
                if hb.literal.contains("<!--") && hb.literal.contains("slide") {
                    self.body.push_str("<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>");
                }
            }
            NodeValue::List(l) => {
                let ordered = l.list_type == ListType::Ordered;
                let num_id = if ordered {
                    self.nums.push(l.start as u32);
                    1 + self.nums.len() as u32
                } else {
                    1
                };
                self.list(c, num_id, 0, ordered);
            }
            NodeValue::Table(t) => self.table(c, &t.alignments),
            NodeValue::DescriptionList => self.blocks(c, quote, indent),
            NodeValue::DescriptionItem(_) => self.blocks(c, quote, indent),
            NodeValue::DescriptionTerm => {
                for p in c.children() {
                    let r = self.inlines(p, Fmt { bold: true, ..Fmt::default() });
                    self.para(normal, &ind, &r);
                }
            }
            NodeValue::DescriptionDetails => self.blocks(c, quote, indent + 1),
            NodeValue::FootnoteDefinition(d) => {
                let mut runs = self.run(&format!("[{}] ", d.name), Fmt { sup: true, ..Fmt::default() });
                for p in c.children() {
                    runs.push_str(&self.inlines(p, Fmt::default()));
                }
                self.footnotes.push(runs);
            }
            _ => self.blocks(c, quote, indent),
        }
    }

    fn list<'n>(&mut self, list: &'n AstNode<'n>, num_id: u32, level: u32, ordered: bool) {
        for item in list.children() {
            let task = match item.data().value {
                NodeValue::TaskItem(t) => Some(t.symbol.is_some()),
                _ => None,
            };
            let mut first = true;
            for b in item.children() {
                let v = b.data().value.clone();
                match v {
                    NodeValue::List(l) => {
                        let ord = l.list_type == ListType::Ordered;
                        let id = if ord {
                            self.nums.push(l.start as u32);
                            1 + self.nums.len() as u32
                        } else {
                            1
                        };
                        self.list(b, id, (level + 1).min(8), ord);
                    }
                    NodeValue::Paragraph => {
                        let mut r = self.inlines(b, Fmt::default());
                        if first {
                            if let Some(done) = task {
                                r = format!("{}{r}", self.run(if done { "☒ " } else { "☐ " }, Fmt::default()));
                            }
                            let ppr = format!("<w:numPr><w:ilvl w:val=\"{level}\"/><w:numId w:val=\"{num_id}\"/></w:numPr>");
                            self.para("ListParagraph", &ppr, &r);
                            first = false;
                        } else {
                            self.para("Normal", &format!("<w:ind w:left=\"{}\"/>", (level + 1) * 720), &r);
                        }
                    }
                    _ => self.block(b, false, level + 1),
                }
            }
            let _ = ordered;
        }
    }

    fn table<'n>(&mut self, t: &'n AstNode<'n>, aligns: &[TableAlignment]) {
        self.body.push_str("<w:tbl><w:tblPr><w:tblStyle w:val=\"TableGrid\"/><w:tblW w:w=\"5000\" w:type=\"pct\"/></w:tblPr>");
        for (ri, row) in t.children().enumerate() {
            self.body.push_str("<w:tr>");
            if ri == 0 {
                // the header row repeats on every page
                self.body.push_str("<w:trPr><w:tblHeader/></w:trPr>");
            }
            for (ci, cell) in row.children().enumerate() {
                let jc = match aligns.get(ci) {
                    Some(TableAlignment::Center) => "<w:jc w:val=\"center\"/>",
                    Some(TableAlignment::Right) => "<w:jc w:val=\"right\"/>",
                    _ => "",
                };
                let shade = if ri == 0 { "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"EDEDED\"/>" } else { "" };
                let r = self.inlines(cell, Fmt { bold: ri == 0, ..Fmt::default() });
                let _ =
                    write!(self.body, "<w:tc><w:tcPr>{shade}</w:tcPr><w:p><w:pPr><w:pStyle w:val=\"Normal\"/>{jc}</w:pPr>{r}</w:p></w:tc>");
            }
            self.body.push_str("</w:tr>");
        }
        // Word wants a paragraph after a table
        self.body.push_str("</w:tbl><w:p/>");
    }
}

fn text_of<'n>(node: &'n AstNode<'n>, out: &mut String) {
    for c in node.children() {
        match &c.data().value {
            NodeValue::Text(t) => out.push_str(t),
            NodeValue::Code(cd) => out.push_str(&cd.literal),
            _ => text_of(c, out),
        }
    }
}

fn level_xml(kind: &str) -> String {
    let mut s = String::new();
    for l in 0..9u32 {
        let left = 720 * (l + 1);
        if kind == "bullet" {
            let ch = ["•", "◦", "▪"][(l % 3) as usize];
            let _ = write!(s, "<w:lvl w:ilvl=\"{l}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"bullet\"/><w:lvlText w:val=\"{ch}\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{left}\" w:hanging=\"360\"/></w:pPr></w:lvl>");
        } else {
            let fmt = ["decimal", "lowerLetter", "lowerRoman"][(l % 3) as usize];
            let _ = write!(s, "<w:lvl w:ilvl=\"{l}\"><w:start w:val=\"1\"/><w:numFmt w:val=\"{fmt}\"/><w:lvlText w:val=\"%{}.\"/><w:lvlJc w:val=\"left\"/><w:pPr><w:ind w:left=\"{left}\" w:hanging=\"360\"/></w:pPr></w:lvl>", l + 1);
        }
    }
    s
}

const STYLES: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:styles xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">",
    "<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Calibri\" w:hAnsi=\"Calibri\" w:eastAsia=\"Calibri\" w:cs=\"Calibri\"/><w:sz w:val=\"22\"/><w:szCs w:val=\"22\"/><w:lang w:val=\"en-US\"/></w:rPr></w:rPrDefault><w:pPrDefault><w:pPr><w:spacing w:after=\"120\" w:line=\"264\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>",
    "<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>",
    "<w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before=\"360\" w:after=\"120\"/><w:outlineLvl w:val=\"0\"/></w:pPr><w:rPr><w:b/><w:color w:val=\"1F3864\"/><w:sz w:val=\"40\"/></w:rPr></w:style>",
    "<w:style w:type=\"paragraph\" w:styleId=\"Heading2\"><w:name w:val=\"heading 2\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before=\"280\" w:after=\"100\"/><w:outlineLvl w:val=\"1\"/></w:pPr><w:rPr><w:b/><w:color w:val=\"1F3864\"/><w:sz w:val=\"32\"/></w:rPr></w:style>",
    "<w:style w:type=\"paragraph\" w:styleId=\"Heading3\"><w:name w:val=\"heading 3\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:keepNext/><w:spacing w:before=\"240\" w:after=\"80\"/><w:outlineLvl w:val=\"2\"/></w:pPr><w:rPr><w:b/><w:color w:val=\"2F5496\"/><w:sz w:val=\"26\"/></w:rPr></w:style>",
    "<w:style w:type=\"paragraph\" w:styleId=\"Heading4\"><w:name w:val=\"heading 4\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:keepNext/><w:outlineLvl w:val=\"3\"/></w:pPr><w:rPr><w:b/><w:i/><w:color w:val=\"2F5496\"/><w:sz w:val=\"24\"/></w:rPr></w:style>",
    "<w:style w:type=\"paragraph\" w:styleId=\"Heading5\"><w:name w:val=\"heading 5\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:keepNext/><w:outlineLvl w:val=\"4\"/></w:pPr><w:rPr><w:b/><w:color w:val=\"404040\"/></w:rPr></w:style>",
    "<w:style w:type=\"paragraph\" w:styleId=\"Heading6\"><w:name w:val=\"heading 6\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:keepNext/><w:outlineLvl w:val=\"5\"/></w:pPr><w:rPr><w:i/><w:color w:val=\"404040\"/></w:rPr></w:style>",
    "<w:style w:type=\"paragraph\" w:styleId=\"Quote\"><w:name w:val=\"Quote\"/><w:basedOn w:val=\"Normal\"/><w:qFormat/><w:pPr><w:pBdr><w:left w:val=\"single\" w:sz=\"18\" w:space=\"8\" w:color=\"A6A6A6\"/></w:pBdr><w:ind w:left=\"360\"/></w:pPr><w:rPr><w:i/><w:color w:val=\"595959\"/></w:rPr></w:style>",
    "<w:style w:type=\"paragraph\" w:styleId=\"Code\"><w:name w:val=\"Code\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F2F2F2\"/><w:spacing w:after=\"0\" w:line=\"240\" w:lineRule=\"auto\"/></w:pPr><w:rPr><w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\" w:cs=\"Consolas\"/><w:sz w:val=\"20\"/></w:rPr></w:style>",
    "<w:style w:type=\"paragraph\" w:styleId=\"ListParagraph\"><w:name w:val=\"List Paragraph\"/><w:basedOn w:val=\"Normal\"/><w:qFormat/><w:pPr><w:spacing w:after=\"60\"/></w:pPr></w:style>",
    "<w:style w:type=\"character\" w:styleId=\"CodeChar\"><w:name w:val=\"Code Char\"/><w:rPr><w:rFonts w:ascii=\"Consolas\" w:hAnsi=\"Consolas\" w:cs=\"Consolas\"/><w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"F2F2F2\"/></w:rPr></w:style>",
    "<w:style w:type=\"character\" w:styleId=\"Hyperlink\"><w:name w:val=\"Hyperlink\"/><w:rPr><w:color w:val=\"0563C1\"/><w:u w:val=\"single\"/></w:rPr></w:style>",
    "<w:style w:type=\"table\" w:default=\"1\" w:styleId=\"TableNormal\"><w:name w:val=\"Normal Table\"/><w:tblPr><w:tblInd w:w=\"0\" w:type=\"dxa\"/><w:tblCellMar><w:top w:w=\"0\" w:type=\"dxa\"/><w:left w:w=\"108\" w:type=\"dxa\"/><w:bottom w:w=\"0\" w:type=\"dxa\"/><w:right w:w=\"108\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr></w:style>",
    "<w:style w:type=\"table\" w:styleId=\"TableGrid\"><w:name w:val=\"Table Grid\"/><w:basedOn w:val=\"TableNormal\"/><w:tblPr><w:tblBorders><w:top w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"BFBFBF\"/><w:left w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"BFBFBF\"/><w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"BFBFBF\"/><w:right w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"BFBFBF\"/><w:insideH w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"BFBFBF\"/><w:insideV w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"BFBFBF\"/></w:tblBorders></w:tblPr></w:style>",
    "</w:styles>"
);

pub(crate) fn options() -> Options<'static> {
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
    e.shortcodes = true;
    o.parse.relaxed_tasklist_matching = true;
    o
}

/// The document as a .docx file. `base` is the folder that relative picture paths start from.
pub fn markdown_to_docx(text: &str, title: &str, base: Option<&Path>) -> Result<Vec<u8>, String> {
    let arena = Arena::new();
    let root = comrak::parse_document(&arena, text, &options());
    let mut b = Builder { base, body: String::new(), links: Vec::new(), images: Vec::new(), nums: Vec::new(), footnotes: Vec::new() };
    b.blocks(root, false, 0);
    let notes = std::mem::take(&mut b.footnotes);
    if !notes.is_empty() {
        b.body.push_str(
            "<w:p><w:pPr><w:pBdr><w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"1\" w:color=\"BFBFBF\"/></w:pBdr></w:pPr></w:p>",
        );
        for n in notes {
            b.para("Normal", "", &n);
        }
    }
    let document = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:document {W_NS}><w:body>{}<w:sectPr><w:pgSz w:w=\"11906\" w:h=\"16838\"/><w:pgMar w:top=\"1418\" w:right=\"1418\" w:bottom=\"1418\" w:left=\"1418\" w:header=\"709\" w:footer=\"709\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>",
        b.body
    );
    let mut numbering = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><w:numbering xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\">");
    let _ = write!(
        numbering,
        "<w:abstractNum w:abstractNumId=\"0\"><w:multiLevelType w:val=\"hybridMultilevel\"/>{}</w:abstractNum>",
        level_xml("bullet")
    );
    let _ = write!(
        numbering,
        "<w:abstractNum w:abstractNumId=\"1\"><w:multiLevelType w:val=\"hybridMultilevel\"/>{}</w:abstractNum>",
        level_xml("decimal")
    );
    numbering.push_str("<w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num>");
    for (i, start) in b.nums.iter().enumerate() {
        let _ = write!(numbering, "<w:num w:numId=\"{}\"><w:abstractNumId w:val=\"1\"/><w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"{start}\"/></w:lvlOverride></w:num>", i + 2);
    }
    numbering.push_str("</w:numbering>");
    let mut rels = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rIdSt\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/><Relationship Id=\"rIdNum\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering\" Target=\"numbering.xml\"/>");
    for (id, url) in &b.links {
        let _ = write!(rels, "<Relationship Id=\"{id}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink\" Target=\"{}\" TargetMode=\"External\"/>", esc(url));
    }
    for im in &b.images {
        let _ = write!(rels, "<Relationship Id=\"{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/image\" Target=\"media/{}\"/>", im.rid, im.name);
    }
    rels.push_str("</Relationships>");
    let types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Default Extension=\"png\" ContentType=\"image/png\"/><Default Extension=\"jpeg\" ContentType=\"image/jpeg\"/><Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/><Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/><Override PartName=\"/word/numbering.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml\"/><Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/></Types>";
    let root_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>";
    let core = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title><dc:creator>Glyphra</dc:creator></cp:coreProperties>",
        esc(title)
    );

    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut z = zip::ZipWriter::new(&mut buf);
        let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut put = |name: &str, data: &[u8]| -> Result<(), String> {
            z.start_file(name, o).map_err(|e| e.to_string())?;
            z.write_all(data).map_err(|e| e.to_string())
        };
        put("[Content_Types].xml", types.as_bytes())?;
        put("_rels/.rels", root_rels.as_bytes())?;
        put("docProps/core.xml", core.as_bytes())?;
        put("word/document.xml", document.as_bytes())?;
        put("word/styles.xml", STYLES.as_bytes())?;
        put("word/numbering.xml", numbering.as_bytes())?;
        put("word/_rels/document.xml.rels", rels.as_bytes())?;
        for im in &b.images {
            put(&format!("word/media/{}", im.name), &im.bytes)?;
        }
        z.finish().map_err(|e| e.to_string())?;
    }
    Ok(buf.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    fn part(bytes: &[u8], name: &str) -> String {
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("zip");
        let mut s = String::new();
        z.by_name(name).expect("part").read_to_string(&mut s).expect("read");
        s
    }

    #[test]
    fn writes_a_word_file_with_the_main_block_types() {
        let md = "---\ntitle: T\n---\n# Title\n\nSome **bold**, *italic* and `code` with a [link](https://example.com).\n\n- one\n- two\n  1. nested\n\n3. three\n\n> quote\n\n```rust\nfn main() {}\n```\n\n| a | b |\n|---|--:|\n| 1 | 2 |\n\n<!-- slide -->\n\n- [x] done\n";
        let docx = markdown_to_docx(md, "T & Co", None).expect("docx");
        let d = part(&docx, "word/document.xml");
        assert!(d.contains("w:val=\"Heading1\""));
        assert!(d.contains("<w:b/>") && d.contains("<w:i/>"));
        assert!(d.contains("<w:hyperlink"));
        assert!(d.contains("w:val=\"Quote\"") && d.contains("w:val=\"Code\""));
        assert!(d.contains("<w:tbl>") && d.contains("w:type=\"page\""));
        assert!(d.contains("☒ "));
        assert!(!d.contains("title: T"));
        assert!(part(&docx, "word/_rels/document.xml.rels").contains("https://example.com"));
        assert!(part(&docx, "word/numbering.xml").contains("w:startOverride w:val=\"3\""));
        assert!(part(&docx, "docProps/core.xml").contains("T &amp; Co"));
    }

    #[test]
    fn embeds_local_pictures() {
        let dir = tempfile::tempdir().expect("dir");
        // 1x1 PNG
        let png: &[u8] = &[
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D, 0x49, 0x48, 0x44, 0x52, 0, 0, 0, 1, 0, 0, 0, 1, 8, 6, 0, 0, 0,
            0x1F, 0x15, 0xC4, 0x89, 0, 0, 0, 0x0D, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0xF8, 0xFF, 0xFF, 0x3F, 0, 5, 0xFE, 2, 0xFE,
            0xA7, 0x35, 0x81, 0x84, 0, 0, 0, 0, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60,
        ];
        std::fs::write(dir.path().join("p.png"), png).expect("write");
        let docx = markdown_to_docx("![pic](p.png)\n", "x", Some(dir.path())).expect("docx");
        assert!(part(&docx, "word/document.xml").contains("a:blip"));
        let mut z = zip::ZipArchive::new(std::io::Cursor::new(&docx)).expect("zip");
        assert!(z.by_name("word/media/image1.png").is_ok());
    }
}
