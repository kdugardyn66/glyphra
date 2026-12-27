//! Several windows: where the tabs of the one go when Settings › Open file changes.
//! Tab → window: every open tab moves to a window of its own. Window → tab: the tabs of all other
//! windows move into the window where Apply was pressed, and those windows close. A tab with
//! unsaved changes shows the editor's own Save / Don't save / Cancel question first; Cancel
//! stops the whole move, and what has not moved stays where it is.

use crate::{editor, shell};
use dioxus::desktop::tao::window::WindowId;
use dioxus::prelude::*;
use gl_core::{AppModel, Command};
use gl_store::OpenIn;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

/// What one window tells another.
enum Msg {
    /// Open this file in a tab.
    Open(PathBuf),
    /// Move all your tabs into this window, then close.
    Gather(WindowId),
    /// The X of the window was pressed: close the documents like File › Close Document, then the window.
    Close,
}

/// Where a tab goes when it leaves its window.
#[derive(Clone, Copy)]
enum Dest {
    NewWindow,
    Window(WindowId),
    /// The tab is only closed (the window is closing).
    Discard,
}

type Known = Vec<(WindowId, UnboundedSender<Msg>)>;

fn windows() -> &'static Mutex<Known> {
    static M: OnceLock<Mutex<Known>> = OnceLock::new();
    M.get_or_init(Default::default)
}

/// Tabs that are on their way to another window.
fn leaving() -> &'static Mutex<HashMap<u64, Dest>> {
    static M: OnceLock<Mutex<HashMap<u64, Dest>>> = OnceLock::new();
    M.get_or_init(Default::default)
}

/// Windows that close when their last tab has gone.
fn closing() -> &'static Mutex<HashSet<WindowId>> {
    static M: OnceLock<Mutex<HashSet<WindowId>>> = OnceLock::new();
    M.get_or_init(Default::default)
}

thread_local! {
    /// The windows of this program (they all live on the main thread): what each shows.
    static OPEN_HERE: std::cell::RefCell<Vec<(WindowId, Signal<AppModel>, dioxus::desktop::DesktopContext)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The file is open in another window: that window comes to the front with the tab selected,
/// and `true` is returned. One file is never open twice (two editors would work in the same
/// unpacked folder and overwrite each other).
pub fn show_elsewhere(path: &std::path::Path) -> bool {
    let me = dioxus::desktop::window().id();
    let found = OPEN_HERE.with(|w| {
        w.borrow().iter().filter(|(id, ..)| *id != me).find_map(|(_, m, ctx)| {
            let i = m.read().tabs.iter().position(|t| t.path == path)?;
            Some((*m, ctx.clone(), i))
        })
    });
    let Some((mut m, ctx, i)) = found else {
        return false;
    };
    m.write().active_tab = Some(i);
    ctx.set_focus();
    true
}

/// Makes this window known to the others, and listens for what they send.
pub fn register(model: Signal<AppModel>) {
    let me = dioxus::desktop::window().id();
    OPEN_HERE.with(|w| w.borrow_mut().push((me, model, dioxus::desktop::window())));
    let (tx, mut rx) = unbounded_channel();
    if let Ok(mut w) = windows().lock() {
        w.push((me, tx));
    }
    spawn(async move {
        while let Some(msg) = rx.recv().await {
            match msg {
                Msg::Open(path) => shell::run(model, Command::OpenPathHere(path)),
                Msg::Close => {
                    let ctx = dioxus::desktop::window();
                    ctx.set_visible(true);
                    ctx.set_focus();
                    if let Ok(mut c) = closing().lock() {
                        c.insert(me);
                    }
                    start(model, Dest::Discard);
                    // no documents: nothing to ask
                    if model.read().tabs.is_empty() {
                        close_for_real();
                    }
                }
                Msg::Gather(into) => {
                    if let Ok(mut c) = closing().lock() {
                        c.insert(me);
                    }
                    start(model, Dest::Window(into));
                }
            }
        }
    });
}

/// This window is gone.
pub fn unregister(me: WindowId) {
    OPEN_HERE.with(|w| w.borrow_mut().retain(|(id, ..)| *id != me));
    if let Ok(mut w) = windows().lock() {
        w.retain(|(id, _)| *id != me);
    }
    if let Ok(mut c) = closing().lock() {
        c.remove(&me);
    }
}

/// Settings › Open file was changed to `to` and applied in this window.
pub fn rearrange(model: Signal<AppModel>, to: OpenIn) {
    match to {
        OpenIn::NewWindow => start(model, Dest::NewWindow),
        OpenIn::OwnTab => {
            let me = dioxus::desktop::window().id();
            if let Ok(w) = windows().lock() {
                for (_, tx) in w.iter().filter(|(id, _)| *id != me) {
                    let _ = tx.send(Msg::Gather(me));
                }
            }
        }
    }
}

fn start(model: Signal<AppModel>, dest: Dest) {
    let ids: Vec<u64> = model.read().tabs.iter().map(|t| t.id).collect();
    if let Ok(mut l) = leaving().lock() {
        for id in ids {
            l.insert(id, dest);
        }
    }
    next(model);
}

/// The next tab of this window that has to leave: it is closed in the editor (which asks about
/// unsaved changes), and `tab_done` carries it over.
fn next(model: Signal<AppModel>) {
    let pick = {
        let l = leaving().lock().ok();
        let m = model.read();
        m.tabs.iter().enumerate().find(|(_, t)| l.as_ref().is_some_and(|l| l.contains_key(&t.id))).map(|(i, t)| (i, t.id, t.dirty))
    };
    match pick {
        Some((i, id, dirty)) => {
            if dirty {
                // the question is in the page of the tab, so the tab must be the one in front
                shell::run(model, Command::ActivateTab(i));
            }
            editor::request_close(model, id);
        }
        None => {
            let me = dioxus::desktop::window().id();
            let last = closing().lock().map(|mut c| c.remove(&me)).unwrap_or(false);
            if last && model.read().tabs.is_empty() {
                close_for_real();
            }
        }
    }
}

/// The editor of this tab is done. A tab that was leaving continues in its other window.
pub fn tab_done(model: Signal<AppModel>, id: u64) {
    let dest = leaving().lock().ok().and_then(|mut l| l.remove(&id));
    // a new document that was never saved has no file to carry over (it was not changed, or its
    // changes were given up when the question was answered with Don't save)
    let path = model.read().tabs.iter().find(|t| t.id == id).map(|t| t.path.clone()).filter(|p| p.is_file());
    shell::run(model, Command::CloseTabById(id));
    // a window of one document goes with its document (unless the document moves on)
    let Some(dest) = dest else {
        close_if_empty(model);
        return;
    };
    if let Some(path) = path {
        match dest {
            Dest::NewWindow => shell::open_window(model, path),
            Dest::Window(w) => {
                if let Some((_, tx)) = windows().lock().ok().and_then(|ws| ws.iter().find(|(i, _)| *i == w).cloned()) {
                    let _ = tx.send(Msg::Open(path));
                }
            }
            Dest::Discard => {}
        }
    }
    next(model);
    close_if_empty(model);
}

/// The window closes now (its closing was only hidden while the documents were asked about).
fn close_for_real() {
    let ctx = dioxus::desktop::window();
    ctx.set_close_behavior(dioxus::desktop::WindowCloseBehaviour::WindowCloses);
    ctx.close();
}

/// A window of one document goes with its document.
fn close_if_empty(model: Signal<AppModel>) {
    if model.read().bare && model.read().tabs.is_empty() {
        close_for_real();
    }
}

/// The question was answered with Cancel: nothing else moves.
pub fn cancelled(model: Signal<AppModel>) {
    let ids: Vec<u64> = model.read().tabs.iter().map(|t| t.id).collect();
    if let Ok(mut l) = leaving().lock() {
        for id in ids {
            l.remove(&id);
        }
    }
    if let Ok(mut c) = closing().lock() {
        c.remove(&dioxus::desktop::window().id());
    }
}

/// A window is being closed (its X, or the program quits): the hidden recovery copies of its
/// documents go, unless a document has changes that are not saved.
pub fn window_closing(id: WindowId) {
    let found = OPEN_HERE.with(|w| w.borrow().iter().find(|(i, ..)| *i == id).map(|(_, m, c)| (*m, c.clone())));
    let Some((model, ctx)) = found else { return };
    forget_recovery(model);
    // the X does what File › Close Document does: the window only hides for a moment, comes back
    // for the question about unsaved changes and goes when the last document is closed
    ctx.set_close_behavior(dioxus::desktop::WindowCloseBehaviour::WindowHides);
    if let Some((_, tx)) = windows().lock().ok().and_then(|ws| ws.iter().find(|(i, _)| *i == id).cloned()) {
        let _ = tx.send(Msg::Close);
    }
}

/// The same for every window (the program quits).
pub fn all_closing() {
    let all: Vec<Signal<AppModel>> = OPEN_HERE.with(|w| w.borrow().iter().map(|(_, m, _)| *m).collect());
    for m in all {
        forget_recovery(m);
    }
}

fn forget_recovery(model: Signal<AppModel>) {
    let m = model.read();
    for t in &m.tabs {
        // Looking into a folder under Documents, Desktop or Downloads makes macOS ask "Glyphra would like to
        // access files in your Documents folder". A saved document without changes has no recovery copy (saving
        // removes it), so nothing is looked up for it. The folder next to a document is only searched while it
        // has changes; the documents folder only for a document that has no file yet (its copy lives there).
        let saved = t.path.is_file();
        if saved && !t.dirty {
            continue;
        }
        let mut dirs: Vec<PathBuf> = Vec::new();
        if saved {
            dirs.extend(t.path.parent().map(|p| p.to_path_buf()));
        } else {
            dirs.push(m.settings.documents_dir.clone());
        }
        gl_editor::package::recovery_forget(&t.path, &t.title, &dirs, !t.dirty);
    }
}

/// The Glyphra window (the one with the Glyphra tab) comes to the front and shows this page. It
/// is opened again when it was closed while documents stayed open in windows of their own.
pub fn show_in_glyphra_window(cmd: Command) {
    let me = dioxus::desktop::window().id();
    let found = OPEN_HERE
        .with(|w| w.borrow().iter().filter(|(id, ..)| *id != me).find(|(_, m, _)| !m.read().bare).map(|(_, m, ctx)| (*m, ctx.clone())));
    match found {
        Some((mut m, ctx)) => {
            let mut w = m.write();
            w.dispatch(cmd);
            w.active_tab = None;
            drop(w);
            ctx.set_focus();
        }
        None => shell::open_glyphra_window(cmd),
    }
}
