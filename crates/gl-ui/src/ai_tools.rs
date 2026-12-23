//! AI Tools: the catalogue of tools per kind of file. A tool runs as a prompt in AI Chat on the
//! document you are looking at; the ones that need more (an e-book file) arrive later.

use crate::shell::run;
use dioxus::prelude::*;
use gl_core::{AppModel, Command, NoticeKind, chat, t, tr, tx};

/// One group of tools on the page.
pub struct Section {
    pub title: &'static str,
    /// CSS class of the file icon (`doc`, `slides`, `sheet`, `other`).
    pub accent: &'static str,
    /// The letter on the file icon.
    pub letter: &'static str,
    /// (title, description)
    pub tools: &'static [(&'static str, &'static str)],
}

pub const SECTIONS: [Section; 4] = [
    Section {
        title: tx("Document"),
        accent: "doc",
        letter: "D",
        tools: &[
            (tx("Translate Document"), tx("Translate a document and keep its formatting")),
            (tx("Compare Documents"), tx("Find the differences between two documents")),
            (tx("Review Document"), tx("Find factual errors, inconsistencies and typos")),
            (tx("Proofread Document"), tx("Fix typos and grammar as suggestions")),
            (tx("Fix Formatting"), tx("Make headings, lists and spacing consistent")),
            (tx("Summarize Document"), tx("Get the key points, figures and dates")),
            (tx("Convert to Book"), tx("Turn documents into e-books (EPUB)")),
        ],
    },
    Section {
        title: tx("Spreadsheet"),
        accent: "sheet",
        letter: "S",
        tools: &[
            (tx("Summarize Spreadsheet"), tx("Totals, trends and what stands out")),
            (tx("Analyze Data"), tx("Find patterns, outliers and insights")),
            (tx("Check Calculations"), tx("Recalculate totals and averages")),
            (tx("Clean Up Table"), tx("Fix formats, spacing and duplicates")),
            (tx("Add Totals"), tx("Add total and average rows or columns")),
            (tx("Sort Table"), tx("Sort the rows by a column you choose")),
            (tx("Suggest Charts"), tx("Which charts fit this data")),
            (tx("Explain Spreadsheet"), tx("What each sheet is for, in plain words")),
            (tx("Translate Spreadsheet"), tx("Translate the text and keep the numbers")),
            (tx("Convert to CSV"), tx("Give every table as CSV")),
        ],
    },
    Section {
        title: tx("Presentation"),
        accent: "slides",
        letter: "P",
        tools: &[
            (tx("Slides from Document"), tx("Draft a slide deck from a document")),
            (tx("Improve Slides"), tx("Tighten titles and bullet points")),
            (tx("Speaker Notes"), tx("Write notes for every slide")),
            (tx("Translate Presentation"), tx("Translate a deck and keep its layout")),
        ],
    },
    Section {
        title: tx("Other Tools"),
        accent: "other",
        letter: "T",
        tools: &[
            (tx("Check Before Publishing"), tx("Find local paths and broken links")),
            (tx("Remove Personal Data"), tx("Clear names, emails and phones")),
        ],
    },
];

/// The catalogue for the editor's AI Tools pane (the page of a document asks for it): the groups,
/// with every title and description in the language of the app.
pub fn catalogue() -> serde_json::Value {
    serde_json::Value::Array(
        SECTIONS
            .iter()
            .map(|sec| {
                serde_json::json!({
                    "title": t(sec.title),
                    "accent": sec.accent,
                    "letter": sec.letter,
                    "tools": sec.tools.iter().map(|(title, desc)| serde_json::json!({
                        "key": title,
                        "title": t(title),
                        "desc": t(desc),
                        "runs": chat::tool(title).is_some(),
                    })).collect::<Vec<_>>(),
                })
            })
            .collect(),
    )
}

#[component]
pub fn AiToolsPage() -> Element {
    let mut model = use_context::<Signal<AppModel>>();
    rsx! {
        div { class: "page ai-tools",
            h1 { {t("AI Tools")} }
            for sec in SECTIONS {
                section { key: "{sec.title}",
                    h2 { {t(sec.title)} }
                    div { class: "tool-grid",
                        for (title , desc) in sec.tools.iter().copied() {
                            button {
                                key: "{title}",
                                class: "tool",
                                onclick: move |_| {
                                    if chat::tool(title).is_some() {
                                        run(model, Command::RunChatTool(title.to_string()));
                                    } else {
                                        model.write().notify(NoticeKind::Info, tr("“{title}” arrives in a later version of Glyphra.", &[("title", &t(title))]));
                                    }
                                },
                                span { class: "tool-ico {sec.accent}", "{sec.letter}" }
                                span { class: "tool-tx",
                                    span { class: "tool-title", {t(title)} }
                                    span { class: "tool-desc", {t(desc)} }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// Whether a section of tools belongs with the topics of `group`: its own kind, and the other tools.
pub fn fits(accent: &str, group: gl_core::chat::Group) -> bool {
    use gl_core::chat::Group;
    matches!((accent, group), ("other", _) | ("doc", Group::Text) | ("sheet", Group::Spreadsheet) | ("slides", Group::Slides))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_has_a_title_and_description_and_titles_are_unique() {
        let mut titles = Vec::new();
        for sec in SECTIONS {
            assert!(!sec.tools.is_empty());
            for (t, d) in sec.tools {
                assert!(!t.is_empty() && !d.is_empty());
                titles.push(*t);
            }
        }
        let n = titles.len();
        titles.sort();
        titles.dedup();
        assert_eq!(n, titles.len());
    }
}
