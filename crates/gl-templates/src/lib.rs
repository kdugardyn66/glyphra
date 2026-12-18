//! The Markdown templates shipped with Glyphra: documents, presentations (`<!-- slide -->`
//! markers) and spreadsheets (Markdown tables, `type: spreadsheet` in the front matter). Carried over from mdCraft.
//!
//! Templates may contain placeholders that [`instantiate`] fills in: `{{author}}`, `{{date}}`,
//! `{{date_long}}`, `{{month_year}}`, `{{year}}`, `{{next_year}}`, `{{quarter}}`.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

/// What a template makes. The order is the order of the tabs on the Templates page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Document,
    Presentation,
    Spreadsheet,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::Document, Kind::Spreadsheet, Kind::Presentation];

    /// The kind as a word for lists ("document").
    pub fn singular(self) -> &'static str {
        match self {
            Kind::Document => "document",
            Kind::Presentation => "presentation",
            Kind::Spreadsheet => "spreadsheet",
        }
    }

    /// The kind as a label (an English key for the translations).
    pub fn singular_label(self) -> &'static str {
        match self {
            Kind::Document => "Document",
            Kind::Presentation => "Presentation",
            Kind::Spreadsheet => "Spreadsheet",
        }
    }

    /// Tab title on the Templates page.
    pub fn plural(self) -> &'static str {
        match self {
            Kind::Document => "Documents",
            Kind::Presentation => "Presentations",
            Kind::Spreadsheet => "Spreadsheets",
        }
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct Template {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    pub description: &'static str,
    /// The theme the template's front matter selects.
    pub theme: &'static str,
    pub keywords: &'static str,
    /// Filter on the Templates page: Business, Personal, Education, Technical.
    pub category: &'static str,
    /// Filter on the Templates page: Report, Letter, Finance …
    pub purpose: &'static str,
    /// Templates are English for now; the filter exists so other languages can be added.
    pub language: &'static str,
    #[serde(skip)]
    pub source: &'static str,
}

macro_rules! t {
    ($id:literal, $name:literal, $kind:ident, $theme:literal, $file:literal, $desc:literal, $kw:literal, $cat:literal, $purpose:literal) => {
        Template {
            id: $id,
            name: $name,
            kind: Kind::$kind,
            description: $desc,
            theme: $theme,
            keywords: $kw,
            category: $cat,
            purpose: $purpose,
            language: "en",
            source: include_str!(concat!("../../../templates/", $file)),
        }
    };
}

static TEMPLATES: &[Template] = &[
    t!(
        "blank",
        "Blank document",
        Document,
        "office",
        "documents/blank.md",
        "An empty page with a title, ready to write.",
        "empty new",
        "Personal",
        "Notes"
    ),
    t!(
        "welcome",
        "Welcome to Glyphra",
        Document,
        "office",
        "documents/welcome.md",
        "A tour of everything Glyphra renders: styles, tables, diagrams, math, charts.",
        "tour sample help guide",
        "Personal",
        "Guide"
    ),
    t!(
        "report",
        "Business report",
        Document,
        "report",
        "documents/report.md",
        "Cover page, contents, executive summary, findings with charts and tables.",
        "annual quarterly analysis",
        "Business",
        "Report"
    ),
    t!(
        "proposal",
        "Project proposal",
        Document,
        "office",
        "documents/proposal.md",
        "Problem, solution, scope, timeline (Gantt), budget and sign-off.",
        "plan bid quote",
        "Business",
        "Plan"
    ),
    t!(
        "letter",
        "Formal letter",
        Document,
        "letter",
        "documents/letter.md",
        "A business letter with letterhead, address block and signature.",
        "correspondence mail cover",
        "Business",
        "Letter"
    ),
    t!(
        "memo",
        "Memo",
        Document,
        "office",
        "documents/memo.md",
        "A one-page internal memo with To / From / Subject block.",
        "memorandum note internal",
        "Business",
        "Letter"
    ),
    t!(
        "minutes",
        "Meeting minutes",
        Document,
        "office",
        "documents/minutes.md",
        "Attendees, agenda, decisions and an action-item checklist.",
        "meeting notes agenda actions",
        "Business",
        "Meeting"
    ),
    t!(
        "resume",
        "Résumé",
        Document,
        "modern",
        "documents/resume.md",
        "A clean one-page CV: profile, experience, skills, education.",
        "cv curriculum vitae job",
        "Personal",
        "Résumé"
    ),
    t!(
        "spec",
        "Technical specification",
        Document,
        "modern",
        "documents/spec.md",
        "Design doc with architecture diagram, API table, sequence diagram, risks.",
        "design doc rfc architecture engineering",
        "Technical",
        "Specification"
    ),
    t!(
        "paper",
        "Research paper",
        Document,
        "classic",
        "documents/paper.md",
        "Academic paper with abstract, equations, figures, footnotes and references.",
        "academic thesis article science math",
        "Education",
        "Report"
    ),
    t!(
        "newsletter",
        "Newsletter",
        Document,
        "newsletter",
        "documents/newsletter.md",
        "A team newsletter with a masthead, highlights and two-column stories.",
        "bulletin update news",
        "Business",
        "Newsletter"
    ),
    t!(
        "blank-deck",
        "Blank presentation",
        Presentation,
        "paper",
        "slides/blank.md",
        "A title slide and a content slide.",
        "empty slides deck new",
        "Personal",
        "Presentation"
    ),
    t!(
        "pitch",
        "Pitch deck",
        Presentation,
        "aurora",
        "slides/pitch.md",
        "Problem, solution, market, traction, business model, team, the ask.",
        "startup investor fundraising",
        "Business",
        "Presentation"
    ),
    t!(
        "status",
        "Project status update",
        Presentation,
        "corporate",
        "slides/status.md",
        "RAG status, milestones, risks and next steps for a steering meeting.",
        "steering report progress",
        "Business",
        "Report"
    ),
    t!(
        "qbr",
        "Quarterly business review",
        Presentation,
        "paper",
        "slides/qbr.md",
        "KPIs, revenue chart, wins and misses, priorities for next quarter.",
        "kpi metrics review results",
        "Business",
        "Report"
    ),
    t!(
        "training",
        "Training workshop",
        Presentation,
        "sunrise",
        "slides/training.md",
        "Agenda, learning objectives, exercises, quiz and wrap-up.",
        "course lesson onboarding",
        "Education",
        "Presentation"
    ),
    t!(
        "tech-talk",
        "Tech talk",
        Presentation,
        "midnight",
        "slides/tech-talk.md",
        "A conference talk with code, architecture diagrams and benchmarks.",
        "conference engineering code",
        "Technical",
        "Presentation"
    ),
    t!(
        "lecture",
        "Lecture",
        Presentation,
        "chalk",
        "slides/lecture.md",
        "A university lecture with definitions, equations and worked examples.",
        "class teaching math science",
        "Education",
        "Presentation"
    ),
    t!(
        "launch",
        "Product launch",
        Presentation,
        "ocean",
        "slides/launch.md",
        "Vision, features, roadmap timeline, pricing and launch plan.",
        "release roadmap marketing",
        "Business",
        "Plan"
    ),
    t!(
        "blank-sheet",
        "Blank spreadsheet",
        Spreadsheet,
        "office",
        "sheets/blank.md",
        "A table with four columns, ready to fill in.",
        "empty new table grid",
        "Personal",
        "Table"
    ),
    t!(
        "budget",
        "Monthly budget",
        Spreadsheet,
        "office",
        "sheets/budget.md",
        "Income and expenses, planned against actual, with a summary.",
        "money household finance spending",
        "Personal",
        "Finance"
    ),
    t!(
        "expenses",
        "Expense report",
        Spreadsheet,
        "office",
        "sheets/expenses.md",
        "Expenses per line and per category, with a total and an approval block.",
        "claim travel reimbursement",
        "Business",
        "Finance"
    ),
    t!(
        "invoice",
        "Invoice",
        Spreadsheet,
        "office",
        "sheets/invoice.md",
        "Lines with quantity and price, subtotal, VAT and total due.",
        "bill customer payment",
        "Business",
        "Finance"
    ),
    t!(
        "project-tracker",
        "Project tracker",
        Spreadsheet,
        "office",
        "sheets/project-tracker.md",
        "Tasks with owner, status, due date and priority, and a status count.",
        "tasks plan planning kanban",
        "Business",
        "Plan"
    ),
    t!(
        "sales",
        "Sales tracker",
        Spreadsheet,
        "office",
        "sheets/sales.md",
        "Sales per region and quarter with totals.",
        "revenue quarter region",
        "Business",
        "Sales"
    ),
    t!(
        "inventory",
        "Inventory list",
        Spreadsheet,
        "office",
        "sheets/inventory.md",
        "Stock, minimum, unit cost and value, with a reorder flag.",
        "stock warehouse supplies",
        "Business",
        "Inventory"
    ),
    t!(
        "timesheet",
        "Timesheet",
        Spreadsheet,
        "office",
        "sheets/timesheet.md",
        "Hours per day and project, with a weekly total.",
        "hours work time week",
        "Business",
        "Time"
    ),
    t!(
        "gradebook",
        "Gradebook",
        Spreadsheet,
        "office",
        "sheets/gradebook.md",
        "Students, test results and averages.",
        "school marks class teacher",
        "Education",
        "Grades"
    ),
];

static LIBRARY: std::sync::RwLock<Option<&'static [Template]>> = std::sync::RwLock::new(None);

/// Replaces the standard templates by those found in the shared templates folder of the computer
/// (`None`: the ones built into the app are used again). The list is kept for the rest of the run.
pub fn set_library(list: Option<Vec<Template>>) {
    if let Ok(mut l) = LIBRARY.write() {
        *l = list.map(|v| &*Box::leak(v.into_boxed_slice()));
    }
}

/// The templates built into the app: the catalogue the shared folder is made from.
pub fn built_in() -> &'static [Template] {
    TEMPLATES
}

/// Every template: documents, presentations and spreadsheets.
pub fn all() -> &'static [Template] {
    LIBRARY.read().ok().and_then(|l| *l).unwrap_or(TEMPLATES)
}

pub fn get(id: &str) -> Option<&'static Template> {
    all().iter().find(|t| t.id.eq_ignore_ascii_case(id.trim()))
}

/// The distinct values of a filter, sorted: `categories()` and `purposes()`.
pub fn categories() -> Vec<&'static str> {
    distinct(|t| t.category)
}

pub fn purposes() -> Vec<&'static str> {
    distinct(|t| t.purpose)
}

pub fn languages() -> Vec<&'static str> {
    distinct(|t| t.language)
}

fn distinct(f: impl Fn(&'static Template) -> &'static str) -> Vec<&'static str> {
    let mut v: Vec<_> = all().iter().map(f).collect();
    v.sort();
    v.dedup();
    v
}

/// What the Templates page asks for. Empty strings mean "any".
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub query: String,
    pub kind: Option<Kind>,
    pub category: String,
    pub purpose: String,
    pub language: String,
}

/// Templates matching the filter, in catalogue order.
pub fn filter(f: &Filter) -> Vec<&'static Template> {
    let words: Vec<String> = f.query.split_whitespace().map(fold).collect();
    all()
        .iter()
        .filter(|t| f.kind.is_none_or(|k| k == t.kind))
        .filter(|t| f.category.is_empty() || t.category == f.category)
        .filter(|t| f.purpose.is_empty() || t.purpose == f.purpose)
        .filter(|t| f.language.is_empty() || t.language == f.language)
        .filter(|t| {
            let hay = fold(&format!("{} {} {} {}", t.id, t.name, t.description, t.keywords));
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .collect()
}

/// Templates whose name, id, description or keywords contain every word of `query`.
pub fn search(query: &str) -> Vec<&'static Template> {
    filter(&Filter { query: query.to_string(), ..Filter::default() })
}

/// Lowercase without the accents people don't type (`résumé` → `resume`).
fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

/// Values for the placeholders.
#[derive(Clone, Debug)]
pub struct Vars {
    pub author: String,
    pub year: i64,
    pub month: u32,
    pub day: u32,
}

const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

impl Vars {
    fn month_name(&self) -> &'static str {
        MONTHS.get(self.month.saturating_sub(1) as usize).copied().unwrap_or("January")
    }
    pub fn pairs(&self) -> Vec<(&'static str, String)> {
        vec![
            ("author", self.author.clone()),
            ("date", format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)),
            ("date_long", format!("{} {} {}", self.day, self.month_name(), self.year)),
            ("month_year", format!("{} {}", self.month_name(), self.year)),
            ("year", self.year.to_string()),
            ("next_year", (self.year + 1).to_string()),
            ("quarter", format!("Q{} {}", (self.month.clamp(1, 12) - 1) / 3 + 1, self.year)),
        ]
    }
}

/// The template's Markdown with its placeholders filled in.
pub fn instantiate(t: &Template, vars: &Vars) -> String {
    fill(t.source, vars)
}

pub fn fill(text: &str, vars: &Vars) -> String {
    let mut out = text.to_string();
    for (k, v) in vars.pairs() {
        out = out.replace(&format!("{{{{{k}}}}}"), &v);
    }
    out
}

/// The name of the file of a template: its name with the characters a file name cannot have replaced.
pub fn file_name_of(name: &str) -> String {
    let n: String =
        name.chars().map(|c| if matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0') { '-' } else { c }).collect();
    n.trim().to_string()
}

/// Whether a template file with this name (without the extension) is one of the standard templates of the app.
pub fn is_standard_file(stem: &str) -> bool {
    built_in().iter().any(|t| file_name_of(t.name) == stem)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars() -> Vars {
        Vars { author: "Ada Lovelace".into(), year: 2026, month: 10, day: 14 }
    }

    #[test]
    fn ids_are_unique_and_sources_present() {
        let mut ids: Vec<_> = all().iter().map(|t| t.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all().len());
        for t in all() {
            assert!(t.source.trim().len() > 20, "{} is empty", t.id);
            assert!(t.source.replace("\r\n", "\n").starts_with("---\n"), "{} has no front matter", t.id);
            assert!(t.source.contains(&format!("theme: {}", t.theme)), "{}: theme differs from the catalogue", t.id);
        }
    }

    #[test]
    fn presentations_have_slides_and_the_rest_do_not() {
        for t in all() {
            assert_eq!(t.source.contains("<!-- slide"), t.kind == Kind::Presentation, "{}", t.id);
        }
    }

    #[test]
    fn spreadsheets_are_markdown_tables_that_hold_together() {
        let sheets: Vec<_> = all().iter().filter(|t| t.kind == Kind::Spreadsheet).collect();
        assert!(sheets.len() >= 9);
        for t in sheets {
            let text = t.source.replace("\r\n", "\n");
            assert!(text.contains("\ntype: spreadsheet\n"), "{} does not say it is a spreadsheet", t.id);
            assert!(text.lines().any(|l| l.starts_with("| -") || l.starts_with("| :")), "{} has no table", t.id);
            // every row of a table has as many cells as its header
            let mut width = None;
            for line in text.lines() {
                if line.starts_with('|') {
                    let n = line.matches('|').count();
                    assert_eq!(*width.get_or_insert(n), n, "{}: uneven row {line}", t.id);
                } else {
                    width = None;
                }
            }
        }
        for t in all().iter().filter(|t| t.kind != Kind::Spreadsheet) {
            assert!(!t.source.contains("type: spreadsheet"), "{}", t.id);
        }
    }

    #[test]
    fn every_kind_has_templates() {
        for k in Kind::ALL {
            assert!(all().iter().any(|t| t.kind == k), "{k:?} has none");
        }
    }

    #[test]
    fn search_folds_accents() {
        assert_eq!(search("resume").first().map(|t| t.id), Some("resume"));
        assert_eq!(search("cv").first().map(|t| t.id), Some("resume"));
        assert_eq!(search("").len(), all().len());
    }

    #[test]
    fn placeholders_are_filled() {
        for t in all() {
            let s = instantiate(t, &vars());
            assert!(!s.contains("{{"), "{} keeps a placeholder", t.id);
        }
        assert!(vars().pairs().contains(&("quarter", "Q4 2026".to_string())));
    }

    #[test]
    fn filters_combine() {
        assert_eq!(filter(&Filter { query: "cv".into(), ..Default::default() }).first().map(|t| t.id), Some("resume"));
        assert_eq!(filter(&Filter::default()).len(), all().len());
        let f = Filter { kind: Some(Kind::Presentation), category: "Business".into(), ..Default::default() };
        let hits = filter(&f);
        assert!(!hits.is_empty() && hits.iter().all(|t| t.kind == Kind::Presentation && t.category == "Business"));
        assert!(categories().contains(&"Education"));
    }
}
