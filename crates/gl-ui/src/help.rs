//! The Help page: the manual. Topics at the left like the sections of Settings, and for the
//! topic you choose a complete description with screenshots. The text is English (it is the
//! manual); the screenshots are compiled into the program, so Help works offline.

use crate::shell::run;
use dioxus::prelude::*;
use gl_core::{AppModel, Command, HelpTopic, t};
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// One piece of a topic.
enum Block {
    /// A heading inside the topic.
    H(&'static str),
    P(&'static str),
    /// A list of points.
    List(&'static [&'static str]),
    /// A numbered list of steps.
    Steps(&'static [&'static str]),
    /// A screenshot (file name without extension) with its caption.
    Shot(&'static str, &'static str),
    /// A tip or a warning, set apart.
    Note(&'static str),
    /// Two columns: what, and what it does.
    Table(&'static [(&'static str, &'static str)]),
}
use Block::*;

macro_rules! shots {
    ($($name:literal),* $(,)?) => {
        fn shot_bytes(name: &str) -> Option<&'static [u8]> {
            match name {
                $($name => Some(include_bytes!(concat!("../assets/help/", $name, ".png")).as_slice()),)*
                _ => None,
            }
        }
        /// Every screenshot the manual can show (a test checks that the text only uses these).
        #[cfg(test)]
        const SHOT_NAMES: &[&str] = &[$($name),*];
    };
}
shots!(
    "home",
    "home-selected",
    "open",
    "templates",
    "collaboration",
    "ai-tools",
    "settings-general",
    "settings-region",
    "settings-ai-models",
    "settings-add-model",
    "settings-assignment",
    "settings-mcp",
    "chat-empty",
    "chat-topics",
    "chat-answer",
    "chat-context",
    "chat-tools",
    "chat-history",
    "chat-wide",
    "doc-open",
    "help",
    "sheet-open",
    "templates-sheets",
);

/// A screenshot as a `data:` address, made once.
fn shot_src(name: &str) -> String {
    static CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let Ok(mut map) = cache.lock() else { return String::new() };
    map.entry(name.to_string())
        .or_insert_with(|| shot_bytes(name).map(|b| format!("data:image/png;base64,{}", base64(b))).unwrap_or_default())
        .clone()
}

fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16) | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8) | u32::from(*chunk.get(2).unwrap_or(&0));
        out.push(ABC[(n >> 18) as usize & 63] as char);
        out.push(ABC[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { ABC[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { ABC[n as usize & 63] as char } else { '=' });
    }
    out
}

/// A piece of the manual. Most are a topic of their own; the topic *Glyphra* is made of four.
#[derive(Clone, Copy)]
enum Part {
    Start,
    Shortcuts,
    Privacy,
    Troubleshooting,
    Home,
    Open,
    Templates,
    AiChat,
    AiTools,
    Collaboration,
    Help,
    SettingsIntro,
    General,
    Region,
    AiModels,
    ModelAssignment,
    McpServers,
}

/// The text of a topic.
fn topic(t: HelpTopic) -> Vec<Block> {
    let one = |p| part(p);
    match t {
        HelpTopic::Glyphra => {
            let mut v = part(Part::Start);
            v.push(H("Menus and shortcuts"));
            v.extend(part(Part::Shortcuts));
            v.push(H("Your files and privacy"));
            v.extend(part(Part::Privacy));
            v.push(H("Troubleshooting"));
            v.extend(part(Part::Troubleshooting));
            v
        }
        HelpTopic::AiChat => one(Part::AiChat),
        HelpTopic::Home => one(Part::Home),
        HelpTopic::Open => one(Part::Open),
        HelpTopic::Templates => one(Part::Templates),
        HelpTopic::Collaboration => one(Part::Collaboration),
        HelpTopic::AiTools => one(Part::AiTools),
        HelpTopic::Help => one(Part::Help),
        HelpTopic::Settings => one(Part::SettingsIntro),
        HelpTopic::General => one(Part::General),
        HelpTopic::Region => one(Part::Region),
        HelpTopic::AiModels => one(Part::AiModels),
        HelpTopic::ModelAssignment => one(Part::ModelAssignment),
        HelpTopic::McpServers => one(Part::McpServers),
    }
}

fn part(p: Part) -> Vec<Block> {
    match p {
        Part::Start => vec![
            P(
                "Glyphra is an editor for Markdown documents, presentations and spreadsheets, with an AI assistant next to your text. It runs on macOS, Windows and Linux. This manual describes version 0.3.4.",
            ),
            Shot("home", "The Home page: create a document, or go back to something you opened before."),
            H("What is where"),
            Table(&[
                (
                    "Left menu bar",
                    "The pages of the program: AI Chat (shows or hides the panel on the right), Home, Open, Templates, Collaboration, AI Tools, and Help and Settings at the bottom.",
                ),
                ("Tabs at the top", "GLYPHRA is the Home tab. Every document you open gets a tab of its own, with a × to close it."),
                ("Middle", "The page you chose, or the editor with your document."),
                (
                    "AI Chat panel",
                    "The right-hand panel where you talk to the AI model you connected. It stays visible while you move between pages.",
                ),
                (
                    "Menu bar",
                    "File, Edit, View, Window and Help. On macOS it is at the top of the screen; on Windows and Linux at the top of the window.",
                ),
            ]),
            H("The first five minutes"),
            Steps(&[
                "Press **Document** on the Home page. A new document opens in a tab; it has no file yet, so the first **Save** asks where to put it. Or choose **Templates** in the left menu bar and pick one that fits (an invoice, a report, a letter).",
                "Open **Settings › AI Models** and connect an AI model (see *AI Models*). Without a model, everything except AI Chat and AI Tools already works.",
                "Open the AI Chat panel and press a topic such as **Summarize document**. The answer appears in the panel, with **Insert** to put it into your document.",
                "Come back to your files later from the list on Home: it remembers what you opened.",
            ]),
            H("Writing in the editor"),
            P(
                "A document opens in a tab with the editor of MdCraft: a ribbon above the text (Home, Insert, Design, Slides, Review, View and Table), the Markdown source on the left and the finished page on the right. Everything you write is plain Markdown in a file on your computer.",
            ),
            Shot("doc-open", "A document in its tab: the ribbon above, the Markdown on the left, the finished page on the right."),
            List(&[
                "**File** (at the left of the ribbon) shows the File ribbon while a document, spreadsheet or presentation is open: Home (back to Glyphra); New (a page over the document: New document, New spreadsheet and New presentation in the middle, then the templates with a search box and the filters Type, Category, Purpose and Language, the standard templates, your personal templates and the shared templates (made by users of this computer in the shared templates folder); the New page of the start screen is the same); Open (Glyphra's Open window; file formats: all Markdown files, standard Markdown .md, documents, presentations, spreadsheets); Open recent (the ten files opened last, each with the icon of its type, and Open Recent, the whole list with pin, show in folder, remove, Cleanup and Clear all); Save and Save As (Glyphra's save window: the places at the left; at the right the file name, the path with buttons for icons, list or columns and for grouping, the files, the File format and New folder, Cancel and Save; a template format shows your templates folder); Export (the same two steps; documents: .docx, .odt, .txt, .rtf; spreadsheets: .xlsx, .ods; presentations: .pptx, .odp; all: .epub, .html and .pdf, which opens the print dialog where you choose Save as PDF); Print (a page with paper size, orientation, margins and a preview of every page, to scroll through; its Print button opens the system's print dialog); Document properties (title, author, theme and so on, and your own properties with a name and a value, kept in the front matter); Close Document (asks to save first when something changed, closes the tab or the window, and brings Glyphra's own tab or window to the front); the Markdown options (editor, preview, fonts, code) are under Settings › Markdown on the start screen. Spreadsheet exports use the Markdown tables, one sheet per table; diagrams, charts and equations are exported as their source text.",
                "**Ctrl+S** (⌘S on macOS) saves. For a new document the first Save works as **Save As**: you choose the name, the folder and the file type. A small dot before the name of the tab means there are changes that are not saved. Closing the tab asks whether to save them.",
                "The ribbon has the usual tools: styles, bold and italic, lists, tables, pictures, links, diagrams (Mermaid, Graphviz, PlantUML), charts, equations and code blocks that run. **Slides** turns a document into a slide show (**F5** presents it), and **Review** has comments, change tracking and spell checking.",
                "The box **Search commands** (Alt+Q) finds any command by its name.",
                "Unsaved work is also kept as a hidden recovery copy (see *Glyphra files* below), so a crash or a forced quit does not lose it; the editor offers it again when you open the file.",
            ]),
            Note(
                "Opening a second document opens a second tab, each with its own editor. The tabs you are not looking at stay as they are, with their unsaved changes.",
            ),
            H("Glyphra files"),
            P(
                "Glyphra saves in six file types. Each is an ordinary zip file with another name, so a picture or a video in your text travels with the document. Inside are the Markdown file, and the folders *picture* (the pictures the text uses), *media* (audio, video and embedded presentations) and *other* (files you linked; links to web addresses are not stored).",
            ),
            Table(&[
                ("**.mdd** and **.mtd**", "A Markdown document, and a template for documents."),
                ("**.mds** and **.mts**", "A Markdown spreadsheet, and a template for spreadsheets."),
                ("**.mdp** and **.mtp**", "A Markdown presentation, and a template for presentations."),
                (
                    "**.md**",
                    "A plain Markdown file. In **Save As** it is the extra choice at the end of the list; pictures stay where they are.",
                ),
            ]),
            P(
                "When you save, pictures, media and linked files that are somewhere else on your computer are copied into the file, and the links in the text are changed to point to the copies. Files of the older MdCraft versions (.mdd, and .mds slide decks) still open: Glyphra offers to save them as .mdd or .mdp and leaves the old file as it is.",
            ),
            H("Recovery copies"),
            P(
                "While a document has changes that are not saved, Glyphra keeps a hidden copy of it. A new document is kept as *Untitled Document 01.mdd* (01 to 99; *Untitled Spreadsheet* and *Untitled Presentation* the same, with .mds and .mdp) in the *Glyphra* folder inside your Documents folder. A document that has a file is kept next to it as *.name.mdd*, *.name.mds* or *.name.mdp*. The copy is removed when you save or close on purpose. After a crash, the editor offers the unsaved changes when you open the file, and Home › File shows the copies of new documents.",
            ),
            Note(
                "Names that start with a dot are hidden in Finder, Explorer and most file managers. Do not delete them while the document is open.",
            ),
            H("Finding your way"),
            List(&[
                "Every button has a tip: rest the mouse on it for a moment.",
                "Press **F1**, or choose **Help › User Guide**, to come back here. The Help button in the left menu bar does the same.",
                "The topics on the left of this page describe each page of the program, from top to bottom.",
            ]),
        ],
        Part::Home => vec![
            P("Home is where Glyphra starts. At the top you create something new; below it is the list of everything you opened before."),
            Shot("home", "Home: Create new, the buttons Cleanup and Clear all, and the list of files."),
            H("Create new"),
            P(
                "**Document** makes a new, empty Markdown document, **Spreadsheet** a new spreadsheet and **Presentation** a new slide deck. It opens in its own tab as *Untitled Document 01* (or *Untitled Spreadsheet 01*, *Untitled Presentation 01*). Nothing is written yet: the first **Save** works as **Save As**, and you choose the name, the folder and the type (.mdd, .mds or .mdp; a template; or a plain .md file).",
            ),
            H("Spreadsheets"),
            Shot(
                "sheet-open",
                "A spreadsheet is a Markdown file: every sheet is a heading with a table under it. It opens in the same editor.",
            ),
            P(
                "A Glyphra spreadsheet is an ordinary Markdown file, so it opens in any text editor and works with Git. The front matter at the top says *type: spreadsheet*. Every sheet is a second-level heading (*## Sheet name*) with a table under it; the first row of the table holds the column titles. Right-aligned columns (a colon at the end of the dashes) hold numbers.",
            ),
            Note(
                "In this version the numbers in a spreadsheet are typed values, not formulas: nothing is recalculated when you change one. The templates have their totals filled in. Ask AI Chat to **Check Calculations** or **Add Totals** (Spreadsheet tools) when you change figures. Calculation arrives with the editor.",
            ),
            H("The list of files"),
            P(
                "Each line shows the name, the folder and when you last opened the file. The newest is on top; pinned files stay on top. Double-click a line to open it.",
            ),
            P(
                "Files that no longer exist on your disk (deleted, renamed or on a drive that is not connected) are shown in a lighter colour. Opening one tells you the file is missing.",
            ),
            Shot("home-selected", "A selected line shows four buttons at its right."),
            P("Click a line once to select it. Four buttons appear:"),
            Table(&[
                (
                    "Open in Chat",
                    "Attaches the file to AI Chat and shows the panel, so you can ask questions about it without opening it first.",
                ),
                ("Show in Folder", "Shows the file in Finder, Explorer or your file manager."),
                (
                    "Pin / Unpin",
                    "A pinned file keeps its place at the top of the list and is never pushed out by newer files. A small pin marks it.",
                ),
                ("Remove from list", "Takes the file off the list. The file itself stays on your disk."),
            ]),
            H("Cleanup and Clear all"),
            List(&[
                "**Cleanup** removes every line whose file no longer exists (the lighter lines). It is greyed out when there is nothing to clean up.",
                "**Clear all** empties the whole list. Your files stay where they are.",
            ]),
            Note("The list remembers the last 50 files and 20 folders. Pinned files are never pushed out by newer ones."),
        ],
        Part::Open => vec![
            P("Use Open to find a file on your computer."),
            Shot("open", "Open: your recent folders and the Browse button."),
            Steps(&[
                "Press **Browse**. A file dialog opens in your Documents folder.",
                "Choose a Markdown (.md, .markdown) or text (.txt) file. The file opens in a tab and is added to the list on Home.",
            ]),
            P(
                "Under **Recent folders** you see the folders you opened files from. Click one to open the file dialog right there. The same command is in the menu: **File › Open…** (Ctrl+O, ⌘O on macOS).",
            ),
            P("You can choose several files at once; each gets a tab. A file that is already open is not opened twice: its tab is shown."),
            Note(
                "Documents that are not Markdown or text (Word, PDF, images) cannot be opened yet. You can still attach any file with a readable text to AI Chat.",
            ),
        ],
        Part::Templates => vec![
            P(
                "Templates are ready-made documents, presentations and spreadsheets. Choosing one creates a new document from it, ready to be saved under a name of your own; the template itself never changes.",
            ),
            Shot("templates", "Templates: search, filters, the Documents, Spreadsheets and Presentations tabs and a page bar."),
            Shot("templates-sheets", "The Spreadsheets tab: budget, invoice, expense report, tracker and more."),
            H("Choosing"),
            Steps(&[
                "Choose the **Documents**, **Spreadsheets** or **Presentations** tab.",
                "Type in the search box (for example *invoice*) or narrow the list with **Category**, **Purpose** and **Language**.",
                "Click a template. A new document is created, filled in with your name (from Settings › General) and today's date where the template has such fields, and opened in a tab.",
            ]),
            H("My templates"),
            P(
                "Below the standard templates, **My templates** lists your own template files (.mtd, .mts, .mtp). The standard templates are the template files in the folder that all users of this computer share; everyone can add or change them there (File › Open, the place *Shared templates*, then Save). Both are kept in a folder per language; when the shared folder has none for your language, the English one is used:",
            ),
            Table(&[
                ("macOS, your own", "~/Library/Application Support/Glyphra/Templates/<language>"),
                ("macOS, shared", "/Users/Shared/Glyphra/Templates/<language>"),
                ("Linux, your own", "~/.local/share/glyphra/templates/<language>"),
                ("Linux, shared", "/usr/local/share/glyphra/templates/<language>"),
                ("Windows, your own", "%APPDATA%\\Glyphra\\Templates\\<language>"),
                ("Windows, shared", "%PUBLIC%\\Glyphra\\Templates\\<language>"),
            ]),
            P(
                "To make a template, write the document and choose **File › Save As** with the file format *template*: it is kept in your templates folder (a template is never saved in any other folder, and a normal file never in a templates folder). The standard templates are put in the shared folder by `scripts/install-system-templates.sh`.",
            ),
            H("Pages"),
            P(
                "The grid shows as many complete rows as fit in the window, so no template is cut off. Use the page bar below the grid (the numbers and the arrows) to see the rest. Make the window taller or wider and more templates show per page.",
            ),
            P("If nothing matches, the page says so; clear the search or a filter."),
        ],
        Part::AiChat => vec![
            P(
                "AI Chat is a conversation with the AI model you connected, next to your document. It can read the document you are looking at and files you attach, and answer about them or rewrite them.",
            ),
            Shot("chat-empty", "AI Chat before the first message: the three groups of topics, the message box and the model picker."),
            H("Before you start"),
            List(&[
                "Connect a model in **Settings › AI Models** (see *AI Models*). Without one, pressing Send takes you to Settings.",
                "AI features must be switched on in Settings › General (they are, by default).",
                "Show or hide the panel with the **AI Chat** button at the top of the left menu bar, or with **View › AI Chat** (Ctrl+Alt+A, ⌘⌥A on macOS).",
            ]),
            H("Asking something"),
            P(
                "Type in the message box and press **Enter** to send. **Shift+Enter** starts a new line. While the model works the panel shows *Thinking…*; the answer then appears as a whole. Long answers can take a while: after three minutes without an answer Glyphra stops waiting and tells you.",
            ),
            Shot("chat-answer", "A question and its answer. The small button under the answer copies it."),
            P(
                "Your next message continues the same conversation, so you can say *shorter* or *in French*. The last 30 messages of the conversation are sent along. Press **+** at the top of the panel for a fresh conversation.",
            ),
            H("The topics"),
            P(
                "The panel offers ready-made topics in three groups: **Text**, **Spreadsheet** and **Slides**. Press the name of a group to see its topics. The group that fits the document you are looking at is shown first: a spreadsheet (its front matter says `type: spreadsheet`) shows Spreadsheet, a document with slides shows Slides, anything else shows Text. The button with the sparkles next to **+** opens the same topics during a conversation.",
            ),
            P(
                "Pressing a topic sends it at once; the text of the prompt is hidden and your chat shows just its name. Topics marked * ask you a short question first (the language, the formula you need, the slide) and wait for your answer.",
            ),
            H("Text"),
            Table(&[
                ("Summarize document", "The key points, then the important figures, names and dates."),
                ("Rewrite text", "Rewrites the text to read clearer, and lists what changed."),
                ("Simplify text", "Shorter sentences and plain words, same meaning."),
                ("Expand content", "Develops thin parts with detail and examples, without inventing facts."),
                ("Proofread document", "Every spelling, grammar and punctuation mistake with its fix, then the corrected text."),
                ("Generate summary", "A short paragraph that can go at the top of the document."),
                ("Translate text *", "Asks for the language, then translates and keeps the Markdown."),
                ("Create table of contents", "A nested list of the headings, with links."),
                ("Suggest title/subtitle", "Five titles with subtitles, and a recommendation."),
                ("Highlight key points", "The most important sentences or facts, and how to mark them in the text."),
            ]),
            H("Spreadsheet"),
            Table(&[
                ("Generate formula *", "Asks what to calculate, then gives the formula, an explanation and an example."),
                ("Explain formula", "Explains the formulas in the sheet in plain words, one by one."),
                ("Analyze dataset", "The columns and their types, totals, averages, extremes and notable findings."),
                ("Clean data", "Fixes spaces, spelling, formats and duplicates, and lists every change."),
                ("Detect outliers", "The rows that stand out, the method used, and whether they look like mistakes."),
                ("Identify trends", "What rises, falls or stays flat, and how strong it is."),
                ("Generate chart", "The best chart for the data as a block the editor draws."),
                ("Generate pivot table *", "Asks what to group and total, then gives the table with totals."),
                ("Fill missing values", "Proposes a value for each empty cell and says why."),
            ]),
            H("Slides"),
            Table(&[
                ("Create presentation outline", "A title slide, then slides with three to five bullets, and a closing slide."),
                ("Generate slide titles", "A clear title for each slide that states its message."),
                ("Create slide bullets", "Three to five short bullets for each slide."),
                ("Suggest slide structure", "The order and purpose of the slides, and what to merge or cut."),
                ("Create conclusion slide", "Three takeaways and a next step."),
                ("Rewrite slide *", "Sharpens the slide you are looking at."),
                ("Add speaker notes", "What to say on each slide, with timing."),
                ("Suggest visual elements", "A chart, diagram, picture or table for each slide."),
                ("Simplify slide", "One idea per slide; detail moves to the notes."),
                ("Create storytelling flow", "A story arc over the slides, with bridging lines."),
            ]),
            P(
                "Topics need an open document or an attached file; if there is none, a message tells you so and nothing is sent. The chat reads the document as it is in the editor, including changes that are not saved yet.",
            ),
            Shot("chat-topics", "The Spreadsheet group, shown first because the open document is a spreadsheet."),
            H("Putting an answer into the document"),
            P(
                "Under every answer, next to the copy button, **Insert** puts the answer into your document at the cursor (it replaces what is selected) and **Replace document** replaces the whole document with it. Both are ordinary edits in the editor: **Ctrl+Z** takes them back.",
            ),
            H("Giving the model something to read"),
            Shot("chat-context", "The + button: include the current document, or attach a file."),
            P("Above the message box small labels show what is sent with your message:"),
            List(&[
                "**The current document** (the tab you are looking at) is included automatically. Press its × to leave it out, or tick **Include the current document** in the **+** menu to bring it back.",
                "**Attached files**: choose **Attach a file…** in the **+** menu, or press **Open in Chat** on a line of the Home list. Press the × on a file to remove it. Files must contain readable text; the ones that do not (a picture, say) are reported and not sent.",
            ]),
            Note(
                "Everything shown above the message box leaves your computer when you press Send: it goes to the provider of the model you chose, and to nobody else. See *Your files and privacy* in the topic *Glyphra*.",
            ),
            H("Tools"),
            Shot("chat-tools", "The Tools button lists the AI Tools; choosing one runs it on the current document."),
            P(
                "The terminal-style button next to **+** opens the list of AI Tools (translate, review, proofread, make slides …). Choosing one sends its prompt for the current document. See the topic *AI Tools*.",
            ),
            H("History"),
            Shot("chat-history", "History: earlier conversations."),
            P(
                "The clock button lists your earlier conversations, newest first, with the time. Click one to continue it, press the bin to delete it, or choose **Delete all chats**. Glyphra keeps up to 50 conversations of up to 200 messages each, on your computer.",
            ),
            H("Model, expand, settings"),
            Shot("chat-wide", "The expanded panel, for long answers."),
            List(&[
                "The picker above the buttons chooses the model for AI Chat. The arrows beside it step to a cheaper or a more capable model of the same provider; the provider and the key stay the same. **Add another provider…** at the bottom of the list opens Settings.",
                "**Expand** (the arrows at the top) makes the panel wider; press it again to make it narrower.",
                "The sliders button opens **Settings › AI Models**.",
                "The **×** hides the panel.",
            ]),
            H("When something goes wrong"),
            P(
                "A problem is shown in the conversation in plain words, for example that the key is wrong, that the model is unknown or that you hit a limit. Press **Try again** to send the same message again. See *Troubleshooting* in the topic *Glyphra*.",
            ),
        ],
        Part::AiTools => vec![
            P(
                "AI Tools is a catalogue of jobs that AI can do on a document, a presentation or a spreadsheet. Each tool is a ready-made prompt that runs in AI Chat on the document you are looking at.",
            ),
            Shot("ai-tools", "AI Tools: Document, Spreadsheet, Presentation and Other Tools."),
            H("Using a tool"),
            Steps(&[
                "Open the document (presentation, spreadsheet) you want the tool to work on.",
                "Open **AI Tools** in the left menu bar and click the tool, or press the Tools button in AI Chat and choose it there.",
                "The AI Chat panel opens, the tool's request is sent with your document, and the answer arrives in the conversation.",
            ]),
            P(
                "If no document is open, a message asks you to open one first. **Compare Documents** needs two: the document you are looking at and a second file you attach, or two attached files.",
            ),
            H("The tools"),
            Table(&[
                ("Translate Document", "Translates and keeps the formatting. Say which language you want."),
                ("Compare Documents", "Finds the differences between two documents."),
                ("Review Document", "Finds factual errors, inconsistencies and typos."),
                ("Proofread Document", "Fixes typos and grammar and gives suggestions."),
                ("Fix Formatting", "Makes headings, lists and spacing consistent."),
                ("Summarize Document", "The key points, figures and dates."),
                ("Slides from Document", "Drafts a slide deck from a document."),
                ("Improve Slides", "Tightens titles and bullet points."),
                ("Speaker Notes", "Writes notes for every slide."),
                ("Translate Presentation", "Translates a deck and keeps its layout."),
                ("Summarize Spreadsheet", "What each sheet holds, key totals and what stands out."),
                ("Analyze Data", "Patterns, trends and outliers, with the numbers behind them."),
                ("Check Calculations", "Recomputes totals, averages and differences and lists the ones that do not match."),
                ("Clean Up Table", "Consistent formats and spacing, no duplicates; values stay the same."),
                ("Add Totals", "Adds total and average rows or columns with the values filled in."),
                ("Sort Table", "Sorts by a column you name and keeps the total row at the bottom."),
                ("Suggest Charts", "Which charts fit the data, and what goes on each axis."),
                ("Explain Spreadsheet", "What each sheet and column is for, in plain words."),
                ("Translate Spreadsheet", "Translates headings and labels and keeps numbers and structure."),
                ("Convert to CSV", "Every table as CSV."),
                ("Check Before Publishing", "Finds local paths, broken links and the like before you share a file."),
                ("Remove Personal Data", "Clears names, emails and phone numbers."),
            ]),
            Note(
                "**Convert to Book** (e-books) arrives in a later version; its button says so. The answers come back in the chat: in this version they are not written into your document, copy what you want to keep.",
            ),
        ],
        Part::Collaboration => vec![
            P("Collaboration will let a team work on documents together, with shared folders, comments and chat, on a server of your own."),
            Shot("collaboration", "The Collaboration page tells you it is coming in a later version."),
            P("Nothing on this page works yet. It is in the menu so you can see where it will be."),
        ],
        Part::SettingsIntro => vec![
            P(
                "Settings has five parts, listed under *Settings* at the left of this page: General, Region, AI Models, Model Assignment and MCP Servers. Open Settings with the button at the bottom of the left menu bar, or with Ctrl+, (⌘, on macOS).",
            ),
            Shot("settings-general", "Settings: the five parts are listed at the left."),
            H("Saving"),
            P(
                "In General and Region, changes are kept when you press **Apply** at the bottom of the page. **Reset to default** puts that part back to how Glyphra came. AI Models, Model Assignment and MCP Servers save as you press their own buttons.",
            ),
            Note("An asterisk (\\*) after an option means it is applied after you restart the program."),
        ],
        Part::General => vec![
            P("General holds the options for you and for the look of the program."),
            Shot("settings-general", "Settings › General."),
            Table(&[
                ("User Name", "Your name. Templates use it for fields such as *Author*."),
                (
                    "Interface language \\*",
                    "The language of the menus and pages. Eleven languages are available. The manual stays in English.",
                ),
                ("Appearance", "System follows your operating system, or choose Light or Dark."),
                (
                    "Light theme / Dark theme",
                    "Modern, Solarized or Light+/Dark+. The Light theme is used in a light appearance, the Dark theme in a dark one.",
                ),
                (
                    "Open file",
                    "Tabbed or Windowed. Tabbed: Glyphra is one window; its first tab, Glyphra, holds the menu on the left, and every new document, spreadsheet or presentation opens in a tab of its own. Opening a file that is already open brings its tab to the front. While a document tab is in front the menu on the left is hidden; choose the Glyphra tab, or File > Home, to get it back. Windowed: the Glyphra window stays as it is, and every new document, spreadsheet or presentation, and every file you open, appears in a window of its own without tabs; a file that is already open comes to the front. File > Home brings the Glyphra window to the front. When you change the setting and press Apply, the open documents move to match; a document with unsaved changes first asks whether to save them, and Cancel stops the move. Each window keeps its own copy of the other settings until you restart.",
                ),
                ("Spelling language detection", "Auto lets Glyphra find the language of a document; Off does not."),
                ("Use graphics acceleration \\*", "Makes drawing faster on most computers. Switch it off if you see display problems."),
                ("Enable AI features \\*", "Turns the AI Chat panel and AI Tools on or off."),
            ]),
            P(
                "The pages are General, Region, Default Folders (the personal and shared document and template folders; an empty field uses the standard folder), the AI group (Models, Model Assignment, MCP Servers) and the Markdown group (Code, diagrams and media; Fonts; Editor; Preview). The Default Folders and Markdown pages save as soon as something changes.",
            ),
            P("Press **Apply** to keep your changes. Options with an asterisk are applied after a restart."),
        ],
        Part::Region => vec![
            P("Region decides how dates, times, numbers, units and currency are written."),
            Shot("settings-region", "Settings › Region."),
            P(
                "Choose a region and everything follows it; the examples under each field show the result. To adjust a single format yourself, tick **Change settings manually**: you can then change the unit of temperature and measurement, the first day of the week, the short and long date and time formats, the number format (decimal symbol, thousands separator) and the currency.",
            ),
            P("Templates and documents created from now on use these formats. **Reset to default** goes back to the region's own formats."),
        ],
        Part::AiModels => vec![
            P(
                "Glyphra does not come with an AI model. You connect your own: an account at a provider (such as OpenAI, Anthropic or Google) with an API key, or a model that runs on your own computer (such as Ollama). You pay the provider directly, for what you use.",
            ),
            H("Connect a provider"),
            Shot("settings-ai-models", "Settings › AI Models: your providers and the default model."),
            P(
                "You connect a **provider** once, with one API key. Its models are then simply choices: there is nothing more to set up per model.",
            ),
            Steps(&[
                "Press **Connect provider**.",
                "Choose the **Provider**. The list is grouped by region and has the well-known providers and local servers.",
                "Paste your **API key** (the eye shows or hides it). Local models such as Ollama need no key. The provider's page where you get a key is mentioned under the field. Only a provider without an address of its own asks for a **Base URL**.",
                "Choose the **Default model**. The list is what the provider itself reports for your key. If your model is missing, choose **Other — type a model ID…**. Press **Connect**.",
            ]),
            Shot("settings-add-model", "Connecting a provider."),
            P(
                "Glyphra asks the provider which models it offers as soon as you choose it, when you open the model list, and with the **Load models from the provider** link. The answer is kept, so the list is there when you are offline. If the provider cannot be asked (a wrong key, no internet), the reason is shown under the Model field and the built-in suggestions stay.",
            ),
            H("Choose and change the default model"),
            List(&[
                "**Default model** lists every model of your connected providers, with its price. Pick another one at any time; no key or form is involved. AI Chat and every task without a model of its own use it.",
                "In AI Chat you switch between models with the picker, for the conversation at hand, without opening Settings.",
                "Under **Providers**, the **⋯** button offers **Change API key** (one key for all models of that provider) and **Remove provider** (its key and models go).",
                "**Custom Providers**: add any server that speaks the OpenAI chat API (a company gateway, vLLM, LiteLLM). Give it a name, the address and the API it speaks. **Import Custom Provider** reads such a definition from a file.",
            ]),
            H("Your key is protected"),
            P(
                "API keys are never shown again after you save them, are stored encrypted on your computer and are sent only to the provider they belong to. See *Your files and privacy* in the topic *Glyphra*.",
            ),
        ],
        Part::ModelAssignment => vec![
            P("Model Assignment lets you use a different model for a different job."),
            Shot("settings-assignment", "Settings › Model Assignment."),
            P(
                "The **Default model** is used everywhere. Under **Custom models per task** you can choose another model for one job, for example a cheaper model for summaries; **Default model** in a line means that job uses the default. In this version AI Chat uses the model you pick in the panel (or the AI Chat line here); the other tasks (Code, Summarization, Translation, Text Analysis, Image generation, OCR, Vision) are saved for the features that arrive later.",
            ),
        ],
        Part::McpServers => vec![
            P("MCP servers give an AI model extra tools (searching files, reading a database)."),
            Shot("settings-mcp", "Settings › MCP Servers."),
            Steps(&[
                "Press **Edit configuration**.",
                "Enter the configuration as JSON, in the form the server's documentation gives.",
                "Press **Save**. Glyphra checks that it is valid and lists the servers it found.",
            ]),
            Note("In this version the configuration is only saved: the tools are not offered to the model yet."),
        ],
        Part::Help => vec![
            P(
                "Help is this manual. It is always one step away: the **Help** button above Settings in the left menu bar, **Help › User Guide** in the menu bar, or **F1**.",
            ),
            Shot("help", "Help: the topics at the left, the manual at the right."),
            List(&[
                "The list at the left has **Glyphra** (an overview, the menus and shortcuts, privacy and troubleshooting), then the pages of the program, then **Settings** with its five parts.",
                "Click a topic to read it. Each topic describes the page of that name, with screenshots of it.",
                "The manual is built into the program, so it works without internet.",
                "The manual is written in English; the names of the topics, menus and buttons follow your interface language.",
            ]),
        ],
        Part::Shortcuts => vec![
            P("Everything in the menu bar can also be done from the pages. On macOS use ⌘ where this table says Ctrl, and ⌥ for Alt."),
            H("Shortcuts"),
            Table(&[
                ("Ctrl+N", "New document"),
                ("Ctrl+O", "Open a file"),
                ("Ctrl+W", "Close the tab"),
                ("Ctrl+1 … Ctrl+5", "Home, Open, Templates, Collaboration, AI Tools"),
                ("Ctrl+Alt+A", "Show or hide AI Chat"),
                ("Ctrl+,", "Settings"),
                ("F1", "This manual"),
                ("Ctrl+Q", "Quit"),
                ("Enter / Shift+Enter", "In AI Chat: send / new line"),
            ]),
            H("The menus"),
            Table(&[
                (
                    "File",
                    "New Document, New Spreadsheet, New Presentation, New from Template…, Open…, Close Tab, and (not on macOS) Settings… and Quit.",
                ),
                ("Edit", "Undo, Redo, Cut, Copy, Paste, Select All."),
                ("View", "Full screen (on Windows and Linux also Home, Open, Templates, Collaboration, AI Tools, AI Chat)."),
                (
                    "Window",
                    "macOS: Minimize, Return to Previous Size, Fill, Center, Move and Resize (halves, quarters, arrange) and the open windows. Windows and Linux: Minimize, Zoom.",
                ),
                ("Help", "User Guide, Menus and shortcuts."),
                ("Glyphra (macOS only)", "About, Settings…, Hide, Quit."),
            ]),
        ],
        Part::Privacy => vec![
            P("Glyphra keeps your files and settings on your computer and talks to the internet only for the things below."),
            H("What leaves your computer"),
            List(&[
                "**When you send a message in AI Chat** (or run a prompt button or tool): your message, the earlier messages of that conversation, the document you are looking at and the files you attached go to the provider of the model you chose. Nobody else sees them. Use the × on the document label to leave the document out.",
                "**When Glyphra asks which models exist**: the provider gets a request with your API key (if it needs one) and nothing about your documents.",
                "Nothing is sent when you only read, open or create documents, and nothing is sent in the background.",
            ]),
            P(
                "What the provider does with the text is governed by your agreement with them. If a document must not leave your computer, use a local model (such as Ollama): then nothing leaves at all.",
            ),
            H("What is stored, and where"),
            Table(&[
                (
                    "Your documents",
                    "In the Glyphra folder inside your Documents folder, as ordinary Markdown files. Glyphra never changes a file you did not ask it to change, and writes in a safe way so that an interrupted save cannot destroy a file.",
                ),
                ("Settings", "settings.json in the settings folder. API keys in it are encrypted, with a key file kept beside it."),
                ("Recent files", "library.json in the settings folder."),
                ("Chat history", "chats.json in the settings folder. Delete a conversation (or all) in the History menu."),
                ("Model lists", "models.json in the settings folder."),
            ]),
            P(
                "The settings folder is *~/Library/Application Support/Glyphra* on macOS, *%APPDATA%\\\\glyphra\\\\Glyphra\\\\config* on Windows and *~/.config/glyphra* on Linux. To start over, close Glyphra and delete the folder.",
            ),
        ],
        Part::Troubleshooting => vec![
            P("The messages Glyphra shows are written to say what to do. Here are the common ones in more detail."),
            Table(&[
                ("Connect an AI model first", "No model is connected. Open Settings › AI Models and press Connect provider."),
                ("There is no API key for …", "The model is listed but its key is missing. Edit the model and paste the key."),
                (
                    "Open a document or attach a file first",
                    "A prompt button or tool needs something to work on. Open a document, or attach a file with **+**.",
                ),
                (
                    "The provider answered with an error (401 / 403)",
                    "The key is wrong, expired or not allowed to use that model. Check it at the provider.",
                ),
                (
                    "The provider does not know this model or address (404)",
                    "The model name or the Base URL is wrong. Choose the model from the list, or check the address in Settings › AI Models.",
                ),
                (
                    "Too many requests or the quota is used up (429)",
                    "You hit the provider's limit or your credit is finished. Wait a moment, or add credit.",
                ),
                (
                    "Couldn't reach the provider",
                    "No internet, a firewall, or a local server (Ollama) that is not running. Start it, then press **Try again**.",
                ),
                (
                    "This model cannot chat",
                    "Some providers (such as DeepL, for translation, or image makers) offer models that do not chat. Choose a chat model.",
                ),
                (
                    "The answer was not understood",
                    "The address answered, but not like a chat model. Check that the Base URL ends where the provider says (for example …/v1).",
                ),
                ("Files could not be read as text", "The attached file is a picture or a binary format. Only text files can be sent."),
            ]),
            H("Other problems"),
            List(&[
                "**A window that stays empty or flickers**: in Settings › General switch off graphics acceleration and restart.",
                "**A file on Home is light grey**: it no longer exists at that place. Press Cleanup to take such lines off the list.",
                "**Settings do not change a language or AI switch**: the options with an asterisk are applied after a restart.",
                "**A damaged settings file**: Glyphra keeps it as settings.json.bad and starts with defaults, so nothing is lost; you can open the .bad file in a text editor.",
            ]),
            P(
                "If something here does not help, note the exact message and what you did before it, and report it on the project page at github.com/kdugardyn66/glyphra.",
            ),
        ],
    }
}

/// `**bold**` and `*italic*` inside a line of text; a backslash makes the next character plain.
fn inline(text: &'static str) -> Element {
    let parts = split_inline(text);
    rsx! {
        for (i , (b , it , s)) in parts.into_iter().enumerate() {
            if b {
                strong { key: "{i}", "{s}" }
            } else if it {
                em { key: "{i}", "{s}" }
            } else {
                span { key: "{i}", "{s}" }
            }
        }
    }
}

fn split_inline(text: &str) -> Vec<(bool, bool, String)> {
    let mut parts: Vec<(bool, bool, String)> = Vec::new();
    let (mut bold, mut italic) = (false, false);
    let mut buf = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            // a backslash makes the next character plain text
            if let Some(n) = chars.next() {
                buf.push(n);
            }
        } else if c == '*' {
            if !buf.is_empty() {
                parts.push((bold, italic, std::mem::take(&mut buf)));
            }
            if chars.peek() == Some(&'*') {
                chars.next();
                bold = !bold;
            } else {
                italic = !italic;
            }
        } else {
            buf.push(c);
        }
    }
    if !buf.is_empty() {
        parts.push((bold, italic, buf));
    }
    parts
}

#[component]
pub fn HelpPage() -> Element {
    let model = use_context::<Signal<AppModel>>();
    let current = model.read().help;
    let blocks = topic(current);
    rsx! {
        div { class: "settings help",
            div { class: "set-nav",
                h2 { {t("Help")} }
                for tp in HelpTopic::ALL {
                    button {
                        key: "{tp.label()}",
                        class: format!("set-item d{}{}", tp.depth(), if tp == current { " active" } else { "" }),
                        onclick: move |_| run(model, Command::OpenHelp(tp)),
                        {t(tp.label())}
                    }
                }
            }
            div { class: "set-pane",
                div { class: "pane-scroll",
                    // keyed by topic, so the page starts at the top for every topic
                    article { key: "{current.label()}", class: "manual selectable",
                        h1 { {t(current.label())} }
                        p { class: "note", {t("The manual is written in English.")} }
                        for (i , b) in blocks.into_iter().enumerate() {
                            match b {
                                H(text) => rsx! { h3 { key: "{i}", "{text}" } },
                                P(text) => rsx! { p { key: "{i}", {inline(text)} } },
                                Note(text) => rsx! { p { key: "{i}", class: "callout", {inline(text)} } },
                                List(items) => rsx! {
                                    ul { key: "{i}",
                                        for (j , it) in items.iter().enumerate() {
                                            li { key: "{j}", {inline(it)} }
                                        }
                                    }
                                },
                                Steps(items) => rsx! {
                                    ol { key: "{i}",
                                        for (j , it) in items.iter().enumerate() {
                                            li { key: "{j}", {inline(it)} }
                                        }
                                    }
                                },
                                Table(rows) => rsx! {
                                    table { key: "{i}", class: "kv",
                                        for (j , (k , v)) in rows.iter().enumerate() {
                                            tr { key: "{j}",
                                                th { {inline(k)} }
                                                td { {inline(v)} }
                                            }
                                        }
                                    }
                                },
                                Shot(name, caption) => rsx! {
                                    figure { key: "{i}",
                                        img { src: shot_src(name), alt: "{caption}" }
                                        figcaption { "{caption}" }
                                    }
                                },
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_topic_has_text_and_every_screenshot_it_names_exists() {
        for tp in HelpTopic::ALL {
            let blocks = topic(tp);
            assert!(blocks.len() >= 3, "{tp:?} is too short");
            for b in blocks {
                if let Shot(name, caption) = b {
                    assert!(SHOT_NAMES.contains(&name), "{tp:?}: unknown screenshot {name}");
                    assert!(!caption.is_empty());
                }
            }
        }
    }

    #[test]
    fn inline_marks_and_escapes() {
        assert_eq!(
            split_inline("a **b** *c* \\* d"),
            vec![
                (false, false, "a ".to_string()),
                (true, false, "b".to_string()),
                (false, false, " ".to_string()),
                (false, true, "c".to_string()),
                (false, false, " * d".to_string()),
            ]
        );
        assert_eq!(split_inline("C:\\\\x"), vec![(false, false, "C:\\x".to_string())]);
    }

    #[test]
    fn base64_matches_the_standard() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"Glyphra!"), "R2x5cGhyYSE=");
    }
}
