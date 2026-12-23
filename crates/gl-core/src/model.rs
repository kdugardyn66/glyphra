//! The application model: which page is showing, the open tabs, the Templates filter, the
//! settings draft and the AI model profiles. Actions arrive as [`Command`]s.

use crate::i18n::{t, tr, tx};
use crate::providers::{self, Protocol, Region};
use gl_store::secrets::{self, Vault};
use gl_store::settings::DEFAULT_MCP_CONFIG;
use gl_store::{
    Appearance, CustomProvider, Library, ModelProfile, OpenIn, Settings, SpellingDetection, Store, ThemeFamily, atomic_write,
    mcp_server_names, now, validate_mcp,
};
use gl_templates::{self as tpl, Filter, Kind, Template};
use std::path::{Path, PathBuf};

/// Templates shown per page on the Templates page.
/// Templates per page until the size of the window is known.
pub const TEMPLATES_PER_PAGE: usize = 10;

/// The grid of templates: the narrowest card, the space between cards and rows, the shape of a
/// thumbnail (width / height) and the height of a card below its thumbnail (gap + name).
const CARD_MIN: f32 = 150.0;
const CARD_GAP: f32 = 18.0;
const ROW_GAP: f32 = 22.0;
const THUMB_RATIO: f32 = 0.707;
const CARD_FOOT: f32 = 30.0;
/// The page bar below the grid, with its margin.
const PAGER: f32 = 66.0;

/// How many templates make complete rows that all show at once in a grid `width` wide, with
/// `height` left for the cards. At least one row, so a tiny window still shows something.
pub fn templates_that_fit(width: f32, height: f32) -> usize {
    let columns = (((width + CARD_GAP) / (CARD_MIN + CARD_GAP)).floor().max(1.0)) as usize;
    let card_w = (width - CARD_GAP * (columns as f32 - 1.0)) / columns as f32;
    let row = card_w / THUMB_RATIO + CARD_FOOT + ROW_GAP;
    let rows = (((height - PAGER + ROW_GAP) / row).floor().max(1.0)) as usize;
    columns * rows
}

pub use crate::files::OPENABLE;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Home,
    Open,
    Templates,
    Collaboration,
    AiTools,
    Settings,
    Help,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsSection {
    General,
    Region,
    DefaultFolders,
    AiModels,
    ModelAssignment,
    McpServers,
    MdCode,
    MdFonts,
    MdEditor,
    MdPreview,
}

/// A group of pages in the list of Settings (a heading above them), or none for the first ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsGroup {
    None,
    Ai,
    Markdown,
}

impl SettingsGroup {
    pub fn label(self) -> &'static str {
        match self {
            SettingsGroup::None => "",
            SettingsGroup::Ai => tx("AI"),
            SettingsGroup::Markdown => tx("Markdown"),
        }
    }
}

impl SettingsSection {
    pub const ALL: [SettingsSection; 10] = [
        SettingsSection::General,
        SettingsSection::Region,
        SettingsSection::DefaultFolders,
        SettingsSection::AiModels,
        SettingsSection::ModelAssignment,
        SettingsSection::McpServers,
        SettingsSection::MdCode,
        SettingsSection::MdFonts,
        SettingsSection::MdEditor,
        SettingsSection::MdPreview,
    ];
    pub fn group(self) -> SettingsGroup {
        match self {
            SettingsSection::General | SettingsSection::Region | SettingsSection::DefaultFolders => SettingsGroup::None,
            SettingsSection::AiModels | SettingsSection::ModelAssignment | SettingsSection::McpServers => SettingsGroup::Ai,
            _ => SettingsGroup::Markdown,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            SettingsSection::General => tx("General"),
            SettingsSection::Region => tx("Region"),
            SettingsSection::DefaultFolders => tx("Default Folders"),
            SettingsSection::AiModels => tx("Models"),
            SettingsSection::ModelAssignment => tx("Model Assignment"),
            SettingsSection::McpServers => tx("MCP Servers"),
            SettingsSection::MdCode => tx("Code, diagrams and media"),
            SettingsSection::MdFonts => tx("Fonts"),
            SettingsSection::MdEditor => tx("Editor"),
            SettingsSection::MdPreview => tx("Preview"),
        }
    }
    /// The page of the editor's options that this section shows (the Markdown pages).
    pub fn markdown_page(self) -> Option<&'static str> {
        match self {
            SettingsSection::MdCode => Some("code"),
            SettingsSection::MdFonts => Some("fonts"),
            SettingsSection::MdEditor => Some("editor"),
            SettingsSection::MdPreview => Some("preview"),
            _ => None,
        }
    }
}

/// The folders Settings › Default Folders lets the user choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultFolder {
    PersonalDocuments,
    PersonalTemplates,
    SharedDocuments,
    SharedTemplates,
}

impl DefaultFolder {
    pub const ALL: [DefaultFolder; 4] = [
        DefaultFolder::PersonalDocuments,
        DefaultFolder::PersonalTemplates,
        DefaultFolder::SharedDocuments,
        DefaultFolder::SharedTemplates,
    ];
    pub fn label(self) -> &'static str {
        match self {
            DefaultFolder::PersonalDocuments => tx("Personal Document Folder"),
            DefaultFolder::PersonalTemplates => tx("Personal Template Folder"),
            DefaultFolder::SharedDocuments => tx("Shared Document Folder"),
            DefaultFolder::SharedTemplates => tx("Shared Template Folder"),
        }
    }
}

fn folder_choices(s: &Settings) -> crate::files::FolderChoices {
    crate::files::FolderChoices {
        personal_templates: s.personal_templates_dir.clone(),
        shared_documents: s.shared_documents_dir.clone(),
        shared_templates: s.shared_templates_dir.clone(),
    }
}

/// The topics of the manual, in the order of the list at the left of the Help page: Glyphra
/// itself, its pages, and under Settings its five parts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpTopic {
    Glyphra,
    AiChat,
    Home,
    Open,
    Templates,
    Collaboration,
    AiTools,
    Help,
    Settings,
    General,
    Region,
    AiModels,
    ModelAssignment,
    McpServers,
}

impl HelpTopic {
    pub const ALL: [HelpTopic; 14] = [
        HelpTopic::Glyphra,
        HelpTopic::AiChat,
        HelpTopic::Home,
        HelpTopic::Open,
        HelpTopic::Templates,
        HelpTopic::Collaboration,
        HelpTopic::AiTools,
        HelpTopic::Help,
        HelpTopic::Settings,
        HelpTopic::General,
        HelpTopic::Region,
        HelpTopic::AiModels,
        HelpTopic::ModelAssignment,
        HelpTopic::McpServers,
    ];
    pub fn label(self) -> &'static str {
        match self {
            HelpTopic::Glyphra => tx("Glyphra"),
            HelpTopic::AiChat => tx("AI Chat"),
            HelpTopic::Home => tx("Home"),
            HelpTopic::Open => tx("Open"),
            HelpTopic::Templates => tx("Templates"),
            HelpTopic::Collaboration => tx("Collaboration"),
            HelpTopic::AiTools => tx("AI Tools"),
            HelpTopic::Help => tx("Help"),
            HelpTopic::Settings => tx("Settings"),
            HelpTopic::General => tx("General"),
            HelpTopic::Region => tx("Region"),
            HelpTopic::AiModels => tx("Models"),
            HelpTopic::ModelAssignment => tx("Model Assignment"),
            HelpTopic::McpServers => tx("MCP Servers"),
        }
    }
    /// How far the topic is indented in the list: 0 for Glyphra, 1 for its pages and Settings,
    /// 2 for the parts of Settings.
    pub fn depth(self) -> u8 {
        match self {
            HelpTopic::Glyphra => 0,
            HelpTopic::General | HelpTopic::Region | HelpTopic::AiModels | HelpTopic::ModelAssignment | HelpTopic::McpServers => 2,
            _ => 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    ShowPage(Page),
    OpenSettings(SettingsSection),
    /// The Help page, at this topic.
    OpenHelp(HelpTopic),
    ToggleAiPanel,
    NewDocument(Kind),
    NewFromTemplate(String),
    /// A new document from a template file (`.mtd .mts .mtp`) of the user or for all users.
    NewFromTemplateFile(PathBuf),
    /// Show the file dialog, starting in this folder (or the documents folder).
    OpenDialog(Option<PathBuf>),
    /// Open a file: in a tab, or in a window of its own when Settings say so.
    OpenPath(PathBuf),
    /// Open a file in a tab of this window, whatever the setting says.
    OpenPathHere(PathBuf),
    /// Attach the file to AI Chat and show the AI panel (Home: "Open in Chat").
    OpenInChat(PathBuf),
    /// Run a new-document command in this window, whatever the setting Open file says.
    CreateHere(Box<Command>),
    /// Take a file off the AI Chat's attachments.
    DetachFromChat(PathBuf),
    /// Send a message in the current chat (a new one when none is open).
    SendChat(String),
    /// Send the last message again after a failure.
    RetryChat,
    /// One of the prompts above the message box (index in `chat::CHIPS`).
    ChatChip(usize),
    /// Show the topics of this group in the chat window.
    SetChatGroup(crate::chat::Group),
    /// Light, dark or the system's: the general setting, which every window and tab follows.
    SetAppearance(Appearance),
    /// A tool from the AI Tools catalogue, run in the chat on the current document (by title).
    RunChatTool(String),
    /// The answer to `Effect::Chat`: the text of the answer, or why it failed.
    ChatReplied {
        chat: String,
        result: Result<String, String>,
    },
    NewChat,
    OpenChat(String),
    DeleteChat(String),
    ClearChats,
    /// Whether the document you are looking at is sent along with your messages.
    ToggleChatDocument,
    ToggleChatExpanded,
    /// "Attach a file…" in the chat: ask for a file to attach.
    ChooseChatFile,
    /// A file chosen for the chat.
    AttachToChat(PathBuf),
    /// Home: show the file in the file manager.
    RevealPath(PathBuf),
    /// Home: pin or unpin a file in the list.
    TogglePin(PathBuf),
    /// Home: take a file off the list (the file itself stays on disk).
    ForgetRecent(PathBuf),
    /// Home: remove everything from the list whose file no longer exists.
    CleanupRecent,
    /// Home: remove everything from the list.
    ClearRecent,
    /// The Glyphra tab (with the menu) comes to the front, on the page it was on.
    ShowGlyphra,
    ActivateTab(usize),
    /// Close this tab at once, without asking the editor about unsaved changes.
    CloseTab(usize),
    CloseActiveTab,
    /// Runs a command of the editor (`file.save`, `file.print`, …) in the document in front.
    EditorCommand(&'static str),
    /// File › Open: the Open page of the start screen, or the Open screen of the document in front.
    MenuOpen,
    /// File › Open Recent…: the Home page of the start screen, or the recent files of the document in front.
    MenuOpenRecent,
    /// The close button of a tab: the editor asks about unsaved changes, then `CloseTabById`.
    AskCloseTab(usize),
    /// The editor of this tab is done (nothing left to save or the changes were let go).
    CloseTabById(u64),
    /// What the editor reports about its document: title, file (None while unsaved) and edits.
    EditorState {
        id: u64,
        title: String,
        path: Option<PathBuf>,
        dirty: bool,
    },
    /// Use this model for AI Chat. The provider must be connected; its key is not asked again.
    UseModel {
        provider: String,
        model: String,
    },
    /// Use the next cheaper or more expensive model of the provider AI Chat is using now.
    StepModel(Step),
    /// Ask the provider (`Some(id)`) or every connected provider (`None`) which models it offers.
    /// Asks again only when the address or key changed, or after ten minutes.
    FetchModels(Option<String>),
    /// Asks every connected provider for its models again, whatever was asked a moment ago.
    RefreshModels,
    /// The "Load models" button: ask this provider now, whatever was asked before.
    ReloadModels(String),
    /// The answer to `Effect::FetchModels`: the text of the answer, or why it failed.
    ModelsFetched {
        provider: String,
        result: Result<String, String>,
    },
    Quit,
}

/// Which way to move in a provider's price list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Cheaper,
    Pricier,
}

/// A model in the lists of Settings and AI Chat.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelEntry {
    pub id: String,
    pub name: String,
    /// "$3 / $15" or a note; empty when the price is not known.
    pub price_short: String,
    /// "$3 in / $15 out per 1M tokens", or what is known; empty when unknown.
    pub price_label: String,
    pub chat: bool,
    pub cost: Option<f32>,
}

/// One entry of the model switcher: a model of a connected provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelChoice {
    pub provider: String,
    pub provider_name: String,
    pub model: String,
    /// The model's name; the price is shown in the list only, never once chosen.
    pub name: String,
    /// "$3 / $15" (per 1M tokens in / out), or empty.
    pub price: String,
    pub current: bool,
}

/// What only the platform layer can do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Send this request to a provider and answer with `Command::ModelsFetched`.
    FetchModels {
        provider: String,
        request: crate::models_api::Request,
    },
    OpenFileDialog {
        start: PathBuf,
    },
    /// Show this file in a new Glyphra window (it opens there with `Command::OpenPathHere`).
    OpenWindow(PathBuf),
    /// A window of its own that starts with this command (a new document or a template).
    OpenWindowWith(Command),
    /// Show this file (or folder) in the file manager.
    Reveal(PathBuf),
    /// Send this request to the model of the chat and answer with `Command::ChatReplied`.
    Chat {
        chat: String,
        request: crate::models_api::Request,
    },
    /// Ask for a file to attach to the chat; the answer is `Command::AttachToChat`.
    ChooseChatFile {
        start: PathBuf,
    },
    /// Ask the editor of this tab to close itself (it asks about unsaved changes first).
    RequestCloseTab(u64),
    /// Run this editor command in the page of this tab.
    EditorCommand {
        id: u64,
        command: &'static str,
    },
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeKind {
    Info,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub kind: NoticeKind,
    pub text: String,
}

/// An open document: a tab with an editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tab {
    /// Never reused while the program runs; the editor of the tab is known by it.
    pub id: u64,
    pub path: PathBuf,
    pub title: String,
    /// The text when the tab was opened (the editor holds the live text).
    pub content: String,
    /// The editor reports unsaved changes.
    pub dirty: bool,
    /// A new document that has no file yet: the first Save asks where to put it.
    pub fresh: Option<Fresh>,
}

/// Where a new document comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fresh {
    /// Its text is `Tab::content` (a blank document or one of the app's templates).
    Text,
    /// A template file (the editor fills it in and brings its pictures along).
    Template(PathBuf),
}

static NEXT_TAB_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// The fields of Settings › General that wait for Apply.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeneralDraft {
    pub user_name: String,
    pub language: String,
    pub appearance: Appearance,
    pub light_theme: ThemeFamily,
    pub dark_theme: ThemeFamily,
    pub open_file_in: OpenIn,
    pub spelling: SpellingDetection,
    pub gpu_acceleration: bool,
    pub ai_enabled: bool,
}

impl GeneralDraft {
    fn from(s: &Settings) -> Self {
        Self {
            user_name: s.user_name.clone(),
            language: s.language.clone(),
            appearance: s.appearance,
            light_theme: s.light_theme,
            dark_theme: s.dark_theme,
            open_file_in: s.open_file_in,
            spelling: s.spelling,
            gpu_acceleration: s.gpu_acceleration,
            ai_enabled: s.ai_enabled,
        }
    }
}

/// A provider that is set up: one API key serves all of its models.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectedProvider {
    pub id: String,
    pub name: String,
    pub needs_key: bool,
    pub has_key: bool,
}

/// The "Connect new AI Model" form.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AddModelForm {
    /// Catalogue id, or `custom:<name>`.
    pub provider: String,
    pub api_key: String,
    pub base_url: String,
    pub model: String,
    pub profile_name: String,
    /// The provider is connected already: its saved key is used, so none is asked for.
    pub connected: bool,
    /// The id of the connected model being edited; `None` when a new one is added.
    pub editing: Option<String>,
}

/// Where a provider's API key is kept (one key for all of its models).
/// Seconds since 1970.
fn unix_now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn provider_key_name(provider: &str) -> String {
    format!("ai.provider.{provider}")
}

impl AddModelForm {
    fn needs_key(&self) -> bool {
        !self.connected && providers::get(&self.provider).is_none_or(|p| p.needs_key)
    }

    /// All required fields are filled in and the URL looks like one.
    pub fn valid(&self) -> bool {
        !self.provider.is_empty()
            && !self.model.trim().is_empty()
            && (self.base_url.starts_with("http://") || self.base_url.starts_with("https://"))
            && (!self.needs_key() || !self.api_key.trim().is_empty())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CustomProviderForm {
    pub name: String,
    pub base_url: String,
    /// A [`Region`] id; empty means local.
    pub region: String,
    /// A [`Protocol`] id; empty means OpenAI Chat Completions.
    pub protocol: String,
}

/// The MCP servers JSON editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpEditor {
    pub text: String,
    pub error: Option<String>,
}

/// The Templates page: tab, search, filters and page number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplatesState {
    pub filter: Filter,
    pub page: usize,
    /// How many fit the window (see `templates_that_fit`).
    pub per_page: usize,
}

/// One row of the Home (recent files) or Open (recent folders) table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub stem: String,
    /// With its dot, e.g. ".md"; empty for folders.
    pub ext: String,
    pub location: String,
    pub when: String,
    pub path: PathBuf,
    /// The file is still on disk (rows of missing files are shown light).
    pub exists: bool,
    pub pinned: bool,
}

/// The templates to show and how many pages there are.
pub struct TemplateView {
    pub items: Vec<&'static Template>,
    pub page: usize,
    pub pages: usize,
    pub total: usize,
}

pub struct AppModel {
    store: Store,
    vault: Vault,
    /// Keys that could not be saved: kept until Glyphra closes.
    memory_secrets: std::collections::HashMap<String, String>,
    pub settings: Settings,
    pub library: Library,
    pub page: Page,
    pub tabs: Vec<Tab>,
    /// Files attached to the AI Chat (shown above the message box).
    pub chat_files: Vec<PathBuf>,
    /// The conversations, newest first, and the one showing (none: a new one starts with the next message).
    pub chats: Vec<crate::chat::Chat>,
    pub chat_current: Option<String>,
    /// The conversation waiting for an answer.
    pub chat_busy: Option<String>,
    /// The API the waiting question was sent to (the model may be switched while waiting).
    chat_sent_to: Protocol,
    /// Why the last question failed (shown under the conversation with "Try again").
    pub chat_error: Option<String>,
    /// Send the document you are looking at along with your messages.
    pub chat_use_document: bool,
    /// The group of topics picked in the chat window; none = the one that fits the document.
    pub chat_group_choice: Option<crate::chat::Group>,
    /// The panel is wide.
    pub chat_expanded: bool,
    /// `Some(i)`: tab `i` is in front instead of a page.
    pub active_tab: Option<usize>,
    /// A window that holds one document and nothing else (Open file: Windowed): no Glyphra tab,
    /// no tab strip, no menu on the left.
    pub bare: bool,
    pub section: SettingsSection,
    /// The topic showing on the Help page.
    pub help: HelpTopic,
    pub draft: GeneralDraft,
    pub templates: TemplatesState,
    pub add_model: Option<AddModelForm>,
    pub custom_form: Option<CustomProviderForm>,
    pub mcp: Option<McpEditor>,
    pub notice: Option<Notice>,
    /// What each provider last said it offers (kept in `models.json`), by provider id.
    received: std::collections::BTreeMap<String, crate::models_api::Received>,
    /// Providers being asked right now.
    models_busy: std::collections::HashSet<String>,
    /// Why the last question to a provider failed (cleared by the next good answer).
    models_failed: std::collections::HashMap<String, String>,
    /// When and with what address/key a provider was last asked.
    models_checked: std::collections::HashMap<String, (std::time::Instant, u64)>,
    /// Bumped whenever the model itself changes the text of a form field (a reset, a provider
    /// choice, a form opening). Text fields use it as their key, so they are rebuilt with the new
    /// text; while the user types they are left alone (a field the app re-fills on every
    /// keystroke would lose characters typed faster than the round trip).
    pub form_gen: u32,
}

/// Choose the interface language at start: the saved one, or on the very first run the language
/// of the operating system (when supported), which is then saved.
pub fn init_language(store: &Store) {
    let first_run = !store.dir().join("settings.json").exists();
    let mut settings = store.load_settings();
    if first_run {
        settings.language = crate::i18n::system_language().to_string();
        let _ = store.save_settings(&settings);
    }
    crate::i18n::set_language(&settings.language);
    crate::region::set(&settings.region);
}

impl AppModel {
    pub fn new(store: Store) -> Self {
        let vault = Vault::at(store.dir().join(secrets::KEY_FILE));
        let settings = store.load_settings();
        let dir = store.dir().to_path_buf();
        crate::files::set_folder_choices(folder_choices(&settings));
        crate::i18n::set_language(&settings.language);
        crate::files::ensure_default_folders();
        let mut library = store.load_library();
        library.prune();
        // The documents folder is where Home starts; make sure it exists and is listed.
        let _ = std::fs::create_dir_all(&settings.documents_dir);
        if library.folders.is_empty() && settings.documents_dir.is_dir() {
            library.touch_folder(&settings.documents_dir, now());
        }
        Self {
            draft: GeneralDraft::from(&settings),
            store,
            vault,
            memory_secrets: Default::default(),
            settings,
            library,
            page: Page::Home,
            tabs: Vec::new(),
            chat_files: Vec::new(),
            chats: crate::chat::load(&dir),
            chat_current: None,
            chat_busy: None,
            chat_sent_to: Protocol::OpenAiChat,
            chat_error: None,
            chat_use_document: true,
            chat_group_choice: None,
            chat_expanded: false,
            active_tab: None,
            bare: false,
            section: SettingsSection::General,
            help: HelpTopic::Glyphra,
            templates: TemplatesState {
                filter: Filter { kind: Some(Kind::Document), ..Default::default() },
                page: 0,
                per_page: TEMPLATES_PER_PAGE,
            },
            add_model: None,
            custom_form: None,
            mcp: None,
            notice: None,
            received: crate::models_api::load_received(&dir),
            models_busy: Default::default(),
            models_failed: Default::default(),
            models_checked: Default::default(),
            form_gen: 0,
        }
    }

    // ------------------------------------------------------------------ commands

    /// A new document in this window: empty, from a built-in template or from a template file.
    fn create_here(&mut self, cmd: Command) {
        match cmd {
            Command::NewDocument(kind) => self.new_document(kind),
            Command::NewFromTemplate(id) => match tpl::get(&id) {
                Some(t) => self.open_fresh(t.kind, tpl::instantiate(t, &self.vars()), Fresh::Text),
                None => self.error(tr("Unknown template “{id}”.", &[("id", &id)])),
            },
            Command::NewFromTemplateFile(p) => match gl_package::format_of(&p).filter(|f| f.template) {
                Some(f) => match crate::files::read_text(&p) {
                    Ok(text) => self.open_fresh(crate::files::kind_of(f.family), text, Fresh::Template(p)),
                    Err(e) => {
                        self.error(tr("Could not open “{path}”: {error}", &[("path", &p.display().to_string()), ("error", &e.to_string())]))
                    }
                },
                None => self.error(tr("“{path}” is not a template.", &[("path", &p.display().to_string())])),
            },
            _ => {}
        }
    }

    pub fn dispatch(&mut self, cmd: Command) -> Vec<Effect> {
        match cmd {
            Command::ShowPage(p) => self.show_page(p),
            Command::OpenSettings(s) => {
                self.show_page(Page::Settings);
                self.section = s;
            }
            Command::OpenHelp(topic) => {
                self.show_page(Page::Help);
                self.help = topic;
            }
            Command::ToggleAiPanel => {
                self.settings.ai_panel_open = !self.settings.ai_panel_open;
                self.save_settings();
            }
            Command::NewDocument(_) | Command::NewFromTemplate(_) | Command::NewFromTemplateFile(_)
                if self.settings.open_file_in == OpenIn::NewWindow =>
            {
                // Open file: In a new window -- a new document gets its own window too
                return vec![Effect::OpenWindowWith(cmd)];
            }
            Command::CreateHere(inner) => self.create_here(*inner),
            Command::NewDocument(_) | Command::NewFromTemplate(_) | Command::NewFromTemplateFile(_) => self.create_here(cmd),
            Command::OpenDialog(start) => {
                let start = start.filter(|d| d.is_dir()).unwrap_or_else(|| self.settings.documents_dir.clone());
                return vec![Effect::OpenFileDialog { start }];
            }
            Command::OpenPath(p) => {
                if self.settings.open_file_in == OpenIn::NewWindow && !self.tabs.iter().any(|t| t.path == p) {
                    let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
                    // a file that cannot be opened is reported here, not in an empty new window
                    if OPENABLE.contains(&ext.as_str()) && p.is_file() {
                        self.library.touch_file(&p, now());
                        self.save_library();
                        return vec![Effect::OpenWindow(p)];
                    }
                }
                self.open_path(&p)
            }
            Command::OpenPathHere(p) => self.open_path(&p),
            Command::OpenInChat(p) => self.attach_to_chat(p),
            Command::DetachFromChat(p) => self.chat_files.retain(|f| *f != p),
            Command::AttachToChat(p) => self.attach_to_chat(p),
            Command::ChooseChatFile => return vec![Effect::ChooseChatFile { start: self.settings.documents_dir.clone() }],
            Command::SendChat(text) => return self.send_chat(&text, None),
            Command::RetryChat => return self.retry_chat(),
            Command::SetChatGroup(g) => self.chat_group_choice = Some(g),
            Command::SetAppearance(a) => {
                self.settings.appearance = a;
                self.draft.appearance = a;
                self.save_settings();
            }
            Command::ChatChip(i) => {
                if let Some(chip) = crate::chat::CHIPS.get(i) {
                    let shown = t(chip.label);
                    return self.send_prompt(chip.prompt, chip.needs, shown);
                }
            }
            Command::RunChatTool(title) => {
                if let Some(tool) = crate::chat::tool(&title) {
                    let shown = t(&title);
                    return self.send_prompt(tool.prompt, tool.needs, shown);
                }
            }
            Command::ChatReplied { chat, result } => self.chat_replied(&chat, result),
            Command::NewChat => {
                if self.chat_busy.is_none() {
                    self.chat_current = None;
                    self.chat_error = None;
                }
            }
            Command::OpenChat(id) => {
                if self.chat_busy.is_none() && self.chats.iter().any(|c| c.id == id) {
                    self.chat_current = Some(id);
                    self.chat_error = None;
                }
            }
            Command::DeleteChat(id) => {
                if self.chat_busy.as_deref() != Some(&id) {
                    self.chats.retain(|c| c.id != id);
                    if self.chat_current.as_deref() == Some(&id) {
                        self.chat_current = None;
                        self.chat_error = None;
                    }
                    self.save_chats();
                }
            }
            Command::ClearChats => {
                if self.chat_busy.is_none() {
                    self.chats.clear();
                    self.chat_current = None;
                    self.chat_error = None;
                    self.save_chats();
                }
            }
            Command::ToggleChatDocument => self.chat_use_document = !self.chat_use_document,
            Command::ToggleChatExpanded => self.chat_expanded = !self.chat_expanded,
            Command::RevealPath(p) => {
                if p.exists() {
                    return vec![Effect::Reveal(p)];
                }
                match p.parent().filter(|d| d.is_dir()) {
                    Some(d) => return vec![Effect::Reveal(d.to_path_buf())],
                    None => self.error(tr("“{path}” no longer exists.", &[("path", &p.display().to_string())])),
                }
            }
            Command::TogglePin(p) => {
                self.library.toggle_pin(&p);
                self.save_library();
            }
            Command::ForgetRecent(p) => {
                self.library.forget_file(&p);
                self.save_library();
            }
            Command::CleanupRecent => {
                let n = self.library.cleanup_files();
                self.save_library();
                self.notify(
                    NoticeKind::Info,
                    if n == 0 {
                        t("Every file in the list still exists.")
                    } else {
                        tr("Removed {n} files that no longer exist from the list.", &[("n", &n.to_string())])
                    },
                );
            }
            Command::ClearRecent => {
                self.library.clear_files();
                self.save_library();
            }
            Command::ShowGlyphra => self.active_tab = None,
            Command::ActivateTab(i) => {
                if i < self.tabs.len() {
                    self.active_tab = Some(i);
                    self.chat_group_choice = None;
                }
            }
            Command::CloseTab(i) => self.close_tab(i),
            Command::AskCloseTab(i) => {
                if let Some(t) = self.tabs.get(i) {
                    return vec![Effect::RequestCloseTab(t.id)];
                }
            }
            Command::CloseTabById(id) => {
                if let Some(i) = self.tabs.iter().position(|t| t.id == id) {
                    self.close_tab(i);
                }
            }
            Command::EditorState { id, title, path, dirty } => {
                if let Some(t) = self.tabs.iter_mut().find(|t| t.id == id) {
                    if !title.is_empty() {
                        t.title = title;
                    }
                    let mut saved_as = None;
                    if let Some(p) = path.filter(|p| *p != t.path) {
                        if p.is_file() {
                            saved_as = Some(p.clone());
                            t.fresh = None;
                        }
                        t.path = p;
                    }
                    t.dirty = dirty;
                    // a document that now has a file (Save, Save As) is one of the recent files
                    if let Some(p) = saved_as {
                        self.library.touch_file(&p, now());
                        self.save_library();
                    }
                }
            }
            Command::UseModel { provider, model } => self.use_model(&provider, &model),
            Command::StepModel(step) => self.step_model(step),
            Command::FetchModels(p) => return self.fetch_models(p, false),
            Command::RefreshModels => return self.fetch_models(None, true),
            Command::ReloadModels(p) => return self.fetch_models(Some(p), true),
            Command::ModelsFetched { provider, result } => self.models_fetched(&provider, result),
            Command::CloseActiveTab => {
                if let Some(t) = self.active_tab.and_then(|i| self.tabs.get(i)) {
                    return vec![Effect::RequestCloseTab(t.id)];
                }
            }
            Command::MenuOpen => return self.menu_open("file.open", Page::Open),
            Command::MenuOpenRecent => return self.menu_open("file.recent", Page::Home),
            Command::EditorCommand(cmd) => {
                if let Some(t) = self.active_tab.and_then(|i| self.tabs.get(i)) {
                    return vec![Effect::EditorCommand { id: t.id, command: cmd }];
                }
            }
            Command::Quit => return vec![Effect::Quit],
        }
        Vec::new()
    }

    /// A File menu item that is a screen: the document in front shows it, else the start screen does.
    fn menu_open(&mut self, editor_command: &'static str, page: Page) -> Vec<Effect> {
        match self.active_tab.and_then(|i| self.tabs.get(i)) {
            Some(t) => vec![Effect::EditorCommand { id: t.id, command: editor_command }],
            None => self.dispatch(Command::ShowPage(page)),
        }
    }

    fn show_page(&mut self, p: Page) {
        self.form_gen += 1;
        self.active_tab = None;
        if p == Page::Settings && self.page != Page::Settings {
            self.draft = GeneralDraft::from(&self.settings);
        }
        if self.page == Page::Settings && p != Page::Settings {
            self.add_model = None;
            self.custom_form = None;
            self.mcp = None;
        }
        self.page = p;
    }

    /// The AI panel on the right is showing.
    pub fn ai_panel_visible(&self) -> bool {
        self.settings.ai_enabled
            && self.settings.ai_panel_open
            && (self.active_tab.is_some() || !matches!(self.page, Page::Settings | Page::Help))
    }

    // ------------------------------------------------------------------ messages

    // ------------------------------------------------------------------ the models of a provider

    /// How to ask `provider` for its models: the catalogue's endpoint, or for a provider you
    /// added yourself the one of the API it speaks.
    fn models_api_of(&self, provider: &str) -> Option<crate::models_api::ModelsApi> {
        if let Some(p) = providers::get(provider) {
            return p.models_api.clone();
        }
        let c = provider.strip_prefix("custom:").and_then(|n| self.settings.custom_providers.iter().find(|c| c.name == n))?;
        Some(crate::models_api::ModelsApi::for_protocol(Protocol::from_id(&c.protocol).unwrap_or(Protocol::OpenAiChat)))
    }

    /// The address and key to ask with: what is typed in the open form for this provider, else
    /// what was saved when it was connected. `None`: nothing to ask with yet.
    fn models_credentials(&self, provider: &str) -> Option<(String, String)> {
        let saved_key = self.secret(&provider_key_name(provider)).unwrap_or_default();
        let needs_key = providers::get(provider).is_some_and(|p| p.needs_key);
        let (base, key) = match self.add_model.as_ref().filter(|f| f.provider == provider) {
            Some(f) => (f.base_url.trim().to_string(), if f.api_key.trim().is_empty() { saved_key } else { f.api_key.trim().to_string() }),
            None => (self.settings.models.iter().find(|m| m.provider == provider)?.base_url.clone(), saved_key),
        };
        (!base.is_empty() && !(needs_key && key.is_empty())).then_some((base, key))
    }

    fn fetch_models(&mut self, only: Option<String>, force: bool) -> Vec<Effect> {
        const AGAIN: std::time::Duration = std::time::Duration::from_secs(10 * 60);
        let ids: Vec<String> = match only {
            Some(p) => vec![p],
            None => {
                let mut v: Vec<String> = self.settings.models.iter().map(|m| m.provider.clone()).collect();
                v.dedup();
                v.sort();
                v.dedup();
                v
            }
        };
        let mut effects = Vec::new();
        for provider in ids {
            let (Some(api), Some((base, key))) = (self.models_api_of(&provider), self.models_credentials(&provider)) else {
                continue;
            };
            let request = match api.request(&base, &key) {
                Ok(r) => r,
                Err(e) => {
                    self.models_failed.insert(provider, e);
                    continue;
                }
            };
            let fingerprint = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                (&request.url, &request.headers).hash(&mut h);
                h.finish()
            };
            let recent = !force && self.models_checked.get(&provider).is_some_and(|(at, fp)| *fp == fingerprint && at.elapsed() < AGAIN);
            if recent || self.models_busy.contains(&provider) {
                continue;
            }
            self.models_busy.insert(provider.clone());
            self.models_failed.remove(&provider);
            self.models_checked.insert(provider.clone(), (std::time::Instant::now(), fingerprint));
            effects.push(Effect::FetchModels { provider, request });
        }
        effects
    }

    fn models_fetched(&mut self, provider: &str, result: Result<String, String>) {
        self.models_busy.remove(provider);
        let format = self.models_api_of(provider).map(|a| a.format);
        let parsed = match (result, format) {
            (Ok(body), Some(f)) => crate::models_api::parse(f, &body),
            (Err(e), _) => Err(e),
            (Ok(_), None) => return,
        };
        match parsed {
            Ok(models) => {
                self.models_failed.remove(provider);
                let fetched = chrono::Local::now().date_naive().format("%Y-%m-%d").to_string();
                self.received.insert(provider.to_string(), crate::models_api::Received { fetched, models });
                if let Ok(text) = serde_json::to_vec_pretty(&self.received) {
                    // not being able to keep the list is no reason to bother you: it is asked again next time
                    let _ = atomic_write(&self.store.dir().join(crate::models_api::FILE), &text);
                }
            }
            Err(e) => {
                // keep asking next time (a wrong key may have been fixed since)
                self.models_checked.remove(provider);
                self.models_failed.insert(provider.to_string(), e);
            }
        }
    }

    /// One line under the model list of a provider: that the models are being loaded, how many
    /// the provider offers, or why the built-in suggestions are shown ("" when nothing was asked).
    pub fn models_note(&self, provider: &str) -> String {
        if self.models_busy.contains(provider) {
            return t("Loading the models from the provider…");
        }
        if let Some(e) = self.models_failed.get(provider) {
            return format!("{} {}", crate::models_api::explain(e), t("Showing the models that came with Glyphra instead."));
        }
        let Some(r) = self.received.get(provider) else {
            return String::new();
        };
        let when = chrono::NaiveDate::parse_from_str(&r.fetched, "%Y-%m-%d")
            .ok()
            .and_then(|d| d.and_hms_opt(0, 0, 0))
            .map(|d| crate::region::pattern(&crate::region::current().short_date, d))
            .unwrap_or_else(|| r.fetched.clone());
        if r.models.is_empty() {
            tr("The provider accepted the API key (checked {date}).", &[("date", &when)])
        } else {
            tr("{n} models from the provider (checked {date}).", &[("n", &r.models.len().to_string()), ("date", &when)])
        }
    }

    /// The models of a provider as shown in the lists: what the provider itself offers (once
    /// asked), with the names and prices of the catalogue; otherwise the catalogue's suggestions.
    /// Chat models come first, cheapest first, the ones without a price after them.
    pub fn models_of(&self, provider: &str) -> Vec<ModelEntry> {
        let known = providers::get(provider).map(|p| p.models.as_slice()).unwrap_or_default();
        let entry = |m: &providers::Model| ModelEntry {
            id: m.id.clone(),
            name: m.name.clone(),
            price_short: m.price_short(),
            price_label: m.price_label(),
            chat: m.chat,
            cost: m.cost(),
        };
        let mut out: Vec<ModelEntry> = match self.received.get(provider).filter(|r| !r.models.is_empty()) {
            Some(r) => r
                .models
                .iter()
                .map(|f| match known.iter().find(|m| m.id == f.id) {
                    Some(m) => entry(m),
                    None => ModelEntry {
                        id: f.id.clone(),
                        name: f.name.clone(),
                        price_short: String::new(),
                        price_label: String::new(),
                        chat: crate::models_api::looks_like_chat(&f.id),
                        cost: None,
                    },
                })
                .collect(),
            None => known.iter().map(entry).collect(),
        };
        out.sort_by(|a, b| {
            let rank = |m: &ModelEntry| (!m.chat, m.cost.unwrap_or(f32::MAX));
            let (x, y) = (rank(a), rank(b));
            x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        out
    }

    // ------------------------------------------------------------------ region

    /// Picks a region (`system` or a country code); its formats replace any manual ones.
    pub fn set_region(&mut self, region: &str) {
        self.settings.region.region = region.to_string();
        self.settings.region.custom = crate::region::effective(&gl_store::RegionSettings { manual: false, ..self.settings.region.clone() });
        self.region_changed();
    }

    /// "Change settings manually": starts from the region's formats, off goes back to them.
    pub fn set_region_manual(&mut self, manual: bool) {
        if manual == self.settings.region.manual {
            return;
        }
        let from = gl_store::RegionSettings { manual: false, ..self.settings.region.clone() };
        self.settings.region.custom = crate::region::effective(&from);
        self.settings.region.manual = manual;
        self.region_changed();
    }

    /// Changes one of the manual formats.
    pub fn edit_region(&mut self, edit: impl FnOnce(&mut gl_store::RegionFormat)) {
        if self.settings.region.manual {
            edit(&mut self.settings.region.custom);
            self.region_changed();
        }
    }

    pub fn reset_region(&mut self) {
        self.settings.region = gl_store::RegionSettings::default();
        self.region_changed();
    }

    fn region_changed(&mut self) {
        crate::region::set(&self.settings.region);
        self.save_settings();
    }

    pub fn notify(&mut self, kind: NoticeKind, text: impl Into<String>) {
        self.notice = Some(Notice { kind, text: text.into() });
    }

    fn error(&mut self, text: String) {
        self.notify(NoticeKind::Error, text);
    }

    pub fn dismiss_notice(&mut self) {
        self.notice = None;
    }

    // ------------------------------------------------------------------ files

    fn vars(&self) -> tpl::Vars {
        use chrono::Datelike;
        let d = chrono::Local::now().date_naive();
        let author =
            if self.settings.user_name.trim().is_empty() { "Author".to_string() } else { self.settings.user_name.trim().to_string() };
        tpl::Vars { author, year: i64::from(d.year()), month: d.month(), day: d.day() }
    }

    fn new_document(&mut self, kind: Kind) {
        let vars = self.vars();
        let text = blank_text(kind, &vars);
        self.open_fresh(kind, text, Fresh::Text);
    }

    /// “Untitled Document 01.mdd”: the next number (01 to 99) that no open tab of this window,
    /// no file and no recovery copy has. The count is shared by all windows of the program and
    /// goes on after each new document, so two windows never give the same name; after 99 it
    /// starts again at the first free number.
    fn untitled_title(&self, kind: Kind) -> String {
        use std::sync::atomic::{AtomicU32, Ordering};
        static LAST: [AtomicU32; 3] = [AtomicU32::new(0), AtomicU32::new(0), AtomicU32::new(0)];
        let family = crate::files::family_of(kind);
        let slot = &LAST[family as usize % 3];
        let dir = &self.settings.documents_dir;
        let title = |n: u32| format!("{} {n:02}.{}", family.untitled(), family.ext(false));
        let free = |t: &String| !self.tabs.iter().any(|x| x.title == *t) && !dir.join(t).exists() && !dir.join(format!(".{t}")).exists();
        let last = slot.load(Ordering::Relaxed);
        let n = (1..=99).map(|i| (last + i - 1) % 99 + 1).find(|n| free(&title(*n))).unwrap_or(99);
        slot.store(n, Ordering::Relaxed);
        title(n)
    }

    /// A new document in a tab. It has no file: the first Save asks where to put it (and in
    /// which type: a package, a template, or a plain `.md`).
    fn open_fresh(&mut self, kind: Kind, text: String, fresh: Fresh) {
        let title = self.untitled_title(kind);
        let id = NEXT_TAB_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = self.settings.documents_dir.join(&title);
        self.tabs.push(Tab { id, path, title, content: text, dirty: false, fresh: Some(fresh) });
        self.active_tab = Some(self.tabs.len() - 1);
        self.chat_group_choice = None;
    }

    /// The template files of this kind (of the user, then for all users) that match the search,
    /// each with the HTML of its thumbnail.
    pub fn file_template_cards(&self, kind: Kind) -> Vec<(crate::files::FileTemplate, String)> {
        self.personal_template_cards(Some(kind))
    }

    /// The template files of this kind (all kinds for `None`) that match the search. They have no
    /// category, purpose or language, so those filters hide them.
    pub fn personal_template_cards(&self, kind: Option<Kind>) -> Vec<(crate::files::FileTemplate, String)> {
        self.template_cards_of(kind, crate::files::file_templates())
    }

    /// The same for the templates of all users (Shared templates).
    pub fn shared_template_cards(&self, kind: Option<Kind>) -> Vec<(crate::files::FileTemplate, String)> {
        self.template_cards_of(kind, crate::files::shared_file_templates())
    }

    fn template_cards_of(&self, kind: Option<Kind>, files: Vec<crate::files::FileTemplate>) -> Vec<(crate::files::FileTemplate, String)> {
        let f = &self.templates.filter;
        if !f.category.is_empty() || !f.purpose.is_empty() || !f.language.is_empty() {
            return Vec::new();
        }
        let query = f.query.trim().to_lowercase();
        let vars = self.vars();
        files
            .into_iter()
            .filter(|t| kind.is_none_or(|k| t.kind == k) && (query.is_empty() || t.name.to_lowercase().contains(&query)))
            .map(|t| {
                let text = crate::files::read_text(&t.path).map(|x| tpl::fill(&x, &vars)).unwrap_or_default();
                let html = crate::preview::thumbnail_html(&text);
                (t, html)
            })
            .collect()
    }

    // ------------------------------------------------------------------ AI Chat

    fn save_chats(&mut self) {
        self.chats.truncate(crate::chat::MAX_CHATS);
        if let Ok(text) = serde_json::to_vec_pretty(&self.chats) {
            // not being able to keep the history is no reason to bother you
            let _ = atomic_write(&self.store.dir().join(crate::chat::FILE), &text);
        }
    }

    /// The wire protocol of a connected model's provider.
    fn chat_protocol(&self, provider: &str) -> Protocol {
        providers::get(provider)
            .map(|p| p.protocol)
            .or_else(|| {
                provider
                    .strip_prefix("custom:")
                    .and_then(|n| self.settings.custom_providers.iter().find(|c| c.name == n))
                    .and_then(|c| Protocol::from_id(&c.protocol))
            })
            .unwrap_or(Protocol::OpenAiChat)
    }

    /// The texts the model gets to work on: the document you are looking at (if switched on) and
    /// the attached files. Files that cannot be read as text are left out and reported.
    fn chat_context(&mut self) -> Vec<crate::chat::Context> {
        let mut out = Vec::new();
        if self.chat_use_document
            && let Some(tab) = self.active_tab.and_then(|i| self.tabs.get(i))
        {
            out.push(crate::chat::Context { name: tab.title.clone(), text: tab.content.clone() });
        }
        let mut unreadable = Vec::new();
        for path in &self.chat_files {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            // a file open in a tab is already there
            if out.iter().any(|c| c.name == name && self.tabs.iter().any(|t| t.path == *path)) {
                continue;
            }
            match crate::files::read_text(path) {
                Ok(text) => out.push(crate::chat::Context { name, text }),
                Err(_) => unreadable.push(name),
            }
        }
        if !unreadable.is_empty() {
            self.notify(
                NoticeKind::Error,
                tr("These files could not be read as text and were not sent: {names}", &[("names", &unreadable.join(", "))]),
            );
        }
        out
    }

    /// A prompt of the chat's chips or tools: needs a document (or two) to work on.
    fn send_prompt(&mut self, prompt: &str, needs: crate::chat::Needs, shown: String) -> Vec<Effect> {
        use crate::chat::Needs;
        let documents = self.chat_context_count();
        let missing = match needs {
            Needs::Nothing => None,
            Needs::Document if documents == 0 => Some(t("Open a document or attach a file first, then try again.")),
            Needs::TwoDocuments if documents < 2 => {
                Some(t("Open a document and attach a second file (or attach two files) first, then try again."))
            }
            _ => None,
        };
        if let Some(m) = missing {
            self.notify(NoticeKind::Info, m);
            return Vec::new();
        }
        if !self.settings.ai_panel_open {
            self.settings.ai_panel_open = true;
            self.save_settings();
        }
        self.send_chat(prompt, Some(shown))
    }

    /// The group of topics in the chat window: the one picked, else the one that fits the open
    /// document (text when there is none).
    pub fn chat_group(&self) -> crate::chat::Group {
        self.chat_group_locked().or(self.chat_group_choice).unwrap_or_else(|| {
            self.active_tab.and_then(|i| self.tabs.get(i)).map_or(crate::chat::Group::Text, |t| crate::chat::Group::of_document(&t.content))
        })
    }

    /// The theme settings as another window of Glyphra saved them, when they differ from ours.
    /// Every window has its own copy of the settings, so the look is passed on through the file.
    pub fn look_saved_elsewhere(&self) -> Option<(Appearance, ThemeFamily, ThemeFamily)> {
        let s = self.store.load_settings();
        let now = (s.appearance, s.light_theme, s.dark_theme);
        (now != (self.settings.appearance, self.settings.light_theme, self.settings.dark_theme)).then_some(now)
    }

    /// Takes over the look saved by another window.
    pub fn take_look(&mut self, look: (Appearance, ThemeFamily, ThemeFamily)) {
        (self.settings.appearance, self.settings.light_theme, self.settings.dark_theme) = look;
        (self.draft.appearance, self.draft.light_theme, self.draft.dark_theme) = look;
    }

    /// The group of the open document when its file type says what it is (a document, a
    /// spreadsheet or a presentation); `None` for a plain Markdown file, where all three are offered.
    pub fn chat_group_locked(&self) -> Option<crate::chat::Group> {
        let t = self.active_tab.and_then(|i| self.tabs.get(i))?;
        let name = t.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| t.title.clone());
        crate::chat::Group::of_extension(&name).or_else(|| crate::chat::Group::of_extension(&t.title))
    }

    /// How many documents would be sent (without reading them).
    fn chat_context_count(&self) -> usize {
        let tab = usize::from(self.chat_use_document && self.active_tab.and_then(|i| self.tabs.get(i)).is_some());
        let open_tab_is_attached =
            self.chat_use_document && self.active_tab.and_then(|i| self.tabs.get(i)).is_some_and(|t| self.chat_files.contains(&t.path));
        tab + self.chat_files.len() - usize::from(open_tab_is_attached)
    }

    fn send_chat(&mut self, text: &str, shown: Option<String>) -> Vec<Effect> {
        let text = text.trim();
        if text.is_empty() {
            return Vec::new();
        }
        if self.chat_busy.is_some() {
            self.notify(NoticeKind::Info, t("Wait for the answer first."));
            return Vec::new();
        }
        if !self.settings.ai_enabled {
            self.notify(NoticeKind::Info, t("AI is switched off in Settings."));
            return Vec::new();
        }
        if self.chat_request_parts().is_err() {
            return Vec::new();
        }
        let now = unix_now();
        let id = match self.chat_current.clone().filter(|id| self.chats.iter().any(|c| c.id == *id)) {
            Some(id) => id,
            None => {
                let id = format!("c{}", now * 1000 + self.chats.len() as u64);
                self.chats.insert(0, crate::chat::Chat::new(id.clone(), shown.as_deref().unwrap_or(text), now));
                self.chat_current = Some(id.clone());
                id
            }
        };
        if let Some(chat) = self.chats.iter_mut().find(|c| c.id == id) {
            chat.messages.push(crate::chat::Message { role: crate::chat::Role::User, text: text.to_string(), shown });
            chat.updated = now;
            let extra = chat.messages.len().saturating_sub(crate::chat::MAX_MESSAGES);
            chat.messages.drain(..extra);
        }
        // the newest conversation first
        self.chats.sort_by_key(|c| std::cmp::Reverse(c.updated));
        self.save_chats();
        self.ask_model(&id)
    }

    fn retry_chat(&mut self) -> Vec<Effect> {
        let Some(id) = self.chat_current.clone() else { return Vec::new() };
        if self.chat_busy.is_some()
            || !self.chats.iter().any(|c| c.id == id && c.messages.last().is_some_and(|m| m.role == crate::chat::Role::User))
        {
            return Vec::new();
        }
        self.ask_model(&id)
    }

    /// The model, address and key of the chat, or says why there are none.
    fn chat_request_parts(&mut self) -> Result<(ModelProfile, Protocol, String, crate::models_api::ModelsApi), ()> {
        let Some(profile) = self.settings.model_for("chat").cloned() else {
            self.notify(NoticeKind::Info, t("Connect an AI model first (Settings › AI Models)."));
            self.section = SettingsSection::AiModels;
            self.page = Page::Settings;
            return Err(());
        };
        let key = self.secret(&provider_key_name(&profile.provider)).unwrap_or_default();
        let needs_key = providers::get(&profile.provider).is_none_or(|p| p.needs_key);
        if needs_key && key.is_empty() {
            self.notify(
                NoticeKind::Error,
                tr(
                    "There is no API key for {provider}. Add it in Settings › AI Models.",
                    &[("provider", &self.provider_name(&profile.provider))],
                ),
            );
            return Err(());
        }
        let protocol = self.chat_protocol(&profile.provider);
        let Some(api) = self.models_api_of(&profile.provider) else {
            self.notify(NoticeKind::Error, t("This model cannot chat. Choose a chat model in Settings › AI Models."));
            return Err(());
        };
        Ok((profile, protocol, key, api))
    }

    /// Send the conversation `id` (ending with a message of yours) to the model.
    fn ask_model(&mut self, id: &str) -> Vec<Effect> {
        self.chat_error = None;
        let Ok((profile, protocol, key, api)) = self.chat_request_parts() else { return Vec::new() };
        let documents = self.chat_context();
        let language =
            crate::i18n::LANGUAGES.iter().find(|(tag, _)| *tag == self.settings.language).map(|(_, name)| *name).unwrap_or("English");
        let system = crate::chat::system_prompt(language, &documents);
        let Some(chat) = self.chats.iter().find(|c| c.id == id) else { return Vec::new() };
        match crate::chat::request(protocol, &api, &profile.base_url, &key, &profile.model, &system, &chat.messages) {
            Ok(request) => {
                self.chat_busy = Some(id.to_string());
                self.chat_sent_to = protocol;
                vec![Effect::Chat { chat: id.to_string(), request }]
            }
            Err(e) => {
                self.chat_error = Some(e);
                Vec::new()
            }
        }
    }

    fn chat_replied(&mut self, id: &str, result: Result<String, String>) {
        if self.chat_busy.as_deref() == Some(id) {
            self.chat_busy = None;
        }
        let parsed = result.map_err(|e| crate::chat::explain(&e)).and_then(|body| crate::chat::parse_reply(self.chat_sent_to, &body));
        let Some(chat) = self.chats.iter_mut().find(|c| c.id == id) else { return };
        match parsed {
            Ok(text) => {
                chat.messages.push(crate::chat::Message { role: crate::chat::Role::Assistant, text, shown: None });
                chat.updated = unix_now();
                self.chat_error = None;
                self.save_chats();
            }
            Err(e) => self.chat_error = Some(e),
        }
    }

    /// Attach a file to AI Chat and make sure the panel is showing.
    fn attach_to_chat(&mut self, path: PathBuf) {
        const MAX_FILES: usize = 10;
        if !self.settings.ai_enabled {
            self.notify(NoticeKind::Info, t("AI is switched off in Settings."));
            return;
        }
        if !path.is_file() {
            self.error(tr("“{path}” no longer exists.", &[("path", &path.display().to_string())]));
            return;
        }
        if !self.chat_files.contains(&path) {
            if self.chat_files.len() >= MAX_FILES {
                self.error(tr("At most {n} files can be attached to a chat.", &[("n", &MAX_FILES.to_string())]));
                return;
            }
            self.chat_files.push(path);
        }
        if !self.settings.ai_panel_open {
            self.settings.ai_panel_open = true;
            self.save_settings();
        }
    }

    fn open_path(&mut self, path: &Path) {
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if !OPENABLE.contains(&ext.as_str()) {
            self.error(tr(
                "Glyphra {version} opens Markdown files (.md, .markdown, .txt) and Glyphra files (.mdd, .mds, .mdp, .mtd, .mts, .mtp).",
                &[("version", gl_store::VERSION)],
            ));
            return;
        }
        if let Some(i) = self.tabs.iter().position(|t| t.path == path) {
            self.active_tab = Some(i);
            self.library.touch_file(path, now());
            self.save_library();
            return;
        }
        match crate::files::read_text(path) {
            Ok(content) => {
                let title = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let id = NEXT_TAB_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                self.tabs.push(Tab { id, path: path.to_path_buf(), title, content, dirty: false, fresh: None });
                self.active_tab = Some(self.tabs.len() - 1);
                self.chat_group_choice = None;
                self.library.touch_file(path, now());
                self.save_library();
            }
            Err(e) => {
                self.error(tr("Could not open “{path}”: {error}", &[("path", &path.display().to_string()), ("error", &e.to_string())]));
            }
        }
    }

    fn close_tab(&mut self, i: usize) {
        if i >= self.tabs.len() {
            return;
        }
        self.tabs.remove(i);
        self.active_tab = match self.active_tab {
            _ if self.tabs.is_empty() => None,
            Some(a) if a == i => Some(i.saturating_sub(1).min(self.tabs.len() - 1)),
            Some(a) if a > i => Some(a - 1),
            other => other,
        };
    }

    /// Recent files, pinned ones first, then newest first (Home). Files that are gone are
    /// included, with `exists` false.
    pub fn recent_file_rows(&self, now: u64, max: usize) -> Vec<Row> {
        let mut entries: Vec<&gl_store::RecentEntry> = self.library.files.iter().collect();
        entries.sort_by_key(|e| !e.pinned); // stable: the order of use is kept inside each group
        entries
            .into_iter()
            .take(max)
            .map(|e| {
                let stem = e.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                let ext = e.path.extension().map(|s| format!(".{}", s.to_string_lossy())).unwrap_or_default();
                Row {
                    stem,
                    ext,
                    location: parent_display(&e.path),
                    when: crate::i18n::time_ago(e.opened, now),
                    path: e.path.clone(),
                    exists: e.path.is_file(),
                    pinned: e.pinned,
                }
            })
            .collect()
    }

    /// What the native menu needs: is a document in front, has it changed, and the recent files.
    pub fn menu_state(&self) -> crate::menu::MenuState {
        let tab = self.active_tab.and_then(|i| self.tabs.get(i));
        crate::menu::MenuState {
            document: tab.is_some(),
            changed: tab.is_some_and(|t| t.dirty),
            recent: self.recent_file_rows(0, crate::menu::RECENT_IN_MENU).into_iter().map(|r| (r.stem + &r.ext, r.exists)).collect(),
        }
    }

    /// The recent file at this place of the list in the menu.
    pub fn recent_file_path(&self, n: usize) -> Option<PathBuf> {
        self.recent_file_rows(0, crate::menu::RECENT_IN_MENU).into_iter().nth(n).map(|r| r.path)
    }

    /// Recent folders that still exist, newest first (Open).
    pub fn recent_folder_rows(&self, now: u64) -> Vec<Row> {
        self.library
            .folders
            .iter()
            .filter(|e| e.path.is_dir())
            .map(|e| Row {
                stem: e.path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| e.path.display().to_string()),
                ext: String::new(),
                location: parent_display(&e.path),
                when: crate::i18n::time_ago(e.opened, now),
                path: e.path.clone(),
                exists: true,
                pinned: false,
            })
            .collect()
    }

    fn save_settings(&mut self) {
        if let Err(e) = self.store.save_settings(&self.settings) {
            self.error(tr("Could not save settings: {error}", &[("error", &e.to_string())]));
        }
    }

    fn save_library(&mut self) {
        if let Err(e) = self.store.save_library(&self.library) {
            self.error(tr("Could not save the recent list: {error}", &[("error", &e.to_string())]));
        }
    }

    // ------------------------------------------------------------------ templates

    pub fn set_templates_kind(&mut self, kind: Kind) {
        self.templates.filter.kind = Some(kind);
        self.templates.page = 0;
    }

    /// The kind to show; `None` shows all of them.
    pub fn set_templates_kind_any(&mut self, kind: Option<Kind>) {
        self.templates.filter.kind = kind;
        self.templates.page = 0;
    }

    pub fn set_templates_query(&mut self, q: String) {
        self.templates.filter.query = q;
        self.templates.page = 0;
    }

    pub fn set_templates_category(&mut self, v: String) {
        self.templates.filter.category = v;
        self.templates.page = 0;
    }

    pub fn set_templates_purpose(&mut self, v: String) {
        self.templates.filter.purpose = v;
        self.templates.page = 0;
    }

    pub fn set_templates_language(&mut self, v: String) {
        self.templates.filter.language = v;
        self.templates.page = 0;
    }

    pub fn set_templates_page(&mut self, p: usize) {
        self.templates.page = p;
    }

    /// The window changed: the grid is `width` wide and `height` of it is on screen. The first
    /// template that was showing stays on screen.
    pub fn fit_templates(&mut self, width: f32, height: f32) {
        let per = templates_that_fit(width, height);
        if per != self.templates.per_page {
            let first = self.templates.page * self.templates.per_page;
            self.templates.per_page = per;
            self.templates.page = first / per;
        }
    }

    pub fn template_view(&self) -> TemplateView {
        let all = tpl::filter(&self.templates.filter);
        let total = all.len();
        let per = self.templates.per_page.max(1);
        let pages = total.div_ceil(per).max(1);
        let page = self.templates.page.min(pages - 1);
        let items = all.into_iter().skip(page * per).take(per).collect();
        TemplateView { items, page, pages, total }
    }

    // ------------------------------------------------------------------ settings › General

    /// The folder now in use for this setting.
    pub fn default_folder(&self, f: DefaultFolder) -> PathBuf {
        match f {
            DefaultFolder::PersonalDocuments => self.settings.documents_dir.clone(),
            DefaultFolder::PersonalTemplates => crate::files::template_bases().0.unwrap_or_default(),
            DefaultFolder::SharedDocuments => crate::files::shared_documents_dir(),
            DefaultFolder::SharedTemplates => crate::files::template_bases().1,
        }
    }

    /// The standard folder of this setting (what an empty field means).
    pub fn standard_folder(&self, f: DefaultFolder) -> PathBuf {
        let (user_t, shared_d, shared_t) = crate::files::standard_folders();
        match f {
            DefaultFolder::PersonalDocuments => gl_store::Store::default_documents_dir(),
            DefaultFolder::PersonalTemplates => user_t.unwrap_or_default(),
            DefaultFolder::SharedDocuments => shared_d,
            DefaultFolder::SharedTemplates => shared_t,
        }
    }

    /// Chooses the folder of a setting; empty (or the standard folder) puts the standard back.
    pub fn set_default_folder(&mut self, f: DefaultFolder, text: &str) {
        let text = text.trim();
        let standard = self.standard_folder(f);
        let chosen = if text.is_empty() || Path::new(text) == standard { None } else { Some(PathBuf::from(text)) };
        match f {
            DefaultFolder::PersonalDocuments => {
                self.settings.documents_dir = chosen.unwrap_or(standard);
                let _ = std::fs::create_dir_all(&self.settings.documents_dir);
            }
            DefaultFolder::PersonalTemplates => self.settings.personal_templates_dir = chosen,
            DefaultFolder::SharedDocuments => self.settings.shared_documents_dir = chosen,
            DefaultFolder::SharedTemplates => self.settings.shared_templates_dir = chosen,
        }
        crate::files::set_folder_choices(folder_choices(&self.settings));
        crate::files::ensure_default_folders();
        self.form_gen += 1;
        self.save_settings();
    }

    pub fn general_dirty(&self) -> bool {
        self.draft != GeneralDraft::from(&self.settings)
    }

    /// Put the General page back to its defaults (still needs Apply).
    pub fn reset_general(&mut self) {
        self.draft = GeneralDraft::from(&Settings::default());
        self.form_gen += 1;
    }

    /// Applies the General page. Returns the new "Open file" choice when it changed (the tabs and
    /// windows then move to match).
    pub fn apply_general(&mut self) -> Option<OpenIn> {
        let d = self.draft.clone();
        let open_changed = d.open_file_in != self.settings.open_file_in;
        let restart = d.language != self.settings.language
            || d.gpu_acceleration != self.settings.gpu_acceleration
            || d.ai_enabled != self.settings.ai_enabled;
        self.settings.user_name = d.user_name.trim().to_string();
        self.settings.language = d.language;
        crate::i18n::set_language(&self.settings.language);
        crate::files::ensure_default_folders();
        self.settings.appearance = d.appearance;
        self.settings.light_theme = d.light_theme;
        self.settings.dark_theme = d.dark_theme;
        self.settings.open_file_in = d.open_file_in;
        self.settings.spelling = d.spelling;
        self.settings.gpu_acceleration = d.gpu_acceleration;
        self.settings.ai_enabled = d.ai_enabled;
        self.draft = GeneralDraft::from(&self.settings);
        self.save_settings();
        if restart {
            self.notify(NoticeKind::Info, t("Saved. Some options apply after you restart Glyphra."));
        }
        open_changed.then_some(self.settings.open_file_in)
    }

    // ------------------------------------------------------------------ settings › AI Models

    /// Catalogue providers followed by the user's own: (id, name).
    pub fn provider_options(&self) -> Vec<(String, String)> {
        providers::all()
            .iter()
            .map(|p| (p.id.to_string(), p.name.to_string()))
            .chain(self.settings.custom_providers.iter().map(|c| (format!("custom:{}", c.name), c.name.clone())))
            .collect()
    }

    /// The providers by region, in the order Settings shows them: (region, [(id, name)]). Custom
    /// providers are listed in the region they were given.
    pub fn provider_groups(&self) -> Vec<(&'static str, Vec<(String, String)>)> {
        Region::ALL
            .into_iter()
            .map(|r| {
                let list = providers::in_region(r)
                    .map(|p| (p.id.to_string(), p.name.to_string()))
                    .chain(
                        self.settings
                            .custom_providers
                            .iter()
                            .filter(|c| Region::from_id(&c.region).unwrap_or(Region::Local) == r)
                            .map(|c| (format!("custom:{}", c.name), c.name.clone())),
                    )
                    .collect::<Vec<_>>();
                (r.label(), list)
            })
            .filter(|(_, l)| !l.is_empty())
            .collect()
    }

    /// A line under the provider choice: what it offers and where to get a key.
    pub fn provider_help(&self, id: &str) -> String {
        if let Some(p) = providers::get(id) {
            return format!("{}. {}", p.blurb, p.help);
        }
        id.strip_prefix("custom:")
            .and_then(|n| self.settings.custom_providers.iter().find(|c| c.name == n))
            .map(|c| {
                let proto = Protocol::from_id(&c.protocol).unwrap_or(Protocol::OpenAiChat);
                format!("Your own provider, speaking {}.", proto.label())
            })
            .unwrap_or_default()
    }

    /// The example shown in the Base URL field of the provider's form.
    pub fn endpoint_hint(&self, id: &str) -> String {
        match providers::get(id) {
            Some(p) if p.needs_endpoint() => p.endpoint_hint.to_string(),
            _ => "Enter URL".to_string(),
        }
    }

    /// The model names to choose from for a provider; empty means "type one".
    pub fn provider_models(&self, provider: &str) -> Vec<(String, String)> {
        self.models_of(provider).into_iter().map(|m| (m.id, m.name)).collect()
    }

    /// The same list with prices for the pickers.
    pub fn provider_model_labels(&self, provider: &str) -> Vec<(String, String, String)> {
        self.models_of(provider).into_iter().map(|m| (m.id, m.name, m.price_short)).collect()
    }

    /// What a connected model costs, for the lists ("" when it is not known).
    pub fn model_price(&self, profile: &ModelProfile) -> String {
        self.models_of(&profile.provider).into_iter().find(|m| m.id == profile.model).map(|m| m.price_label).unwrap_or_default()
    }

    fn provider_name(&self, id: &str) -> String {
        self.provider_options().into_iter().find(|(i, _)| i == id).map(|(_, n)| n).unwrap_or_else(|| id.to_string())
    }

    pub fn begin_add_model(&mut self) {
        self.custom_form = None;
        self.form_gen += 1;
        self.add_model = Some(AddModelForm::default());
    }

    pub fn cancel_add_model(&mut self) {
        self.add_model = None;
    }

    /// Choosing a provider fills in its address and clears the model.
    pub fn select_provider(&mut self, id: &str) {
        let url = match providers::get(id) {
            Some(p) => p.base_url.to_string(),
            None => id
                .strip_prefix("custom:")
                .and_then(|n| self.settings.custom_providers.iter().find(|c| c.name == n))
                .map(|c| c.base_url.clone())
                .unwrap_or_default(),
        };
        // a provider that is connected keeps its address and key
        let known = self.settings.models.iter().find(|m| m.provider == id).map(|m| m.base_url.clone());
        self.form_gen += 1;
        if let Some(f) = &mut self.add_model {
            f.provider = id.to_string();
            f.connected = known.is_some();
            f.base_url = known.unwrap_or(url);
            f.model.clear();
            f.api_key.clear();
        }
    }

    /// Opens the form with a connected model: its provider, address, model and name can be changed.
    pub fn begin_edit_model(&mut self, id: &str) {
        let Some(p) = self.settings.model(id).cloned() else {
            return;
        };
        self.custom_form = None;
        self.form_gen += 1;
        self.add_model = Some(AddModelForm {
            connected: self.provider_connected(&p.provider),
            provider: p.provider,
            api_key: String::new(),
            base_url: p.base_url,
            model: p.model,
            profile_name: p.name,
            editing: Some(id.to_string()),
        });
    }

    /// Connect the model in the form. The API key is saved encrypted in the settings (see `secrets::Vault`), never as plain text.
    pub fn submit_add_model(&mut self) {
        let Some(form) = self.add_model.clone().filter(AddModelForm::valid) else {
            return;
        };
        let editing = form.editing.clone().filter(|e| self.settings.model(e).is_some());
        let id = editing.clone().unwrap_or_else(|| self.settings.next_model_id());
        let model_label = self
            .provider_models(&form.provider)
            .into_iter()
            .find(|(i, _)| *i == form.model)
            .map(|(_, n)| n)
            .unwrap_or_else(|| form.model.trim().to_string());
        let name = match form.profile_name.trim() {
            "" => {
                let full = self.provider_name(&form.provider);
                // "Anthropic (Claude)" -> "Anthropic": the profile name stays short
                format!("{} - {}", full.split(" (").next().unwrap_or(&full), model_label)
            }
            n => n.to_string(),
        };
        if !form.api_key.trim().is_empty() {
            self.store_secret(&provider_key_name(&form.provider), form.api_key.trim());
        }
        let profile = ModelProfile {
            id: id.clone(),
            provider: form.provider.clone(),
            base_url: form.base_url.trim().to_string(),
            model: form.model.trim().to_string(),
            name,
        };
        match self.settings.models.iter_mut().find(|m| editing.as_deref() == Some(m.id.as_str())) {
            Some(existing) => {
                let old_provider = std::mem::replace(existing, profile).provider;
                // the key belongs to the provider: it goes when no model uses the provider any more
                if old_provider != form.provider && !self.settings.models.iter().any(|m| m.provider == old_provider) {
                    let key = provider_key_name(&old_provider);
                    self.settings.secrets.remove(&key);
                    self.memory_secrets.remove(&key);
                }
            }
            None => self.settings.models.push(profile),
        }
        if self.settings.default_model.is_none() {
            self.settings.default_model = Some(id);
        }
        self.add_model = None;
        self.save_settings();
    }

    fn store_secret(&mut self, name: &str, value: &str) {
        match self.vault.seal(name, value) {
            Ok(sealed) => {
                self.settings.secrets.insert(name.to_string(), sealed);
                self.memory_secrets.remove(name);
            }
            Err(_) => {
                self.memory_secrets.insert(name.to_string(), value.to_string());
                self.notify(
                    NoticeKind::Info,
                    t("The API key could not be saved (the encryption key file is not writable), so it is kept only until Glyphra closes."),
                );
            }
        }
    }

    /// The saved API key of a model, decrypted from the settings (or from memory when it could not be saved).
    pub fn api_key(&self, model_id: &str) -> Option<String> {
        let profile = self.settings.model(model_id)?;
        self.secret(&provider_key_name(&profile.provider))
    }

    fn secret(&self, name: &str) -> Option<String> {
        self.memory_secrets.get(name).cloned().or_else(|| self.settings.secrets.get(name).and_then(|s| self.vault.open(name, s).ok()))
    }

    /// The provider has been set up: a model of it is connected (and its key saved, if it needs one).
    pub fn provider_connected(&self, provider: &str) -> bool {
        let needs_key = providers::get(provider).is_none_or(|p| p.needs_key);
        self.settings.models.iter().any(|m| m.provider == provider) && (!needs_key || self.secret(&provider_key_name(provider)).is_some())
    }

    /// Models of the connected providers, to switch between without touching the provider or
    /// its key: the catalogue's chat models cheapest first, then models you typed yourself.
    pub fn model_choices(&self) -> Vec<ModelChoice> {
        let current = self.settings.model_for("chat");
        let mut out = Vec::new();
        for (provider, provider_name) in self.provider_options() {
            if !self.provider_connected(&provider) {
                continue;
            }
            let is_current = |model: &str| current.is_some_and(|c| c.provider == provider && c.model == model);
            let known: Vec<_> = self.models_of(&provider).into_iter().filter(|m| m.chat).collect();
            for m in &known {
                out.push(ModelChoice {
                    provider: provider.clone(),
                    provider_name: provider_name.clone(),
                    model: m.id.clone(),
                    name: m.name.clone(),
                    price: m.price_short.clone(),
                    current: is_current(&m.id),
                });
            }
            for p in self.settings.models.iter().filter(|p| p.provider == provider && !known.iter().any(|m| m.id == p.model)) {
                out.push(ModelChoice {
                    provider: provider.clone(),
                    provider_name: provider_name.clone(),
                    model: p.model.clone(),
                    name: p.model.clone(),
                    price: String::new(),
                    current: is_current(&p.model),
                });
            }
        }
        out
    }

    /// The id of the profile for a model of a connected provider; it is made (same provider,
    /// address and key) when there is none yet, so a model never needs any set-up of its own.
    fn ensure_profile(&mut self, provider: &str, model: &str) -> Option<String> {
        let existing = self.settings.models.iter().find(|m| m.provider == provider && m.model == model).map(|m| m.id.clone());
        if existing.is_some() {
            return existing;
        }
        let base_url = self.settings.models.iter().find(|m| m.provider == provider).map(|m| m.base_url.clone())?;
        let id = self.settings.next_model_id();
        let full = self.provider_name(provider);
        let label =
            self.provider_models(provider).into_iter().find(|(i, _)| i == model).map(|(_, n)| n).unwrap_or_else(|| model.to_string());
        let name = format!("{} - {}", full.split(" (").next().unwrap_or(&full), label);
        self.settings.models.push(ModelProfile {
            id: id.clone(),
            provider: provider.to_string(),
            base_url,
            model: model.to_string(),
            name,
        });
        Some(id)
    }

    /// The default model: what AI Chat and every task without a model of its own use. It can be
    /// any model of a connected provider.
    pub fn set_default_choice(&mut self, provider: &str, model: &str) {
        if !self.provider_connected(provider) {
            self.error(t("Connect this provider first (Settings › AI Models)."));
            return;
        }
        let Some(id) = self.ensure_profile(provider, model) else {
            return;
        };
        self.settings.default_model = Some(id);
        // AI Chat follows the default again; a model picked in the chat is an exception
        self.settings.assignments.remove("chat");
        self.save_settings();
    }

    /// (provider, model) of the default model.
    pub fn default_choice(&self) -> Option<(String, String)> {
        let p = self.settings.default_model.as_deref().and_then(|id| self.settings.model(id)).or_else(|| self.settings.models.first())?;
        Some((p.provider.clone(), p.model.clone()))
    }

    /// The providers that are set up, with whether their one API key is saved.
    pub fn connected_providers(&self) -> Vec<ConnectedProvider> {
        self.provider_options()
            .into_iter()
            .filter(|(id, _)| self.provider_connected(id))
            .map(|(id, name)| ConnectedProvider {
                needs_key: providers::get(&id).is_none_or(|p| p.needs_key),
                has_key: self.secret(&provider_key_name(&id)).is_some(),
                id,
                name,
            })
            .collect()
    }

    /// Replace the one API key of a provider.
    pub fn set_provider_key(&mut self, provider: &str, key: &str) {
        if key.trim().is_empty() || !self.settings.models.iter().any(|m| m.provider == provider) {
            return;
        }
        self.store_secret(&provider_key_name(provider), key.trim());
        self.save_settings();
    }

    /// Disconnect a provider: its key and its models go.
    pub fn remove_provider(&mut self, provider: &str) {
        let ids: Vec<String> = self.settings.models.iter().filter(|m| m.provider == provider).map(|m| m.id.clone()).collect();
        for id in ids {
            self.settings.remove_model(&id);
        }
        let key = provider_key_name(provider);
        self.settings.secrets.remove(&key);
        self.memory_secrets.remove(&key);
        self.save_settings();
    }

    /// Whether the form asks for an address: only providers that have none of their own.
    pub fn asks_for_address(&self, provider: &str) -> bool {
        providers::get(provider).is_some_and(|p| p.needs_endpoint())
    }

    /// Use this model for AI Chat. A model of a connected provider that has no profile yet gets
    /// one (same provider, address and key), so switching never asks for anything.
    pub fn use_model(&mut self, provider: &str, model: &str) {
        if !self.provider_connected(provider) {
            self.error(t("Connect this provider first (Settings › AI Models)."));
            return;
        }
        let Some(id) = self.ensure_profile(provider, model) else {
            return;
        };
        self.settings.assignments.insert("chat".to_string(), id);
        self.save_settings();
    }

    /// The next cheaper or more expensive model of the provider AI Chat uses now.
    pub fn step_model(&mut self, step: Step) {
        let Some(current) = self.settings.model_for("chat").cloned() else {
            self.error(t("Connect an AI model first (Settings › AI Models)."));
            return;
        };
        let ladder: Vec<_> = self.models_of(&current.provider).into_iter().filter(|m| m.chat).collect();
        let Some(at) = ladder.iter().position(|m| m.id == current.model) else {
            self.notify(NoticeKind::Info, t("This model has no price list to step through. Pick another one from the list."));
            return;
        };
        let to = match step {
            Step::Cheaper => at.checked_sub(1),
            Step::Pricier => Some(at + 1).filter(|n| *n < ladder.len()),
        };
        match to.and_then(|n| ladder.get(n)) {
            Some(m) => self.use_model(&current.provider, &m.id),
            None => {
                let which = if step == Step::Cheaper { t("cheapest") } else { t("most expensive") };
                self.notify(
                    NoticeKind::Info,
                    tr(
                        "{model} is already the {which} model of {provider}.",
                        &[("model", &current.name), ("which", &which), ("provider", &self.provider_name(&current.provider))],
                    ),
                );
            }
        }
    }

    pub fn delete_model(&mut self, id: &str) {
        let provider = self.settings.model(id).map(|m| m.provider.clone());
        self.settings.remove_model(id);
        // the key belongs to the provider: it goes with its last model
        if let Some(p) = provider.filter(|p| !self.settings.models.iter().any(|m| &m.provider == p)) {
            let name = provider_key_name(&p);
            self.settings.secrets.remove(&name);
            self.memory_secrets.remove(&name);
        }
        self.save_settings();
    }

    pub fn make_default_model(&mut self, id: &str) {
        if self.settings.model(id).is_some() {
            self.settings.default_model = Some(id.to_string());
            self.save_settings();
        }
    }

    pub fn begin_custom_provider(&mut self) {
        self.add_model = None;
        self.form_gen += 1;
        self.custom_form = Some(CustomProviderForm::default());
    }

    pub fn cancel_custom_provider(&mut self) {
        self.custom_form = None;
    }

    /// Add a provider of the user's own.
    pub fn submit_custom_provider(&mut self) {
        let Some(f) = self.custom_form.clone() else {
            return;
        };
        let (name, url) = (f.name.trim().to_string(), f.base_url.trim().to_string());
        if name.is_empty() || !(url.starts_with("http://") || url.starts_with("https://")) {
            self.error(t("A custom provider needs a name and an address starting with http:// or https://."));
            return;
        }
        if self.provider_options().iter().any(|(_, n)| n.eq_ignore_ascii_case(&name)) {
            self.error(tr("There is already a provider called “{name}”.", &[("name", &name)]));
            return;
        }
        let region = Region::from_id(&f.region).unwrap_or(Region::Local).id().to_string();
        let protocol = Protocol::from_id(&f.protocol).unwrap_or(Protocol::OpenAiChat).id().to_string();
        self.settings.custom_providers.push(CustomProvider { name, base_url: url, region, protocol });
        self.custom_form = None;
        self.save_settings();
    }

    pub fn delete_custom_provider(&mut self, name: &str) {
        self.settings.custom_providers.retain(|c| c.name != name);
        self.save_settings();
    }

    // ------------------------------------------------------------------ settings › Model Assignment

    pub fn set_default_model(&mut self, id: Option<String>) {
        self.settings.default_model = id.filter(|i| self.settings.model(i).is_some());
        self.save_settings();
    }

    /// `None` = use the default model for this task.
    pub fn assign_model(&mut self, task: &str, id: Option<String>) {
        match id.filter(|i| self.settings.model(i).is_some()) {
            Some(i) => {
                self.settings.assignments.insert(task.to_string(), i);
            }
            None => {
                self.settings.assignments.remove(task);
            }
        }
        self.save_settings();
    }

    // ------------------------------------------------------------------ settings › MCP Servers

    pub fn open_mcp_editor(&mut self) {
        self.form_gen += 1;
        self.mcp = Some(McpEditor { text: self.settings.mcp_config.clone(), error: None });
    }

    pub fn set_mcp_text(&mut self, text: String) {
        if let Some(e) = &mut self.mcp {
            e.text = text;
            e.error = None;
        }
    }

    pub fn cancel_mcp_editor(&mut self) {
        self.mcp = None;
    }

    pub fn save_mcp(&mut self) {
        let Some(e) = &mut self.mcp else { return };
        match validate_mcp(&e.text) {
            Ok(()) => {
                self.settings.mcp_config = e.text.clone();
                self.mcp = None;
                self.save_settings();
            }
            Err(msg) => e.error = Some(msg),
        }
    }

    /// The names of the configured MCP servers (empty when the JSON is not valid).
    pub fn mcp_server_names(&self) -> Vec<String> {
        mcp_server_names(&self.settings.mcp_config)
    }
}

fn parent_display(path: &Path) -> String {
    path.parent().map(|p| p.display().to_string()).unwrap_or_default()
}

/// The text of a new, empty file of this kind.
pub fn blank_text(kind: Kind, vars: &tpl::Vars) -> String {
    let text = match kind {
        Kind::Document => tpl::get("blank").map(|t| t.source).unwrap_or("# Untitled\n"),
        Kind::Presentation => tpl::get("blank-deck").map(|t| t.source).unwrap_or("# Untitled\n"),
        Kind::Spreadsheet => tpl::get("blank-sheet").map(|t| t.source).unwrap_or("# Untitled\n"),
    };
    tpl::fill(text, vars)
}

/// Used by tests and the UI for the "no models" hint.
pub fn default_mcp() -> &'static str {
    DEFAULT_MCP_CONFIG
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture {
        m: AppModel,
        _dir: tempfile::TempDir,
    }

    fn fixture() -> Fixture {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::at(dir.path().join("cfg"));
        let mut s = store.load_settings();
        s.documents_dir = dir.path().join("docs");
        store.save_settings(&s).unwrap();
        Fixture { m: AppModel::new(store), _dir: dir }
    }

    fn fill_form(m: &mut AppModel, provider: &str, model: &str) {
        m.begin_add_model();
        m.select_provider(provider);
        if let Some(f) = &mut m.add_model {
            f.api_key = "sk-test".into();
            f.model = model.into();
        }
    }

    #[test]
    fn the_open_items_of_the_menu_follow_the_focus() {
        let mut f = fixture();
        assert!(f.m.dispatch(Command::MenuOpen).is_empty());
        assert_eq!(f.m.page, Page::Open);
        f.m.dispatch(Command::MenuOpenRecent);
        assert_eq!(f.m.page, Page::Home);
        f.m.dispatch(Command::NewDocument(Kind::Document));
        let id = f.m.tabs[0].id;
        assert_eq!(f.m.dispatch(Command::MenuOpen), vec![Effect::EditorCommand { id, command: "file.open" }]);
        assert_eq!(f.m.dispatch(Command::MenuOpenRecent), vec![Effect::EditorCommand { id, command: "file.recent" }]);
    }

    #[test]
    fn starts_on_home_with_the_documents_folder_listed() {
        let f = fixture();
        assert_eq!(f.m.page, Page::Home);
        assert!(f.m.settings.documents_dir.is_dir());
        assert_eq!(f.m.recent_folder_rows(now()).len(), 1);
        assert!(f.m.ai_panel_visible());
    }

    #[test]
    fn navigation_and_the_ai_panel() {
        let mut f = fixture();
        f.m.dispatch(Command::ShowPage(Page::Templates));
        assert_eq!(f.m.page, Page::Templates);
        assert!(f.m.ai_panel_visible());
        f.m.dispatch(Command::OpenSettings(SettingsSection::McpServers));
        assert_eq!((f.m.page, f.m.section), (Page::Settings, SettingsSection::McpServers));
        assert!(!f.m.ai_panel_visible(), "Settings has no AI panel");
        f.m.dispatch(Command::ShowPage(Page::Home));
        f.m.dispatch(Command::ToggleAiPanel);
        assert!(!f.m.ai_panel_visible());
    }

    #[test]
    fn show_glyphra_brings_the_menu_back_without_changing_the_page() {
        let mut f = fixture();
        f.m.dispatch(Command::ShowPage(Page::Templates));
        f.m.dispatch(Command::NewDocument(Kind::Document));
        assert!(f.m.active_tab.is_some());
        f.m.dispatch(Command::ShowGlyphra);
        assert!(f.m.active_tab.is_none());
        assert_eq!(f.m.page, Page::Templates);
        assert!(!f.m.bare);
    }

    #[test]
    fn disabled_ai_hides_the_panel() {
        let mut f = fixture();
        f.m.draft.ai_enabled = false;
        f.m.apply_general();
        assert!(!f.m.ai_panel_visible());
        assert!(f.m.notice.is_some(), "restart note");
    }

    /// A file in the documents folder, opened in a tab.
    fn open_file(f: &mut Fixture, name: &str, text: &str) -> PathBuf {
        let p = f.m.settings.documents_dir.join(name);
        std::fs::write(&p, text).unwrap();
        f.m.dispatch(Command::OpenPath(p.clone()));
        p
    }

    #[test]
    fn new_documents_have_no_file_until_the_editor_saves_them() {
        let mut f = fixture();
        for (kind, title) in [
            (Kind::Document, "Untitled Document 01.mdd"),
            (Kind::Presentation, "Untitled Presentation 01.mdp"),
            (Kind::Spreadsheet, "Untitled Spreadsheet 01.mds"),
        ] {
            f.m.dispatch(Command::NewDocument(kind));
            let t = f.m.tabs.last().unwrap();
            assert_eq!(shape(&t.title), shape(title), "{title}");
            assert!(t.fresh.is_some() && !t.path.exists(), "{title}");
        }
        f.m.dispatch(Command::NewDocument(Kind::Document));
        // every new document goes on counting
        assert_eq!(number(&f.m.tabs[3].title), number(&f.m.tabs[0].title) + 1);
        assert_eq!((f.m.tabs.len(), f.m.active_tab), (4, Some(3)));
        assert!(f.m.recent_file_rows(now(), 20).is_empty(), "nothing is saved yet");
        let sheet = &f.m.tabs[2].content;
        assert!(sheet.contains("type: spreadsheet") && sheet.contains("| A |") && !sheet.contains("{{"));
        assert!(f.m.notice.is_none());
        // the editor saved the first one as a package: now it is a file and a recent file
        let id = f.m.tabs[0].id;
        let saved = f.m.settings.documents_dir.join("Plan.mdd");
        std::fs::write(&saved, "x").unwrap();
        f.m.dispatch(Command::EditorState { id, title: "Plan.mdd".into(), path: Some(saved.clone()), dirty: false });
        assert!(f.m.tabs[0].fresh.is_none());
        let rows = f.m.recent_file_rows(now(), 20);
        assert_eq!((rows.len(), rows[0].ext.as_str()), (1, ".mdd"));
        // never the name of a tab that is open
        f.m.dispatch(Command::NewDocument(Kind::Document));
        assert!(f.m.tabs[..4].iter().all(|t| t.title != f.m.tabs[4].title));
    }

    /// "Untitled Document 07.mdd" without its number.
    fn shape(title: &str) -> String {
        title.chars().filter(|c| !c.is_ascii_digit()).collect()
    }

    fn number(title: &str) -> u32 {
        title.chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap()
    }

    #[test]
    fn two_windows_never_give_two_documents_the_same_name() {
        let (mut a, mut b) = (fixture(), fixture());
        let mut names = std::collections::HashSet::new();
        for _ in 0..4 {
            for f in [&mut a, &mut b] {
                f.m.dispatch(Command::NewDocument(Kind::Document));
                f.m.dispatch(Command::NewDocument(Kind::Spreadsheet));
                f.m.dispatch(Command::NewDocument(Kind::Presentation));
            }
        }
        for f in [&a, &b] {
            for t in &f.m.tabs {
                assert!(names.insert(t.title.clone()), "{} is there twice", t.title);
            }
        }
        assert_eq!(names.len(), 24);
    }

    #[test]
    fn templates_make_a_new_document_with_the_text_filled_in() {
        let mut f = fixture();
        f.m.settings.user_name = "Ada".into();
        f.m.dispatch(Command::NewFromTemplate("memo".into()));
        let t = &f.m.tabs[0];
        assert_eq!(shape(&t.title), shape("Untitled Document 01.mdd"));
        assert!(t.content.contains("Ada") && !t.content.contains("{{"));
        assert_eq!(t.fresh, Some(Fresh::Text));
        f.m.dispatch(Command::NewFromTemplate("nope".into()));
        assert_eq!(f.m.notice.as_ref().map(|n| n.kind), Some(NoticeKind::Error));
    }

    #[test]
    fn a_template_file_makes_a_new_document() {
        let mut f = fixture();
        let t = f.m.settings.documents_dir.join("Letter.mtd");
        let work = f.m.settings.documents_dir.join("none");
        gl_package::pack(&work, "Letter.md", "# Dear {{author}}\n", &t).unwrap();
        f.m.dispatch(Command::NewFromTemplateFile(t.clone()));
        assert_eq!(f.m.tabs[0].fresh, Some(Fresh::Template(t.clone())));
        assert_eq!(shape(&f.m.tabs[0].title), shape("Untitled Document 01.mdd"));
        assert!(f.m.tabs[0].content.starts_with("# Dear"));
        let sheet = f.m.settings.documents_dir.join("Budget.mts");
        gl_package::pack(&work, "Budget.md", "# B\n", &sheet).unwrap();
        f.m.dispatch(Command::NewFromTemplateFile(sheet));
        assert_eq!(shape(&f.m.tabs[1].title), shape("Untitled Spreadsheet 01.mds"));
        // a file that is not a template
        let before = f.m.tabs.len();
        let doc = f.m.settings.documents_dir.join("a.mdd");
        gl_package::pack(&work, "a.md", "# a\n", &doc).unwrap();
        f.m.dispatch(Command::NewFromTemplateFile(doc));
        assert_eq!((f.m.tabs.len(), f.m.notice.as_ref().map(|n| n.kind)), (before, Some(NoticeKind::Error)));
    }

    #[test]
    fn packages_and_older_files_open() {
        let mut f = fixture();
        let dir = f.m.settings.documents_dir.clone();
        let work = dir.join("none");
        let p = dir.join("Report.mdd");
        gl_package::pack(&work, "Report.md", "# From a package\n", &p).unwrap();
        f.m.dispatch(Command::OpenPath(p.clone()));
        assert_eq!((f.m.tabs[0].title.as_str(), f.m.tabs[0].content.as_str()), ("Report.mdd", "# From a package\n"));
        assert!(f.m.tabs[0].fresh.is_none());
        let old = open_file(&mut f, "Old.mdd", "# Older\n");
        assert_eq!(f.m.tabs[1].content, "# Older\n");
        assert_eq!(f.m.tabs[1].path, old);
        assert!(f.m.notice.is_none());
    }

    #[test]
    fn opening_the_same_file_twice_reuses_the_tab_and_closing_moves_focus() {
        let mut f = fixture();
        let first = open_file(&mut f, "one.md", "# one\n");
        open_file(&mut f, "two.md", "# two\n");
        f.m.dispatch(Command::OpenPath(first));
        assert_eq!((f.m.tabs.len(), f.m.active_tab), (2, Some(0)));
        f.m.dispatch(Command::CloseTab(0));
        assert_eq!((f.m.tabs.len(), f.m.active_tab), (1, Some(0)));
        // the close button asks the editor first; the tab goes when the editor is done
        let id = f.m.tabs[0].id;
        assert_eq!(f.m.dispatch(Command::CloseActiveTab), vec![Effect::RequestCloseTab(id)]);
        assert_eq!(f.m.active_tab, Some(0));
        f.m.dispatch(Command::CloseTabById(id));
        assert_eq!(f.m.active_tab, None);
    }

    #[test]
    fn changing_open_file_reports_the_move() {
        let mut f = fixture();
        f.m.draft.open_file_in = OpenIn::NewWindow;
        assert_eq!(f.m.apply_general(), Some(OpenIn::NewWindow));
        assert_eq!(f.m.apply_general(), None, "nothing changed the second time");
        f.m.draft.open_file_in = OpenIn::OwnTab;
        assert_eq!(f.m.apply_general(), Some(OpenIn::OwnTab));
    }

    #[test]
    fn a_new_document_gets_its_own_window_when_settings_say_so() {
        let mut f = fixture();
        f.m.settings.open_file_in = OpenIn::NewWindow;
        let new = Command::NewDocument(Kind::Spreadsheet);
        assert_eq!(f.m.dispatch(new.clone()), vec![Effect::OpenWindowWith(new.clone())]);
        assert!(f.m.tabs.is_empty());
        // the new window makes the document as a tab of its own
        assert!(f.m.dispatch(Command::CreateHere(Box::new(new))).is_empty());
        assert_eq!(f.m.tabs.len(), 1);
        // as a tab when the setting says so
        f.m.settings.open_file_in = OpenIn::OwnTab;
        assert!(f.m.dispatch(Command::NewDocument(Kind::Document)).is_empty());
        assert_eq!(f.m.tabs.len(), 2);
    }

    #[test]
    fn a_file_opens_in_a_new_window_when_settings_say_so() {
        let mut f = fixture();
        let file = f.m.settings.documents_dir.join("w.md");
        std::fs::create_dir_all(&f.m.settings.documents_dir).unwrap();
        std::fs::write(&file, "# W\n").unwrap();
        f.m.settings.open_file_in = OpenIn::NewWindow;
        assert_eq!(f.m.dispatch(Command::OpenPath(file.clone())), vec![Effect::OpenWindow(file.clone())]);
        assert!(f.m.tabs.is_empty());
        // the new window opens it as a tab
        assert!(f.m.dispatch(Command::OpenPathHere(file.clone())).is_empty());
        assert_eq!(f.m.tabs.len(), 1);
        // already open here: it just comes to the front
        assert!(f.m.dispatch(Command::OpenPath(file.clone())).is_empty());
        assert_eq!(f.m.tabs.len(), 1);
        // a file that cannot be opened is an error here, not an empty window
        let missing = f.m.settings.documents_dir.join("none.md");
        f.m.tabs.clear();
        f.m.active_tab = None;
        assert!(f.m.dispatch(Command::OpenPath(missing)).is_empty());
        assert!(f.m.notice.is_some());
        f.m.settings.open_file_in = OpenIn::OwnTab;
        assert!(f.m.dispatch(Command::OpenPath(file)).is_empty());
        assert_eq!(f.m.tabs.len(), 1);
    }

    #[test]
    fn editor_state_updates_the_tab() {
        let mut f = fixture();
        f.m.dispatch(Command::NewDocument(Kind::Document));
        let id = f.m.tabs[0].id;
        let moved = f.m.tabs[0].path.with_file_name("moved.md");
        f.m.dispatch(Command::EditorState { id, title: "moved.md".into(), path: Some(moved.clone()), dirty: true });
        assert_eq!((f.m.tabs[0].title.as_str(), f.m.tabs[0].path.clone(), f.m.tabs[0].dirty), ("moved.md", moved, true));
        f.m.dispatch(Command::EditorState { id: 9999, title: "x".into(), path: None, dirty: false });
        assert_eq!(f.m.tabs.len(), 1);
    }

    #[test]
    fn unsupported_and_missing_files_give_a_message() {
        let mut f = fixture();
        f.m.dispatch(Command::OpenPath(PathBuf::from("/nowhere/a.docx")));
        assert!(f.m.notice.as_ref().is_some_and(|n| n.text.contains("Markdown")));
        f.m.dismiss_notice();
        f.m.dispatch(Command::OpenPath(PathBuf::from("/nowhere/a.md")));
        assert_eq!(f.m.notice.as_ref().map(|n| n.kind), Some(NoticeKind::Error));
    }

    #[test]
    fn home_list_pins_shows_missing_files_and_cleans_up() {
        let mut f = fixture();
        let a = open_file(&mut f, "a.md", "# a\n");
        let b = open_file(&mut f, "b.md", "# b\n");
        f.m.dispatch(Command::CloseTab(1));
        let gone = f.m.settings.documents_dir.join("gone.md");
        std::fs::write(&gone, "x").unwrap();
        f.m.dispatch(Command::OpenPath(gone.clone()));
        f.m.dispatch(Command::CloseTab(f.m.active_tab.unwrap()));
        std::fs::remove_file(&gone).unwrap();
        let rows = f.m.recent_file_rows(now(), 30);
        assert_eq!(rows.len(), 3, "the missing file stays, shown light");
        assert!(rows.iter().find(|r| r.path == gone).is_some_and(|r| !r.exists));
        // opening a missing file is an error that keeps it in the list
        f.m.dispatch(Command::OpenPath(gone.clone()));
        assert_eq!(f.m.notice.as_ref().map(|n| n.kind), Some(NoticeKind::Error));
        assert_eq!(f.m.recent_file_rows(now(), 30).len(), 3);
        // pinned first, and the pin shows
        f.m.dispatch(Command::TogglePin(a.clone()));
        let rows = f.m.recent_file_rows(now(), 30);
        assert_eq!((rows[0].path.clone(), rows[0].pinned), (a.clone(), true));
        // show in folder: the file, or its folder when it is gone, else a message
        assert_eq!(f.m.dispatch(Command::RevealPath(a.clone())), vec![Effect::Reveal(a.clone())]);
        let dir = f.m.settings.documents_dir.clone();
        assert_eq!(f.m.dispatch(Command::RevealPath(gone.clone())), vec![Effect::Reveal(dir)]);
        f.m.dismiss_notice();
        assert!(f.m.dispatch(Command::RevealPath(PathBuf::from("/nowhere/a/b.md"))).is_empty());
        assert!(f.m.notice.is_some());
        // open in chat: attaches the file (once) and shows the AI panel; a missing file is refused
        f.m.settings.ai_enabled = true;
        f.m.settings.ai_panel_open = false;
        f.m.dispatch(Command::OpenInChat(b.clone()));
        f.m.dispatch(Command::OpenInChat(b.clone()));
        assert!(f.m.settings.ai_panel_open);
        assert_eq!(f.m.chat_files, std::slice::from_ref(&b));
        f.m.dispatch(Command::OpenInChat(gone.clone()));
        assert_eq!(f.m.chat_files.len(), 1);
        f.m.dispatch(Command::DetachFromChat(b.clone()));
        assert!(f.m.chat_files.is_empty());
        f.m.dispatch(Command::OpenInChat(b.clone()));
        // clean up only drops the missing file; remove drops one; clear all drops the rest
        f.m.dispatch(Command::CleanupRecent);
        assert_eq!(f.m.recent_file_rows(now(), 30).len(), 2);
        f.m.dispatch(Command::ForgetRecent(b.clone()));
        assert_eq!(f.m.recent_file_rows(now(), 30).len(), 1);
        assert!(b.is_file(), "the file itself is untouched");
        f.m.dispatch(Command::ClearRecent);
        assert!(f.m.recent_file_rows(now(), 30).is_empty() && a.is_file());
        // the list survives a restart
        let again = AppModel::new(Store::at(f.m.store.dir().to_path_buf()));
        assert!(again.recent_file_rows(now(), 30).is_empty());
    }

    #[test]
    fn open_dialog_starts_in_the_given_or_documents_folder() {
        let mut f = fixture();
        let docs = f.m.settings.documents_dir.clone();
        assert_eq!(f.m.dispatch(Command::OpenDialog(None)), vec![Effect::OpenFileDialog { start: docs.clone() }]);
        assert_eq!(f.m.dispatch(Command::OpenDialog(Some(PathBuf::from("/nope")))), vec![Effect::OpenFileDialog { start: docs }]);
        assert_eq!(f.m.dispatch(Command::Quit), vec![Effect::Quit]);
    }

    #[test]
    fn the_templates_per_page_follow_the_window() {
        // 3 columns of 161 px, thumbnails 228 px high: 2 rows in 700 px, leaving room for the page bar
        assert_eq!(templates_that_fit(520.0, 700.0), 6);
        assert_eq!(templates_that_fit(520.0, 600.0), 3, "one row when two would push the page bar out");
        assert_eq!(templates_that_fit(1100.0, 700.0), 12);
        assert_eq!(templates_that_fit(1100.0, 1000.0), 18, "a taller window shows a third row");
        // never nothing, even in a tiny window
        assert_eq!(templates_that_fit(100.0, 50.0), 1);
        let mut f = fixture();
        f.m.set_templates_page(1);
        f.m.fit_templates(1100.0, 700.0);
        assert_eq!((f.m.templates.per_page, f.m.templates.page), (12, 0), "the first template shown stays in view");
        assert_eq!((f.m.template_view().items.len(), f.m.template_view().pages), (11, 1));
        f.m.fit_templates(520.0, 700.0);
        assert_eq!((f.m.template_view().items.len(), f.m.template_view().pages), (6, 2));
    }

    #[test]
    fn template_paging_and_filters() {
        let mut f = fixture();
        let v = f.m.template_view();
        assert_eq!(v.total, 11);
        assert_eq!((v.items.len(), v.pages), (10, 2));
        f.m.set_templates_page(1);
        assert_eq!(f.m.template_view().items.len(), 1);
        f.m.set_templates_kind(Kind::Presentation);
        assert_eq!(f.m.templates.page, 0);
        assert_eq!(f.m.template_view().total, 8);
        f.m.set_templates_kind(Kind::Spreadsheet);
        let v = f.m.template_view();
        assert_eq!((v.total, v.items.len(), v.pages), (9, 9, 1));
        f.m.set_templates_query("budget".into());
        assert_eq!(f.m.template_view().items.first().map(|t| t.id), Some("budget"));
        f.m.set_templates_query(String::new());
        f.m.set_templates_query("zzz".into());
        let v = f.m.template_view();
        assert_eq!((v.total, v.pages, v.items.len()), (0, 1, 0));
        f.m.set_templates_page(9);
        assert_eq!(f.m.template_view().page, 0, "page is clamped");
    }

    #[test]
    fn one_key_per_provider_serves_all_its_models() {
        let mut f = fixture();
        fill_form(&mut f.m, "anthropic", "claude-sonnet-5-5");
        f.m.submit_add_model();
        // the second model of the same provider asks for no key and keeps the address
        f.m.begin_add_model();
        f.m.select_provider("anthropic");
        assert!(f.m.add_model.as_ref().is_some_and(|a| a.connected));
        f.m.add_model.as_mut().unwrap().model = "claude-haiku-5-5".into();
        assert!(f.m.add_model.as_ref().unwrap().valid());
        f.m.submit_add_model();
        assert_eq!(f.m.settings.models.len(), 2);
        assert_eq!(f.m.api_key("m1").as_deref(), Some("sk-test"));
        assert_eq!(f.m.api_key("m2").as_deref(), Some("sk-test"));
        // the key stays until the provider's last model is removed
        f.m.delete_model("m1");
        assert_eq!(f.m.api_key("m2").as_deref(), Some("sk-test"));
        f.m.delete_model("m2");
        assert!(!f.m.provider_connected("anthropic"));
        assert_eq!(f.m.secret("ai.provider.anthropic"), None);
        // a provider that is not connected still needs its key
        f.m.begin_add_model();
        f.m.select_provider("anthropic");
        f.m.add_model.as_mut().unwrap().model = "claude-haiku-5-5".into();
        assert!(!f.m.add_model.as_ref().unwrap().valid());
    }

    #[test]
    fn switching_models_stays_inside_the_provider_and_never_asks_for_a_key() {
        let mut f = fixture();
        assert!(f.m.model_choices().is_empty());
        fill_form(&mut f.m, "anthropic", "claude-sonnet-5-5");
        f.m.submit_add_model();
        let ladder_models = f.m.models_of("anthropic");
        let ladder: Vec<_> = ladder_models.iter().filter(|m| m.chat).map(|m| m.id.as_str()).collect();
        assert!(ladder.len() >= 3);
        let choices = f.m.model_choices();
        assert!(choices.iter().all(|c| c.provider == "anthropic"), "only connected providers are offered");
        assert_eq!(choices.iter().filter(|c| c.current).map(|c| c.model.as_str()).collect::<Vec<_>>(), ["claude-sonnet-5-5"]);
        assert!(choices.iter().all(|c| c.price.contains('$') && !c.name.contains('$')));
        // step down: a model with no profile yet gets one, on the same provider and key
        let at = ladder.iter().position(|m| *m == "claude-sonnet-5-5").unwrap();
        f.m.dispatch(Command::StepModel(Step::Pricier));
        let up = f.m.settings.model_for("chat").unwrap().clone();
        assert_eq!(up.provider, "anthropic");
        // the next more expensive model of the ladder (or the same one when it is the most expensive)
        assert!(ladder.get(at + 1).is_none_or(|next| *next == up.model.as_str()), "{ladder:?} -> {}", up.model);
        f.m.dispatch(Command::UseModel { provider: "anthropic".into(), model: ladder[0].into() });
        assert_eq!(f.m.settings.model_for("chat").map(|m| m.model.as_str()), Some(ladder[0]));
        assert_eq!(f.m.api_key(&f.m.settings.model_for("chat").unwrap().id.clone()).as_deref(), Some("sk-test"));
        // already the cheapest: a message, no change
        f.m.dispatch(Command::StepModel(Step::Cheaper));
        assert_eq!(f.m.settings.model_for("chat").map(|m| m.model.as_str()), Some(ladder[0]));
        assert!(f.m.notice.as_ref().is_some_and(|n| n.text.contains("cheapest")));
        // the default model for other tasks is untouched
        assert_eq!(f.m.settings.default_model.as_deref(), Some("m1"));
        // a provider that is not connected cannot be switched to
        f.m.dispatch(Command::UseModel { provider: "openai".into(), model: "x".into() });
        assert!(f.m.notice.as_ref().is_some_and(|n| n.kind == NoticeKind::Error));
    }

    #[test]
    fn providers_are_grouped_by_region_and_custom_ones_join_their_region() {
        let mut f = fixture();
        let labels: Vec<_> = f.m.provider_groups().iter().map(|g| g.0).collect();
        assert_eq!(labels, ["Europe (EU)", "Asia-Pacific (APAC)", "North America (US/CA)", "Local & custom"]);
        f.m.begin_custom_provider();
        f.m.custom_form = Some(CustomProviderForm {
            name: "Corp".into(),
            base_url: "https://ai.corp/v1".into(),
            region: "eu".into(),
            protocol: "anthropic".into(),
        });
        f.m.submit_custom_provider();
        let groups = f.m.provider_groups();
        assert!(groups[0].1.iter().any(|(id, _)| id == "custom:Corp"));
        assert!(!groups[3].1.iter().any(|(id, _)| id == "custom:Corp"));
        assert!(f.m.provider_help("custom:Corp").contains("Anthropic"));
        assert!(f.m.provider_help("mistral").contains("console.mistral.ai"));
    }

    #[test]
    fn providers_with_their_own_endpoint_start_empty_with_a_hint() {
        let mut f = fixture();
        f.m.begin_add_model();
        f.m.select_provider("microsoft");
        assert_eq!(f.m.add_model.as_ref().map(|a| a.base_url.as_str()), Some(""));
        assert!(f.m.endpoint_hint("microsoft").contains("azure"));
        assert_eq!(f.m.endpoint_hint("openai"), "Enter URL");
        f.m.select_provider("deepseek");
        assert_eq!(f.m.add_model.as_ref().map(|a| a.base_url.as_str()), Some("https://api.deepseek.com"));
        assert!(!f.m.provider_models("deepseek").is_empty());
    }

    #[test]
    fn general_settings_wait_for_apply_and_persist() {
        let mut f = fixture();
        assert!(!f.m.general_dirty());
        f.m.draft.user_name = "  Kris ".into();
        f.m.draft.appearance = Appearance::Dark;
        f.m.draft.dark_theme = ThemeFamily::Solarized;
        assert!(f.m.general_dirty());
        assert_eq!(f.m.settings.appearance, Appearance::System);
        f.m.apply_general();
        assert_eq!((f.m.settings.user_name.as_str(), f.m.settings.appearance), ("Kris", Appearance::Dark));
        assert_eq!(f.m.settings.theme_attrs().0, "solarized-dark");
        assert!(!f.m.general_dirty());
        let reloaded = f.m.store.load_settings();
        assert_eq!((reloaded.appearance, reloaded.dark_theme), (Appearance::Dark, ThemeFamily::Solarized));
        let gen_before = f.m.form_gen;
        f.m.reset_general();
        assert!(f.m.general_dirty());
        assert!(f.m.form_gen > gen_before, "fields are rebuilt after a reset");
        // leaving and re-entering Settings discards an unapplied draft
        f.m.dispatch(Command::OpenSettings(SettingsSection::General));
        f.m.dispatch(Command::ShowPage(Page::Home));
        f.m.dispatch(Command::OpenSettings(SettingsSection::General));
        assert!(!f.m.general_dirty());
    }

    #[test]
    fn adding_a_model_validates_names_it_and_keeps_the_key_out_of_the_file() {
        let mut f = fixture();
        f.m.begin_add_model();
        assert!(!f.m.add_model.as_ref().unwrap().valid());
        f.m.select_provider("anthropic");
        assert_eq!(f.m.add_model.as_ref().unwrap().base_url, "https://api.anthropic.com");
        f.m.submit_add_model();
        assert!(f.m.settings.models.is_empty(), "invalid form does nothing");
        fill_form(&mut f.m, "anthropic", "claude-sonnet-5-5");
        f.m.submit_add_model();
        let m = &f.m.settings.models[0];
        assert_eq!(m.name, "Anthropic - Claude Sonnet 5.5");
        assert_eq!(f.m.settings.default_model.as_deref(), Some("m1"));
        assert_eq!(f.m.api_key("m1").as_deref(), Some("sk-test"));
        let saved = std::fs::read_to_string(f.m.store.dir().join("settings.json")).unwrap();
        assert!(!saved.contains("sk-test"));
        assert!(f.m.add_model.is_none());
    }

    #[test]
    fn local_providers_need_no_key_but_need_a_model() {
        let mut f = fixture();
        f.m.begin_add_model();
        f.m.select_provider("ollama");
        assert!(!f.m.add_model.as_ref().unwrap().valid());
        f.m.add_model.as_mut().unwrap().model = "llama3".into();
        f.m.add_model.as_mut().unwrap().profile_name = "My Llama".into();
        assert!(f.m.add_model.as_ref().unwrap().valid());
        f.m.submit_add_model();
        assert_eq!(f.m.settings.models[0].name, "My Llama");
        assert_eq!(f.m.api_key("m1"), None);
    }

    #[test]
    fn custom_providers_appear_in_the_provider_list() {
        let mut f = fixture();
        f.m.begin_custom_provider();
        f.m.custom_form = Some(CustomProviderForm { name: "Corp".into(), base_url: "ftp://x".into(), ..Default::default() });
        f.m.submit_custom_provider();
        assert!(f.m.settings.custom_providers.is_empty() && f.m.notice.is_some());
        f.m.custom_form = Some(CustomProviderForm { name: "Corp".into(), base_url: "https://ai.corp/v1".into(), ..Default::default() });
        f.m.submit_custom_provider();
        assert!(f.m.provider_options().iter().any(|(id, _)| id == "custom:Corp"));
        f.m.begin_add_model();
        f.m.select_provider("custom:Corp");
        assert_eq!(f.m.add_model.as_ref().unwrap().base_url, "https://ai.corp/v1");
        f.m.custom_form = Some(CustomProviderForm { name: "corp".into(), base_url: "https://x".into(), ..Default::default() });
        f.m.submit_custom_provider();
        assert_eq!(f.m.settings.custom_providers.len(), 1, "names are unique");
        f.m.delete_custom_provider("Corp");
        assert!(f.m.settings.custom_providers.is_empty());
    }

    #[test]
    fn assignments_default_and_delete() {
        let mut f = fixture();
        fill_form(&mut f.m, "anthropic", "claude-sonnet-5-5");
        f.m.submit_add_model();
        fill_form(&mut f.m, "openai", "gpt-4o");
        f.m.submit_add_model();
        assert_eq!(f.m.settings.model_for("code").unwrap().id, "m1");
        f.m.assign_model("code", Some("m2".into()));
        assert_eq!(f.m.settings.model_for("code").unwrap().id, "m2");
        f.m.assign_model("code", Some("zz".into()));
        assert_eq!(f.m.settings.model_for("code").unwrap().id, "m1", "unknown ids unassign");
        f.m.make_default_model("m2");
        assert_eq!(f.m.settings.model_for("ocr").unwrap().id, "m2");
        f.m.delete_model("m2");
        assert_eq!(f.m.settings.default_model.as_deref(), Some("m1"));
        assert_eq!(f.m.api_key("m2"), None);
    }

    #[test]
    fn mcp_editor_validates_before_saving() {
        let mut f = fixture();
        assert!(f.m.mcp_server_names().is_empty());
        f.m.open_mcp_editor();
        f.m.set_mcp_text("{ broken".into());
        f.m.save_mcp();
        assert!(f.m.mcp.as_ref().unwrap().error.is_some());
        assert_eq!(f.m.settings.mcp_config, default_mcp());
        f.m.set_mcp_text(r#"{"mcpServers":{"files":{"command":"x"},"web":{"url":"u"}}}"#.into());
        f.m.save_mcp();
        assert!(f.m.mcp.is_none());
        assert_eq!(f.m.mcp_server_names(), ["files", "web"]);
        assert!(f.m.store.load_settings().mcp_config.contains("files"));
    }

    #[test]
    fn a_provider_is_connected_once_and_its_models_are_only_choices() {
        let mut f = fixture();
        fill_form(&mut f.m, "anthropic", "claude-sonnet-5-5");
        f.m.submit_add_model();
        assert_eq!(f.m.connected_providers().len(), 1);
        assert!(f.m.connected_providers()[0].has_key);
        // another model of the same provider: no form, no key, no profile name
        f.m.set_default_choice("anthropic", "claude-opus-5-5");
        assert_eq!(f.m.default_choice(), Some(("anthropic".to_string(), "claude-opus-5-5".to_string())));
        let id = f.m.settings.default_model.clone().unwrap();
        assert_eq!(f.m.api_key(&id).as_deref(), Some("sk-test"));
        // and back, without a second profile for the same model
        f.m.set_default_choice("anthropic", "claude-sonnet-5-5");
        assert_eq!(f.m.settings.models.len(), 2);
        // the one key is replaced for all models at once
        f.m.set_provider_key("anthropic", "sk-new");
        assert!(f.m.settings.models.iter().all(|p| f.m.api_key(&p.id).as_deref() == Some("sk-new")));
        // disconnecting takes the key and the models along
        f.m.remove_provider("anthropic");
        assert!(f.m.settings.models.is_empty() && f.m.connected_providers().is_empty());
        assert!(f.m.settings.secrets.is_empty());
    }

    #[test]
    fn api_keys_are_saved_encrypted_in_the_settings_and_survive_a_restart() {
        let mut f = fixture();
        fill_form(&mut f.m, "anthropic", "claude-sonnet-5-5");
        f.m.submit_add_model();
        let file = std::fs::read_to_string(f.m.store.dir().join("settings.json")).unwrap();
        assert!(file.contains("\"secrets\"") && file.contains("v1:"));
        assert!(!file.contains("sk-test"), "never as plain text");
        let id = f.m.settings.models[0].id.clone();
        assert_eq!(f.m.api_key(&id).as_deref(), Some("sk-test"));
        let again = AppModel::new(f.m.store.clone());
        assert_eq!(again.api_key(&id).as_deref(), Some("sk-test"));
        // settings copied to another computer: the key is simply not there, nothing breaks
        let other = tempfile::tempdir().unwrap();
        std::fs::copy(f.m.store.dir().join("settings.json"), {
            std::fs::create_dir_all(other.path().join("cfg")).unwrap();
            other.path().join("cfg").join("settings.json")
        })
        .unwrap();
        let moved = AppModel::new(Store::at(other.path().join("cfg")));
        assert_eq!(moved.api_key(&id), None);
        assert!(!moved.provider_connected("anthropic"));
    }

    #[test]
    fn a_connected_model_can_be_edited_and_moved_to_another_provider() {
        let mut f = fixture();
        fill_form(&mut f.m, "deepseek", "deepseek-chat");
        f.m.submit_add_model();
        let id = f.m.settings.models[0].id.clone();
        assert_eq!(f.m.settings.default_model.as_deref(), Some(id.as_str()));
        // same provider, another model: the key stays and nothing is asked for
        f.m.begin_edit_model(&id);
        let form = f.m.add_model.clone().unwrap();
        assert!(form.connected && form.editing.as_deref() == Some(id.as_str()) && form.api_key.is_empty());
        // to another provider, which needs its own key
        f.m.select_provider("mistral");
        assert!(!f.m.add_model.as_ref().unwrap().valid());
        f.m.add_model.as_mut().unwrap().api_key = "sk-mistral".into();
        f.m.add_model.as_mut().unwrap().model = "mistral-large-latest".into();
        f.m.add_model.as_mut().unwrap().profile_name.clear();
        f.m.submit_add_model();
        assert_eq!(f.m.settings.models.len(), 1, "the model is changed, not added");
        let m = &f.m.settings.models[0];
        assert_eq!((m.id.as_str(), m.provider.as_str()), (id.as_str(), "mistral"));
        assert!(m.name.starts_with("Mistral"), "{}", m.name);
        assert_eq!(f.m.settings.default_model.as_deref(), Some(id.as_str()));
        assert_eq!(f.m.api_key(&id).as_deref(), Some("sk-mistral"));
        assert!(!f.m.settings.secrets.contains_key("ai.provider.deepseek"), "the old provider's key goes with it");
        assert!(f.m.add_model.is_none());
    }

    #[test]
    fn editing_an_unknown_model_does_nothing() {
        let mut f = fixture();
        f.m.begin_edit_model("nope");
        assert!(f.m.add_model.is_none());
    }

    fn connect_anthropic(f: &mut Fixture) {
        fill_form(&mut f.m, "anthropic", "claude-sonnet-5-5");
        f.m.submit_add_model();
    }

    const ANTHROPIC_ANSWER: &str =
        r#"{"data":[{"id":"claude-sonnet-5-5","display_name":"Sonnet"},{"id":"claude-brand-new-9","display_name":"Claude Brand New 9"}]}"#;

    #[test]
    fn a_connected_provider_is_asked_for_its_models_and_the_answer_replaces_the_suggestions() {
        let mut f = fixture();
        // nothing connected, nothing to ask with
        assert!(f.m.dispatch(Command::FetchModels(None)).is_empty());
        connect_anthropic(&mut f);
        let effects = f.m.dispatch(Command::FetchModels(None));
        let [Effect::FetchModels { provider, request }] = effects.as_slice() else { panic!("{effects:?}") };
        assert_eq!(provider, "anthropic");
        assert_eq!(request.url, "https://api.anthropic.com/v1/models?limit=1000");
        assert!(request.headers.contains(&("x-api-key".to_string(), "sk-test".to_string())));
        assert!(f.m.models_note("anthropic").contains("Loading"));
        // not asked twice while the answer is on its way, nor again at once
        assert!(f.m.dispatch(Command::FetchModels(Some("anthropic".into()))).is_empty());
        f.m.dispatch(Command::ModelsFetched { provider: "anthropic".into(), result: Ok(ANTHROPIC_ANSWER.into()) });
        let list = f.m.provider_models("anthropic");
        assert_eq!(list.len(), 2, "only what the provider offers");
        assert!(list.contains(&("claude-brand-new-9".to_string(), "Claude Brand New 9".to_string())));
        assert!(f.m.models_note("anthropic").starts_with("2 models from the provider"));
        // known models keep their price, new ones have none and come last
        let labels = f.m.provider_model_labels("anthropic");
        assert!(labels[0].2.contains('$') && labels[1].2.is_empty(), "{labels:?}");
        // the chat switcher offers the same models
        assert!(f.m.model_choices().iter().any(|c| c.model == "claude-brand-new-9"));
        assert!(f.m.dispatch(Command::FetchModels(None)).is_empty(), "asked less than ten minutes ago");
        assert_eq!(f.m.dispatch(Command::ReloadModels("anthropic".into())).len(), 1, "the button always asks");
        // the list survives a restart
        let again = AppModel::new(Store::at(f.m.store.dir().to_path_buf()));
        assert!(again.provider_models("anthropic").iter().any(|(i, _)| i == "claude-brand-new-9"));
    }

    #[test]
    fn a_failed_question_keeps_the_suggestions_and_is_asked_again_next_time() {
        let mut f = fixture();
        connect_anthropic(&mut f);
        let before = f.m.provider_models("anthropic");
        f.m.dispatch(Command::FetchModels(None));
        f.m.dispatch(Command::ModelsFetched { provider: "anthropic".into(), result: Err("https://x: status code 401".into()) });
        assert_eq!(f.m.provider_models("anthropic"), before);
        let note = f.m.models_note("anthropic");
        assert!(note.contains("API key") && note.contains("came with Glyphra"), "{note}");
        assert!(f.m.notice.is_none(), "no pop-up for a background question");
        assert_eq!(f.m.dispatch(Command::FetchModels(None)).len(), 1);
        // an answer that is not a model list changes nothing either
        f.m.dispatch(Command::ModelsFetched { provider: "anthropic".into(), result: Ok("<html>".into()) });
        assert_eq!(f.m.provider_models("anthropic"), before);
        assert!(!f.m.models_note("anthropic").is_empty());
    }

    #[test]
    fn the_form_asks_with_the_key_and_address_typed_before_connecting() {
        let mut f = fixture();
        f.m.begin_add_model();
        f.m.select_provider("openai");
        assert!(f.m.dispatch(Command::FetchModels(Some("openai".into()))).is_empty(), "no key yet");
        f.m.add_model.as_mut().unwrap().api_key = "sk-typed".into();
        let effects = f.m.dispatch(Command::FetchModels(Some("openai".into())));
        let [Effect::FetchModels { request, .. }] = effects.as_slice() else { panic!("{effects:?}") };
        assert_eq!(request.url, "https://api.openai.com/v1/models");
        assert_eq!(request.headers[0].1, "Bearer sk-typed");
        // another key is another question
        f.m.dispatch(Command::ModelsFetched { provider: "openai".into(), result: Err("status code 401".into()) });
        f.m.add_model.as_mut().unwrap().api_key = "sk-other".into();
        assert_eq!(f.m.dispatch(Command::FetchModels(Some("openai".into()))).len(), 1);
        // a local server needs no key; your own provider speaks the API you chose
        f.m.select_provider("ollama");
        let effects = f.m.dispatch(Command::FetchModels(Some("ollama".into())));
        let [Effect::FetchModels { request, .. }] = effects.as_slice() else { panic!("{effects:?}") };
        assert_eq!(request.url, "http://localhost:11434/api/tags");
        assert!(request.headers.is_empty());
        // Microsoft has no address until you type yours
        f.m.select_provider("microsoft");
        f.m.add_model.as_mut().unwrap().api_key = "k".into();
        assert!(f.m.dispatch(Command::FetchModels(Some("microsoft".into()))).is_empty());
        f.m.add_model.as_mut().unwrap().base_url = "https://res.openai.azure.com/openai/v1".into();
        let effects = f.m.dispatch(Command::FetchModels(Some("microsoft".into())));
        let [Effect::FetchModels { request, .. }] = effects.as_slice() else { panic!("{effects:?}") };
        assert_eq!(request.url, "https://res.openai.azure.com/openai/v1/models");
        assert_eq!(request.headers[0], ("api-key".to_string(), "k".to_string()));
    }

    const OPENAI_ANSWER: &str = r#"{"choices":[{"message":{"role":"assistant","content":"Here is the summary."}}]}"#;

    fn connect_openai(f: &mut Fixture) {
        fill_form(&mut f.m, "openai", "gpt-5");
        f.m.submit_add_model();
        f.m.settings.ai_enabled = true;
    }

    #[test]
    fn a_message_goes_to_the_model_with_the_document_and_the_answer_is_kept() {
        let mut f = fixture();
        // no model yet: the chat sends you to Settings instead of sending nothing
        assert!(f.m.dispatch(Command::SendChat("Hi".into())).is_empty());
        assert!(f.m.chats.is_empty());
        connect_openai(&mut f);
        f.m.dispatch(Command::NewDocument(Kind::Document));
        f.m.tabs[0].content = "# Plan\nBuy milk.".into();
        let effects = f.m.dispatch(Command::SendChat("  What is in my document?  ".into()));
        let [Effect::Chat { chat, request }] = effects.as_slice() else { panic!("{effects:?}") };
        assert_eq!(request.url, "https://api.openai.com/v1/chat/completions");
        let body = request.body.as_deref().unwrap_or_default();
        assert!(body.contains("Buy milk.") && body.contains("What is in my document?") && body.contains("\"gpt-5\""), "{body}");
        assert!(!body.contains("sk-test"), "the key is a header, never in the text");
        assert_eq!(f.m.chat_busy.as_deref(), Some(chat.as_str()));
        // one question at a time
        assert!(f.m.dispatch(Command::SendChat("again".into())).is_empty());
        f.m.dispatch(Command::ChatReplied { chat: chat.clone(), result: Ok(OPENAI_ANSWER.into()) });
        assert!(f.m.chat_busy.is_none() && f.m.chat_error.is_none());
        let c = &f.m.chats[0];
        assert_eq!(
            (c.messages.len(), c.messages[1].text.as_str(), c.title.as_str()),
            (2, "Here is the summary.", "What is in my document?")
        );
        // a follow-up goes into the same conversation, with the earlier messages
        let effects = f.m.dispatch(Command::SendChat("Shorter".into()));
        let [Effect::Chat { request, .. }] = effects.as_slice() else { panic!("{effects:?}") };
        assert!(request.body.as_deref().unwrap_or_default().contains("Here is the summary."));
        assert_eq!(f.m.chats.len(), 1);
        // the conversation survives a restart
        f.m.dispatch(Command::ChatReplied { chat: chat.clone(), result: Ok(OPENAI_ANSWER.into()) });
        let again = AppModel::new(Store::at(f.m.store.dir().to_path_buf()));
        assert_eq!((again.chats.len(), again.chats[0].messages.len()), (1, 4));
    }

    #[test]
    fn failures_show_under_the_chat_and_try_again_sends_the_same_message() {
        let mut f = fixture();
        connect_openai(&mut f);
        let effects = f.m.dispatch(Command::SendChat("Hello".into()));
        let [Effect::Chat { chat, .. }] = effects.as_slice() else { panic!("{effects:?}") };
        f.m.dispatch(Command::ChatReplied {
            chat: chat.clone(),
            result: Err(r#"status code 401: {"error":{"message":"Incorrect API key"}}"#.into()),
        });
        assert!(f.m.chat_error.as_deref().is_some_and(|e| e.contains("API key")));
        assert_eq!(f.m.chats[0].messages.len(), 1, "your message stays");
        let effects = f.m.dispatch(Command::RetryChat);
        assert!(matches!(effects.as_slice(), [Effect::Chat { .. }]) && f.m.chat_error.is_none());
        f.m.dispatch(Command::ChatReplied { chat: chat.clone(), result: Ok("<html>".into()) });
        assert!(f.m.chat_error.is_some(), "an answer that is not understood is an error too");
        // a model that cannot chat is refused before anything is sent
        f.m.dispatch(Command::ChatReplied { chat: chat.clone(), result: Ok(OPENAI_ANSWER.into()) });
        assert_eq!(f.m.chats[0].messages.len(), 2);
    }

    #[test]
    fn the_chat_window_has_the_three_groups_of_topics() {
        use crate::chat::{CHIPS, Group};
        let count = |g: Group| CHIPS.iter().filter(|c| c.group == g).count();
        assert_eq!((count(Group::Text), count(Group::Spreadsheet), count(Group::Slides)), (10, 9, 10));
        let names: Vec<&str> = CHIPS.iter().map(|c| c.label).collect();
        for n in [
            "Summarize document",
            "Suggest title/subtitle",
            "Highlight key points",
            "Generate pivot table",
            "Fill missing values",
            "Create storytelling flow",
        ] {
            assert!(names.contains(&n), "{n}");
        }
        // every prompt is filled in and each name is unique
        assert!(CHIPS.iter().all(|c| c.prompt.len() > 40));
        assert_eq!(names.iter().collect::<std::collections::HashSet<_>>().len(), names.len());
        // the group follows the document unless you pick one
        let mut f = fixture();
        assert_eq!(f.m.chat_group(), Group::Text);
        f.m.dispatch(Command::NewDocument(Kind::Spreadsheet));
        assert_eq!(f.m.chat_group(), Group::Spreadsheet);
        // a spreadsheet keeps its own topics: the picked group is for plain Markdown files only
        f.m.dispatch(Command::SetChatGroup(Group::Slides));
        assert_eq!(f.m.chat_group(), Group::Spreadsheet);
        assert_eq!(f.m.chat_group_locked(), Some(Group::Spreadsheet));
        f.m.dispatch(Command::NewDocument(Kind::Presentation));
        assert_eq!(f.m.chat_group(), Group::Slides);
        f.m.dispatch(Command::NewDocument(Kind::Document));
        assert_eq!(f.m.chat_group(), Group::Text);
        assert_eq!(Group::of_document("---\ntitle: x\ntype: spreadsheet\n---\n# S"), Group::Spreadsheet);
        assert_eq!(Group::of_document("# Plain"), Group::Text);
    }

    #[test]
    fn chips_and_tools_need_a_document_and_history_can_be_managed() {
        let mut f = fixture();
        connect_openai(&mut f);
        // "Summarize document" without a document says so and sends nothing
        assert!(f.m.dispatch(Command::ChatChip(0)).is_empty());
        assert!(f.m.notice.as_ref().is_some_and(|n| n.text.contains("document")) && f.m.chats.is_empty());
        // with a document open it is sent, and shows under its name
        f.m.dispatch(Command::NewDocument(Kind::Document));
        assert!(matches!(f.m.dispatch(Command::ChatChip(0)).as_slice(), [Effect::Chat { .. }]));
        let first = f.m.chats[0].id.clone();
        assert_eq!(f.m.chats[0].messages[0].shown.as_deref(), Some("Summarize document"));
        f.m.dispatch(Command::ChatReplied { chat: first.clone(), result: Ok(OPENAI_ANSWER.into()) });
        // a tool on an open document; comparing needs two
        f.m.dispatch(Command::NewChat);
        assert!(matches!(f.m.dispatch(Command::RunChatTool("Check Before Publishing".into())).as_slice(), [Effect::Chat { .. }]));
        assert_eq!(f.m.chats.len(), 2);
        let second = f.m.chat_current.clone().unwrap_or_default();
        f.m.dispatch(Command::ChatReplied { chat: second.clone(), result: Ok(OPENAI_ANSWER.into()) });
        f.m.dispatch(Command::NewChat);
        assert!(f.m.dispatch(Command::RunChatTool("Compare Documents".into())).is_empty());
        assert!(f.m.dispatch(Command::RunChatTool("Convert to Book".into())).is_empty());
        // history: open an old chat, delete one, delete all
        f.m.dispatch(Command::OpenChat(first.clone()));
        assert_eq!(f.m.chat_current.as_deref(), Some(first.as_str()));
        f.m.dispatch(Command::DeleteChat(first.clone()));
        assert!(f.m.chat_current.is_none() && f.m.chats.len() == 1);
        f.m.dispatch(Command::ClearChats);
        assert!(f.m.chats.is_empty());
        let again = AppModel::new(Store::at(f.m.store.dir().to_path_buf()));
        assert!(again.chats.is_empty());
    }

    #[test]
    fn attached_files_are_sent_as_text_and_binary_files_are_reported() {
        let mut f = fixture();
        connect_openai(&mut f);
        let dir = f.m.settings.documents_dir.clone();
        let (text, bin) = (dir.join("notes.md"), dir.join("pic.png"));
        std::fs::write(&text, "Secret plan: tea.").unwrap();
        std::fs::write(&bin, [0xff_u8, 0xfe, 0x00, 0x80]).unwrap();
        f.m.dispatch(Command::AttachToChat(text.clone()));
        f.m.dispatch(Command::AttachToChat(bin.clone()));
        let effects = f.m.dispatch(Command::SendChat("Read them".into()));
        let [Effect::Chat { request, .. }] = effects.as_slice() else { panic!("{effects:?}") };
        let body = request.body.as_deref().unwrap_or_default();
        assert!(body.contains("Secret plan: tea.") && body.contains("notes.md") && !body.contains("pic.png"));
        assert!(f.m.notice.as_ref().is_some_and(|n| n.text.contains("pic.png")));
        // the chat asks for a file with a dialog that starts in your documents
        assert_eq!(f.m.dispatch(Command::ChooseChatFile), vec![Effect::ChooseChatFile { start: dir }]);
        // the current document can be switched off
        f.m.dispatch(Command::ToggleChatDocument);
        assert!(!f.m.chat_use_document);
    }

    #[test]
    fn help_opens_at_a_topic_and_closes_the_ai_panel_like_settings() {
        let mut f = fixture();
        f.m.dispatch(Command::OpenHelp(HelpTopic::AiModels));
        assert_eq!((f.m.page, f.m.help), (Page::Help, HelpTopic::AiModels));
        assert!(!f.m.ai_panel_visible());
        f.m.dispatch(Command::ShowPage(Page::Home));
        assert!(f.m.ai_panel_visible());
        assert_eq!(HelpTopic::ALL.len(), 14);
        assert_eq!((HelpTopic::Glyphra.depth(), HelpTopic::Settings.depth(), HelpTopic::Region.depth()), (0, 1, 2));
        assert_eq!(crate::menu::command_for_menu_id("help.manual"), Some(Command::OpenHelp(HelpTopic::Glyphra)));
    }
}
