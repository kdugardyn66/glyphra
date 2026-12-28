//! References: bibliography sources and their citation styles, number formats for notes and
//! the table of authorities.
//!
//! Sources live in the front matter, one JSON object per line (valid YAML), so a document stays one file:
//!
//! ```yaml
//! references:
//!   - {"id":"brown2023","type":"article","author":"Brown, Tom","title":"Documents as data","year":"2023","container":"Journal of Examples"}
//! citation-style: iso690
//! ```
//!
//! In the text a citation is written `[@brown2023]` or `[@brown2023, p. 12; @lee2020]`.

use crate::markdown::escape_html;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Person {
    pub family: String,
    pub given: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Source {
    pub id: String,
    /// book, article, web, report, misc
    pub kind: String,
    pub authors: Vec<Person>,
    pub title: String,
    pub year: String,
    /// Publisher (book, misc), institution (report)
    pub publisher: String,
    /// Journal (article) or website name (web)
    pub container: String,
    pub volume: String,
    pub issue: String,
    pub pages: String,
    pub url: String,
    /// Report number
    pub number: String,
    /// ISBN, DOI, …
    pub ident: String,
}

fn person(s: &str) -> Person {
    let s = s.trim();
    if let Some((f, g)) = s.split_once(',') {
        return Person { family: f.trim().to_string(), given: g.trim().to_string() };
    }
    match s.rsplit_once(' ') {
        Some((g, f)) => Person { family: f.trim().to_string(), given: g.trim().to_string() },
        None => Person { family: s.to_string(), given: String::new() },
    }
}

/// The sources of the front matter (`references:` followed by lines `  - {json}`).
pub fn parse_sources(front_matter: &str) -> Vec<Source> {
    let mut out = Vec::new();
    let mut inside = false;
    for line in front_matter.lines() {
        if !line.starts_with(' ') && !line.starts_with('\t') {
            inside = line.trim_end().starts_with("references:");
            continue;
        }
        if !inside {
            continue;
        }
        let Some(rest) = line.trim_start().strip_prefix('-') else { continue };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(rest.trim()) else { continue };
        let g = |k: &str| v.get(k).map(|x| x.as_str().map(str::to_string).unwrap_or_else(|| x.to_string())).unwrap_or_default();
        let id = g("id");
        if id.is_empty() {
            continue;
        }
        out.push(Source {
            id,
            kind: if g("type").is_empty() { "book".into() } else { g("type") },
            authors: g("author").split(';').filter(|a| !a.trim().is_empty()).map(person).collect(),
            title: g("title"),
            year: g("year"),
            publisher: g("publisher"),
            container: g("container"),
            volume: g("volume"),
            issue: g("issue"),
            pages: g("pages"),
            url: g("url"),
            number: g("number"),
            ident: g("ident"),
        });
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Apa,
    Chicago,
    Harvard,
    Ieee,
    Mca,
    Iso690,
    Oscola,
}

impl Style {
    pub fn from_key(k: &str) -> Style {
        match k.trim().to_ascii_lowercase().as_str() {
            "apa" => Style::Apa,
            "chicago" => Style::Chicago,
            "harvard" | "harvard-anglia" => Style::Harvard,
            "ieee" => Style::Ieee,
            "mca" => Style::Mca,
            "oscola" => Style::Oscola,
            _ => Style::Iso690,
        }
    }
    /// Numbered in the text and the list ([1]).
    pub fn numeric(self) -> bool {
        matches!(self, Style::Ieee | Style::Mca)
    }
    /// The citation is a footnote with the full reference.
    pub fn footnote(self) -> bool {
        self == Style::Oscola
    }
    pub fn heading(self) -> &'static str {
        match self {
            Style::Apa | Style::Ieee | Style::Mca => "References",
            Style::Harvard => "Reference list",
            _ => "Bibliography",
        }
    }
}

fn initials(given: &str) -> String {
    given
        .split(|c: char| c.is_whitespace() || c == '-')
        .filter_map(|p| p.trim_matches('.').chars().next())
        .map(|c| format!("{}.", c.to_uppercase()))
        .collect::<Vec<_>>()
        .join(" ")
}

fn full(p: &Person) -> String {
    if p.given.is_empty() {
        p.family.clone()
    } else {
        format!("{} {}", p.given, p.family)
    }
}

fn inverted(p: &Person, short: bool) -> String {
    let g = if short { initials(&p.given) } else { p.given.clone() };
    if g.is_empty() {
        p.family.clone()
    } else {
        format!("{}, {g}", p.family)
    }
}

fn join(list: &[String], last: &str) -> String {
    match list.len() {
        0 => String::new(),
        1 => list[0].clone(),
        n => format!("{}{last}{}", list[..n - 1].join(", "), list[n - 1]),
    }
}

/// The authors as the list of a style.
fn authors(s: &Source, st: Style) -> String {
    let a = &s.authors;
    if a.is_empty() {
        return String::new();
    }
    match st {
        Style::Apa => {
            let l: Vec<String> = a.iter().map(|p| inverted(p, true)).collect();
            if l.len() > 1 {
                format!("{}, & {}", l[..l.len() - 1].join(", "), l[l.len() - 1])
            } else {
                l[0].clone()
            }
        }
        Style::Chicago => {
            let l: Vec<String> = a.iter().enumerate().map(|(i, p)| if i == 0 { inverted(p, false) } else { full(p) }).collect();
            join(&l, ", and ")
        }
        Style::Harvard => {
            let l: Vec<String> = a.iter().map(|p| inverted(p, true)).collect();
            join(&l, " and ")
        }
        Style::Ieee => {
            let l: Vec<String> = a
                .iter()
                .map(|p| if p.given.is_empty() { p.family.clone() } else { format!("{} {}", initials(&p.given), p.family) })
                .collect();
            join(&l, ", and ")
        }
        Style::Mca | Style::Oscola => join(&a.iter().map(full).collect::<Vec<_>>(), if st == Style::Oscola { " and " } else { ", and " }),
        Style::Iso690 => a
            .iter()
            .map(|p| if p.given.is_empty() { p.family.to_uppercase() } else { format!("{}, {}", p.family.to_uppercase(), p.given) })
            .collect::<Vec<_>>()
            .join("; "),
    }
}

/// "Brown", "Brown and Smith", "Brown et al."
fn short_authors(s: &Source) -> String {
    match s.authors.len() {
        0 => s.title.clone(),
        1 => s.authors[0].family.clone(),
        2 => format!("{} & {}", s.authors[0].family, s.authors[1].family),
        _ => format!("{} et al.", s.authors[0].family),
    }
}

/// The text of a citation in the running text, without markup: "(Brown, 2023, p. 12)".
pub fn cite_text(st: Style, items: &[(&Source, usize, &str)]) -> String {
    let loc = |l: &str, sep: &str| if l.trim().is_empty() { String::new() } else { format!("{sep}{}", l.trim()) };
    if st.numeric() {
        let parts: Vec<String> = items.iter().map(|(_, n, l)| format!("{n}{}", loc(l, ", "))).collect();
        return format!("[{}]", parts.join(", "));
    }
    let parts: Vec<String> = items
        .iter()
        .map(|(s, _, l)| {
            let who = short_authors(s);
            let year = if s.year.is_empty() { "n.d.".to_string() } else { s.year.clone() };
            match st {
                Style::Chicago => format!("{who} {year}{}", loc(l, ", ")),
                _ => format!("{who}, {year}{}", loc(l, ", ")),
            }
        })
        .collect();
    format!("({})", parts.join("; "))
}

fn tail(s: &str, end: &str) -> String {
    if s.is_empty() {
        String::new()
    } else {
        format!("{s}{end}")
    }
}

fn locator_part(s: &Source, vol_pre: &str, iss_pre: &str, pages_pre: &str, wrap_issue: bool) -> String {
    let mut o = String::new();
    if !s.volume.is_empty() {
        o.push_str(&format!("{vol_pre}{}", escape_html(&s.volume)));
    }
    if !s.issue.is_empty() {
        if wrap_issue {
            o.push_str(&format!("({})", escape_html(&s.issue)));
        } else {
            o.push_str(&format!("{iss_pre}{}", escape_html(&s.issue)));
        }
    }
    if !s.pages.is_empty() {
        o.push_str(&format!("{pages_pre}{}", escape_html(&s.pages)));
    }
    o
}

/// One entry of the bibliography (HTML); `n` is the number in numbered styles.
pub fn bib_entry(st: Style, s: &Source, n: usize) -> String {
    let e = |x: &str| escape_html(x);
    let a = e(&authors(s, st));
    let t = e(&s.title);
    let y = e(&s.year);
    let c = e(&s.container);
    let p = e(&s.publisher);
    let u = e(&s.url);
    let article = s.kind == "article";
    let web = s.kind == "web";
    let report = s.kind == "report";
    let it = |x: &str| if x.is_empty() { String::new() } else { format!("<i>{x}</i>") };
    let vip = locator_part(s, ", ", ", no. ", ", pp. ", false);
    match st {
        Style::Apa => {
            let lead = format!("{}({}). ", tail(&a, " "), if y.is_empty() { "n.d." } else { &y });
            let body = if article {
                let loc = locator_part(s, ", ", "", ", ", true);
                format!("{}. {}{loc}.", t, it(&c))
            } else if web {
                format!("{}. {}{}", it(&t), tail(&c, ". "), u)
            } else if report {
                let num = if s.number.is_empty() { String::new() } else { format!(" (Report No. {})", e(&s.number)) };
                format!("{}{num}. {}", it(&t), tail(&p, "."))
            } else {
                format!("{}. {}", it(&t), tail(&p, "."))
            };
            format!("{lead}{body}").replace("(). ", "").trim().to_string()
        }
        Style::Chicago => {
            let lead = format!("{}{}. ", tail(&a, ". "), if y.is_empty() { "n.d" } else { &y });
            let body = if article {
                let loc = locator_part(s, " ", "", ": ", true);
                format!("“{t}”. {}{loc}.", it(&c))
            } else if web {
                format!("“{t}”. {}{}.", tail(&c, ". "), u)
            } else {
                format!("{}. {}", it(&t), tail(&p, "."))
            };
            format!("{lead}{body}")
        }
        Style::Harvard => {
            let lead = format!("{}{}. ", tail(&a, ", "), if y.is_empty() { "n.d." } else { &y });
            let body = if article {
                let loc = locator_part(s, ", ", "", ", pp. ", true);
                format!("{t}. {}{loc}.", it(&c))
            } else if web {
                format!("{}. [online] {}Available at: {u}", it(&t), tail(&c, ". "))
            } else {
                format!("{}. {}", it(&t), tail(&p, "."))
            };
            format!("{lead}{body}")
        }
        Style::Ieee | Style::Mca => {
            let lead = format!("[{n}] {}", tail(&a, ", "));
            let yr = if y.is_empty() { String::new() } else { format!(", {y}") };
            let body = if article {
                format!("“{t}”, {}{vip}{yr}.", it(&c))
            } else if web {
                format!("“{t}”, {}{}. [Online]. Available: {u}", tail(&c, ""), yr.trim_start_matches(',')).replace("..", ".")
            } else if report {
                let num = if s.number.is_empty() { String::new() } else { format!(", no. {}", e(&s.number)) };
                format!("“{t}”, {}{num}{yr}.", p)
            } else {
                format!("{}. {}{yr}.", it(&t), p)
            };
            format!("{lead}{body}")
        }
        Style::Iso690 => {
            let yr = if y.is_empty() { "n.d.".to_string() } else { y.clone() };
            let lead = format!("{}{yr}. ", tail(&a, ", "));
            let id = if s.ident.is_empty() { String::new() } else { format!(", {}", e(&s.ident)) };
            let body = if article {
                let loc = locator_part(s, ", ", ", no. ", ", pp. ", false);
                format!("{t}. {}{loc}{id}", it(&c))
            } else if web {
                format!("{}. {}Available at: {u}{id}", it(&t), tail(&c, ". "))
            } else {
                format!("{}. {}{id}", it(&t), p)
            };
            format!("{lead}{body}").trim_end_matches('.').to_string()
        }
        Style::Oscola => {
            // the list is by surname and initials
            let by: Vec<String> = s
                .authors
                .iter()
                .map(|p| {
                    if p.given.is_empty() {
                        p.family.clone()
                    } else {
                        format!("{} {}", p.family, initials(&p.given).replace(['.', ' '], ""))
                    }
                })
                .collect();
            let who = e(&join(&by, " and "));
            let y2 = if y.is_empty() { String::new() } else { format!(" ({y})") };
            let body = if article {
                format!("‘{t}’{y2} {}", c)
            } else if web {
                format!("‘{t}’ ({}{y}) {u}", tail(&c, ", "))
            } else {
                format!("{}{}", it(&t), if p.is_empty() && y.is_empty() { String::new() } else { format!(" ({}{y})", tail(&p, " ")) })
            };
            format!("{}{body}", tail(&who, ", "))
        }
    }
}

/// The footnote of a citation in OSCOLA (the full reference, authors in the order of the title page).
pub fn oscola_note(s: &Source, locator: &str) -> String {
    let e = |x: &str| escape_html(x);
    let a = e(&authors(s, Style::Oscola));
    let t = e(&s.title);
    let y = e(&s.year);
    let y2 = if y.is_empty() { String::new() } else { format!(" ({y})") };
    let body = match s.kind.as_str() {
        "article" => {
            let vol = if s.volume.is_empty() { String::new() } else { format!(" {}", e(&s.volume)) };
            let pg = if s.pages.is_empty() { String::new() } else { format!(" {}", e(&s.pages)) };
            format!("‘{t}’{y2}{vol} {}{pg}", e(&s.container))
        }
        "web" => {
            format!("‘{t}’ ({}{y}) {}", if s.container.is_empty() { String::new() } else { format!("{}, ", e(&s.container)) }, e(&s.url))
        }
        _ => format!(
            "<i>{t}</i>{}",
            if s.publisher.is_empty() && y.is_empty() {
                String::new()
            } else {
                format!(" ({}{y})", if s.publisher.is_empty() { String::new() } else { format!("{} ", e(&s.publisher)) })
            }
        ),
    };
    let loc = if locator.trim().is_empty() { String::new() } else { format!(", {}", e(locator.trim())) };
    let who = if a.is_empty() { String::new() } else { format!("{a}, ") };
    format!("{who}{body}{loc}.")
}

// ------------------------------------------------------------------ number formats

const GREEK_L: &str = "αβγδεζηθικλμνξοπρστυφχψω";
const GREEK_U: &str = "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩ";
const CYR_L: &str = "абвгдежзиклмнопрстуфхцчшщэюя";
const CYR_U: &str = "АБВГДЕЖЗИКЛМНОПРСТУФХЦЧШЩЭЮЯ";

fn roman(mut n: usize, upper: bool) -> String {
    let t = [
        (1000, "m"),
        (900, "cm"),
        (500, "d"),
        (400, "cd"),
        (100, "c"),
        (90, "xc"),
        (50, "l"),
        (40, "xl"),
        (10, "x"),
        (9, "ix"),
        (5, "v"),
        (4, "iv"),
        (1, "i"),
    ];
    let mut o = String::new();
    for (v, s) in t {
        while n >= v {
            o.push_str(s);
            n -= v;
        }
    }
    if upper {
        o.to_uppercase()
    } else {
        o
    }
}

fn alpha(mut n: usize, letters: &[char]) -> String {
    let mut o = Vec::new();
    let m = letters.len();
    while n > 0 {
        n -= 1;
        o.push(letters[n % m]);
        n /= m;
    }
    o.iter().rev().collect()
}

/// The number `n` (1-based) in a number type of the list editor: dec, lr, ur, la, ua, grl, gru, cyl, cyu, kal, kau;
/// `sym` gives * † ‡ § ‖ ¶ (doubled after the sixth).
pub fn number_text(kind: &str, n: usize) -> String {
    let n = n.max(1);
    let chars = |s: &str| s.chars().collect::<Vec<_>>();
    match kind {
        "lr" => roman(n, false),
        "ur" => roman(n, true),
        "la" => alpha(n, &chars("abcdefghijklmnopqrstuvwxyz")),
        "ua" => alpha(n, &chars("ABCDEFGHIJKLMNOPQRSTUVWXYZ")),
        "grl" => alpha(n, &chars(GREEK_L)),
        "gru" => alpha(n, &chars(GREEK_U)),
        "cyl" => alpha(n, &chars(CYR_L)),
        "cyu" => alpha(n, &chars(CYR_U)),
        "kal" => alpha(n, &(0..33).filter_map(|i| char::from_u32(0x10d0 + i)).collect::<Vec<_>>()),
        "kau" => alpha(n, &(0..33).filter_map(|i| char::from_u32(0x1c90 + i)).collect::<Vec<_>>()),
        "sym" => {
            let s = ['*', '†', '‡', '§', '‖', '¶'];
            s[(n - 1) % 6].to_string().repeat((n - 1) / 6 + 1)
        }
        _ => n.to_string(),
    }
}

/// "<type>)" with the number put in.
pub fn number_with_format(kind: &str, template: &str, n: usize) -> String {
    let num = number_text(kind, n);
    if template.contains("<type>") {
        template.replacen("<type>", &num, 1)
    } else {
        num
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FM: &str = "title: T\nreferences:\n  - {\"id\":\"brown2023\",\"type\":\"article\",\"author\":\"Brown, Tom\",\"title\":\"Documents as data\",\"year\":\"2023\",\"container\":\"Journal of Examples\"}\ncitation-style: apa\n";

    fn brown() -> Source {
        parse_sources(FM).remove(0)
    }

    #[test]
    fn sources_are_read_from_the_front_matter() {
        let s = parse_sources(FM);
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].id, "brown2023");
        assert_eq!(s[0].authors[0].family, "Brown");
        assert_eq!(s[0].kind, "article");
    }

    #[test]
    fn the_examples_of_the_styles() {
        let s = brown();
        assert_eq!(bib_entry(Style::Apa, &s, 1), "Brown, T. (2023). Documents as data. <i>Journal of Examples</i>.");
        assert_eq!(bib_entry(Style::Chicago, &s, 1), "Brown, Tom. 2023. “Documents as data”. <i>Journal of Examples</i>.");
        assert_eq!(bib_entry(Style::Harvard, &s, 1), "Brown, T., 2023. Documents as data. <i>Journal of Examples</i>.");
        assert_eq!(bib_entry(Style::Ieee, &s, 1), "[1] T. Brown, “Documents as data”, <i>Journal of Examples</i>, 2023.");
        assert_eq!(bib_entry(Style::Mca, &s, 1), "[1] Tom Brown, “Documents as data”, <i>Journal of Examples</i>, 2023.");
        assert_eq!(bib_entry(Style::Iso690, &s, 1), "BROWN, Tom, 2023. Documents as data. <i>Journal of Examples</i>");
        assert_eq!(bib_entry(Style::Oscola, &s, 1), "Brown T, ‘Documents as data’ (2023) Journal of Examples");
        assert_eq!(oscola_note(&s, ""), "Tom Brown, ‘Documents as data’ (2023) Journal of Examples.");
    }

    #[test]
    fn citations_in_the_text() {
        let s = brown();
        assert_eq!(cite_text(Style::Apa, &[(&s, 1, "p. 12")]), "(Brown, 2023, p. 12)");
        assert_eq!(cite_text(Style::Chicago, &[(&s, 1, "")]), "(Brown 2023)");
        assert_eq!(cite_text(Style::Ieee, &[(&s, 3, "")]), "[3]");
    }

    #[test]
    fn number_types() {
        assert_eq!(number_text("lr", 4), "iv");
        assert_eq!(number_text("ua", 27), "AA");
        assert_eq!(number_text("sym", 7), "**");
        assert_eq!(number_with_format("dec", "<type>)", 2), "2)");
    }
}
