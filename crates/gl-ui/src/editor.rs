//! The editor in a tab: one MdCraft engine per open document (a local server inside this
//! program), shown in a frame. The page does not know it is not in its own window: what it asks
//! of the desktop (file dialogs, links, title, closing) arrives here as window messages.

use crate::shell::run;
use dioxus::prelude::*;
use gl_core::{AppModel, Command, Fresh};
use gl_editor::{App, Mode};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

fn engines() -> &'static Mutex<HashMap<u64, Arc<App>>> {
    static M: OnceLock<Mutex<HashMap<u64, Arc<App>>>> = OnceLock::new();
    M.get_or_init(Default::default)
}

/// Tabs whose page has said it is ready (a page that never loaded cannot be asked to close).
fn ready() -> &'static Mutex<HashSet<u64>> {
    static M: OnceLock<Mutex<HashSet<u64>>> = OnceLock::new();
    M.get_or_init(Default::default)
}

/// Where the editor keeps its own settings, recent files and recovery copies.
pub fn init(config_dir: &Path) {
    gl_editor::util::on_shared_templates_changed(gl_core::files::reload_standard_templates);
    gl_editor::util::set_config_dir(config_dir.join("editor"));
    // Insert › Date & time follows the region of the settings (formats and, for the names, the language)
    gl_editor::util::set_date_formatter(|| {
        let f = gl_core::region::current();
        let now = gl_core::region::now();
        let p = |s: &str| gl_core::region::pattern(s, now);
        vec![
            p(&f.long_date),
            p(&f.short_date),
            p(&f.short_datetime),
            p(&f.long_datetime),
            p(&f.short_time),
            p(&f.long_time),
            p("yyyy-MM-dd"),
        ]
    });
    gl_editor::package::clean_old();
    set_template_dirs();
    // templates of older versions (.mdd, .mds) become .mtd and .mtp files of the user
    gl_editor::user_templates::migrate_legacy(&config_dir.join("editor").join("templates"));
}

/// Tells the editors where templates are kept (a folder for each language: it follows the
/// language of the interface).
fn set_template_dirs() {
    let (user, system) = gl_core::files::template_dirs();
    let user = user.unwrap_or_else(|| gl_editor::util::config_dir().join("templates"));
    gl_editor::util::set_template_dirs(user, system);
}

/// Re-reads where templates are kept (after Settings › Default Folders changed).
pub fn refresh_template_dirs() {
    set_template_dirs();
}

/// The address of the editor page that shows one group of Markdown options in Settings (`code`,
/// `fonts`, `editor` or `preview`). The page has an editor engine of its own.
pub fn settings_frame(which: &str) -> Result<String, String> {
    let id = 4_000_000_000
        + match which {
            "code" => 1,
            "fonts" => 2,
            "preview" => 3,
            _ => 4,
        };
    address(id, json!({"options": which}))
}

/// The address of the editor page that is the Open dialog of the start screen, with its tab number
/// (its messages come to the same place as the ones of the tabs).
pub fn open_frame() -> Result<(u64, String), String> {
    let id = 4_000_000_010;
    address(id, json!({"openDialog": true})).map(|u| (id, u))
}

/// The address of the editor page that is File › New on the start screen, with its tab number.
pub fn new_frame() -> Result<(u64, String), String> {
    let id = 4_000_000_011;
    address(id, json!({"newPage": true})).map(|u| (id, u))
}

/// What the editor of a tab shows first: the file, or a new document that has no file yet.
fn startup_of(path: &Path, title: &str, fresh: Option<&(Fresh, String)>) -> Value {
    match fresh {
        None => json!({"open": gl_editor::util::norm_path(path).to_string_lossy()}),
        Some((Fresh::Text, text)) => json!({"new": {"name": title, "text": text}}),
        Some((Fresh::Template(t), _)) => json!({"userTemplate": t.to_string_lossy()}),
    }
}

/// The address of the editor of this tab; the engine starts on first use.
fn address(id: u64, startup: Value) -> Result<String, String> {
    let mut map = engines().lock().map_err(|_| "the editors are not available".to_string())?;
    if map.contains_key(&id) {
        return Ok(frame_url(id));
    }
    set_template_dirs();
    let app = gl_editor::start_on(Mode::Desktop, None)?;
    if let Ok(mut s) = app.startup.lock() {
        *s = startup;
    }
    map.insert(id, app);
    Ok(frame_url(id))
}

/// The name of the custom protocol through which the window reaches the editors.
pub const PROTOCOL: &str = "glyphra-editor";

/// Where the frame of this tab loads from. A page of the window may not show an `http` frame
/// (it counts as mixed content), so the window asks its own protocol, which hands the request
/// to the engine of the tab (and brings the engine's key along).
fn frame_url(id: u64) -> String {
    if cfg!(windows) { format!("http://{PROTOCOL}.e{id}/") } else { format!("{PROTOCOL}://e{id}/") }
}

/// The tab a request is for: the host is `e<id>` (on Windows `glyphra-editor.e<id>`).
fn tab_of(host: &str) -> Option<u64> {
    let host = host.rsplit('.').next().unwrap_or(host);
    host.strip_prefix('e')?.parse().ok()
}

/// Answers the requests of the frames: forwards each to the engine of its tab, on this computer.
pub fn serve(request: dioxus::desktop::wry::http::Request<Vec<u8>>, responder: dioxus::desktop::wry::RequestAsyncResponder) {
    std::thread::spawn(move || responder.respond(forward(&request)));
}

type Answer = dioxus::desktop::wry::http::Response<std::borrow::Cow<'static, [u8]>>;

fn forward(request: &dioxus::desktop::wry::http::Request<Vec<u8>>) -> Answer {
    use dioxus::desktop::wry::http::Response;
    let failure = |code: u16, text: &str| -> Answer {
        Response::builder()
            .status(code)
            .header("Content-Type", "text/plain; charset=utf-8")
            .body(std::borrow::Cow::Owned(text.as_bytes().to_vec()))
            .unwrap_or_default()
    };
    let Some(id) = request.uri().host().and_then(tab_of) else { return failure(404, "no such editor") };
    let found = engines().lock().ok().and_then(|m| m.get(&id).map(|a| (a.port.load(std::sync::atomic::Ordering::SeqCst), a.token.clone())));
    let Some((port, token)) = found else { return failure(404, "this editor is closed") };
    let target = request.uri().path_and_query().map(|p| p.as_str()).unwrap_or("/");
    let url = format!("http://127.0.0.1:{port}{target}");
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(60)).redirects(0).build();
    let mut call = agent.request(request.method().as_str(), &url).set("Cookie", &format!("mlt={token}"));
    for name in ["Content-Type", "Range", "If-None-Match", "If-Modified-Since", "Accept"] {
        if let Some(v) = request.headers().get(name).and_then(|v| v.to_str().ok()) {
            call = call.set(name, v);
        }
    }
    let sent = if request.body().is_empty() { call.call() } else { call.send_bytes(request.body()) };
    let resp = match sent {
        Ok(r) => r,
        Err(ureq::Error::Status(_, r)) => r,
        Err(e) => return failure(502, &e.to_string()),
    };
    let mut out = Response::builder().status(resp.status());
    for name in [
        "Content-Type",
        "Cache-Control",
        "Content-Range",
        "Accept-Ranges",
        "ETag",
        "Last-Modified",
        "Content-Disposition",
        "Content-Security-Policy",
    ] {
        if let Some(v) = resp.header(name) {
            out = out.header(name, v);
        }
    }
    let mut body = Vec::new();
    if std::io::Read::read_to_end(&mut resp.into_reader(), &mut body).is_err() {
        return failure(502, "the editor did not finish its answer");
    }
    out.body(std::borrow::Cow::Owned(body)).unwrap_or_default()
}

/// Stops the engines of the tabs of this window that are gone. `mine` holds the tabs this window
/// has started an engine for (other windows have theirs).
pub fn prune(mine: &mut HashSet<u64>, open: &[u64]) {
    mine.extend(open.iter().copied());
    let gone: Vec<u64> = mine.iter().copied().filter(|id| !open.contains(id)).collect();
    release(&gone);
    for id in gone {
        mine.remove(&id);
    }
}

/// Stops the engines of these tabs.
pub fn release(ids: &[u64]) {
    let Ok(mut map) = engines().lock() else { return };
    for id in ids {
        if let Some(app) = map.remove(id) {
            app.shutdown();
        }
        if let Ok(mut r) = ready().lock() {
            r.remove(id);
        }
    }
}

/// The text as it is in the editor now (edits that are not saved yet included).
pub fn live_text(id: u64, path: &Path) -> Option<String> {
    let app = engines().lock().ok()?.get(&id)?.clone();
    let st = app.state.lock().ok()?;
    let key = gl_editor::util::norm_path(path);
    st.docs.get(&key).or_else(|| st.docs.get(path)).or_else(|| st.docs.values().next()).cloned()
}

/// Puts text into the document of this tab: `insert` (at the cursor), `append` or `replace-all`.
pub fn apply(id: u64, op: &str, text: &str) {
    send(id, json!({"mdhost": {"op": op, "text": text}}));
}

/// Asks the page of this tab to close itself. A page that never became ready closes at once.
pub fn request_close(model: Signal<AppModel>, id: u64) {
    let is_ready = ready().lock().map(|r| r.contains(&id)).unwrap_or(false);
    if is_ready {
        send(id, json!({"mdnative": {"fn": "requestClose", "args": []}}));
    } else {
        crate::windows::tab_done(model, id);
    }
}

/// Runs a command of the editor (Save, Print, …) in the page of this tab.
pub fn run_command(id: u64, command: &str) {
    send(id, json!({"mdhost": {"op": "command", "cmd": command}}));
}

/// Sends a message to the frame of this tab.
fn send(id: u64, payload: Value) {
    let js = format!("window.__glHub && window.__glHub({id}, {payload})");
    let _ = document::eval(&js);
}

fn reply(id: u64, call: u64, value: Value, error: Option<String>) {
    send(id, json!({"mdreply": {"id": call, "value": value, "error": error}}));
}

const HUB_JS: &str = r#"
if (!window.__glHub) {
  window.__glHub = (id, payload) => {
    const f = document.querySelector('iframe[data-tab="' + id + '"]');
    if (f && f.contentWindow) f.contentWindow.postMessage(payload, '*');
  };
  window.addEventListener('message', (ev) => {
    const m = ev.data;
    if (!m || !m.mdcraft) return;
    for (const f of document.querySelectorAll('iframe[data-tab]')) {
      if (f.contentWindow === ev.source) { dioxus.send({ tab: Number(f.dataset.tab), msg: m.mdcraft }); return; }
    }
  });
}
await new Promise(() => {});
"#;

/// Receives what the pages ask of the desktop.
async fn hub(model: Signal<AppModel>, mut rects: Signal<std::collections::HashMap<u64, ([f64; 4], String)>>) {
    let mut eval = document::eval(HUB_JS);
    while let Ok(v) = eval.recv::<Value>().await {
        let Some(id) = v["tab"].as_u64() else { continue };
        let msg = v["msg"].clone();
        // where the page keeps its chat pane (the chat is drawn over it), or that it does not
        if msg["cmd"] == "chat-rect" {
            let mut all = rects.write();
            if msg["show"].as_bool().unwrap_or(false) {
                let n = |k: &str| msg[k].as_f64().unwrap_or(0.0);
                all.insert(id, ([n("x"), n("y"), n("w"), n("h")], msg["bg"].as_str().unwrap_or("").to_string()));
            } else {
                all.remove(&id);
            }
            continue;
        }
        handle(model, id, msg);
    }
}

fn handle(model: Signal<AppModel>, id: u64, msg: Value) {
    let cmd = msg["cmd"].as_str().unwrap_or("").to_string();
    let call = msg["id"].as_u64().unwrap_or(0);
    match cmd.as_str() {
        "ready" => {
            if let Ok(mut r) = ready().lock() {
                r.insert(id);
            }
        }
        "set-title" => {
            if msg["open"].as_bool().unwrap_or(false) {
                let path = msg["path"].as_str().filter(|p| !p.is_empty()).map(PathBuf::from);
                let title = msg["name"].as_str().unwrap_or("").to_string();
                run(model, Command::EditorState { id, title, path, dirty: msg["dirty"].as_bool().unwrap_or(false) });
            }
        }
        // File › Home: back to the Glyphra tab (or, in a window of its own, the Glyphra window)
        "home" => run(model, Command::ShowPage(gl_core::Page::Home)),
        // Home › Glyphra: AI Chat shows or hides the panel, AI Tools opens the catalogue
        // (with `open` it is a request for that state, so the pane and the chat never both show)
        "ai-chat" => {
            let want = msg["open"].as_bool();
            if want.is_none_or(|w| w != model.read().ai_panel_visible()) {
                run(model, Command::ToggleAiPanel);
            }
        }
        // the pipette of the Home ribbon: the colour anywhere on the screen, or "unavailable" (the page then uses its own)
        "pipette" => {
            spawn(async move {
                let picked = tokio::task::spawn_blocking(crate::pipette::sample).await.unwrap_or_else(|e| Err(e.to_string()));
                let reply = match picked {
                    Ok(Some(color)) => json!({"mdhost": {"op": "pipette", "color": color}}),
                    Ok(None) => json!({"mdhost": {"op": "pipette", "cancelled": true}}),
                    Err(error) => json!({"mdhost": {"op": "pipette", "error": error}}),
                };
                send(id, reply);
            });
        }
        "ai-tools" => run(model, Command::ShowPage(gl_core::Page::AiTools)),
        // the AI Tools pane of the page: the catalogue, and a tool to run on this document
        "app-appearance" => {
            let a = match msg["value"].as_str() {
                Some("light") => gl_store::Appearance::Light,
                Some("dark") => gl_store::Appearance::Dark,
                _ => gl_store::Appearance::System,
            };
            run(model, Command::SetAppearance(a));
        }
        "ai-tools-list" => {
            send(id, theme_message(&model.read().settings));
            send(id, json!({"mdhost": {"op": "aiTools", "sections": crate::ai_tools::catalogue()}}));
            send(id, json!({"mdhost": {"op": "aiPanel", "open": model.read().ai_panel_visible()}}));
        }
        "ai-tool" => {
            if let Some(title) = msg["title"].as_str() {
                if gl_core::chat::tool(title).is_some() {
                    run(model, Command::RunChatTool(title.to_string()));
                } else {
                    let mut model = model;
                    model.write().notify(
                        gl_core::NoticeKind::Info,
                        gl_core::tr("“{title}” arrives in a later version of Glyphra.", &[("title", &gl_core::t(title))]),
                    );
                }
            }
        }
        "quit" => crate::windows::tab_done(model, id),
        "close-cancelled" => crate::windows::cancelled(model),
        "open-external" => {
            if let Some(url) = msg["url"].as_str() {
                open_external(url);
            }
        }
        "reveal" => {
            if let Some(p) = msg["path"].as_str() {
                run(model, Command::RevealPath(PathBuf::from(p)));
            }
        }
        "new-window" => {
            // a window of its own becomes a tab of this one
            if let Some(p) = msg["path"].as_str() {
                run(model, Command::OpenPath(PathBuf::from(p)));
            } else if let Some(p) = msg["userTemplate"].as_str() {
                run(model, Command::NewFromTemplateFile(PathBuf::from(p)));
            } else if let Some(t) = msg["template"].as_str() {
                run(model, Command::NewFromTemplate(t.to_string()));
            } else {
                run(model, Command::NewDocument(gl_templates::Kind::Document));
            }
        }
        // File › Recent and Open Recent: Glyphra's own list of recent files
        "recent" | "recent-act" => {
            let path = msg["path"].as_str().map(PathBuf::from);
            let act = if cmd == "recent-act" { msg["act"].as_str().unwrap_or("") } else { "" };
            match (act, path) {
                ("pin", Some(p)) => run(model, Command::TogglePin(p)),
                ("forget", Some(p)) => run(model, Command::ForgetRecent(p)),
                ("cleanup", _) => run(model, Command::CleanupRecent),
                ("clear", _) => run(model, Command::ClearRecent),
                _ => {}
            }
            let max = msg["max"].as_u64().unwrap_or(10) as usize;
            let rows: Vec<Value> = model
                .read()
                .recent_file_rows(gl_store::now(), max)
                .into_iter()
                .map(|r| {
                    json!({"name": format!("{}{}", r.stem, r.ext), "location": r.location, "when": r.when,
                           "path": r.path.to_string_lossy(), "exists": r.exists, "pinned": r.pinned})
                })
                .collect();
            reply(id, call, json!(rows), None);
        }
        "open-dialog" => {
            spawn(async move {
                let mut d = crate::shell::file_dialog().set_title(msg["title"].as_str().unwrap_or("Open"));
                d = add_filters(d, &msg["filters"]);
                if let Some(dir) = msg["dir"].as_str().map(PathBuf::from).filter(|d| d.is_dir()) {
                    d = d.set_directory(dir);
                }
                let picked = d.pick_file().await.map(|f| json!(f.path().to_string_lossy()));
                reply(id, call, picked.unwrap_or(Value::Null), None);
            });
        }
        "save-dialog" => {
            spawn(async move {
                let answer = save_dialog(&msg).await;
                reply(id, call, answer.unwrap_or(Value::Null), None);
            });
        }
        "print" => {
            // the document's page goes to a window of its own and the system's print dialog opens for it
            let page = msg["page"].as_str().unwrap_or("").to_string();
            let title = msg["title"].as_str().unwrap_or("Print").to_string();
            let url = format!("{}{page}", frame_url(id).trim_end_matches('/'));
            spawn(async move {
                if page.is_empty() {
                    reply(id, call, Value::Null, Some(gl_core::t("Printing is not available here. Export a PDF or HTML file instead.")));
                    return;
                }
                match crate::shell::print_url(&url, &title).await {
                    Ok(()) => reply(id, call, json!(true), None),
                    Err(e) => reply(id, call, Value::Null, Some(e)),
                }
            });
        }
        _ => {
            // fullscreen, theme, zoom: the frame is part of Glyphra's window
            if call != 0 && !["fullscreen", "theme", "zoom"].contains(&cmd.as_str()) {
                reply(id, call, Value::Null, Some(format!("unknown command {cmd}")));
            }
        }
    }
}

fn add_filters(mut d: rfd::AsyncFileDialog, filters: &Value) -> rfd::AsyncFileDialog {
    for f in filters.as_array().map(|a| a.as_slice()).unwrap_or(&[]) {
        let name = f.get(0).and_then(|n| n.as_str()).unwrap_or("Files");
        let exts: Vec<String> = f
            .get(1)
            .and_then(|e| e.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        if !exts.is_empty() && !exts.iter().any(|e| e == "*") {
            d = d.add_filter(name, &exts);
        }
    }
    d
}

/// Save As, with the choice of the file type: `{path, type}`; a plain one answers the path.
async fn save_dialog(msg: &Value) -> Option<Value> {
    let mut d = crate::shell::file_dialog().set_title(msg["title"].as_str().unwrap_or("Save As"));
    if let Some(dir) = msg["dir"].as_str().map(PathBuf::from).filter(|d| d.is_dir()) {
        d = d.set_directory(dir);
    }
    let name = msg["name"].as_str().unwrap_or("Document.md").to_string();
    let Some(types) = msg["types"].as_array().filter(|t| !t.is_empty()) else {
        d = add_filters(d, &msg["filters"]).set_file_name(&name);
        return d.save_file().await.map(|f| json!(f.path().to_string_lossy()));
    };
    let types: Vec<(String, String)> = types
        .iter()
        .filter_map(|t| Some((t["label"].as_str()?.to_string(), t["ext"].as_str()?.trim_start_matches('.').to_string())))
        .collect();
    let selected = (msg["type"].as_u64().unwrap_or(0) as usize).min(types.len().saturating_sub(1));
    let stem = name.rsplit_once('.').map(|(s, _)| s).unwrap_or(&name);
    d = d.set_file_name(format!("{stem}.{}", types[selected].1));
    // the first type is the one that is chosen when the window opens (macOS shows the list as
    // "File type" under the name; Windows and Linux in the type box)
    for (i, (label, ext)) in types.iter().enumerate() {
        if i == selected {
            d = d.add_filter(label, &[ext.as_str()]);
        }
    }
    for (i, (label, ext)) in types.iter().enumerate() {
        if i != selected {
            d = d.add_filter(label, &[ext.as_str()]);
        }
    }
    let file = d.save_file().await?;
    let mut path = file.path().to_path_buf();
    // the extension that was typed decides the type
    let found = path.extension().and_then(|e| e.to_str()).and_then(|e| types.iter().position(|(_, x)| x.eq_ignore_ascii_case(e)));
    let kind = match found {
        Some(i) => i,
        None => {
            path.set_extension(&types[selected].1);
            selected
        }
    };
    Some(json!({"path": path.to_string_lossy(), "type": kind}))
}

/// Opens a web address or mail link in the system's own program.
fn open_external(url: &str) {
    if !(url.starts_with("https://") || url.starts_with("http://") || url.starts_with("mailto:")) {
        return;
    }
    use std::process::Command as C;
    let _ = if cfg!(target_os = "macos") {
        C::new("open").arg(url).spawn()
    } else if cfg!(target_os = "windows") {
        C::new("rundll32").arg("url.dll,FileProtocolHandler").arg(url).spawn()
    } else {
        C::new("xdg-open").arg(url).spawn()
    };
}

/// A frame for every open document. The frames of the other tabs stay (hidden), so what is not
/// saved yet is not lost when you look at another tab or at Home.
#[component]
pub fn Editors() -> Element {
    let model = use_context::<Signal<AppModel>>();
    // the tabs of this window that have an engine (not reactive: it is only read while drawing)
    let mine = use_hook(|| std::rc::Rc::new(std::cell::RefCell::new(HashSet::<u64>::new())));
    let rects = use_signal(std::collections::HashMap::<u64, ([f64; 4], String)>::new);
    use_hook(|| {
        spawn(hub(model, rects));
    });
    let m = model.read();
    // new documents and their recovery copies go to the documents folder of Glyphra
    gl_editor::util::set_documents_dir(m.settings.documents_dir.clone());
    gl_editor::util::set_shared_documents_dir(gl_core::files::shared_documents_dir());
    let frames: Vec<(u64, Value, bool)> = m
        .tabs
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let fresh = t.fresh.clone().map(|f| (f, t.content.clone()));
            (t.id, startup_of(&t.path, &t.title, fresh.as_ref()), m.active_tab == Some(i))
        })
        .collect();
    let chat_open = m.ai_panel_visible();
    let look = theme_message(&m.settings);
    let chat_wide = m.chat_expanded;
    let active_id = m.active_tab.and_then(|i| m.tabs.get(i)).map(|t| t.id);
    drop(m);
    // the chat and the panes of the page take turns: tell the pages when the chat shows or hides
    let last_chat = use_hook(|| std::rc::Rc::new(std::cell::Cell::new(None::<bool>)));
    if last_chat.replace(Some(chat_open)).is_some_and(|was| was != chat_open) {
        for (id, _, _) in &frames {
            send(*id, json!({"mdhost": {"op": "aiPanel", "open": chat_open}}));
        }
    }
    // every tab follows the general theme setting
    let last_look = use_hook(|| std::rc::Rc::new(std::cell::RefCell::new(None::<Value>)));
    if last_look.replace(Some(look.clone())).is_some_and(|was| was != look) {
        for (id, _, _) in &frames {
            send(*id, look.clone());
        }
    }
    prune(&mut mine.borrow_mut(), &frames.iter().map(|f| f.0).collect::<Vec<_>>());
    let chat_rect = active_id.and_then(|id| rects.read().get(&id).cloned()).filter(|_| chat_open);
    rsx! {
        div { class: "editors",
            // the chat of a document is a pane of its page: drawn here, over the room the page keeps for it
            if let Some(([x, y, w, h], bg)) = chat_rect {
                {
                    let w = if chat_wide { w.max(560.0) } else { w };
                    // the colours of the page's panes (background, border, text, dimmed text, hover)
                    let c: Vec<&str> = bg.split('|').collect();
                    // a dark pane gets dark form controls (the model list) and the other way round
                    let dark = c.first().is_some_and(|b| {
                        let n: Vec<f64> = b
                            .trim_start_matches("rgba(")
                            .trim_start_matches("rgb(")
                            .trim_end_matches(')')
                            .split(',')
                            .filter_map(|x| x.trim().parse().ok())
                            .collect();
                        n.len() >= 3 && (n[0] + n[1] + n[2]) / 3.0 < 128.0
                    });
                    let scheme = if dark { "dark" } else { "light" };
                    // light: white with black letters; dark: the dark of the page with white letters
                    let (fill, ink) = match (dark, c.first()) {
                        (true, Some(b)) => (b.to_string(), "#ffffff"),
                        _ => ("#ffffff".to_string(), "#000000"),
                    };
                    let vars = match c.as_slice() {
                        [b, line, text, dim, hover, font, checked, accent_ink, covered] if !b.is_empty() => {
                            let hide = "";
                            let _ = (b, text);
                            format!(
                            "--panel: {fill}; --field: {fill}; --bg: {fill}; --window: {fill}; --rail: {fill}; --border: {line}; --border-strong: {line}; --text: {ink}; --muted: {dim}; --faint: {dim}; --hover: {hover}; --card: {fill}; --card-hover: {hover}; --active: {hover}; color: {ink}; color-scheme: {scheme}; font-family: {font}; --chat-checked: {checked}; --chat-ink: {accent_ink}; {hide}"
                        )}
                        _ => String::new(),
                    };
                    let covered = bg.ends_with("|1");
                    rsx! {
                div {
                    class: if covered { "chat-overlay covered" } else { "chat-overlay" },
                    style: "left: {x}px; top: {y}px; width: {w}px; bottom: {h}px; {vars}",
                    crate::ai_panel::AiPanel {}
                }
                    }
                }
            }
            // every tab has a slot of its own, kept by the tab's number: a frame that is not
            // kept is pointed at another page, and its unsaved edits would be gone
            for (id , startup , active) in frames {
                div { key: "{id}", class: "editor-slot",
                    match address(id, startup) {
                        Ok(url) => rsx! {
                            iframe {
                                class: if active { "editor-frame active" } else { "editor-frame" },
                                "data-tab": "{id}",
                                src: "{url}",
                                allow: "clipboard-read; clipboard-write; fullscreen",
                            }
                        },
                        Err(e) => rsx! {
                            div { class: if active { "editor-error active" } else { "editor-error" }, "{e}" }
                        },
                    }
                }
            }
        }
    }
}

/// The general theme setting as the page names it.
fn appearance_name(a: gl_store::Appearance) -> &'static str {
    match a {
        gl_store::Appearance::Light => "light",
        gl_store::Appearance::Dark => "dark",
        gl_store::Appearance::System => "system",
    }
}

/// What the pages need to look like the rest of Glyphra: light, dark or the system's, and the
/// colour family chosen for each.
fn theme_message(s: &gl_store::Settings) -> Value {
    json!({"mdhost": {
        "op": "appTheme",
        "appearance": appearance_name(s.appearance),
        "light": s.light_theme.light_id(),
        "dark": s.dark_theme.dark_id(),
    }})
}
