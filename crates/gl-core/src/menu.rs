//! The native menu bar as data. The app turns it into a real menu; the tests here prove that
//! every item is a command, ids are unique and shortcuts are not used twice.

use crate::i18n::tx;
use crate::model::{Command, HelpTopic, Page, SettingsSection};
use gl_templates::Kind;

/// Items the operating system implements itself (edit commands must stay native on macOS).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Native {
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Minimize,
    Zoom,
    Fullscreen,
    BringAllToFront,
    Hide,
    HideOthers,
    ShowAll,
    Services,
    About,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Entry {
    Item {
        id: &'static str,
        label: &'static str,
        accel: Option<&'static str>,
        command: Command,
    },
    Native(Native),
    /// The submenu Open Recent (its items follow the recent files: ids `recent.0`, `recent.1`, …).
    OpenRecent,
    /// An item the window itself carries out (Window › Fill …): it has no command of the model.
    Action {
        id: &'static str,
        label: &'static str,
    },
    /// A line of text in a menu that cannot be chosen (Halves, Quarters, Arrange).
    Header(&'static str),
    /// A submenu.
    Sub {
        label: &'static str,
        entries: Vec<Entry>,
    },
    /// The open windows (ids `window.show.0`, `window.show.1`, …): they follow the windows of the program.
    Windows,
    Separator,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Menu {
    pub label: &'static str,
    pub entries: Vec<Entry>,
}

fn item(id: &'static str, label: &'static str, accel: Option<&'static str>, command: Command) -> Entry {
    Entry::Item { id, label, accel, command }
}

/// How many recent files the menu shows.
pub const RECENT_IN_MENU: usize = 10;

/// What decides which items of the menu can be used, and what the Open Recent submenu shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MenuState {
    /// A document is in front.
    pub document: bool,
    /// ... and it has changes that are not saved.
    pub changed: bool,
    /// The recent files: the name and whether the file still exists.
    pub recent: Vec<(String, bool)>,
}

impl MenuState {
    /// Whether the item with this id can be used now.
    pub fn enabled(&self, id: &str) -> bool {
        match id {
            "file.save" => self.document && self.changed,
            "file.saveAs" | "file.export" | "file.print" | "file.info" => self.document,
            _ => true,
        }
    }
}

type Sync = fn(&MenuState);
static SYNC: std::sync::OnceLock<Sync> = std::sync::OnceLock::new();

/// The app says how the native menu is brought up to date.
pub fn set_sync(f: Sync) {
    let _ = SYNC.set(f);
}

/// Brings the native menu up to date with this state (nothing happens without a native menu).
pub fn sync(state: &MenuState) {
    if let Some(f) = SYNC.get() {
        f(state);
    }
}

/// The menu bar. On macOS the first menu is the application menu (About, Settings…, Quit);
/// elsewhere Settings and Quit live in File.
pub fn menu_bar(mac: bool) -> Vec<Menu> {
    let settings = item("app.settings", tx("Settings…"), Some("CmdOrCtrl+,"), Command::OpenSettings(SettingsSection::General));
    let quit = item("app.quit", if mac { tx("Quit Glyphra") } else { tx("Quit") }, Some("CmdOrCtrl+Q"), Command::Quit);
    let mut bar = Vec::new();
    if mac {
        bar.push(Menu {
            label: "Glyphra",
            entries: vec![
                Entry::Native(Native::About),
                Entry::Separator,
                settings.clone(),
                Entry::Separator,
                Entry::Native(Native::Services),
                Entry::Separator,
                Entry::Native(Native::Hide),
                Entry::Native(Native::HideOthers),
                Entry::Native(Native::ShowAll),
                Entry::Separator,
                quit.clone(),
            ],
        });
    }
    let mut file = vec![
        item("file.new.document", tx("New Document"), Some("CmdOrCtrl+N"), Command::NewDocument(Kind::Document)),
        item("file.new.spreadsheet", tx("New Spreadsheet"), None, Command::NewDocument(Kind::Spreadsheet)),
        item("file.new.presentation", tx("New Presentation"), None, Command::NewDocument(Kind::Presentation)),
        item("file.templates", tx("New from Template…"), None, Command::ShowPage(Page::Templates)),
        Entry::Separator,
        item("file.open", tx("Open…"), Some("CmdOrCtrl+O"), Command::MenuOpen),
        Entry::OpenRecent,
        Entry::Separator,
        // the keys of these live in the editor itself (it also hears them)
        item("file.save", tx("Save"), None, Command::EditorCommand("file.save")),
        item("file.saveAs", tx("Save As…"), None, Command::EditorCommand("file.saveAs")),
        Entry::Separator,
        item("file.export", tx("Export…"), None, Command::EditorCommand("file.export")),
        item("file.print", tx("Print…"), None, Command::EditorCommand("file.printPage")),
        Entry::Separator,
        item("file.info", tx("Document Properties…"), None, Command::EditorCommand("file.info")),
        Entry::Separator,
        item("file.close", tx("Close Tab"), Some("CmdOrCtrl+W"), Command::CloseActiveTab),
    ];
    if !mac {
        file.extend([Entry::Separator, settings, Entry::Separator, quit]);
    }
    bar.push(Menu { label: tx("File"), entries: file });
    bar.push(Menu {
        label: tx("Edit"),
        entries: vec![
            Entry::Native(Native::Undo),
            Entry::Native(Native::Redo),
            Entry::Separator,
            Entry::Native(Native::Cut),
            Entry::Native(Native::Copy),
            Entry::Native(Native::Paste),
            Entry::Native(Native::SelectAll),
        ],
    });
    // On the Mac the pages live in the left menu bar of the window; the View menu keeps the system's full screen item only
    let view = if mac {
        vec![Entry::Native(Native::Fullscreen)]
    } else {
        vec![
            item("view.home", tx("Home"), Some("CmdOrCtrl+1"), Command::ShowPage(Page::Home)),
            item("view.templates", tx("New"), Some("CmdOrCtrl+2"), Command::ShowPage(Page::Templates)),
            item("view.open", tx("Open"), Some("CmdOrCtrl+3"), Command::ShowPage(Page::Open)),
            item("view.collaboration", tx("Collaboration"), Some("CmdOrCtrl+4"), Command::ShowPage(Page::Collaboration)),
            item("view.ai-tools", tx("AI Tools"), Some("CmdOrCtrl+5"), Command::ShowPage(Page::AiTools)),
            Entry::Separator,
            item("view.ai-chat", tx("AI Chat"), Some("CmdOrCtrl+Alt+A"), Command::ToggleAiPanel),
            Entry::Separator,
            Entry::Native(Native::Fullscreen),
        ]
    };
    bar.push(Menu { label: tx("View"), entries: view });
    bar.push(Menu {
        label: tx("Window"),
        entries: if mac {
            mac_window_menu()
        } else {
            vec![Entry::Native(Native::Minimize), Entry::Native(Native::Zoom), Entry::Separator, Entry::Native(Native::BringAllToFront)]
        },
    });
    bar.push(Menu {
        label: tx("Help"),
        entries: vec![item("help.manual", tx("User Guide"), Some("F1"), Command::OpenHelp(HelpTopic::Glyphra))],
    });
    bar
}

fn action(id: &'static str, label: &'static str) -> Entry {
    Entry::Action { id, label }
}

/// The Window menu of the Mac: the window arranged on the screen, and the open windows.
fn mac_window_menu() -> Vec<Entry> {
    vec![
        Entry::Native(Native::Minimize),
        action("window.restore", tx("Return to Previous Size")),
        action("window.fill", tx("Fill")),
        action("window.center", tx("Center")),
        Entry::Separator,
        Entry::Sub {
            label: tx("Move and Resize"),
            entries: vec![
                Entry::Header(tx("Halves")),
                action("window.left", tx("Left")),
                action("window.right", tx("Right")),
                action("window.top", tx("Top")),
                action("window.bottom", tx("Bottom")),
                Entry::Separator,
                Entry::Header(tx("Quarters")),
                action("window.topleft", tx("Top Left")),
                action("window.topright", tx("Top Right")),
                action("window.bottomleft", tx("Bottom Left")),
                action("window.bottomright", tx("Bottom Right")),
                Entry::Separator,
                Entry::Header(tx("Arrange")),
                action("window.arrlr", tx("Left & Right")),
                action("window.arrrl", tx("Right & Left")),
                action("window.arrtb", tx("Top & Bottom")),
                action("window.arrbt", tx("Bottom & Top")),
                action("window.arrq", tx("Quarters")),
                Entry::Separator,
                action("window.return", tx("Return to Previous Size")),
            ],
        },
        Entry::Separator,
        Entry::Windows,
    ]
}

/// One open window in the list of the Window menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowRow {
    pub title: String,
    /// The window in front.
    pub front: bool,
}

type WindowsSync = fn(&[WindowRow]);
static WINDOWS_SYNC: std::sync::OnceLock<WindowsSync> = std::sync::OnceLock::new();

/// The app says how the list of open windows of the native menu is brought up to date.
pub fn set_windows_sync(f: WindowsSync) {
    let _ = WINDOWS_SYNC.set(f);
}

/// Brings the list of open windows in the native menu up to date.
pub fn sync_windows(rows: &[WindowRow]) {
    if let Some(f) = WINDOWS_SYNC.get() {
        f(rows);
    }
}

/// The command behind a menu item id.
pub fn command_for_menu_id(id: &str) -> Option<Command> {
    if id == "file.recent" {
        // the last item of the submenu Open Recent
        return Some(Command::MenuOpenRecent);
    }
    [true, false].iter().flat_map(|mac| menu_bar(*mac)).flat_map(|m| m.entries).find_map(|e| match e {
        Entry::Item { id: i, command, .. } if i == id => Some(command),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn flatten(e: Entry) -> Vec<Entry> {
        match e {
            Entry::Sub { entries, .. } => entries.into_iter().flat_map(flatten).collect(),
            other => vec![other],
        }
    }

    #[test]
    fn the_mac_window_menu_has_the_arrange_items_and_the_list_of_windows() {
        let w = menu_bar(true).into_iter().find(|m| m.label == "Window").unwrap();
        let ids: Vec<_> = w
            .entries
            .iter()
            .cloned()
            .flat_map(flatten)
            .filter_map(|e| if let Entry::Action { id, .. } = e { Some(id) } else { None })
            .collect();
        for id in ["window.restore", "window.fill", "window.center", "window.left", "window.bottomright", "window.arrq", "window.return"] {
            assert!(ids.contains(&id), "{id}");
        }
        assert!(w.entries.contains(&Entry::Windows));
        assert!(!w.entries.contains(&Entry::Native(Native::BringAllToFront)));
    }

    #[test]
    fn ids_and_shortcuts_are_unique_per_platform() {
        for mac in [true, false] {
            let mut ids = HashSet::new();
            let mut keys = HashSet::new();
            for e in menu_bar(mac).into_iter().flat_map(|m| m.entries).flat_map(flatten) {
                if let Entry::Action { id, .. } = e {
                    assert!(ids.insert(id), "duplicate id {id}");
                }
                if let Entry::Item { id, accel, .. } = e {
                    assert!(ids.insert(id), "duplicate id {id}");
                    if let Some(a) = accel {
                        assert!(keys.insert(a), "duplicate shortcut {a}");
                    }
                }
            }
        }
    }

    #[test]
    fn settings_and_quit_exist_on_every_platform() {
        for mac in [true, false] {
            let all: Vec<_> = menu_bar(mac).into_iter().flat_map(|m| m.entries).collect();
            for id in ["app.settings", "app.quit", "file.open", "file.new.document"] {
                assert!(all.iter().any(|e| matches!(e, Entry::Item { id: i, .. } if *i == id)), "{id} missing (mac={mac})");
            }
        }
        assert_eq!(menu_bar(true)[0].label, "Glyphra");
        assert_eq!(menu_bar(false)[0].label, "File");
    }

    #[test]
    fn items_are_active_by_the_document_in_front() {
        let none = MenuState::default();
        let clean = MenuState { document: true, ..Default::default() };
        let changed = MenuState { document: true, changed: true, ..Default::default() };
        assert!(!none.enabled("file.saveAs") && !none.enabled("file.print") && !none.enabled("file.info"));
        assert!(clean.enabled("file.export") && !clean.enabled("file.save"));
        assert!(changed.enabled("file.save") && none.enabled("file.open"));
    }

    #[test]
    fn ids_map_back_to_commands() {
        assert_eq!(command_for_menu_id("view.templates"), Some(Command::ShowPage(Page::Templates)));
        assert_eq!(command_for_menu_id("nope"), None);
    }
}
