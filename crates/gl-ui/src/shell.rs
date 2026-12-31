//! The root component: title bar with tabs, the left menu bar, the page in front, the AI panel
//! on the right and the notice bar.

use crate::icons::{Icon, Logo};
use crate::{ai_panel, ai_tools, collaboration, editor, help, home, open, settings, templates, windows};
use dioxus::core::spawn_forever;
use dioxus::prelude::*;
use gl_core::{AppModel, Command, Effect, HelpTopic, NoticeKind, Page, SettingsSection, command_for_menu_id, t};
use gl_store::Store;
use std::time::Duration;

/// Run a command and carry out what only the platform can do.
pub fn run(mut model: Signal<AppModel>, cmd: Command) {
    if matches!(
        cmd,
        Command::SendChat(_) | Command::RetryChat | Command::ChatChip(_) | Command::RunChatTool(_) | Command::ToggleChatDocument
    ) {
        sync_live_text(&mut model);
    }
    // a window of one document has no pages: Glyphra's window shows them
    if model.read().bare && matches!(cmd, Command::ShowPage(_) | Command::OpenSettings(_) | Command::OpenHelp(_)) {
        windows::show_in_glyphra_window(cmd);
        return;
    }
    // a file that another window has open is not opened a second time: that window comes forward
    if let Command::OpenPath(p) = &cmd
        && !model.read().tabs.iter().any(|t| t.path == *p)
        && windows::show_elsewhere(p)
    {
        return;
    }
    let effects = model.write().dispatch(cmd);
    for e in effects {
        exec(model, e);
    }
}

/// The chat reads the document as it is in the editor, unsaved edits included.
fn sync_live_text(model: &mut Signal<AppModel>) {
    let Some((id, path)) = ({
        let m = model.read();
        m.active_tab.and_then(|i| m.tabs.get(i)).map(|t| (t.id, t.path.clone()))
    }) else {
        return;
    };
    if let Some(text) = editor::live_text(id, &path) {
        let mut m = model.write();
        if let Some(t) = m.tabs.iter_mut().find(|t| t.id == id) {
            t.content = text;
        }
    }
}

fn exec(mut model: Signal<AppModel>, effect: Effect) {
    match effect {
        Effect::Quit => {
            // only this window: the others keep their editors
            let ids: Vec<u64> = model.read().tabs.iter().map(|t| t.id).collect();
            editor::release(&ids);
            let ctx = dioxus::desktop::window();
            ctx.set_close_behavior(dioxus::desktop::WindowCloseBehaviour::WindowCloses);
            ctx.close()
        }
        Effect::OpenWindow(path) => open_window(model, path),
        Effect::OpenWindowWith(cmd) => open_window_with(model, cmd),
        Effect::RequestCloseTab(id) => editor::request_close(model, id),
        Effect::EditorCommand { id, command } => editor::run_command(id, command),
        Effect::FetchModels { provider, request } => {
            // not tied to the component that asked: forms are rebuilt while the answer is on its way
            spawn_forever(async move {
                let result =
                    tokio::task::spawn_blocking(move || fetch_text(&request, MODELS_TIMEOUT)).await.unwrap_or_else(|e| Err(e.to_string()));
                run(model, Command::ModelsFetched { provider, result });
            });
        }
        Effect::Reveal(path) => {
            if let Err(e) = reveal(&path) {
                model.write().notify(
                    gl_core::NoticeKind::Error,
                    gl_core::tr("Could not open the file manager: {error}", &[("error", &e.to_string())]),
                );
            }
        }
        Effect::Chat { chat, request } => {
            spawn_forever(async move {
                let result =
                    tokio::task::spawn_blocking(move || fetch_text(&request, CHAT_TIMEOUT)).await.unwrap_or_else(|e| Err(e.to_string()));
                run(model, Command::ChatReplied { chat, result });
            });
        }
        Effect::ChooseChatFile { start } => {
            spawn_forever(async move {
                let dialog = crate::shell::file_dialog().set_directory(&start).add_filter(t("Text files"), &gl_core::OPENABLE);
                if let Some(files) = dialog.pick_files().await {
                    for f in files {
                        run(model, Command::AttachToChat(f.path().to_path_buf()));
                    }
                }
            });
        }
        Effect::OpenFileDialog { start } => {
            spawn(async move {
                let dialog =
                    crate::shell::file_dialog().set_directory(&start).add_filter(t("Markdown and Glyphra files"), &gl_core::OPENABLE);
                if let Some(files) = dialog.pick_files().await {
                    for f in files {
                        run(model, Command::OpenPath(f.path().to_path_buf()));
                    }
                }
            });
        }
    }
}

/// Show a file in the system's file manager (selected where the system can do that).
fn reveal(path: &std::path::Path) -> std::io::Result<()> {
    use std::process::Command;
    let mut cmd = if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        if path.is_dir() {
            c.arg(path)
        } else {
            c.arg("-R").arg(path)
        };
        c
    } else if cfg!(target_os = "windows") {
        let mut c = Command::new("explorer");
        if path.is_dir() {
            c.arg(path)
        } else {
            c.arg(format!("/select,{}", path.display()))
        };
        c
    } else {
        // no standard way to select a file: open its folder
        let mut c = Command::new("xdg-open");
        c.arg(if path.is_dir() { path } else { path.parent().unwrap_or(path) });
        c
    };
    cmd.spawn().map(|_| ())
}

/// The most that is read from a provider's answer.
const MAX_ANSWER: u64 = 2 * 1024 * 1024;
const MODELS_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(20);
/// A model may take a while to write a long answer.
const CHAT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(180);
/// The most kept of an error answer, to explain it.
const MAX_ERROR: u64 = 2000;

/// Send a request to a provider: a GET, or a POST with its JSON body. Never redirected (a
/// redirect could carry the API key to another server); at most `MAX_ANSWER` bytes are read.
fn fetch_text(request: &gl_core::models_api::Request, timeout: std::time::Duration) -> Result<String, String> {
    use std::io::Read;
    let agent = ureq::AgentBuilder::new().timeout(timeout).redirects(0).build();
    let mut call = if request.body.is_some() { agent.post(&request.url) } else { agent.get(&request.url) };
    for (name, value) in &request.headers {
        call = call.set(name, value);
    }
    // the address (which may hold the key as a query) is not part of the error
    let sent = match &request.body {
        Some(body) => call.send_string(body),
        None => call.call(),
    };
    let resp = sent.map_err(|e| match e {
        ureq::Error::Status(code, resp) => {
            // the provider's own explanation, if it gave one
            let mut detail = String::new();
            let _ = resp.into_reader().take(MAX_ERROR).read_to_string(&mut detail);
            format!("status code {code}: {detail}")
        }
        ureq::Error::Transport(t) => t.kind().to_string(),
    })?;
    let mut text = String::new();
    resp.into_reader().take(MAX_ANSWER + 1).read_to_string(&mut text).map_err(|e| e.to_string())?;
    if text.len() as u64 > MAX_ANSWER {
        return Err("The answer is too large.".into());
    }
    Ok(text)
}

/// How a new window is made (the binary knows the title, size and native menu).
static SYSTEM_OPENED: std::sync::Mutex<Vec<std::path::PathBuf>> = std::sync::Mutex::new(Vec::new());

/// Files the system asks the program to open (macOS: double-click or Open with in Finder).
pub fn system_opened(files: Vec<std::path::PathBuf>) {
    if let Ok(mut q) = SYSTEM_OPENED.lock() {
        q.extend(files);
    }
}

static WINDOW_CONFIG: std::sync::OnceLock<fn() -> dioxus::desktop::Config> = std::sync::OnceLock::new();

/// Tells how to make the window for a file that opens in a new window.
pub fn set_window_config(make: fn() -> dioxus::desktop::Config) {
    let _ = WINDOW_CONFIG.set(make);
}

/// Opens this file in a window of its own: a second Glyphra with the file as its one tab.
pub(crate) fn open_window(model: Signal<AppModel>, path: std::path::PathBuf) {
    let Some(make) = WINDOW_CONFIG.get() else {
        run(model, Command::OpenPathHere(path));
        return;
    };
    let dom = VirtualDom::new_with_props(Root, RootProps { open: Some(path), create: None, bare: true, go: None });
    // the window appears on its own; there is nothing to wait for
    drop(dioxus::desktop::window().new_window(dom, make()));
}

/// What the print window shows until the document's page is there.
#[component]
fn PrintHost() -> Element {
    rsx! {
        div { style: "padding:24px;font:14px sans-serif;color:#666", {t("Preparing the print dialog…")} }
    }
}

/// Prints a page of an editor with the system's print dialog: the page opens in a window of its
/// own (the dialog prints the whole web view, so nothing else may be in it) and the window goes
/// away when the dialog is done (on macOS and Windows a while later).
pub(crate) async fn print_url(url: &str, title: &str) -> Result<(), String> {
    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    };
    let make = WINDOW_CONFIG.get().ok_or_else(|| t("Printing is not available here. Export a PDF or HTML file instead."))?;
    let parent = dioxus::desktop::window();
    let ctx = parent.new_window(VirtualDom::new(PrintHost), print_window_config(make(), &parent, title)).resolve().await;
    // the page is made ready out of sight: only the print dialog is to be seen
    ctx.set_visible(false);
    ctx.set_title(title);
    if !cfg!(target_os = "macos") {
        ctx.set_inner_size(dioxus::desktop::LogicalSize::new(900.0, 760.0));
    }
    ctx.webview.load_url(url).map_err(|e| e.to_string())?;
    // the page says when its fonts, pictures and styles are in
    let ready = Arc::new(AtomicBool::new(false));
    for _ in 0..240 {
        tokio::time::sleep(Duration::from_millis(250)).await;
        let flag = ready.clone();
        let _ = ctx.webview.evaluate_script_with_callback("window.__printReady === true", move |r| {
            if r.trim() == "true" {
                flag.store(true, Ordering::SeqCst);
            }
        });
        tokio::time::sleep(Duration::from_millis(100)).await;
        if ready.load(Ordering::SeqCst) {
            break;
        }
    }
    if !ready.load(Ordering::SeqCst) {
        ctx.close();
        return Err(t("The page could not be prepared for printing."));
    }
    #[cfg(target_os = "macos")]
    {
        // the dialog of macOS is a sheet of a window: this one is a dot, a child of the document's
        // window at its top centre, so the dialog hangs there, comes to the front with that
        // document and goes behind it with the other windows and programs
        use dioxus::desktop::tao::dpi::PhysicalPosition;
        if let (Ok(p), size) = (parent.inner_position(), parent.inner_size()) {
            ctx.set_outer_position(PhysicalPosition::new(p.x + (size.width / 2) as i32, p.y));
        }
        ctx.set_visible(true);
    }
    ctx.set_focus();
    let shown = ctx.webview.print();
    // Linux holds here until the dialog is closed. On macOS the dialog is a sheet of this window and
    // Windows shows it next to the window, and both return at once: closing the window now would
    // take the dialog away, so the window stays (and can be closed by hand) for a while
    if cfg!(any(windows, target_os = "macos")) {
        tokio::time::sleep(Duration::from_secs(600)).await;
    }
    ctx.close();
    shown.map_err(|e| e.to_string())
}

/// The window that holds a page for printing. On macOS it is a one-pixel child of the window of the
/// document (its dialog is a sheet of it); elsewhere an ordinary window that stays hidden.
#[cfg(target_os = "macos")]
fn print_window_config(config: dioxus::desktop::Config, parent: &dioxus::desktop::DesktopContext, title: &str) -> dioxus::desktop::Config {
    use dioxus::desktop::tao::platform::macos::{WindowBuilderExtMacOS, WindowExtMacOS};
    let builder = dioxus::desktop::WindowBuilder::new()
        .with_title(title)
        .with_visible(false)
        .with_decorations(false)
        .with_resizable(false)
        .with_inner_size(dioxus::desktop::LogicalSize::new(1.0, 1.0))
        .with_parent_window(parent.ns_window());
    config.with_window(builder)
}

#[cfg(not(target_os = "macos"))]
fn print_window_config(
    config: dioxus::desktop::Config,
    _parent: &dioxus::desktop::DesktopContext,
    _title: &str,
) -> dioxus::desktop::Config {
    config
}

/// A file dialog that belongs to the window it was asked in: that window cannot be used until the dialog
/// is closed (on macOS the dialog hangs from the window as a sheet), and it comes back to the front with
/// that window. Other windows stay usable.
pub(crate) fn file_dialog() -> rfd::AsyncFileDialog {
    let d = rfd::AsyncFileDialog::new();
    let ctx = dioxus::desktop::window();
    d.set_parent(&ctx.window)
}

/// A new Glyphra window (Home, Settings …), for when the first one was closed.
pub(crate) fn open_glyphra_window(cmd: Command) {
    let Some(make) = WINDOW_CONFIG.get() else { return };
    let dom = VirtualDom::new_with_props(Root, RootProps { open: None, create: None, bare: false, go: Some(cmd) });
    drop(dioxus::desktop::window().new_window(dom, make()));
}

/// A window of its own for a new document or a template.
pub(crate) fn open_window_with(model: Signal<AppModel>, cmd: Command) {
    let Some(make) = WINDOW_CONFIG.get() else {
        run(model, Command::CreateHere(Box::new(cmd)));
        return;
    };
    let dom = VirtualDom::new_with_props(Root, RootProps { open: None, create: Some(cmd), bare: true, go: None });
    drop(dioxus::desktop::window().new_window(dom, make()));
}

/// The whole window. `open` is the file a new window was made for, `create` the new document.
#[component]
pub fn Root(
    #[props(default)] open: Option<std::path::PathBuf>,
    #[props(default)] create: Option<Command>,
    /// A window for one document: no Glyphra tab, no tab strip, no menu.
    #[props(default)]
    bare: bool,
    /// What a new Glyphra window shows first (a page).
    #[props(default)]
    go: Option<Command>,
) -> Element {
    let model = use_context_provider(|| {
        let store = Store::platform();
        editor::init(store.dir());
        let mut m = AppModel::new(store);
        m.bare = bare;
        if let Some(g) = go.clone() {
            m.dispatch(g);
        }
        if let Some(p) = open.clone() {
            m.dispatch(Command::OpenPathHere(p));
        }
        if let Some(c) = create.clone() {
            m.dispatch(Command::CreateHere(Box::new(c)));
        }
        Signal::new(m)
    });

    use_hook(|| windows::register(model));
    // files the system handed to the program (double-click, "Open with"): the first window opens
    // them the way the setting Open file says, each in its own tab or window
    let primary = use_hook(move || {
        static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let first = open.is_none() && create.is_none() && !STARTED.swap(true, std::sync::atomic::Ordering::Relaxed);
        if first {
            for a in std::env::args_os().skip(1).filter(|a| !a.to_string_lossy().starts_with("--")) {
                let p = std::path::PathBuf::from(a);
                if p.is_file() {
                    run(model, Command::OpenPath(p));
                }
            }
        }
        first
    });
    // macOS hands the files of a double-click in Finder (or "Open with") over as an event, also
    // before this window exists and while the program runs already: `system_opened` collects
    // them and the first window opens them
    if primary {
        use_hook(move || {
            spawn(async move {
                loop {
                    let files: Vec<std::path::PathBuf> = SYSTEM_OPENED.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
                    for p in files.into_iter().filter(|p| p.is_file()) {
                        run(model, Command::OpenPath(p));
                    }
                    tokio::time::sleep(Duration::from_millis(250)).await;
                }
            });
        });
    }
    let me = dioxus::desktop::window().id();
    use_drop(move || windows::unregister(me));

    // Native menu items arrive here as ids. Every window hears them; the one in front acts.
    dioxus::desktop::use_muda_event_handler(move |event| {
        // a minimized window has no focus, and it is the one that Restore is for
        if event.id.0 == "window.restore" || event.id.0 == "window.return" {
            windows::restore();
            return;
        }
        if !dioxus::desktop::window().is_focused() {
            return;
        }
        if let Some(n) = event.id.0.strip_prefix("window.show.").and_then(|n| n.parse::<usize>().ok()) {
            windows::show_nth(n);
        } else if event.id.0.starts_with("window.") {
            spawn(windows::arrange(event.id.0.clone()));
        } else if let Some(n) = event.id.0.strip_prefix("recent.").and_then(|n| n.parse::<usize>().ok()) {
            let path = model.read().recent_file_path(n);
            if let Some(p) = path {
                run(model, Command::OpenPath(p));
            }
        } else if let Some(cmd) = command_for_menu_id(&event.id.0) {
            run(model, cmd);
        }
    });

    // the theme is one setting for all windows: a change made in another window shows here too
    use_hook(move || {
        let mut model = model;
        spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(1000)).await;
                let seen = model.peek().look_saved_elsewhere();
                if let Some(look) = seen {
                    model.write().take_look(look);
                }
            }
        });
    });

    // the menu follows the document in front of the window that has the focus
    use_hook(move || {
        spawn(async move {
            let mut last: Option<gl_core::menu::MenuState> = None;
            let mut last_rows: Option<Vec<gl_core::menu::WindowRow>> = None;
            loop {
                tokio::time::sleep(Duration::from_millis(300)).await;
                windows::note_minimized();
                if !dioxus::desktop::window().is_focused() {
                    last = None;
                    last_rows = None;
                    continue;
                }
                let state = model.read().menu_state();
                if last.as_ref() != Some(&state) {
                    gl_core::menu::sync(&state);
                    last = Some(state);
                }
                let rows = windows::window_rows();
                if last_rows.as_ref() != Some(&rows) {
                    gl_core::menu::sync_windows(&rows);
                    last_rows = Some(rows);
                }
            }
        });
    });

    let m = model.read();
    let (theme, light_theme, dark_theme) = m.settings.theme_attrs();
    let class = if cfg!(target_os = "macos") { "app mac" } else { "app" };
    let panel = m.ai_panel_visible();
    let in_doc = m.active_tab.is_some();
    // the menu on the left belongs to the Glyphra tab: a document in front hides it
    let show_rail = !in_doc && !bare;
    let page = m.page;
    drop(m);

    rsx! {
        style { dangerous_inner_html: crate::CSS }
        div { class: "{class}", "data-theme": "{theme}", "data-light": "{light_theme}", "data-dark": "{dark_theme}",
            TitleBar {}
            div { class: "body",
                if show_rail {
                    Rail {}
                }
                main { class: "content",
                    editor::Editors {}
                    if !in_doc {
                        match page {
                            Page::Home => rsx! { home::HomePage {} },
                            Page::Open => rsx! { open::OpenPage {} },
                            Page::Templates => rsx! { templates::TemplatesPage {} },
                            Page::Collaboration => rsx! { collaboration::CollaborationPage {} },
                            Page::AiTools => rsx! { ai_tools::AiToolsPage {} },
                            Page::Settings => rsx! { settings::SettingsPage {} },
                            Page::Help => rsx! { help::HelpPage {} },
                        }
                    }
                }
                if panel && !in_doc {  // in a document the chat is a pane of the page (see editor.rs)
                    ai_panel::AiPanel {}
                }
            }
            NoticeBar {}
        }
    }
}

/// A double click on the strip above the page maximizes the window, or restores it when it is maximized
/// (the strip replaces the native title bar on macOS, which does this itself elsewhere).
fn toggle_maximized() {
    if cfg!(target_os = "macos") {
        let window = dioxus::desktop::window();
        window.set_maximized(!window.is_maximized());
    }
}

/// The strip above the page: the Home tab, then one tab per open document. On macOS the
/// window has no native title bar, so the traffic lights sit at the left of this strip and an
/// empty part of it moves the window.
#[component]
fn TitleBar() -> Element {
    let model = use_context::<Signal<AppModel>>();
    let m = model.read();
    let tabs: Vec<(usize, String, bool)> = m.tabs.iter().enumerate().map(|(i, t)| (i, t.title.clone(), t.dirty)).collect();
    let active = m.active_tab;
    let bare = m.bare;
    drop(m);
    if bare {
        // a window of one document: its name, no tabs
        let name = tabs.first().map(|t| (t.1.clone(), t.2)).unwrap_or_default();
        return rsx! {
            div {
                class: "titlebar bare",
                onmousedown: move |_| {
                    if cfg!(target_os = "macos") {
                        dioxus::desktop::window().drag();
                    }
                },
                ondoubleclick: move |_| toggle_maximized(),
                div { class: "traffic-space" }
                span { class: "bare-title", title: "{name.0}",
                    if name.1 {
                        span { class: "tab-dirty", "● " }
                    }
                    "{name.0}"
                }
            }
        };
    }
    rsx! {
        div {
            class: "titlebar",
            onmousedown: move |_| {
                if cfg!(target_os = "macos") {
                    dioxus::desktop::window().drag();
                }
            },
            ondoubleclick: move |_| toggle_maximized(),
            div { class: "traffic-space" }
            button {
                class: if active.is_none() { "tab home active" } else { "tab home" },
                onmousedown: move |e| e.stop_propagation(),
                ondoubleclick: move |e| e.stop_propagation(),
                onclick: move |_| run(model, Command::ShowGlyphra),
                Logo { class: "tab-logo" }
                span { "GLYPHRA" }
            }
            for (i , title , dirty) in tabs {
                div { key: "{i}", class: if active == Some(i) { "tab doc active" } else { "tab doc" }, onmousedown: move |e| e.stop_propagation(), ondoubleclick: move |e| e.stop_propagation(),
                    button { class: "tab-title", title: "{title}", onclick: move |_| run(model, Command::ActivateTab(i)),
                        if dirty {
                            span { class: "tab-dirty", "● " }
                        }
                        "{title}"
                    }
                    button { class: "tab-close", title: t("Close"), onclick: move |_| run(model, Command::AskCloseTab(i)), Icon { name: "x", size: 12 } }
                }
            }
        }
    }
}

/// The left menu bar: AI Chat, then Home, Open, Templates, Collaboration, AI Tools, and
/// Settings at the bottom.
#[component]
fn Rail() -> Element {
    let model = use_context::<Signal<AppModel>>();
    let m = model.read();
    let page = if m.active_tab.is_some() { None } else { Some(m.page) };
    let panel = m.ai_panel_visible();
    let ai_on = m.settings.ai_enabled;
    drop(m);
    let on = move |p: Page| {
        if page == Some(p) { "rail-btn active" } else { "rail-btn" }
    };
    rsx! {
        nav { class: "rail",
            button {
                class: if panel { "rail-btn active" } else if ai_on { "rail-btn" } else { "rail-btn off" },
                title: t("Show or hide the AI panel"),
                onclick: move |_| {
                    if ai_on {
                        run(model, Command::ToggleAiPanel);
                    } else {
                        let mut m = model;
                        m.write().notify(NoticeKind::Info, t("AI features are off. Turn them on in Settings › General (applies after a restart)."));
                    }
                },
                Icon { name: "chat", size: 26 }
                span { {t("AI Chat")} }
            }
            div { class: "rail-sep" }
            button { class: on(Page::Home), onclick: move |_| run(model, Command::ShowPage(Page::Home)),
                Icon { name: "home", size: 26 }
                span { {t("Home")} }
            }
            button { class: on(Page::Templates), onclick: move |_| run(model, Command::ShowPage(Page::Templates)),
                Icon { name: "templates", size: 26 }
                span { {t("New")} }
            }
            button { class: on(Page::Open), onclick: move |_| run(model, Command::ShowPage(Page::Open)),
                Icon { name: "folder-open", size: 26 }
                span { {t("Open")} }
            }
            button { class: on(Page::Collaboration), onclick: move |_| run(model, Command::ShowPage(Page::Collaboration)),
                Icon { name: "collaboration", size: 26 }
                span { {t("Collaboration")} }
            }
            button { class: on(Page::AiTools), onclick: move |_| run(model, Command::ShowPage(Page::AiTools)),
                Icon { name: "sparkles", size: 26 }
                span { {t("AI Tools")} }
            }
            div { class: "rail-grow" }
            button { class: on(Page::Help), onclick: move |_| run(model, Command::OpenHelp(HelpTopic::Glyphra)),
                Icon { name: "help", size: 26 }
                span { {t("Help")} }
            }
            button { class: on(Page::Settings), onclick: move |_| run(model, Command::OpenSettings(SettingsSection::General)),
                Icon { name: "settings", size: 26 }
                span { {t("Settings")} }
            }
        }
    }
}

/// Errors and information, at the top of the window. Gone after a few seconds, or on click.
#[component]
fn NoticeBar() -> Element {
    let mut model = use_context::<Signal<AppModel>>();
    // a memo, so the timer starts only when the notice itself changes
    let notice_memo = use_memo(move || model.read().notice.clone());
    let notice = notice_memo();
    use_effect(move || {
        if let Some(n) = notice_memo() {
            spawn(async move {
                tokio::time::sleep(Duration::from_secs(8)).await;
                // only dismiss the notice that was on screen when the timer started
                if model.peek().notice.as_ref() == Some(&n) {
                    model.write().dismiss_notice();
                }
            });
        }
    });
    let Some(n) = notice else { return rsx! {} };
    let class = if n.kind == NoticeKind::Error { "notice error" } else { "notice" };
    rsx! {
        div { class: "{class}", role: "alert",
            span { class: "msg selectable", "{n.text}" }
            button { class: "icon-btn", title: t("Dismiss"), onclick: move |_| model.write().dismiss_notice(), Icon { name: "x", size: 14 } }
        }
    }
}
