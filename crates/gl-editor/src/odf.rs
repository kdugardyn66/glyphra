//! OpenDocument Text (.odt) from Markdown, and the parts the other OpenDocument writers share.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use comrak::nodes::TableAlignment;

use crate::docx::esc;
use crate::export::{blocks, entry, stored, zip_entries, Block, Run};

pub(crate) const NS: &str = "xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" xmlns:table=\"urn:oasis:names:tc:opendocument:xmlns:table:1.0\" xmlns:draw=\"urn:oasis:names:tc:opendocument:xmlns:drawing:1.0\" xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:svg=\"urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0\" xmlns:presentation=\"urn:oasis:names:tc:opendocument:xmlns:presentation:1.0\"";

/// The manifest of an ODF package: `mime` and the listed parts.
pub(crate) fn manifest(mime: &str, parts: &[&str]) -> String {
    let mut m = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><manifest:manifest xmlns:manifest=\"urn:oasis:names:tc:opendocument:xmlns:manifest:1.0\" manifest:version=\"1.3\"><manifest:file-entry manifest:full-path=\"/\" manifest:media-type=\"{mime}\"/>");
    for p in parts {
        let _ = write!(m, "<manifest:file-entry manifest:full-path=\"{p}\" manifest:media-type=\"text/xml\"/>");
    }
    m.push_str("</manifest:manifest>");
    m
}

pub(crate) fn meta(title: &str) -> String {
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document-meta {NS} office:version=\"1.3\"><office:meta><dc:title>{}</dc:title><dc:creator>Glyphra</dc:creator></office:meta></office:document-meta>", esc(title))
}

/// Text style names for run looks, collected while writing: `T1`, `T2`…
#[derive(Default)]
pub(crate) struct TextStyles {
    map: BTreeMap<String, String>,
}

impl TextStyles {
    fn name(&mut self, r: &Run) -> Option<String> {
        if !(r.bold || r.italic || r.strike || r.code || r.sup || r.sub || r.link.is_some()) {
            return None;
        }
        let mut props = String::new();
        if r.bold {
            props.push_str(" fo:font-weight=\"bold\"");
        }
        if r.italic {
            props.push_str(" fo:font-style=\"italic\"");
        }
        if r.strike {
            props.push_str(" style:text-line-through-style=\"solid\"");
        }
        if r.code {
            props.push_str(" style:font-name=\"Courier New\" fo:background-color=\"#f2f2f2\"");
        }
        if r.sup {
            props.push_str(" style:text-position=\"super 58%\"");
        }
        if r.sub {
            props.push_str(" style:text-position=\"sub 58%\"");
        }
        if r.link.is_some() {
            props.push_str(" fo:color=\"#0563c1\" style:text-underline-style=\"solid\" style:text-underline-width=\"auto\" style:text-underline-color=\"font-color\"");
        }
        let n = self.map.len() + 1;
        Some(self.map.entry(props).or_insert_with(|| format!("T{n}")).clone())
    }

    pub(crate) fn xml(&self) -> String {
        self.map
            .iter()
            .map(|(props, name)| {
                format!("<style:style style:name=\"{name}\" style:family=\"text\"><style:text-properties{props}/></style:style>")
            })
            .collect()
    }

    pub(crate) fn runs(&mut self, runs: &[Run]) -> String {
        let mut o = String::new();
        for r in runs {
            let mut t = String::new();
            for (i, line) in r.text.split('\n').enumerate() {
                if i > 0 {
                    t.push_str("<text:line-break/>");
                }
                t.push_str(&esc(line).replace("  ", " <text:s/>"));
            }
            let inner = match self.name(r) {
                Some(n) if r.link.is_none() => format!("<text:span text:style-name=\"{n}\">{t}</text:span>"),
                Some(n) => format!("<text:span text:style-name=\"{n}\">{t}</text:span>"),
                None => t,
            };
            match &r.link {
                Some(u) => {
                    let _ = write!(o, "<text:a xlink:type=\"simple\" xlink:href=\"{}\">{inner}</text:a>", esc(u));
                }
                None => o.push_str(&inner),
            }
        }
        o
    }
}

struct W {
    ts: TextStyles,
    body: String,
    lists: u32,
    tables: u32,
    table_styles: String,
}

impl W {
    fn blocks(&mut self, bs: &[Block], quote: bool) {
        for b in bs {
            let pstyle = if quote { "Quotations" } else { "Text_20_body" };
            match b {
                Block::Heading(l, r) => {
                    let x = self.ts.runs(r);
                    let _ = write!(self.body, "<text:h text:style-name=\"Heading_20_{l}\" text:outline-level=\"{l}\">{x}</text:h>");
                }
                Block::Para(r) => {
                    let x = self.ts.runs(r);
                    let _ = write!(self.body, "<text:p text:style-name=\"{pstyle}\">{x}</text:p>");
                }
                Block::Code(c) => {
                    for l in c.split('\n') {
                        let _ = write!(
                            self.body,
                            "<text:p text:style-name=\"Preformatted_20_Text\">{}</text:p>",
                            esc(l).replace("  ", " <text:s/>")
                        );
                    }
                }
                Block::Quote(inner) => self.blocks(inner, true),
                Block::Rule => self.body.push_str("<text:p text:style-name=\"Horizontal_20_Line\"/>"),
                Block::PageBreak => self.body.push_str("<text:p text:style-name=\"PageBreak\"/>"),
                Block::List { ordered, start, items } => {
                    self.lists += 1;
                    let style = if *ordered { "LNum" } else { "LBullet" };
                    let _ = write!(self.body, "<text:list text:style-name=\"{style}\">");
                    self.list_items(*ordered, *start, items);
                    self.body.push_str("</text:list>");
                }
                Block::Table { rows, aligns } => self.table(rows, aligns),
            }
        }
    }

    fn list_items(&mut self, ordered: bool, start: usize, items: &[(Option<bool>, Vec<Block>)]) {
        for (n, (task, inner)) in items.iter().enumerate() {
            let sv = if ordered && n == 0 && start != 1 { format!(" text:start-value=\"{start}\"") } else { String::new() };
            let _ = write!(self.body, "<text:list-item{sv}>");
            let mut first = true;
            for ib in inner {
                match ib {
                    Block::Para(r) => {
                        let mut r = r.clone();
                        if first {
                            if let Some(done) = task {
                                r.insert(0, Run { text: if *done { "\u{2612} " } else { "\u{2610} " }.into(), ..Run::default() });
                            }
                        }
                        let x = self.ts.runs(&r);
                        let _ = write!(self.body, "<text:p text:style-name=\"List_20_Contents\">{x}</text:p>");
                        first = false;
                    }
                    Block::List { ordered, start, items } => {
                        let style = if *ordered { "LNum" } else { "LBullet" };
                        let _ = write!(self.body, "<text:list text:style-name=\"{style}\">");
                        self.list_items(*ordered, *start, items);
                        self.body.push_str("</text:list>");
                    }
                    other => self.blocks(std::slice::from_ref(other), false),
                }
            }
            self.body.push_str("</text:list-item>");
        }
    }

    fn table(&mut self, rows: &[Vec<Vec<Run>>], aligns: &[TableAlignment]) {
        self.tables += 1;
        let t = self.tables;
        let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let _ = write!(self.table_styles, "<style:style style:name=\"Tbl{t}\" style:family=\"table\"><style:table-properties style:width=\"16.5cm\" table:align=\"margins\"/></style:style>");
        let _ = write!(self.body, "<table:table table:name=\"Table{t}\" table:style-name=\"Tbl{t}\"><table:table-column table:number-columns-repeated=\"{cols}\"/>");
        for (ri, row) in rows.iter().enumerate() {
            self.body.push_str(if ri == 0 { "<table:table-header-rows><table:table-row>" } else { "<table:table-row>" });
            for c in 0..cols {
                let runs: Vec<Run> =
                    row.get(c).cloned().unwrap_or_default().into_iter().map(|r| Run { bold: r.bold || ri == 0, ..r }).collect();
                let x = self.ts.runs(&runs);
                let p = match aligns.get(c) {
                    Some(TableAlignment::Right) => "TableRight",
                    Some(TableAlignment::Center) => "TableCenter",
                    _ => "TableCell",
                };
                let cell = if ri == 0 { "CellHead" } else { "CellBody" };
                let _ = write!(self.body, "<table:table-cell table:style-name=\"{cell}\" office:value-type=\"string\"><text:p text:style-name=\"{p}\">{x}</text:p></table:table-cell>");
            }
            self.body.push_str(if ri == 0 { "</table:table-row></table:table-header-rows>" } else { "</table:table-row>" });
        }
        self.body.push_str("</table:table>");
    }
}

const STYLES: &str = concat!(
    "<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document-styles xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" xmlns:text=\"urn:oasis:names:tc:opendocument:xmlns:text:1.0\" xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" office:version=\"1.3\">",
    "<office:font-face-decls><style:font-face style:name=\"Calibri\" svg:font-family=\"Calibri\" xmlns:svg=\"urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0\"/><style:font-face style:name=\"Courier New\" svg:font-family=\"'Courier New'\" xmlns:svg=\"urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0\"/></office:font-face-decls>",
    "<office:styles>",
    "<style:default-style style:family=\"paragraph\"><style:text-properties style:font-name=\"Calibri\" fo:font-size=\"11pt\"/></style:default-style>",
    "<style:style style:name=\"Standard\" style:family=\"paragraph\" style:class=\"text\"/>",
    "<style:style style:name=\"Text_20_body\" style:display-name=\"Text body\" style:family=\"paragraph\" style:parent-style-name=\"Standard\"><style:paragraph-properties fo:margin-top=\"0cm\" fo:margin-bottom=\"0.2cm\" fo:line-height=\"115%\"/></style:style>",
    "<style:style style:name=\"Heading\" style:family=\"paragraph\" style:parent-style-name=\"Standard\" style:next-style-name=\"Text_20_body\"><style:paragraph-properties fo:margin-top=\"0.5cm\" fo:margin-bottom=\"0.2cm\" fo:keep-with-next=\"always\"/><style:text-properties fo:font-weight=\"bold\" fo:color=\"#1f3864\"/></style:style>",
    "<style:style style:name=\"Heading_20_1\" style:display-name=\"Heading 1\" style:family=\"paragraph\" style:parent-style-name=\"Heading\" style:default-outline-level=\"1\"><style:text-properties fo:font-size=\"20pt\"/></style:style>",
    "<style:style style:name=\"Heading_20_2\" style:display-name=\"Heading 2\" style:family=\"paragraph\" style:parent-style-name=\"Heading\" style:default-outline-level=\"2\"><style:text-properties fo:font-size=\"16pt\"/></style:style>",
    "<style:style style:name=\"Heading_20_3\" style:display-name=\"Heading 3\" style:family=\"paragraph\" style:parent-style-name=\"Heading\" style:default-outline-level=\"3\"><style:text-properties fo:font-size=\"13pt\" fo:color=\"#2f5496\"/></style:style>",
    "<style:style style:name=\"Heading_20_4\" style:display-name=\"Heading 4\" style:family=\"paragraph\" style:parent-style-name=\"Heading\" style:default-outline-level=\"4\"><style:text-properties fo:font-size=\"12pt\" fo:font-style=\"italic\"/></style:style>",
    "<style:style style:name=\"Heading_20_5\" style:display-name=\"Heading 5\" style:family=\"paragraph\" style:parent-style-name=\"Heading\" style:default-outline-level=\"5\"><style:text-properties fo:font-size=\"11pt\"/></style:style>",
    "<style:style style:name=\"Heading_20_6\" style:display-name=\"Heading 6\" style:family=\"paragraph\" style:parent-style-name=\"Heading\" style:default-outline-level=\"6\"><style:text-properties fo:font-size=\"11pt\" fo:font-style=\"italic\" fo:font-weight=\"normal\"/></style:style>",
    "<style:style style:name=\"Quotations\" style:family=\"paragraph\" style:parent-style-name=\"Text_20_body\"><style:paragraph-properties fo:margin-left=\"0.8cm\" fo:border-left=\"1.5pt solid #a6a6a6\" fo:padding-left=\"0.3cm\"/><style:text-properties fo:font-style=\"italic\" fo:color=\"#595959\"/></style:style>",
    "<style:style style:name=\"Preformatted_20_Text\" style:display-name=\"Preformatted Text\" style:family=\"paragraph\" style:parent-style-name=\"Standard\"><style:paragraph-properties fo:margin-top=\"0cm\" fo:margin-bottom=\"0cm\" fo:background-color=\"#f2f2f2\"/><style:text-properties style:font-name=\"Courier New\" fo:font-size=\"10pt\"/></style:style>",
    "<style:style style:name=\"List_20_Contents\" style:display-name=\"List Contents\" style:family=\"paragraph\" style:parent-style-name=\"Standard\"><style:paragraph-properties fo:margin-bottom=\"0.1cm\"/></style:style>",
    "<style:style style:name=\"Horizontal_20_Line\" style:display-name=\"Horizontal Line\" style:family=\"paragraph\" style:parent-style-name=\"Standard\"><style:paragraph-properties fo:border-bottom=\"0.75pt solid #999999\" fo:margin-bottom=\"0.3cm\"/></style:style>",
    "<style:style style:name=\"PageBreak\" style:family=\"paragraph\" style:parent-style-name=\"Standard\"><style:paragraph-properties fo:break-before=\"page\"/></style:style>",
    "<style:style style:name=\"TableCell\" style:family=\"paragraph\" style:parent-style-name=\"Standard\"/>",
    "<style:style style:name=\"TableRight\" style:family=\"paragraph\" style:parent-style-name=\"Standard\"><style:paragraph-properties fo:text-align=\"end\"/></style:style>",
    "<style:style style:name=\"TableCenter\" style:family=\"paragraph\" style:parent-style-name=\"Standard\"><style:paragraph-properties fo:text-align=\"center\"/></style:style>",
    "<style:style style:name=\"CellBody\" style:family=\"table-cell\"><style:table-cell-properties fo:padding=\"0.1cm\" fo:border=\"0.5pt solid #bfbfbf\"/></style:style>",
    "<style:style style:name=\"CellHead\" style:family=\"table-cell\"><style:table-cell-properties fo:padding=\"0.1cm\" fo:border=\"0.5pt solid #bfbfbf\" fo:background-color=\"#ededed\"/></style:style>",
    "<text:list-style style:name=\"LBullet\"><text:list-level-style-bullet text:level=\"1\" text:bullet-char=\"•\"><style:list-level-properties text:list-level-position-and-space-mode=\"label-alignment\"><style:list-level-label-alignment text:label-followed-by=\"listtab\" text:list-tab-stop-position=\"1cm\" fo:text-indent=\"-0.6cm\" fo:margin-left=\"1cm\"/></style:list-level-properties></text:list-level-style-bullet><text:list-level-style-bullet text:level=\"2\" text:bullet-char=\"◦\"><style:list-level-properties text:list-level-position-and-space-mode=\"label-alignment\"><style:list-level-label-alignment text:label-followed-by=\"listtab\" text:list-tab-stop-position=\"2cm\" fo:text-indent=\"-0.6cm\" fo:margin-left=\"2cm\"/></style:list-level-properties></text:list-level-style-bullet><text:list-level-style-bullet text:level=\"3\" text:bullet-char=\"▪\"><style:list-level-properties text:list-level-position-and-space-mode=\"label-alignment\"><style:list-level-label-alignment text:label-followed-by=\"listtab\" text:list-tab-stop-position=\"3cm\" fo:text-indent=\"-0.6cm\" fo:margin-left=\"3cm\"/></style:list-level-properties></text:list-level-style-bullet></text:list-style>",
    "<text:list-style style:name=\"LNum\"><text:list-level-style-number text:level=\"1\" style:num-suffix=\".\" style:num-format=\"1\"><style:list-level-properties text:list-level-position-and-space-mode=\"label-alignment\"><style:list-level-label-alignment text:label-followed-by=\"listtab\" text:list-tab-stop-position=\"1cm\" fo:text-indent=\"-0.7cm\" fo:margin-left=\"1cm\"/></style:list-level-properties></text:list-level-style-number><text:list-level-style-number text:level=\"2\" style:num-suffix=\".\" style:num-format=\"a\"><style:list-level-properties text:list-level-position-and-space-mode=\"label-alignment\"><style:list-level-label-alignment text:label-followed-by=\"listtab\" text:list-tab-stop-position=\"2cm\" fo:text-indent=\"-0.7cm\" fo:margin-left=\"2cm\"/></style:list-level-properties></text:list-level-style-number><text:list-level-style-number text:level=\"3\" style:num-suffix=\".\" style:num-format=\"i\"><style:list-level-properties text:list-level-position-and-space-mode=\"label-alignment\"><style:list-level-label-alignment text:label-followed-by=\"listtab\" text:list-tab-stop-position=\"3cm\" fo:text-indent=\"-0.7cm\" fo:margin-left=\"3cm\"/></style:list-level-properties></text:list-level-style-number></text:list-style>",
    "</office:styles>",
    "<office:automatic-styles><style:page-layout style:name=\"pm1\"><style:page-layout-properties fo:page-width=\"21cm\" fo:page-height=\"29.7cm\" fo:margin-top=\"2.5cm\" fo:margin-bottom=\"2.5cm\" fo:margin-left=\"2.5cm\" fo:margin-right=\"2.5cm\"/></style:page-layout></office:automatic-styles>",
    "<office:master-styles><style:master-page style:name=\"Standard\" style:page-layout-name=\"pm1\"/></office:master-styles></office:document-styles>"
);

pub fn to_odt(text: &str, title: &str) -> Result<Vec<u8>, String> {
    let mut w = W { ts: TextStyles::default(), body: String::new(), lists: 0, tables: 0, table_styles: String::new() };
    w.blocks(&blocks(text), false);
    let content = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document-content {NS} office:version=\"1.3\"><office:automatic-styles>{}{}</office:automatic-styles><office:body><office:text>{}</office:text></office:body></office:document-content>",
        w.ts.xml(),
        w.table_styles,
        w.body
    );
    zip_entries(vec![
        stored("mimetype", "application/vnd.oasis.opendocument.text"),
        entry("META-INF/manifest.xml", manifest("application/vnd.oasis.opendocument.text", &["content.xml", "styles.xml", "meta.xml"])),
        entry("content.xml", content),
        entry("styles.xml", STYLES),
        entry("meta.xml", meta(title)),
    ])
}
