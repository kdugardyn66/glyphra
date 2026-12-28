//! The reference features of a document, done on the AST after the main pass: captions and their
//! numbers, cross-references, footnotes and endnotes, citations with a bibliography, the table of
//! figures and the table of authorities.
//!
//! Text conventions (all plain Markdown, so the source stays readable):
//! * caption: a paragraph `Figure: Sales per quarter {#fig-sales}` (labels Figure, Table, Equation, Listing, Chart);
//! * cross-reference: an empty link `[](#fig-sales "label")`; the title says what is shown (label, caption, text,
//!   number, page, pos), `+pos` adds above/below, `nolink` leaves out the link;
//! * footnote `[^1]` with `[^1]: text`; endnote `[^en1]` with `[^en1]: text`; a label that starts with a symbol is the mark itself;
//! * citation `[@key, p. 3; @other]`, bibliography `[BIBLIOGRAPHY]`;
//! * `<toa category="Cases" authority="Brown">marked text</toa>` (or the older `<!--toa:Cases|Brown v. Board-->`) marks an authority, `[TOA]` lists them; `[TOF Figure]` lists captions.

use super::*;
use crate::refs::{self, Source, Style};
use comrak::arena_tree::Node;
use comrak::nodes::{Ast, LineColumn};

const LABELS: &[&str] = &["Figure", "Table", "Equation", "Listing", "Chart"];
pub(super) const CITE_TOKEN: &str = "<span data-mlcite=\"";
pub(super) const REF_TOKEN: &str = "<!--mlref:";
const TOA_ORDER: &[&str] = &["Cases", "Statutes", "Other Authorities", "Rules", "Treatises", "Regulations", "Constitutional Provisions"];

fn new_node<'a>(arena: &'a Arena<'a>, v: NodeValue) -> &'a AstNode<'a> {
    arena.alloc(Node::new(RefCell::new(Ast::new(v, LineColumn { line: 0, column: 0 }))))
}

fn html_block<'a>(arena: &'a Arena<'a>, html: String) -> &'a AstNode<'a> {
    new_node(arena, NodeValue::HtmlBlock(NodeHtmlBlock { block_type: 6, literal: html }))
}

fn set_inline(node: &AstNode, html: String) {
    while let Some(c) = node.first_child() {
        c.detach();
    }
    node.data_mut().value = NodeValue::HtmlInline(html);
}

struct Caption {
    label: String,
    n: usize,
    id: String,
    text: String,
    line: usize,
}

struct Note {
    name: String,
    endnote: bool,
    mark: String,
    section: usize,
    page: usize,
    block: usize,
    /// the node of the block that holds the reference
    holder: usize,
    /// ready-made content (citations of a footnote style); else taken from the definition
    html: Option<String>,
    line: usize,
}

struct Counters {
    n: usize,
    section: usize,
    page: usize,
}

fn meta_get<'m>(meta: &'m [(String, String)], k: &str) -> Option<&'m str> {
    meta.iter().find(|(key, _)| key.eq_ignore_ascii_case(k)).map(|(_, v)| v.as_str()).filter(|v| !v.is_empty())
}

fn toc_pages_html(headings: &[Heading]) -> String {
    let min = headings.iter().map(|h| h.level).min().unwrap_or(1);
    let mut h = String::from("<nav class=\"ml-toc ml-toc-pages\">");
    for hd in headings {
        h.push_str(&format!(
            "<div class=\"ml-toc-row t{}\" style=\"--lvl:{}\"><a href=\"#{id}\"><span class=\"ml-toc-t\">{}</span><span class=\"ml-lead\"></span><span class=\"ml-pg\" data-pageof=\"{id}\">·</span></a></div>",
            hd.level,
            hd.level - min,
            escape_html(&hd.text),
            id = escape_html(&hd.id)
        ));
    }
    h.push_str("</nav>");
    h
}

pub(super) fn toc_html_pages(headings: &[Heading]) -> String {
    if headings.is_empty() {
        return "<nav class=\"ml-toc\"><p class=\"ml-note\">(no headings)</p></nav>".into();
    }
    toc_pages_html(headings)
}

/// The words after a `Label:` at the start of a caption paragraph.
fn caption_label(first: &str) -> Option<(&'static str, &str)> {
    for l in LABELS {
        if let Some(rest) = first.strip_prefix(l).and_then(|r| r.strip_prefix(':')) {
            return Some((l, rest.trim_start()));
        }
    }
    None
}

fn split_cite(item: &str) -> Option<(String, String)> {
    let item = item.trim().trim_start_matches('-');
    let item = item.strip_prefix('@')?;
    let end = item.find(|c: char| c == ',' || c.is_whitespace()).unwrap_or(item.len());
    let key = item[..end].trim().to_string();
    if key.is_empty() {
        return None;
    }
    Some((key, item[end..].trim_start_matches(',').trim().to_string()))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn run<'a>(
    ctx: &Ctx,
    arena: &'a Arena<'a>,
    root: &'a AstNode<'a>,
    opts: &Options,
    headings: &[Heading],
    meta: &[(String, String)],
    front_matter: &str,
    tokens: &[(&'a AstNode<'a>, String)],
) {
    let sources = refs::parse_sources(front_matter);
    let style = Style::from_key(meta_get(meta, "citation-style").unwrap_or("iso690"));
    let fn_loc = meta_get(meta, "footnotes").unwrap_or("page").to_string();
    let en_loc = meta_get(meta, "endnotes").unwrap_or("document").to_string();
    let setting = |foot: bool, k: &str, d: &str| {
        meta_get(meta, &format!("{}-{k}", if foot { "footnote" } else { "endnote" })).unwrap_or(d).to_string()
    };
    let start_of = |foot: bool| setting(foot, "start", "1").parse::<usize>().unwrap_or(1).max(1);

    let nodes: Vec<&'a AstNode<'a>> = root.descendants().collect();
    // quick exit: nothing of this in the document
    let any = nodes.iter().any(|n| {
        matches!(
            &n.data().value,
            NodeValue::FootnoteReference(_)
                | NodeValue::FootnoteDefinition(_)
                | NodeValue::Paragraph
                | NodeValue::HtmlInline(_)
                | NodeValue::Link(_)
        )
    }) || !tokens.is_empty();
    if !any {
        return;
    }

    let mut captions: Vec<Caption> = Vec::new();
    let mut counts: HashMap<&'static str, usize> = HashMap::new();
    let mut notes: Vec<Note> = Vec::new();
    let mut defs: HashMap<String, &'a AstNode<'a>> = HashMap::new();
    let mut xrefs: Vec<&'a AstNode<'a>> = Vec::new();
    let mut cited: Vec<String> = Vec::new(); // sources in the order of their first citation
    let mut toa: Vec<(String, String, String)> = Vec::new(); // category, text, id
    let mut h1_nodes: Vec<&'a AstNode<'a>> = Vec::new();
    let mut page_nodes: Vec<&'a AstNode<'a>> = Vec::new();
    let mut c = [Counters { n: 0, section: 0, page: 0 }, Counters { n: 0, section: 0, page: 0 }]; // footnotes, endnotes
    let mut section = 0usize;
    let mut page = 0usize;
    // the top-level block each node sits in (to put "below text" notes after it)
    let top_of = |n: &'a AstNode<'a>| {
        let mut cur = n;
        while let Some(p) = cur.parent() {
            if p.parent().is_none() {
                return cur;
            }
            cur = p;
        }
        cur
    };
    let node_key = |n: &AstNode| n as *const AstNode as usize;
    let mut holders: HashMap<usize, &'a AstNode<'a>> = HashMap::new();

    for &node in &nodes {
        let value = node.data().value.clone();
        match value {
            NodeValue::Heading(h) if h.level == 1 => {
                section += 1;
                h1_nodes.push(node);
            }
            NodeValue::HtmlBlock(hb) => {
                if hb.literal.contains("class=\"ml-page-break\"") {
                    page += 1;
                    page_nodes.push(node);
                }
                let t = hb.literal.trim().to_string();
                if t.starts_with("<!--toa:") {
                    if let Some(html) = toa_mark(&t, &mut toa) {
                        replace_with_html(node, html);
                    }
                }
            }
            NodeValue::HtmlInline(s) => {
                if let Some(content) = s.strip_prefix(CITE_TOKEN).and_then(|r| r.strip_suffix("\">")) {
                    let content = util::html_unescape(content);
                    let content = content.as_str();
                    // the closing </span> of the tag goes
                    if let Some(next) = node.next_sibling() {
                        if matches!(&next.data().value, NodeValue::HtmlInline(t) if t == "</span>") {
                            next.detach();
                        }
                    }
                    let mut items: Vec<(&Source, usize, String)> = Vec::new();
                    let mut missing: Vec<String> = Vec::new();
                    for part in content.split(';') {
                        let Some((key, loc)) = split_cite(part) else { continue };
                        match sources.iter().find(|x| x.id == key) {
                            Some(src) => {
                                let pos = cited.iter().position(|k| *k == key).unwrap_or_else(|| {
                                    cited.push(key.clone());
                                    cited.len() - 1
                                });
                                items.push((src, pos + 1, loc));
                            }
                            None => missing.push(key),
                        }
                    }
                    let mut html = String::new();
                    if style.footnote() {
                        // OSCOLA: the citation is a footnote with the full reference
                        for (src, _, loc) in &items {
                            let idx = if page_or_section_restart(&setting(true, "numbering", "continuous"), &mut c[0], section, page) {
                                1
                            } else {
                                c[0].n + 1
                            };
                            c[0].n = idx;
                            let number = start_of(true) - 1 + idx;
                            let mark = refs::number_with_format(&setting(true, "number", "dec"), &setting(true, "format", ""), number);
                            let name = format!("cite{}", notes.len() + 1);
                            let holder = top_of(node);
                            holders.insert(node_key(holder), holder);
                            html.push_str(&format!(
                                "<sup class=\"ml-fn\" id=\"fnref-{name}\"><a href=\"#fn-{name}\">{}</a></sup>",
                                escape_html(&mark)
                            ));
                            notes.push(Note {
                                name,
                                endnote: false,
                                mark,
                                section,
                                page,
                                block: node_key(holder),
                                holder: node_key(holder),
                                html: Some(refs::oscola_note(src, loc)),
                                line: node.data().sourcepos.start.line,
                            });
                        }
                    } else if !items.is_empty() {
                        let refs_: Vec<(&Source, usize, &str)> = items.iter().map(|(s, n, l)| (*s, *n, l.as_str())).collect();
                        let text = refs::cite_text(style, &refs_);
                        html.push_str(&format!(
                            "<span class=\"ml-cite\"><a href=\"#bib-{}\">{}</a></span>",
                            escape_html(&items[0].0.id),
                            escape_html(&text)
                        ));
                    }
                    for k in missing {
                        html.push_str(&format!(
                            "<span class=\"ml-cite-missing\" title=\"No source with this name\">[?{}]</span>",
                            escape_html(&k)
                        ));
                    }
                    set_inline(node, html);
                } else if s.starts_with("<!--toa:") {
                    if let Some(html) = toa_mark(s.trim(), &mut toa) {
                        set_inline(node, html);
                    }
                } else if s.starts_with("<toa ") || s.starts_with("<toa>") {
                    // <toa category="Cases" authority="Short name">marked text</toa>
                    if let Some(html) = toa_tag(s.trim(), &mut toa) {
                        set_inline(node, html);
                    }
                } else if s.trim() == "</toa>" {
                    node.detach();
                }
            }
            NodeValue::FootnoteReference(r) => {
                let endnote = r.name.len() > 2 && r.name.starts_with("en") && r.name[2..].chars().all(|ch| ch.is_ascii_digit());
                let existing = notes.iter().find(|n| n.name == r.name).map(|n| n.mark.clone());
                let custom = r.name.chars().next().map(|ch| !ch.is_alphanumeric()).unwrap_or(false);
                let mark = if let Some(m) = existing {
                    m
                } else {
                    let foot = !endnote;
                    let k = if foot { 0 } else { 1 };
                    let mode = setting(foot, "numbering", "continuous");
                    let m = if custom {
                        r.name.clone()
                    } else {
                        let idx = if page_or_section_restart(&mode, &mut c[k], section, page) { 1 } else { c[k].n + 1 };
                        c[k].n = idx;
                        let number = start_of(foot) - 1 + idx;
                        refs::number_with_format(
                            &setting(foot, "number", if foot { "dec" } else { "lr" }),
                            &setting(foot, "format", ""),
                            number,
                        )
                    };
                    let holder = top_of(node);
                    holders.insert(node_key(holder), holder);
                    notes.push(Note {
                        name: r.name.clone(),
                        endnote,
                        mark: m.clone(),
                        section,
                        page,
                        block: node_key(holder),
                        holder: node_key(holder),
                        html: None,
                        line: node.data().sourcepos.start.line,
                    });
                    m
                };
                let id = escape_html(&r.name);
                set_inline(
                    node,
                    format!(
                        "<sup class=\"ml-fn{}\" id=\"fnref-{id}\"><a href=\"#fn-{id}\">{}</a></sup>",
                        if endnote { " ml-en" } else { "" },
                        escape_html(&mark)
                    ),
                );
            }
            NodeValue::FootnoteDefinition(d) => {
                defs.insert(d.name.clone(), node);
            }
            NodeValue::Link(l) => {
                if l.url.starts_with('#') && node.first_child().is_none() {
                    xrefs.push(node);
                }
            }
            NodeValue::Paragraph => {
                let Some(first) = node.first_child() else { continue };
                let NodeValue::Text(t) = first.data().value.clone() else { continue };
                let Some((label, rest)) = caption_label(&t) else { continue };
                if rest.is_empty() && first.next_sibling().is_none() {
                    continue;
                }
                let rest = rest.to_string();
                // an explicit id at the end: {#fig-sales}
                let mut id = None;
                if let Some(last) = node.last_child() {
                    let last_val = last.data().value.clone();
                    if let NodeValue::Text(lt) = last_val {
                        let lt: &str = &lt;
                        if let (Some(i), true) = (lt.rfind("{#"), lt.trim_end().ends_with('}')) {
                            let name = lt[i + 2..lt.trim_end().len() - 1].trim().to_string();
                            if !name.is_empty() && name.chars().all(|ch| ch.is_alphanumeric() || matches!(ch, '-' | '_' | ':' | '.')) {
                                id = Some(name);
                                let keep = lt[..i].trim_end().to_string();
                                last.data_mut().value = NodeValue::Text(keep.into());
                            }
                        }
                    }
                }
                // strip the label from the first text
                let first_now = match first.data().value.clone() {
                    NodeValue::Text(t) => t.to_string(),
                    _ => t.to_string(),
                };
                let after = caption_label(&first_now).map(|(_, r)| r.to_string()).unwrap_or(rest);
                first.data_mut().value = NodeValue::Text(after.into());
                let n = counts.entry(label).or_insert(0);
                *n += 1;
                let n = *n;
                let id = id.unwrap_or_else(|| format!("cap-{}-{n}", label.to_ascii_lowercase()));
                let text = node.collect_text().trim().to_string();
                let open = new_node(
                    arena,
                    NodeValue::HtmlInline(format!(
                        "<span class=\"ml-caption\" id=\"{}\" data-label=\"{label}\" data-n=\"{n}\"><b class=\"ml-caption-label\">{label} {n}:</b> ",
                        escape_html(&id)
                    )),
                );
                first.insert_before(open);
                node.append(new_node(arena, NodeValue::HtmlInline("</span>".into())));
                captions.push(Caption { label: label.to_string(), n, id, text, line: node.data().sourcepos.start.line });
            }
            _ => {}
        }
    }

    // ---- the text of the cross-references
    let line_of = |n: &AstNode| n.data().sourcepos.start.line;
    for node in xrefs {
        let NodeValue::Link(l) = node.data().value.clone() else { continue };
        let id = l.url.trim_start_matches('#').to_string();
        let mut what = "label".to_string();
        let (mut pos, mut link, mut named, mut onpage) = (false, true, false, false);
        for tok in l.title.split([' ', ',', '+']).filter(|s| !s.is_empty()) {
            match tok {
                "pos" | "above" | "below" => pos = true,
                "nolink" => link = false,
                "onpage" => onpage = true,
                other => {
                    what = other.to_string();
                    named = true;
                }
            }
        }
        // only the position word, no item text: "as shown below"
        let word_only = pos && !named && !onpage;
        if word_only {
            what = "pos".to_string();
        }
        let here = line_of(node);
        // text, line, target of the page number, number of a heading
        let (text, line, page_target, is_heading): (Option<String>, usize, String, bool) =
            if let Some(c) = captions.iter().find(|c| c.id == id) {
                let t = match what.as_str() {
                    "caption" => format!("{} {}: {}", c.label, c.n, c.text),
                    "text" => c.text.clone(),
                    "number" => c.n.to_string(),
                    "pos" | "page" => String::new(),
                    _ => format!("{} {}", c.label, c.n),
                };
                (Some(t), c.line, id.clone(), false)
            } else if let Some(h) = headings.iter().find(|h| h.id == id) {
                let t = match what.as_str() {
                    "page" | "pos" => String::new(),
                    _ => h.text.clone(),
                };
                (Some(t), h.line, id.clone(), true)
            } else if let Some(n) = notes.iter().find(|n| format!("fn-{}", n.name) == id || n.name == id) {
                let t = match what.as_str() {
                    "page" | "pos" => String::new(),
                    "number" => n.mark.clone(),
                    // "Footnote 1", "Endnote i"
                    _ => format!("{} {}", if n.endnote { "Endnote" } else { "Footnote" }, n.mark),
                };
                (Some(t), n.line, format!("fnref-{}", n.name), false)
            } else {
                (None, 0, id.clone(), false)
            };
        let Some(mut text) = text else {
            set_inline(node, format!("<span class=\"ml-xref-missing\" title=\"No target with this name\">[?{}]</span>", escape_html(&id)));
            continue;
        };
        let above = if here > line { "above" } else { "below" };
        let is_page = what == "page";
        if word_only {
            text = above.to_string();
        } else if pos && !is_page {
            text = format!("{text} {above}");
        }
        let page_span = format!("<span class=\"ml-pg\" data-pageof=\"{}\">·</span>", escape_html(&page_target));
        let mut body = if is_page {
            page_span.clone()
        } else if is_heading && !word_only {
            // the number of the heading (when the document numbers its headings) is filled in by the page script
            format!("<span class=\"ml-hnum\" data-headingof=\"{}\"></span>{}", escape_html(&id), escape_html(&text))
        } else {
            escape_html(&text)
        };
        if onpage && !is_page && !word_only {
            body = format!("{body} on page {page_span}");
        }
        let html = if link {
            format!("<a class=\"ml-xref\" href=\"#{}\">{body}</a>", escape_html(&id))
        } else {
            format!("<span class=\"ml-xref\">{body}</span>")
        };
        set_inline(node, html);
    }

    // ---- the notes
    let mut item_html: HashMap<String, String> = HashMap::new();
    for n in &notes {
        let content = match (&n.html, defs.get(&n.name)) {
            (Some(h), _) => format!("<p>{h}</p>"),
            (None, Some(def)) => {
                let mut s = String::new();
                for ch in def.children() {
                    let _ = comrak::format_html(ch, opts, &mut s);
                }
                s
            }
            _ => "<p><span class=\"ml-note\">(note text missing)</span></p>".into(),
        };
        let id = escape_html(&n.name);
        item_html.insert(
            n.name.clone(),
            format!("<div class=\"ml-fnitem\" id=\"fn-{id}\"><a class=\"ml-fnmark\" href=\"#fnref-{id}\">{}</a><div class=\"ml-fntext\">{content}</div></div>", escape_html(&n.mark)),
        );
    }
    for def in defs.values() {
        def.detach();
    }
    // where each group of notes goes: (insert before this node, or at the end)
    enum At<'a> {
        After(&'a AstNode<'a>),
        Before(&'a AstNode<'a>),
        End,
    }
    let mut groups: Vec<(String, At<'a>, String, String)> = Vec::new(); // key, where, class, html
    let mut add = |key: String, at: At<'a>, class: &str, html: &str| {
        if let Some(g) = groups.iter_mut().find(|g| g.0 == key) {
            g.3.push_str(html);
        } else {
            groups.push((key, at, class.to_string(), html.to_string()));
        }
    };
    for n in &notes {
        let html = &item_html[&n.name];
        let loc = if n.endnote { &en_loc } else { &fn_loc };
        let class = if n.endnote { "ml-notes ml-endnotes" } else { "ml-notes ml-footnotes" };
        let kind = if n.endnote { "en" } else { "fn" };
        match loc.as_str() {
            "text" => {
                if let Some(holder) = holders.get(&n.holder) {
                    add(format!("{kind}:block:{}", n.block), At::After(holder), class, html);
                }
            }
            "section" => {
                let at = match h1_nodes.get(n.section) {
                    Some(h) => At::Before(h),
                    None => At::End,
                };
                add(format!("{kind}:section:{}", n.section), at, class, html);
            }
            _ if !n.endnote => {
                let at = match page_nodes.get(n.page) {
                    Some(p) => At::Before(p),
                    None => At::End,
                };
                add(format!("{kind}:page:{}", n.page), at, class, html);
            }
            _ => add(format!("{kind}:end"), At::End, class, html),
        }
    }
    for (_, at, class, html) in groups {
        let node = html_block(arena, format!("<section class=\"{class}\"><hr>{html}</section>\n"));
        match at {
            At::After(n) => n.insert_after(node),
            At::Before(n) => n.insert_before(node),
            At::End => root.append(node),
        }
    }

    // ---- tables made from what was collected
    for (node, spec) in tokens {
        let (kind, args) = spec.split_once(':').unwrap_or((spec.as_str(), ""));
        let args: Vec<&str> = args.split_whitespace().collect();
        let pages = args.contains(&"pages");
        let html = match kind {
            "toc" => {
                if pages {
                    toc_html_pages(headings)
                } else {
                    toc_html(headings)
                }
            }
            "tof" => {
                let label = args.iter().find(|a| **a != "pages" && **a != "links").copied();
                let rows: Vec<&Caption> =
                    captions.iter().filter(|c| label.map(|l| l.eq_ignore_ascii_case(&c.label)).unwrap_or(true)).collect();
                if rows.is_empty() {
                    "<nav class=\"ml-tof\"><p class=\"ml-note\">(no captions: write a line like “Figure: text”)</p></nav>".to_string()
                } else {
                    let mut h = String::from("<nav class=\"ml-tof ml-toc ml-toc-pages\">");
                    for c in rows {
                        let id = escape_html(&c.id);
                        let pg = if pages {
                            format!("<span class=\"ml-lead\"></span><span class=\"ml-pg\" data-pageof=\"{id}\">·</span>")
                        } else {
                            String::new()
                        };
                        h.push_str(&format!(
                            "<div class=\"ml-toc-row\"><a href=\"#{id}\"><span class=\"ml-toc-t\">{} {}: {}</span>{pg}</a></div>",
                            escape_html(&c.label),
                            c.n,
                            escape_html(&c.text)
                        ));
                    }
                    h.push_str("</nav>");
                    h
                }
            }
            "toa" => {
                if toa.is_empty() {
                    "<nav class=\"ml-toa\"><p class=\"ml-note\">(no authorities marked)</p></nav>".to_string()
                } else {
                    let mut cats: Vec<&str> = TOA_ORDER.iter().copied().filter(|c| toa.iter().any(|t| t.0 == *c)).collect();
                    for t in &toa {
                        if !cats.contains(&t.0.as_str()) {
                            cats.push(&t.0);
                        }
                    }
                    let mut h = String::from("<nav class=\"ml-toa ml-toc ml-toc-pages\">");
                    for cat in cats {
                        h.push_str(&format!("<div class=\"ml-toa-cat\">{}</div>", escape_html(cat)));
                        let mut entries: Vec<(&str, Vec<&str>)> = Vec::new();
                        for (c, text, id) in &toa {
                            if c != cat {
                                continue;
                            }
                            match entries.iter_mut().find(|e| e.0 == text) {
                                Some(e) => e.1.push(id),
                                None => entries.push((text, vec![id])),
                            }
                        }
                        entries.sort_by_key(|e| e.0.to_lowercase());
                        for (text, ids) in entries {
                            h.push_str(&format!(
                                "<div class=\"ml-toc-row\"><a href=\"#{}\"><span class=\"ml-toc-t\">{}</span><span class=\"ml-lead\"></span><span class=\"ml-pg\" data-pageof=\"{}\">·</span></a></div>",
                                escape_html(ids[0]),
                                escape_html(text),
                                escape_html(&ids.join(" "))
                            ));
                        }
                    }
                    h.push_str("</nav>");
                    h
                }
            }
            "bibliography" => bibliography_html(&sources, &cited, style, args.contains(&"cited")),
            _ => String::new(),
        };
        let sp = sp_attr(ctx, node);
        let html = html.replacen('>', &format!("{sp}>"), 1);
        replace_with_html(node, html + "\n");
    }
}

/// `true` when the counter starts again here (a new section or page, as the numbering says).
fn page_or_section_restart(mode: &str, c: &mut Counters, section: usize, page: usize) -> bool {
    let restart = match mode {
        "section" => c.section != section,
        "page" => c.page != page,
        _ => false,
    };
    c.section = section;
    c.page = page;
    restart
}

/// The value of `key=` in the attributes of a `<toa …>` tag: quoted, or running up to the next
/// `category=` / `authority=` (so that a short text with spaces works without quotes too).
fn toa_attr(tag: &str, key: &str) -> Option<String> {
    let inner = tag.trim_start_matches("<toa").trim_end_matches('>').trim_end_matches('/');
    let at = inner.find(&format!("{key}="))?;
    let rest = &inner[at + key.len() + 1..];
    let value = match rest.chars().next()? {
        q @ ('"' | '\'') => rest[1..].split(q).next().unwrap_or("").to_string(),
        _ => {
            let end = ["category=", "authority="].iter().filter_map(|k| rest.find(&format!(" {k}"))).min().unwrap_or(rest.len());
            rest[..end].to_string()
        }
    };
    Some(util::html_unescape(value.trim()))
}

fn toa_tag(tag: &str, toa: &mut Vec<(String, String, String)>) -> Option<String> {
    let authority = toa_attr(tag, "authority")?;
    if authority.is_empty() {
        return None;
    }
    let cat = toa_attr(tag, "category").filter(|c| !c.is_empty()).unwrap_or_else(|| "Other Authorities".to_string());
    // "cases" and "Cases" are the same category
    let cat = TOA_ORDER.iter().find(|c| c.eq_ignore_ascii_case(&cat)).map(|c| c.to_string()).unwrap_or(cat);
    let id = format!("toa-{}", toa.len() + 1);
    toa.push((cat, authority, id.clone()));
    Some(format!("<span class=\"ml-toa-mark\" id=\"{id}\"></span>"))
}

fn toa_mark(t: &str, toa: &mut Vec<(String, String, String)>) -> Option<String> {
    let body = t.strip_prefix("<!--toa:")?.strip_suffix("-->")?;
    let (cat, text) = body.split_once('|')?;
    let id = format!("toa-{}", toa.len() + 1);
    toa.push((cat.trim().to_string(), text.trim().to_string(), id.clone()));
    Some(format!("<span class=\"ml-toa-mark\" id=\"{id}\"></span>"))
}

fn bibliography_html(sources: &[Source], cited: &[String], style: Style, only_cited: bool) -> String {
    let mut list: Vec<(&Source, usize)> = Vec::new();
    for (i, k) in cited.iter().enumerate() {
        if let Some(s) = sources.iter().find(|s| s.id == *k) {
            list.push((s, i + 1));
        }
    }
    let mut rest: Vec<&Source> = sources.iter().filter(|s| !cited.contains(&s.id)).collect();
    if !only_cited {
        rest.sort_by_key(|s| s.authors.first().map(|a| a.family.to_lowercase()).unwrap_or_else(|| s.title.to_lowercase()));
        for s in rest {
            list.push((s, list.len() + 1));
        }
    }
    if !style.numeric() {
        list.sort_by_key(|(s, _)| {
            (s.authors.first().map(|a| a.family.to_lowercase()).unwrap_or_else(|| s.title.to_lowercase()), s.year.clone())
        });
    }
    if list.is_empty() {
        return "<section class=\"ml-bib\"><p class=\"ml-note\">(no sources: add them with References › Citations)</p></section>".into();
    }
    let mut h = String::from("<section class=\"ml-bib\">");
    for (s, n) in list {
        let n = if style.numeric() { n } else { 0 };
        h.push_str(&format!("<div class=\"ml-bib-item\" id=\"bib-{}\">{}</div>", escape_html(&s.id), refs::bib_entry(style, s, n)));
    }
    h.push_str("</section>");
    h
}
