# Glyphra

Markdown documents and presentations in one workspace, with AI and team
collaboration. Rust and Dioxus; macOS, Linux and Windows.

**Version 0.3.4** — quick access block before the File tab (AutoSave switch, Save, Undo, Redo).

**Version 0.3.3** — Design ribbon: Pages, Fonts (body and code font and size), page background colour, watermark, page setup (A3, Tabloid, Legal, A4, Letter, A5; portrait or landscape; narrow, normal, wide margins); menu order File, Home, Insert, Design, Slides, References, Review, View.

**Version 0.3.2** — Reference ribbon: table of contents (with page numbers or links), captions, table of figures, cross-references, table of authorities, footnotes and endnotes with note options, citations with 7 styles and a bibliography, Citations pane.

**Version 0.3.1** — Insert ribbon: Image (from file, from clipboard), diagrams (Mermaid, Graphviz, PlantUML, WaveDrom), chart gallery with all OnlyOffice types (incl. 3D), SmartArt, Include file (file symbol with name, copied into the file folder), code blocks per group plus runnable code, equations with previews; Cover Page moved to Design, new References tab (Table of Contents).

**Version 0.3.0** — the Home ribbon: Glyphra (AI Chat, AI Tools), Clipboard, Font (change case, badges, highlight, font color), Paragraph (bullets, numbering, multilevel list, alignment, shading, quote, line, callouts, code blocks by language group), Styles (Normal, Heading 1–6, Code, Quote, Title, Subtitle) and Find & Replace.

**Version 0.2.4** — Open file: Tabbed (a Glyphra tab plus one tab per document, menu hidden on document tabs) or Windowed (each document in its own window without tabs).

**Version 0.2.1** — Glyphra's own file types, on top of 0.2.0 (the editor of MdCraft in every tab, and the AI Chat topics):

- **File types**: `.mdd` (document), `.mds` (spreadsheet), `.mdp` (presentation) and the templates `.mtd`, `.mts`, `.mtp` are renamed zip files: the Markdown file plus the folders `picture/`, `media/` and `other/`. Saving copies pictures, media and linked files into the package. A new document has no file until the first Save, which acts as Save As (a package, a template, or a plain `.md`). Templates go to a folder per language: yours, or (checkbox *System*) the one for all users; the templates that come with the app are installed there. Unsaved work is kept as a hidden recovery copy (`.Untitled Document 01.mdd` in `~/Documents/Glyphra`, or `.name.mdd` next to the document). Older MdCraft `.mdd` and `.mds` slide files still open and are saved as the new types

Version 0.2.0:

- **Editor**: every document opens in a tab with MdCraft's editor: ribbon (Home, Insert, Design, Slides, Review, View, Table), Markdown source with live preview, File view (templates, My templates, Save As .mdd/.mds/.mdp, templates or .md, export HTML/PDF, print), diagrams (Mermaid, Graphviz, PlantUML), charts, maths, code chunks, slide show (F5), comments and spell check. One engine per tab, in this program; nothing is sent anywhere. MdCraft's own command line, MCP server and agent bridge are **not** part of Glyphra
- **AI Chat topics** in three groups, shown in the chat window: Text (10), Spreadsheet (9), Slides (10). The group follows the open document; answers can be put into the document with **Insert** or **Replace document**

The start screen and the left menu bar:

- **Home**: Create new (Text, Sheet, Slides) and your recent files
- **Open**: recent folders and Browse
- **Templates**: Markdown templates in three tabs (Documents, Spreadsheets, Presentations), with search, Category / Purpose / Language filters and live thumbnails
- **Settings › AI Models**: 19 providers by region (Europe, Asia-Pacific, North America, local) with 55 models, ported from Glyphra; custom providers pick an API and region
- **AI Tools**: the catalogue of planned tools (they arrive in a later version)
- **Collaboration**: placeholder for the server part
- **AI Chat**: the right-hand panel, toggled from the menu bar. Ask the model you connected; the prompt buttons, History, attachments and the AI Tools run in it
- **Settings**: General (applied with *Apply*; Appearance (System, Light or Dark), a light theme (Modern Light, Solarized Light, Light+) and a dark theme (Modern Dark, Solarized Dark, Dark+); default System with Modern Light and Modern Dark), AI Models (providers, API keys encrypted (AES-256-GCM) inside the settings file), Model Assignment, MCP Servers (validated JSON editor)

The editor is MdCraft's, by the same author, taken in without its CLI, MCP and agent parts; its notices are in
[docs/mdcraft/](docs/mdcraft/). See [docs/consolidation.md](docs/consolidation.md) for the roadmap and for what came from mdCraft,
Glyphra 0.2 and ONLYOFFICE's layout.

## Run

```
cargo run -p glyphra
```

Linux needs `libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev`. Settings live in the platform's config
folder (`GLYPHRA_CONFIG_DIR` overrides it); new documents go to `~/Documents/Glyphra`.

## Build packages

```
./build.sh                 # on macOS: Glyphra.app and Glyphra-0.2.0-macos-<arch>.dmg in dist/
./build.sh --universal     # Apple silicon + Intel in one binary
./build.sh --no-dmg        # the .app only
./build.sh --run           # build and open the app
```

**Linux:** `./build.sh` makes a `.tar.gz`, plus `.deb`, `.rpm` and AppImage when `dpkg-deb`, `rpmbuild` and
`appimagetool` are installed (`--tar-only` for the archive alone). **Windows:** `.\scripts\build-windows.ps1`
makes a portable `.zip`; `-Msi` adds an installer (WiX CLI), `-Arch arm64` targets Windows on ARM.

**macOS:** needs Rust and the Xcode command line tools. The `.dmg` is made with `diskutil image` on macOS 26 and newer
and with `hdiutil` on older systems; Finder lays out the window (allow Terminal to control Finder when
asked, or `DMG_LAYOUT=0` for a plain image, as in CI). Without `APPLE_SIGNING_IDENTITY` the app is ad-hoc
signed and runs on the Mac that built it; set `APPLE_SIGNING_IDENTITY` and `APPLE_NOTARY_PROFILE` to sign
and notarize for distribution. `./build.sh --help` lists every option. The window background is
`packaging/macos/dmg-background.svg` (`tools/gen_dmg_background.sh` renders the PNGs).

## Layout

| Path | What |
|---|---|
| `crates/gl-core` | Model, commands, menu bar as data, AI providers, chat topics (no UI) |
| `crates/gl-editor` | The editor engine (from MdCraft, formerly `mdcraft-core`): renderer, local server (127.0.0.1, per tab) and the editor interface (`web/`); bundle sources in `tools/editor-bundle` |
| `crates/gl-store` | Settings, recent files, atomic writes, encrypted API keys |
| `crates/gl-templates` | The Markdown templates |
| `crates/gl-ui` | Dioxus components and `glyphra.css` |
| `apps/glyphra` | The binary and the native menu |
| `deploy/` | Docker Compose and nginx for the server side (skeleton) |

## Licence

MIT or Apache-2.0, at your option.


## Where the models come from

Once a provider is connected (or while you type its key in the form), Glyphra asks the provider's own models endpoint which models it offers and lists exactly those in Settings › AI Models and in the AI Chat model picker. The endpoints, how the key is sent and how the answer is read are data in `crates/gl-core/data/catalog.json` (`models_api` per provider; code in `crates/gl-core/src/models_api.rs`):

| Provider | Request |
|---|---|
| OpenAI, Mistral, Alibaba, DeepSeek, Moonshot, Sakana, Z.AI, Meta, xAI, LM Studio | `GET <base>/models`, `Authorization: Bearer <key>` |
| Anthropic | `GET /v1/models`, `x-api-key` + `anthropic-version` |
| Google Gemini | `GET /v1beta/models?key=<key>` |
| Cohere | `GET https://api.cohere.com/v1/models`, Bearer |
| Microsoft Foundry | `GET https://<resource>.openai.azure.com/openai/v1/models`, `api-key` |
| Ollama | `GET /api/tags` (no key) |
| Aleph Alpha | `GET <your endpoint>/models_available`, Bearer |
| Black Forest Labs | `GET https://api.bfl.ai/v1/models`, Bearer |
| DeepL | `GET /v2/languages?type=target`, `DeepL-Auth-Key` (lists languages, not models: a good answer only proves the key) |
| Your own OpenAI-compatible endpoint | `GET <base>/v1/models`, Bearer (providers you add yourself use the endpoint of the API they speak) |

It asks when a provider is chosen, when the model list is opened (Settings or AI Chat), and with the **Load models from the provider** link; the same address and key are not asked again within ten minutes. The answer is kept in `models.json` in the config folder, so the list is there when offline. Prices come from the built-in catalogue (the providers' endpoints do not publish them): models the provider offers that the catalogue does not know are listed without a price. If asking fails (wrong key, offline, no list at that address), the built-in suggestions stay and the reason is shown under the Model field. A model missing from the list can always be used: choose **Other — type a model ID…**.

Safety: the key is sent only to the provider's own address (or the endpoint you entered), over https (http only for `localhost`); redirects are never followed; answers are capped at 2 MB and 1000 models; the address with the key is never put in an error message.

## Languages

The interface is available in English (US/UK), Spanish (Latin America/Spain), Portuguese (Brazil/Portugal),
French (Canada/France), German, Italian and Dutch. Choose it in Settings › General › Interface language
(applies immediately; native menus follow after a restart). On first run Glyphra uses your system language
when it is supported, otherwise English (US).

Translations live in `crates/gl-core/i18n/<tag>.json` as `"English text": "translation"`.
Regional files (es-ES, pt-PT, fr-CA, en-GB) hold only the differences from their parent (es-419, pt-BR, fr-FR, English).
To add a language: add the JSON file, register it in `i18n.rs` (`LANGUAGES`, `CATALOGS`), and the tests check it
has every key with matching `{placeholders}`. Wrap new UI text in `t("…")`, `tr("… {x}", &[("x", v)])` or `tx("…")` for constants.

## Region

Settings › Region sets units (temperature, measurement), the first day of the week, short and long date and time
formats, decimal and thousands symbols and the currency (symbol, ISO code, text pattern for positive and negative
amounts). Pick one of 248 countries (or System) and its usual formats apply; tick "Change settings manually" to set
your own. Changes save at once. Date patterns use `yyyy MM dd dddd MMMM HH hh mm ss sss a`; text in `'quotes'` is kept.

The country data (currency, symbol, number, currency, date and time formats) comes from the World Currencies
workbook: `python3 tools/gen_region.py <workbook.xlsx> crates/gl-store/data/region.json` regenerates
`crates/gl-store/data/region.json`. Units and the first weekday are not in the workbook (`gl-store/src/region.rs`).
Known limits: one thousands symbol per region (Austria writes currency with dots, numbers with spaces; Glyphra
uses spaces for both), long dates have no weekday and month names come from the interface language.
Rendering lives in `crates/gl-core/src/region.rs` (`region::pattern`, `number`, `currency`, `temperature`, `length`);
set `GLYPHRA_REGION_EXPECTED` to run the test that compares all countries with the workbook's example strings.

A model of a connected provider can be changed or moved to another provider with "Edit" in the model's menu.

## Spreadsheets

A spreadsheet is a Markdown file: `type: spreadsheet` in the front matter, and every sheet a `## Heading` with a pipe table under it. **Create new › Spreadsheet** on Home, **File › New Spreadsheet** and the Spreadsheets tab of Templates (budget, expense report, invoice, project tracker, sales tracker, inventory, timesheet, gradebook, blank) make one; AI Tools has a Spreadsheet group (summarize, analyze, check calculations, clean up, add totals, sort, charts, explain, translate, CSV). Numbers are plain values: nothing is calculated yet, formulas come with the editor. Templates live in `templates/sheets/`.

## Help

**Help** (the button above Settings in the left menu bar, **Help › User Guide**, or **F1**) opens the manual: topics at the left like the sections of Settings, and for each topic a full description with screenshots. The text is in `crates/gl-ui/src/help.rs`; the screenshots are in `crates/gl-ui/assets/help/` and are compiled into the program, so Help works offline. When a page changes, retake its screenshot (1280×820 window, light theme, the sample data in `docs/`-style fixtures) and keep the file name. The manual is English only; the topic names and menu items are translated.

## AI Chat

Messages go to the chat model chosen in the panel, over the provider's own API: OpenAI-style chat completions (OpenAI, Ollama and the other compatible providers), Anthropic Messages and Google Gemini. DeepL and BFL cannot chat. The request code is in `crates/gl-core/src/chat.rs`.

- **What is sent**: your message, the earlier messages of that conversation (the last 30) and, as context, the document you are looking at plus any files you attached with **+**. Switch the document off with the ✕ on its pill. Nothing else leaves your computer, and only when you send.
- **Topics and AI Tools** are ready-made prompts: they need an open document or an attached file (Compare Documents needs two) and say so when missing. The chat reads the text as it is in the editor, unsaved edits included. *Convert to Book* arrives later.
- **History** is kept in `chats.json` in the config folder (50 chats, 200 messages each); delete one chat or all of them from the History menu.
- Answers arrive as a whole (no streaming); a long answer can take up to three minutes before a timeout is reported, with **Try again**.
