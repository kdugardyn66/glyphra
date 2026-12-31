# What came from where

| Source | Taken | Not yet taken (planned) |
|---|---|---|
| **mdCraft** (base functionality) | The 19 document and deck templates and placeholder logic (`gl-templates`); the "everything is a command" and "never lose work" rules; atomic writes | `gl-editor` renderer (diagrams, charts, math, media), CodeMirror editor and its commands, slides/present mode, CLI and MCP server |
| **Glyphra 0.2** (AI) | Dioxus 0.7 desktop startup and native-menu pattern; key storage (`secrets.rs`, now AES-GCM in the settings file); logo and app icons; the settings and Apply idea | `kd-ai` provider layer (streaming chat, tasks), Fluent i18n (4 languages), packaging scripts |
| **ONLYOFFICE Desktop Editors** (layout) | Layout only, from screenshots: icon rail, Create new cards, Open, Templates gallery, AI Tools catalogue, Settings pages, right-hand AI panel. No code or assets | Left and right editor toolbars; document server (collaboration) |

ONLYOFFICE is AGPL-licensed. Glyphra uses none of its code, text or artwork; if that ever changes,
the licence consequences need to be settled first.

## Roadmap

| Version | Content |
|---|---|
| **0.1.0** | Start screen, left menu bar, Open, Templates, AI Tools catalogue, Settings (General, AI Models, Model Assignment, MCP Servers), AI panel layout, read-only document view, macOS `.app` + `.dmg`, Linux and Windows packages (`./build.sh`) |
| **0.2.0** | Editor: all of MdCraft (renderer, CodeMirror editor, ribbon, File view, export, slides) in every tab, one in-process engine per tab, without MdCraft's CLI, MCP and agent bridge; AI Chat topics for Text, Spreadsheet and Slides with Insert/Replace into the editor |
| **0.2.3** | Files the system hands to the program (double-click, Open with, command line) are opened, following the setting Open file; Open file: In a new window also applies to new documents and templates; untitled documents are numbered on across all windows (never the same name twice), and a file open in one window is not opened again in another; hidden recovery copies exist as long as a document is open; the in-app file lists show the new file types; files opened from Finder (double-click, Open with) are opened on macOS; closing a window or quitting removes the hidden recovery copies of documents without unsaved changes |
| **0.2.4** | Open file is now Tabbed or Windowed. Tabbed: the first tab is Glyphra, every new document, spreadsheet or presentation opens in a tab, an open file comes to the front; the menu on the left is hidden while a document tab is in front and comes back with the Glyphra tab or File > Home. Windowed: the Glyphra window stays, each new or opened document gets its own window without tabs; File > Home brings the Glyphra window to the front; with a document, spreadsheet or presentation open, File is a ribbon tab (Home first; New (blank document, spreadsheet and presentation, then the templates with search and Type/Category/Purpose/Language filters, standard and personal, in a page over the document); The start screen's Templates page is the same page. Open with the system's Open window and a file format list; Open recent with the ten latest files and an Open Recent page like Glyphra's Home list; Save, Save As; Save As and Export: Glyphra's own save window (name, path, view and grouping buttons, files, File format) (.docx .odt .txt .rtf / .xlsx .ods / .pptx .odp, and .epub .html .pdf for all; template formats show the templates folder); Print page in the pane, then the system's print dialog; Document properties with own properties (File › Options is gone: the options are Settings › Markdown on the start screen, next to Settings › Default Folders for the personal and shared document and template folders); Close Document closes the tab or window and focuses Glyphra; file icons per type) instead of the full-screen File view; the editor engine crate `mdcraft-core` is now `gl-editor`, and `mdcraft-templates` is folded into `gl-templates` |
| **0.3.1** | Insert ribbon: Image dropdown (from file, from clipboard; copied into `picture/` or `images/`), diagrams incl. PlantUML and WaveDrom with own icons, chart gallery (Column, Line, Pie, Bar, Area, Stock, XY, Radar, Combo, 3D variants), SmartArt, Include file (symbol + name above/left/right/under; copied into `other/` or `files/`), code blocks per group and runnable Python/JS/TS, equation previews; Cover Page → Design; References tab with Table of Contents |
| **0.3.3** | Design ribbon: Pages (cover, copyright, contents, main body, appendix, bibliography, index), Fonts with code size (`monofontsize`), page colour (`pagecolor`), page setup in mm and inches; tab order File, Home, Insert, Design, Slides, References, Review, View; Slides inactive unless a presentation is open, Design inactive for spreadsheets |
| **0.3.4** | Quick access block before the File tab: AutoSave switch, Save, Undo, Redo |
| **0.3.2** | Reference ribbon: `[TOC]`/`[TOC pages]`, captions (`Figure: text {#id}`) with `[TOF]`, cross-references (`[](#id "label")`), `<!--toa:Cat\|Text-->` with `[TOA]`, footnotes/endnotes (`[^1]`, `[^en1]`) with note options in the front matter, citations (`[@key]`) from `references:` in the front matter, 7 styles, `[BIBLIOGRAPHY]`, Citations pane |
| **0.3.0** | The Home ribbon of the editor: Glyphra (AI Chat shows or hides the AI panel, AI Tools opens the catalogue; only inside Glyphra), Clipboard (Cut, Copy / Paste, Clear Formatting), Font (font, size, bigger, smaller, Change case, bold, italic, underline, strikethrough, inline code, subscript, superscript, Badges green/amber/red, highlight color, font color), Paragraph (Bullets, Numbering, Multilevel list = numbered headings starting with Heading 1, indents, Alignment, Shading, Quote, Horizontal line, Callout, Code block by language group with submenus), Styles (Normal, Heading 1–6, Code, Quote, Title, Subtitle) and Find & Replace; menus can have submenus |
| **0.2.2** | AI Models: connect a provider once with one API key; models are only choices (default model picker, change or remove the key per provider); no per-model Edit, Base URL or Profile name |
| **0.2.1** | Glyphra file types: `.mdd .mtd .mds .mts .mdp .mtp` (zip packages with `picture/`, `media/`, `other/` and the Markdown file), template folders per language (user and all users), first Save as Save As, hidden recovery copies, installer step and file associations; old `.mdd`/`.mds` still open |
| 0.3.0 | AI Chat and AI Tools on `kd-ai` (providers, streaming, model assignment in use); local SQLite cache |
| 0.4.0 | i18n (en, nl, fr, de) |
| 0.5.0 | Collaboration server (Rust, PostgreSQL, nginx, Docker): accounts, shared folders, live editing, comments, chat |
| later | ChromeOS; iOS, iPadOS and Android apps |

## What 0.2.0 took from MdCraft

Taken in: `mdcraft-core`, renamed `gl-editor` in 0.2.4 (comrak renderer, the local server and the whole editor interface),
the CodeMirror bundle sources (its template loader was folded into `gl-templates` in 0.2.4: one catalogue of 28 templates for both Glyphra and the editor). Left out on purpose: `mdcraft-cli`
(command line, MCP server, live bridge) and the in-page agent (`agent.rs`, `agent.js`).
Changed: the engine is started once per tab inside Glyphra; the window reaches it through the
`glyphra-editor` protocol (a frame may not load an `http` page from the window); native
dialogs, links, title, close and "new window" go to Glyphra through window messages
(`embed.js`); the editor's settings, recent files and recovery copies live in Glyphra's own
settings folder under `editor/`; the code builds without the Unix-only parts so Windows can
build it (not yet tried there).

## Glyphra files (0.2.1)

| Extension | Holds | Template |
|---|---|---|
| `.mdd` | Markdown document | `.mtd` |
| `.mds` | Markdown spreadsheet | `.mts` |
| `.mdp` | Markdown presentation | `.mtp` |

A file is a zip: `<name>.md` in the root, and the folders `picture/`, `media/`, `other/` (links through URLs are not stored). The code is in `crates/gl-package` (zip reading and writing, template folders, recovery names) and `crates/gl-editor/src/package.rs` (the editor: work folder, copying linked files in).

| | macOS | Linux | Windows |
|---|---|---|---|
| Templates, shared (the standard templates) | `/Users/Shared/Glyphra/Templates/<language>` | `/usr/local/share/glyphra/templates/<language>` | `%PUBLIC%\Glyphra\Templates\<language>` |
| Templates, user | `~/Library/Application Support/Glyphra/Templates/<language>` | `~/.local/share/glyphra/templates/<language>` | `%APPDATA%\Glyphra\Templates\<language>` |

The Linux and Windows folders were chosen by the usual conventions of those systems (the macOS ones are as specified). The templates that come with the app are written to the folder for all users in `en-US` by `glyphra --install-templates` (run by the `.deb`/`.rpm` scripts and the MSI; the app also tries it at start) and carry a note in the zip so the app lists them once.
