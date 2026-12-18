//! Spreadsheet export: every Markdown table becomes a sheet (named after the heading above it).
//! `.xlsx`, `.ods` and `.csv`. Numbers like `1,234.50` and `12%` are written as numbers.

use std::fmt::Write as _;

use crate::docx::esc;
use crate::export::{blocks, entry, plain, stored, zip_entries, Block};
use crate::odf::{manifest, meta, NS};

#[derive(Clone, Debug)]
pub(crate) struct Cell {
    pub text: String,
    pub num: Option<f64>,
    pub pct: bool,
    pub bold: bool,
    pub header: bool,
}

pub(crate) struct Sheet {
    pub name: String,
    pub rows: Vec<Vec<Cell>>,
}

/// A number written the way people write it in a Markdown table, or None.
fn number(s: &str) -> Option<(f64, bool)> {
    let t = s.trim();
    let (t, pct) = match t.strip_suffix('%') {
        Some(x) => (x.trim_end(), true),
        None => (t, false),
    };
    let body = t.strip_prefix(['-', '+', '\u{2212}']).unwrap_or(t);
    if body.is_empty() || !body.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return None;
    }
    let (int, frac) = body.split_once('.').map_or((body, ""), |(a, b)| (a, b));
    let int_ok = if int.contains(',') {
        let parts: Vec<&str> = int.split(',').collect();
        !parts[0].is_empty()
            && parts[0].len() <= 3
            && parts[1..].iter().all(|p| p.len() == 3)
            && int.chars().all(|c| c.is_ascii_digit() || c == ',')
    } else {
        int.chars().all(|c| c.is_ascii_digit())
    };
    if !int_ok || !frac.chars().all(|c| c.is_ascii_digit()) || (body.contains('.') && frac.is_empty()) {
        return None;
    }
    let clean: String = t.chars().filter(|c| *c != ',').map(|c| if c == '\u{2212}' { '-' } else { c }).collect();
    let v: f64 = clean.parse().ok()?;
    Some((if pct { v / 100.0 } else { v }, pct))
}

fn sheet_name(raw: &str, used: &[String], n: usize) -> String {
    let mut s: String = raw.chars().filter(|c| !"[]:*?/\\".contains(*c)).collect::<String>().trim().chars().take(31).collect();
    if s.is_empty() {
        s = format!("Sheet{n}");
    }
    let base = s.clone();
    let mut i = 2;
    while used.iter().any(|u| u.eq_ignore_ascii_case(&s)) {
        let suffix = format!(" {i}");
        s = format!("{}{suffix}", base.chars().take(31 - suffix.len()).collect::<String>());
        i += 1;
    }
    s
}

pub(crate) fn sheets(text: &str) -> Result<Vec<Sheet>, String> {
    let mut out: Vec<Sheet> = Vec::new();
    let mut heading = String::new();
    for b in blocks(text) {
        match b {
            Block::Heading(_, r) => heading = plain(&r),
            Block::Table { rows, .. } => {
                let used: Vec<String> = out.iter().map(|s| s.name.clone()).collect();
                let name = sheet_name(&heading, &used, out.len() + 1);
                let rows = rows
                    .iter()
                    .enumerate()
                    .map(|(ri, r)| {
                        r.iter()
                            .map(|c| {
                                let text = plain(c).trim().to_string();
                                let n = number(&text);
                                Cell {
                                    num: n.map(|x| x.0),
                                    pct: n.is_some_and(|x| x.1),
                                    bold: !c.is_empty() && c.iter().all(|x| x.bold),
                                    header: ri == 0,
                                    text,
                                }
                            })
                            .collect()
                    })
                    .collect();
                out.push(Sheet { name, rows });
                heading.clear();
            }
            _ => {}
        }
    }
    if out.is_empty() {
        return Err("The document has no table to export. A spreadsheet is made of Markdown tables.".into());
    }
    Ok(out)
}

fn col_letters(mut n: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (n % 26) as u8) as char);
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    s
}

fn num_text(v: f64) -> String {
    let s = format!("{v}");
    if s == "-0" {
        "0".into()
    } else {
        s
    }
}

pub fn to_xlsx(text: &str, title: &str) -> Result<Vec<u8>, String> {
    let sheets = sheets(text)?;
    let mut entries = Vec::new();
    let mut ct = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/><Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>");
    let mut wb = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets>");
    let mut rels = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">");
    for (i, s) in sheets.iter().enumerate() {
        let n = i + 1;
        let _ = write!(ct, "<Override PartName=\"/xl/worksheets/sheet{n}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>");
        let _ = write!(wb, "<sheet name=\"{}\" sheetId=\"{n}\" r:id=\"rId{n}\"/>", esc(&s.name));
        let _ = write!(rels, "<Relationship Id=\"rId{n}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet\" Target=\"worksheets/sheet{n}.xml\"/>");
        let cols = s.rows.iter().map(Vec::len).max().unwrap_or(1);
        let mut x = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetViews><sheetView workbookViewId=\"0\"><pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/></sheetView></sheetViews><cols>");
        for c in 0..cols {
            let w = s.rows.iter().filter_map(|r| r.get(c)).map(|c| c.text.chars().count()).max().unwrap_or(8).clamp(8, 60);
            let _ = write!(x, "<col min=\"{}\" max=\"{}\" width=\"{}\" customWidth=\"1\"/>", c + 1, c + 1, w + 2);
        }
        x.push_str("</cols><sheetData>");
        for (ri, r) in s.rows.iter().enumerate() {
            let _ = write!(x, "<row r=\"{}\">", ri + 1);
            for (ci, c) in r.iter().enumerate() {
                if c.text.is_empty() {
                    continue;
                }
                let r_ref = format!("{}{}", col_letters(ci), ri + 1);
                let style = if c.header {
                    1
                } else if c.pct && c.num.is_some() {
                    2
                } else if c.bold {
                    3
                } else {
                    0
                };
                match c.num {
                    Some(v) if !c.header => {
                        let _ = write!(x, "<c r=\"{r_ref}\" s=\"{style}\"><v>{}</v></c>", num_text(v));
                    }
                    _ => {
                        let _ = write!(
                            x,
                            "<c r=\"{r_ref}\" s=\"{style}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>",
                            esc(&c.text)
                        );
                    }
                }
            }
            x.push_str("</row>");
        }
        x.push_str("</sheetData></worksheet>");
        entries.push(entry(&format!("xl/worksheets/sheet{n}.xml"), x));
    }
    ct.push_str("</Types>");
    wb.push_str("</sheets></workbook>");
    let k = sheets.len() + 1;
    let _ = write!(rels, "<Relationship Id=\"rId{k}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/></Relationships>");
    let styles = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts><fills count=\"3\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill><fill><patternFill patternType=\"solid\"><fgColor rgb=\"FFEDEDED\"/></patternFill></fill></fills><borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders><cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"4\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/><xf numFmtId=\"0\" fontId=\"1\" fillId=\"2\" borderId=\"0\" xfId=\"0\" applyFont=\"1\" applyFill=\"1\"/><xf numFmtId=\"10\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/><xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\"/></cellXfs><cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles></styleSheet>";
    let root_rels = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"xl/workbook.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>";
    let core = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title><dc:creator>Glyphra</dc:creator></cp:coreProperties>", esc(title));
    let mut all = vec![
        entry("[Content_Types].xml", ct),
        entry("_rels/.rels", root_rels),
        entry("docProps/core.xml", core),
        entry("xl/workbook.xml", wb),
        entry("xl/_rels/workbook.xml.rels", rels),
        entry("xl/styles.xml", styles),
    ];
    all.extend(entries);
    zip_entries(all)
}

pub fn to_ods(text: &str, title: &str) -> Result<Vec<u8>, String> {
    let sheets = sheets(text)?;
    let mut body = String::new();
    for s in &sheets {
        let cols = s.rows.iter().map(Vec::len).max().unwrap_or(1);
        let _ = write!(
            body,
            "<table:table table:name=\"{}\"><table:table-column table:style-name=\"co\" table:number-columns-repeated=\"{cols}\"/>",
            esc(&s.name)
        );
        for r in &s.rows {
            body.push_str("<table:table-row>");
            for c in 0..cols {
                let Some(cell) = r.get(c) else {
                    body.push_str("<table:table-cell/>");
                    continue;
                };
                let st = if cell.header {
                    "ceh"
                } else if cell.bold {
                    "ceb"
                } else {
                    "ce"
                };
                match cell.num {
                    Some(v) if !cell.header => {
                        let kind = if cell.pct { "percentage" } else { "float" };
                        let _ = write!(body, "<table:table-cell table:style-name=\"{st}\" office:value-type=\"{kind}\" office:value=\"{}\"><text:p>{}</text:p></table:table-cell>", num_text(v), esc(&cell.text));
                    }
                    _ if cell.text.is_empty() => body.push_str("<table:table-cell/>"),
                    _ => {
                        let _ = write!(body, "<table:table-cell table:style-name=\"{st}\" office:value-type=\"string\"><text:p>{}</text:p></table:table-cell>", esc(&cell.text));
                    }
                }
            }
            body.push_str("</table:table-row>");
        }
        body.push_str("</table:table>");
    }
    let content = format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document-content {NS} office:version=\"1.3\"><office:automatic-styles><style:style style:name=\"co\" style:family=\"table-column\"><style:table-column-properties style:column-width=\"3.2cm\"/></style:style><style:style style:name=\"ce\" style:family=\"table-cell\"/><style:style style:name=\"ceb\" style:family=\"table-cell\"><style:text-properties fo:font-weight=\"bold\"/></style:style><style:style style:name=\"ceh\" style:family=\"table-cell\"><style:table-cell-properties fo:background-color=\"#ededed\"/><style:text-properties fo:font-weight=\"bold\"/></style:style></office:automatic-styles><office:body><office:spreadsheet>{body}</office:spreadsheet></office:body></office:document-content>"
    );
    zip_entries(vec![
        stored("mimetype", "application/vnd.oasis.opendocument.spreadsheet"),
        entry("META-INF/manifest.xml", manifest("application/vnd.oasis.opendocument.spreadsheet", &["content.xml", "meta.xml"])),
        entry("content.xml", content),
        entry("meta.xml", meta(title)),
    ])
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// UTF-8 with a byte order mark (spreadsheet programs need it to read accents). With several
/// tables each one follows a line with its name and a blank line separates them.
pub fn to_csv(text: &str) -> String {
    let Ok(sheets) = sheets(text) else { return "\u{feff}".to_string() };
    let mut out = String::from("\u{feff}");
    for (i, s) in sheets.iter().enumerate() {
        if i > 0 {
            out.push_str("\r\n");
        }
        if sheets.len() > 1 {
            let _ = write!(out, "{}\r\n", csv_field(&s.name));
        }
        for r in &s.rows {
            let line: Vec<String> = r
                .iter()
                .map(|c| match c.num {
                    Some(_) if !c.header => csv_field(&c.text.replace(',', "")),
                    _ => csv_field(&c.text),
                })
                .collect();
            out.push_str(&line.join(","));
            out.push_str("\r\n");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_read_like_people_write_them() {
        assert_eq!(number("3,450.00"), Some((3450.0, false)));
        assert_eq!(number("-11.10"), Some((-11.1, false)));
        assert_eq!(number("12%"), Some((0.12, true)));
        assert_eq!(number("1,23"), None);
        assert_eq!(number("2026-10-14"), None);
        assert_eq!(number("Salary"), None);
        assert_eq!(number("5."), None);
    }
}
