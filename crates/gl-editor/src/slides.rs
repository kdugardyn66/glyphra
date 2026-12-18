//! Presentation export: `.pptx` and `.odp`. Every `<!-- slide -->` marker starts a slide; the first
//! heading of a slide is its title and the rest is the body (text, lists, tables). Speaker notes
//! (`Note:` lines), pictures and the theme of the deck are not carried over.

use std::fmt::Write as _;

use comrak::nodes::TableAlignment;

use crate::docx::esc;
use crate::export::{blocks, entry, plain, stored, zip_entries, Block, Run};
use crate::odf::{manifest, meta, TextStyles, NS};

pub(crate) struct Slide {
    pub title: String,
    pub body: Vec<Block>,
}

fn is_marker(line: &str) -> bool {
    let t = line.trim();
    t.starts_with("<!--") && t.ends_with("-->") && t[4..].trim_start().starts_with("slide")
}

fn strip_front_matter(text: &str) -> &str {
    if let Some(rest) = text.strip_prefix("---\n") {
        if let Some(i) = rest.find("\n---") {
            let after = &rest[i + 4..];
            return after.split_once('\n').map_or("", |x| x.1);
        }
    }
    text
}

pub(crate) fn slides(text: &str) -> Vec<Slide> {
    let text = strip_front_matter(text);
    let mut chunks: Vec<String> = vec![String::new()];
    for line in text.lines() {
        if is_marker(line) {
            chunks.push(String::new());
        } else if let Some(c) = chunks.last_mut() {
            c.push_str(line);
            c.push('\n');
        }
    }
    let mut out = Vec::new();
    for c in chunks {
        if c.trim().is_empty() {
            continue;
        }
        let mut body = blocks(&c);
        let title = match body.iter().position(|b| matches!(b, Block::Heading(..))) {
            Some(i) => match body.remove(i) {
                Block::Heading(_, r) => plain(&r),
                _ => String::new(),
            },
            None => String::new(),
        };
        // speaker notes stay out of the slide
        body.retain(|b| !matches!(b, Block::Para(r) if plain(r).trim_start().starts_with("Note:")));
        body.retain(|b| !matches!(b, Block::Rule | Block::PageBreak));
        out.push(Slide { title, body });
    }
    if out.is_empty() {
        out.push(Slide { title: String::new(), body: Vec::new() });
    }
    out
}

// ------------------------------------------------------------------------------------- pptx

fn a_runs(runs: &[Run], size: u32, force_bold: bool, mono: bool) -> String {
    let mut o = String::new();
    for r in runs {
        for (i, line) in r.text.split('\n').enumerate() {
            if i > 0 {
                o.push_str("<a:br/>");
            }
            if line.is_empty() {
                continue;
            }
            let mut attrs = format!("lang=\"en-US\" sz=\"{size}\" dirty=\"0\"");
            if r.bold || force_bold {
                attrs.push_str(" b=\"1\"");
            }
            if r.italic {
                attrs.push_str(" i=\"1\"");
            }
            if r.strike {
                attrs.push_str(" strike=\"sngStrike\"");
            }
            if r.sup {
                attrs.push_str(" baseline=\"30000\"");
            } else if r.sub {
                attrs.push_str(" baseline=\"-25000\"");
            }
            if r.link.is_some() {
                attrs.push_str(" u=\"sng\"");
            }
            let font = if mono || r.code { "<a:latin typeface=\"Consolas\"/><a:cs typeface=\"Consolas\"/>" } else { "" };
            let _ = write!(o, "<a:r><a:rPr {attrs}>{font}</a:rPr><a:t>{}</a:t></a:r>", esc(line));
        }
    }
    o
}

struct Paras {
    xml: String,
    lines: usize,
}

fn a_paras(bs: &[Block], level: usize, size: u32, p: &mut Paras) {
    for b in bs {
        match b {
            Block::Heading(_, r) => {
                let _ = write!(p.xml, "<a:p><a:pPr marL=\"0\" indent=\"0\"><a:buNone/></a:pPr>{}</a:p>", a_runs(r, size, true, false));
                p.lines += 1;
            }
            Block::Para(r) => {
                let _ = write!(
                    p.xml,
                    "<a:p><a:pPr marL=\"{}\" indent=\"0\"><a:buNone/></a:pPr>{}</a:p>",
                    level * 342_900,
                    a_runs(r, size, false, false)
                );
                p.lines += 1;
            }
            Block::Quote(inner) => a_paras(inner, level, size, p),
            Block::Code(c) => {
                for l in c.split('\n') {
                    let _ = write!(
                        p.xml,
                        "<a:p><a:pPr marL=\"{}\" indent=\"0\"><a:buNone/></a:pPr>{}</a:p>",
                        level * 342_900,
                        a_runs(&[Run { text: l.to_string(), ..Run::default() }], size.saturating_sub(200), false, true)
                    );
                    p.lines += 1;
                }
            }
            Block::List { ordered, start, items } => {
                for (n, (task, inner)) in items.iter().enumerate() {
                    let mut first = true;
                    for ib in inner {
                        match ib {
                            Block::Para(r) => {
                                let mut r = r.clone();
                                if first {
                                    if let Some(done) = task {
                                        r.insert(0, Run { text: if *done { "\u{2612} " } else { "\u{2610} " }.into(), ..Run::default() });
                                    }
                                    let bu = if *ordered {
                                        format!(
                                            "<a:buFont typeface=\"+mj-lt\"/><a:buAutoNum type=\"arabicPeriod\" startAt=\"{}\"/>",
                                            start + n
                                        )
                                    } else {
                                        "<a:buFont typeface=\"Arial\"/><a:buChar char=\"•\"/>".to_string()
                                    };
                                    let _ = write!(
                                        p.xml,
                                        "<a:p><a:pPr marL=\"{}\" indent=\"-285750\">{bu}</a:pPr>{}</a:p>",
                                        342_900 * (level + 1),
                                        a_runs(&r, size, false, false)
                                    );
                                } else {
                                    let _ = write!(
                                        p.xml,
                                        "<a:p><a:pPr marL=\"{}\" indent=\"0\"><a:buNone/></a:pPr>{}</a:p>",
                                        342_900 * (level + 1),
                                        a_runs(&r, size, false, false)
                                    );
                                }
                                p.lines += 1;
                                first = false;
                            }
                            other => a_paras(std::slice::from_ref(other), level + 1, size, p),
                        }
                    }
                }
            }
            Block::Table { .. } | Block::Rule | Block::PageBreak => {}
        }
    }
}

fn a_table(rows: &[Vec<Vec<Run>>], aligns: &[TableAlignment], x: i64, y: i64, w: i64, id: u32, size: u32) -> String {
    let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
    let cw = w / cols as i64;
    let rh = 420_000_i64;
    let mut s = format!("<p:graphicFrame><p:nvGraphicFramePr><p:cNvPr id=\"{id}\" name=\"Table {id}\"/><p:cNvGraphicFramePr><a:graphicFrameLocks noGrp=\"1\"/></p:cNvGraphicFramePr><p:nvPr/></p:nvGraphicFramePr><p:xfrm><a:off x=\"{x}\" y=\"{y}\"/><a:ext cx=\"{w}\" cy=\"{}\"/></p:xfrm><a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/table\"><a:tbl><a:tblPr firstRow=\"1\"/><a:tblGrid>", rh * rows.len() as i64);
    for _ in 0..cols {
        let _ = write!(s, "<a:gridCol w=\"{cw}\"/>");
    }
    s.push_str("</a:tblGrid>");
    let ln = |t: &str| format!("<a:{t} w=\"6350\"><a:solidFill><a:srgbClr val=\"BFBFBF\"/></a:solidFill></a:{t}>");
    for (ri, row) in rows.iter().enumerate() {
        let _ = write!(s, "<a:tr h=\"{rh}\">");
        for c in 0..cols {
            let algn = match aligns.get(c) {
                Some(TableAlignment::Right) => "r",
                Some(TableAlignment::Center) => "ctr",
                _ => "l",
            };
            let runs = row.get(c).cloned().unwrap_or_default();
            let fill = if ri == 0 { "<a:solidFill><a:srgbClr val=\"EDEDED\"/></a:solidFill>" } else { "" };
            let _ = write!(s, "<a:tc><a:txBody><a:bodyPr/><a:lstStyle/><a:p><a:pPr algn=\"{algn}\"/>{}</a:p></a:txBody><a:tcPr>{}{}{}{}{fill}</a:tcPr></a:tc>", a_runs(&runs, size, ri == 0, false), ln("lnL"), ln("lnR"), ln("lnT"), ln("lnB"));
        }
        s.push_str("</a:tr>");
    }
    s.push_str("</a:tbl></a:graphicData></a:graphic></p:graphicFrame>");
    s
}

const NS_P: &str = "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\"";
const GROUP: &str = "<p:nvGrpSpPr><p:cNvPr id=\"1\" name=\"\"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/><a:chOff x=\"0\" y=\"0\"/><a:chExt cx=\"0\" cy=\"0\"/></a:xfrm></p:grpSpPr>";
const TITLE_BOX: (i64, i64, i64, i64) = (609_600, 365_760, 10_972_800, 1_000_000);
const BODY_BOX: (i64, i64, i64, i64) = (609_600, 1_500_000, 10_972_800, 4_700_000);

fn ph_sp(id: u32, name: &str, ph: &str, b: (i64, i64, i64, i64), anchor: &str, inner: &str) -> String {
    format!("<p:sp><p:nvSpPr><p:cNvPr id=\"{id}\" name=\"{name}\"/><p:cNvSpPr><a:spLocks noGrp=\"1\"/></p:cNvSpPr><p:nvPr><p:ph {ph}/></p:nvPr></p:nvSpPr><p:spPr><a:xfrm><a:off x=\"{}\" y=\"{}\"/><a:ext cx=\"{}\" cy=\"{}\"/></a:xfrm></p:spPr><p:txBody><a:bodyPr anchor=\"{anchor}\"><a:normAutofit/></a:bodyPr><a:lstStyle/>{inner}</p:txBody></p:sp>", b.0, b.1, b.2, b.3)
}

const THEME: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><a:theme xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" name=\"Glyphra\"><a:themeElements><a:clrScheme name=\"Glyphra\"><a:dk1><a:srgbClr val=\"1F1F1F\"/></a:dk1><a:lt1><a:srgbClr val=\"FFFFFF\"/></a:lt1><a:dk2><a:srgbClr val=\"1F3864\"/></a:dk2><a:lt2><a:srgbClr val=\"EDEDED\"/></a:lt2><a:accent1><a:srgbClr val=\"0F766E\"/></a:accent1><a:accent2><a:srgbClr val=\"2F5496\"/></a:accent2><a:accent3><a:srgbClr val=\"C55A11\"/></a:accent3><a:accent4><a:srgbClr val=\"7F7F7F\"/></a:accent4><a:accent5><a:srgbClr val=\"BF9000\"/></a:accent5><a:accent6><a:srgbClr val=\"548235\"/></a:accent6><a:hlink><a:srgbClr val=\"0563C1\"/></a:hlink><a:folHlink><a:srgbClr val=\"954F72\"/></a:folHlink></a:clrScheme><a:fontScheme name=\"Glyphra\"><a:majorFont><a:latin typeface=\"Calibri\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:majorFont><a:minorFont><a:latin typeface=\"Calibri\"/><a:ea typeface=\"\"/><a:cs typeface=\"\"/></a:minorFont></a:fontScheme><a:fmtScheme name=\"Glyphra\"><a:fillStyleLst><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:fillStyleLst><a:lnStyleLst><a:ln w=\"6350\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln><a:ln w=\"12700\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln><a:ln w=\"19050\"><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:ln></a:lnStyleLst><a:effectStyleLst><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle><a:effectStyle><a:effectLst/></a:effectStyle></a:effectStyleLst><a:bgFillStyleLst><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></a:bgFillStyleLst></a:fmtScheme></a:themeElements></a:theme>";

pub fn to_pptx(text: &str, title: &str) -> Result<Vec<u8>, String> {
    let slides = slides(text);
    let mut entries = Vec::new();
    let mut ct = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/ppt/presentation.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.presentation.main+xml\"/><Override PartName=\"/ppt/slideMasters/slideMaster1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideMaster+xml\"/><Override PartName=\"/ppt/slideLayouts/slideLayout1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slideLayout+xml\"/><Override PartName=\"/ppt/theme/theme1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.theme+xml\"/><Override PartName=\"/docProps/core.xml\" ContentType=\"application/vnd.openxmlformats-package.core-properties+xml\"/>");
    let mut pres_rels = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster\" Target=\"slideMasters/slideMaster1.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme\" Target=\"theme/theme1.xml\"/>");
    let mut id_list = String::new();
    for (i, s) in slides.iter().enumerate() {
        let n = i + 1;
        let _ = write!(ct, "<Override PartName=\"/ppt/slides/slide{n}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.presentationml.slide+xml\"/>");
        let _ = write!(pres_rels, "<Relationship Id=\"rId{}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slide\" Target=\"slides/slide{n}.xml\"/>", n + 2);
        let _ = write!(id_list, "<p:sldId id=\"{}\" r:id=\"rId{}\"/>", 255 + n, n + 2);

        let tables: Vec<&Block> = s.body.iter().filter(|b| matches!(b, Block::Table { .. })).collect();
        let mut paras = Paras { xml: String::new(), lines: 0 };
        let probe = |size| {
            let mut p = Paras { xml: String::new(), lines: 0 };
            a_paras(&s.body, 0, size, &mut p);
            p.lines
        };
        let lines = probe(2400);
        let size = if lines <= 7 {
            2400
        } else if lines <= 10 {
            2000
        } else if lines <= 14 {
            1600
        } else {
            1400
        };
        a_paras(&s.body, 0, size, &mut paras);
        let mut tree = String::from(GROUP);
        let t_runs = if s.title.is_empty() {
            String::from("<a:p><a:endParaRPr lang=\"en-US\"/></a:p>")
        } else {
            format!("<a:p><a:r><a:rPr lang=\"en-US\" sz=\"3600\" b=\"1\" dirty=\"0\"/><a:t>{}</a:t></a:r></a:p>", esc(&s.title))
        };
        tree.push_str(&ph_sp(2, "Title", "type=\"title\"", TITLE_BOX, "b", &t_runs));
        let mut next_id = 3;
        let body_box = if tables.is_empty() {
            BODY_BOX
        } else if paras.lines == 0 {
            (BODY_BOX.0, BODY_BOX.1, BODY_BOX.2, 0)
        } else {
            (BODY_BOX.0, BODY_BOX.1, BODY_BOX.2, 1_700_000)
        };
        if paras.lines > 0 {
            tree.push_str(&ph_sp(next_id, "Content", "type=\"body\" idx=\"1\"", body_box, "t", &paras.xml));
            next_id += 1;
        }
        let mut ty = if paras.lines > 0 && !tables.is_empty() { BODY_BOX.1 + 1_800_000 } else { BODY_BOX.1 };
        for t in tables {
            if let Block::Table { rows, aligns } = t {
                tree.push_str(&a_table(rows, aligns, BODY_BOX.0, ty, BODY_BOX.2, next_id, if rows.len() > 8 { 1200 } else { 1600 }));
                next_id += 1;
                ty += 420_000 * rows.len() as i64 + 200_000;
            }
        }
        let slide = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><p:sld {NS_P}><p:cSld><p:spTree>{tree}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sld>");
        entries.push(entry(&format!("ppt/slides/slide{n}.xml"), slide));
        entries.push(entry(&format!("ppt/slides/_rels/slide{n}.xml.rels"), "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout\" Target=\"../slideLayouts/slideLayout1.xml\"/></Relationships>"));
    }
    ct.push_str("</Types>");
    pres_rels.push_str("</Relationships>");
    let presentation = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><p:presentation {NS_P}><p:sldMasterIdLst><p:sldMasterId id=\"2147483648\" r:id=\"rId1\"/></p:sldMasterIdLst><p:sldIdLst>{id_list}</p:sldIdLst><p:sldSz cx=\"12192000\" cy=\"6858000\"/><p:notesSz cx=\"6858000\" cy=\"9144000\"/></p:presentation>");
    let master_shapes = format!(
        "{}{}",
        ph_sp(2, "Title", "type=\"title\"", TITLE_BOX, "b", "<a:p><a:r><a:rPr lang=\"en-US\"/><a:t>Title</a:t></a:r></a:p>"),
        ph_sp(3, "Body", "type=\"body\" idx=\"1\"", BODY_BOX, "t", "<a:p><a:r><a:rPr lang=\"en-US\"/><a:t>Text</a:t></a:r></a:p>")
    );
    let master = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><p:sldMaster {NS_P}><p:cSld><p:bg><p:bgRef idx=\"1001\"><a:schemeClr val=\"bg1\"/></p:bgRef></p:bg><p:spTree>{GROUP}{master_shapes}</p:spTree></p:cSld><p:clrMap bg1=\"lt1\" tx1=\"dk1\" bg2=\"lt2\" tx2=\"dk2\" accent1=\"accent1\" accent2=\"accent2\" accent3=\"accent3\" accent4=\"accent4\" accent5=\"accent5\" accent6=\"accent6\" hlink=\"hlink\" folHlink=\"folHlink\"/><p:sldLayoutIdLst><p:sldLayoutId id=\"2147483649\" r:id=\"rId1\"/></p:sldLayoutIdLst><p:txStyles><p:titleStyle><a:lvl1pPr algn=\"l\"><a:defRPr sz=\"3600\" b=\"1\"><a:solidFill><a:schemeClr val=\"tx2\"/></a:solidFill><a:latin typeface=\"+mj-lt\"/></a:defRPr></a:lvl1pPr></p:titleStyle><p:bodyStyle><a:lvl1pPr marL=\"0\" indent=\"0\"><a:buNone/><a:defRPr sz=\"2400\"><a:solidFill><a:schemeClr val=\"tx1\"/></a:solidFill><a:latin typeface=\"+mn-lt\"/></a:defRPr></a:lvl1pPr></p:bodyStyle><p:otherStyle><a:lvl1pPr><a:defRPr sz=\"1800\"/></a:lvl1pPr></p:otherStyle></p:txStyles></p:sldMaster>");
    let layout = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><p:sldLayout {NS_P} type=\"obj\" preserve=\"1\"><p:cSld name=\"Title and Content\"><p:spTree>{GROUP}{master_shapes}</p:spTree></p:cSld><p:clrMapOvr><a:masterClrMapping/></p:clrMapOvr></p:sldLayout>");
    let core = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><cp:coreProperties xmlns:cp=\"http://schemas.openxmlformats.org/package/2006/metadata/core-properties\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\"><dc:title>{}</dc:title><dc:creator>Glyphra</dc:creator></cp:coreProperties>", esc(title));
    let mut all = vec![
        entry("[Content_Types].xml", ct),
        entry("_rels/.rels", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"ppt/presentation.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties\" Target=\"docProps/core.xml\"/></Relationships>"),
        entry("docProps/core.xml", core),
        entry("ppt/presentation.xml", presentation),
        entry("ppt/_rels/presentation.xml.rels", pres_rels),
        entry("ppt/slideMasters/slideMaster1.xml", master),
        entry("ppt/slideMasters/_rels/slideMaster1.xml.rels", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideLayout\" Target=\"../slideLayouts/slideLayout1.xml\"/><Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme\" Target=\"../theme/theme1.xml\"/></Relationships>"),
        entry("ppt/slideLayouts/slideLayout1.xml", layout),
        entry("ppt/slideLayouts/_rels/slideLayout1.xml.rels", "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?><Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/slideMaster\" Target=\"../slideMasters/slideMaster1.xml\"/></Relationships>"),
        entry("ppt/theme/theme1.xml", THEME),
    ];
    all.extend(entries);
    zip_entries(all)
}

// ------------------------------------------------------------------------------------- odp

struct OdpW {
    ts: TextStyles,
    xml: String,
}

impl OdpW {
    fn blocks(&mut self, bs: &[Block]) {
        for b in bs {
            match b {
                Block::Heading(_, r) | Block::Para(r) => {
                    let x = self.ts.runs(r);
                    let _ = write!(self.xml, "<text:p>{x}</text:p>");
                }
                Block::Quote(inner) => self.blocks(inner),
                Block::Code(c) => {
                    for l in c.split('\n') {
                        let _ = write!(self.xml, "<text:p text:style-name=\"PCode\">{}</text:p>", esc(l).replace("  ", " <text:s/>"));
                    }
                }
                Block::List { ordered, start, items } => self.list(*ordered, *start, items),
                Block::Table { .. } | Block::Rule | Block::PageBreak => {}
            }
        }
    }

    fn list(&mut self, ordered: bool, start: usize, items: &[(Option<bool>, Vec<Block>)]) {
        let _ = write!(self.xml, "<text:list text:style-name=\"{}\">", if ordered { "LNum" } else { "LBullet" });
        for (n, (task, inner)) in items.iter().enumerate() {
            let sv = if ordered && n == 0 && start != 1 { format!(" text:start-value=\"{start}\"") } else { String::new() };
            let _ = write!(self.xml, "<text:list-item{sv}>");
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
                        let _ = write!(self.xml, "<text:p>{x}</text:p>");
                        first = false;
                    }
                    Block::List { ordered, start, items } => self.list(*ordered, *start, items),
                    other => self.blocks(std::slice::from_ref(other)),
                }
            }
            self.xml.push_str("</text:list-item>");
        }
        self.xml.push_str("</text:list>");
    }

    fn table(&mut self, rows: &[Vec<Vec<Run>>], aligns: &[TableAlignment]) {
        let cols = rows.iter().map(Vec::len).max().unwrap_or(1).max(1);
        let _ = write!(self.xml, "<table:table><table:table-column table:number-columns-repeated=\"{cols}\"/>");
        for (ri, row) in rows.iter().enumerate() {
            self.xml.push_str("<table:table-row>");
            for c in 0..cols {
                let runs: Vec<Run> =
                    row.get(c).cloned().unwrap_or_default().into_iter().map(|r| Run { bold: r.bold || ri == 0, ..r }).collect();
                let x = self.ts.runs(&runs);
                let p = match aligns.get(c) {
                    Some(TableAlignment::Right) => "PRight",
                    Some(TableAlignment::Center) => "PCenter",
                    _ => "PCell",
                };
                let _ = write!(self.xml, "<table:table-cell table:style-name=\"{}\" office:value-type=\"string\"><text:p text:style-name=\"{p}\">{x}</text:p></table:table-cell>", if ri == 0 { "CHead" } else { "CBody" });
            }
            self.xml.push_str("</table:table-row>");
        }
        self.xml.push_str("</table:table>");
    }
}

pub fn to_odp(text: &str, title: &str) -> Result<Vec<u8>, String> {
    let slides = slides(text);
    let mut w = OdpW { ts: TextStyles::default(), xml: String::new() };
    for (i, s) in slides.iter().enumerate() {
        let n = i + 1;
        let _ = write!(w.xml, "<draw:page draw:name=\"Slide {n}\" draw:style-name=\"dp1\" draw:master-page-name=\"Default\">");
        let t = if s.title.is_empty() { String::new() } else { esc(&s.title) };
        let _ = write!(w.xml, "<draw:frame draw:style-name=\"gr1\" draw:layer=\"layout\" svg:width=\"25.2cm\" svg:height=\"2.4cm\" svg:x=\"1.4cm\" svg:y=\"0.9cm\" presentation:class=\"title\"><draw:text-box><text:p text:style-name=\"PTitle\">{t}</text:p></draw:text-box></draw:frame>");
        let tables: Vec<&Block> = s.body.iter().filter(|b| matches!(b, Block::Table { .. })).collect();
        let text_blocks: Vec<Block> = s.body.iter().filter(|b| !matches!(b, Block::Table { .. })).cloned().collect();
        let mut y = 3.6_f64;
        if !text_blocks.is_empty() {
            let h = if tables.is_empty() { 10.8 } else { 4.0 };
            let _ = write!(w.xml, "<draw:frame draw:style-name=\"gr1\" draw:layer=\"layout\" svg:width=\"25.2cm\" svg:height=\"{h}cm\" svg:x=\"1.4cm\" svg:y=\"3.6cm\" presentation:class=\"outline\"><draw:text-box>");
            w.blocks(&text_blocks);
            w.xml.push_str("</draw:text-box></draw:frame>");
            y += h + 0.4;
        }
        for t in tables {
            if let Block::Table { rows, aligns } = t {
                let h = 0.9 * rows.len() as f64;
                let _ = write!(w.xml, "<draw:frame draw:style-name=\"gr1\" draw:layer=\"layout\" svg:width=\"25.2cm\" svg:height=\"{h}cm\" svg:x=\"1.4cm\" svg:y=\"{y}cm\">");
                w.table(rows, aligns);
                w.xml.push_str("</draw:frame>");
                y += h + 0.4;
            }
        }
        w.xml.push_str("</draw:page>");
    }
    let list_styles = "<text:list-style style:name=\"LBullet\"><text:list-level-style-bullet text:level=\"1\" text:bullet-char=\"•\"><style:list-level-properties text:space-before=\"0.4cm\" text:min-label-width=\"0.6cm\"/></text:list-level-style-bullet><text:list-level-style-bullet text:level=\"2\" text:bullet-char=\"◦\"><style:list-level-properties text:space-before=\"1.4cm\" text:min-label-width=\"0.6cm\"/></text:list-level-style-bullet><text:list-level-style-bullet text:level=\"3\" text:bullet-char=\"▪\"><style:list-level-properties text:space-before=\"2.4cm\" text:min-label-width=\"0.6cm\"/></text:list-level-style-bullet></text:list-style><text:list-style style:name=\"LNum\"><text:list-level-style-number text:level=\"1\" style:num-suffix=\".\" style:num-format=\"1\"><style:list-level-properties text:space-before=\"0.4cm\" text:min-label-width=\"0.7cm\"/></text:list-level-style-number><text:list-level-style-number text:level=\"2\" style:num-suffix=\".\" style:num-format=\"a\"><style:list-level-properties text:space-before=\"1.4cm\" text:min-label-width=\"0.7cm\"/></text:list-level-style-number></text:list-style>";
    let auto = format!(
        "{}<style:style style:name=\"dp1\" style:family=\"drawing-page\"/><style:style style:name=\"gr1\" style:family=\"graphic\"><style:graphic-properties draw:stroke=\"none\" draw:fill=\"none\" draw:auto-grow-height=\"false\" draw:textarea-vertical-align=\"top\"/></style:style><style:style style:name=\"PTitle\" style:family=\"paragraph\"><style:text-properties fo:font-size=\"32pt\" fo:font-weight=\"bold\" fo:color=\"#1f3864\"/></style:style><style:style style:name=\"PCode\" style:family=\"paragraph\"><style:text-properties style:font-name=\"Courier New\" fo:font-size=\"16pt\"/></style:style><style:style style:name=\"PCell\" style:family=\"paragraph\"><style:text-properties fo:font-size=\"14pt\"/></style:style><style:style style:name=\"PRight\" style:family=\"paragraph\"><style:paragraph-properties fo:text-align=\"end\"/><style:text-properties fo:font-size=\"14pt\"/></style:style><style:style style:name=\"PCenter\" style:family=\"paragraph\"><style:paragraph-properties fo:text-align=\"center\"/><style:text-properties fo:font-size=\"14pt\"/></style:style><style:style style:name=\"CBody\" style:family=\"table-cell\"><style:table-cell-properties fo:padding=\"0.1cm\" fo:border=\"0.5pt solid #bfbfbf\" fo:background-color=\"#ffffff\"/></style:style><style:style style:name=\"CHead\" style:family=\"table-cell\"><style:table-cell-properties fo:padding=\"0.1cm\" fo:border=\"0.5pt solid #bfbfbf\" fo:background-color=\"#ededed\"/></style:style>{list_styles}",
        w.ts.xml()
    );
    let content = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document-content {NS} office:version=\"1.3\"><office:automatic-styles>{auto}</office:automatic-styles><office:body><office:presentation>{}</office:presentation></office:body></office:document-content>", w.xml);
    let styles = "<?xml version=\"1.0\" encoding=\"UTF-8\"?><office:document-styles xmlns:office=\"urn:oasis:names:tc:opendocument:xmlns:office:1.0\" xmlns:style=\"urn:oasis:names:tc:opendocument:xmlns:style:1.0\" xmlns:fo=\"urn:oasis:names:tc:opendocument:xmlns:xsl-fo-compatible:1.0\" xmlns:svg=\"urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0\" office:version=\"1.3\"><office:font-face-decls><style:font-face style:name=\"Courier New\" svg:font-family=\"'Courier New'\"/><style:font-face style:name=\"Calibri\" svg:font-family=\"Calibri\"/></office:font-face-decls><office:styles><style:default-style style:family=\"paragraph\"><style:text-properties style:font-name=\"Calibri\" fo:font-size=\"20pt\"/></style:default-style></office:styles><office:automatic-styles><style:page-layout style:name=\"pm1\"><style:page-layout-properties fo:page-width=\"28cm\" fo:page-height=\"15.75cm\" fo:margin-top=\"0cm\" fo:margin-bottom=\"0cm\" fo:margin-left=\"0cm\" fo:margin-right=\"0cm\"/></style:page-layout></office:automatic-styles><office:master-styles><style:master-page style:name=\"Default\" style:page-layout-name=\"pm1\"/></office:master-styles></office:document-styles>";
    zip_entries(vec![
        stored("mimetype", "application/vnd.oasis.opendocument.presentation"),
        entry(
            "META-INF/manifest.xml",
            manifest("application/vnd.oasis.opendocument.presentation", &["content.xml", "styles.xml", "meta.xml"]),
        ),
        entry("content.xml", content),
        entry("styles.xml", styles),
        entry("meta.xml", meta(title)),
    ])
}
