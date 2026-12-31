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
use std::time::Duration;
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

// ---------------------------------------------------------------------------------------------
// Window menu: the list of open windows, and arranging the window on the screen.

/// The rows of the Window menu: with one window (tabs) it is Glyphra; with several each window is named by its document.
pub fn window_rows() -> Vec<gl_core::menu::WindowRow> {
    OPEN_HERE.with(|w| {
        let w = w.borrow();
        let one = w.len() <= 1;
        w.iter()
            .map(|(_, m, ctx)| {
                let m = m.read();
                let title = match m.active_tab.and_then(|i| m.tabs.get(i)) {
                    Some(t) if !one => t.title.clone(),
                    _ => "Glyphra".to_string(),
                };
                gl_core::menu::WindowRow { title, front: ctx.is_focused() }
            })
            .collect()
    })
}

/// Window › the nth window of the list comes to the front.
pub fn show_nth(n: usize) {
    let ctx = OPEN_HERE.with(|w| w.borrow().get(n).map(|(_, _, c)| c.clone()));
    if let Some(ctx) = ctx {
        ctx.set_visible(true);
        ctx.set_minimized(false);
        ctx.set_focus();
    }
}

/// A rectangle on the screen in physical pixels: x, y, width, height.
pub type Rect = (i32, i32, i32, i32);

/// Where the window goes for an arrangement of the Window menu, inside the area `a` (the visible part of the screen).
/// `None` for an id that is no arrangement.
pub fn arranged(id: &str, a: Rect) -> Option<Rect> {
    let (x, y, w, h) = a;
    let (hw, hh) = (w / 2, h / 2);
    Some(match id {
        "window.left" => (x, y, hw, h),
        "window.right" => (x + w - hw, y, hw, h),
        "window.top" => (x, y, w, hh),
        "window.bottom" => (x, y + h - hh, w, hh),
        "window.topleft" => (x, y, hw, hh),
        "window.topright" => (x + w - hw, y, hw, hh),
        "window.bottomleft" => (x, y + h - hh, hw, hh),
        "window.bottomright" => (x + w - hw, y + h - hh, hw, hh),
        _ => return None,
    })
}

/// Where a window of this size is centred in the area.
pub fn centred(size: (i32, i32), a: Rect) -> (i32, i32) {
    (a.0 + (a.2 - size.0) / 2, a.1 + (a.3 - size.1) / 2)
}

thread_local! {
    /// The place of a window before it was arranged (Window › Restore), and the visible part of each screen.
    static BEFORE: std::cell::RefCell<HashMap<WindowId, Rect>> = std::cell::RefCell::new(HashMap::new());
    static VISIBLE: std::cell::RefCell<HashMap<(i32, i32), Rect>> = std::cell::RefCell::new(HashMap::new());
}

fn frame(ctx: &dioxus::desktop::DesktopContext) -> Option<Rect> {
    let p = ctx.outer_position().ok()?;
    let s = ctx.outer_size();
    Some((p.x, p.y, s.width as i32, s.height as i32))
}

fn place(ctx: &dioxus::desktop::DesktopContext, r: Rect) {
    use dioxus::desktop::tao::dpi::{PhysicalPosition, PhysicalSize};
    // the size asked for is the one inside the frame of the window
    let (o, i) = (ctx.outer_size(), ctx.inner_size());
    // (a frame that is smaller than its inside is no measurement: no window manager)
    let (dw, dh) = (o.width as i32 - i.width as i32, o.height as i32 - i.height as i32);
    let (dw, dh) = (dw.max(0), dh.max(0));
    ctx.set_inner_size(PhysicalSize::new((r.2 - dw).max(1) as u32, (r.3 - dh).max(1) as u32));
    ctx.set_outer_position(PhysicalPosition::new(r.0, r.1));
}

/// The part of the screen a window can use (without the menu bar and the Dock). The system tells it only through a
/// window that is as large as it can get, so the window is made so once, measured, and put back.
async fn visible_area(ctx: &dioxus::desktop::DesktopContext) -> Option<Rect> {
    let monitor = ctx.current_monitor()?;
    let (mp, ms) = (monitor.position(), monitor.size());
    let screen: Rect = (mp.x, mp.y, ms.width as i32, ms.height as i32);
    let key = (mp.x, mp.y);
    if let Some(r) = VISIBLE.with(|v| v.borrow().get(&key).copied()) {
        return Some(r);
    }
    // (a frame without size is no measurement: no window manager)
    let start = frame(ctx).filter(|f| f.2 > 100 && f.3 > 100)?;
    let was_max = ctx.is_maximized();
    if !was_max {
        ctx.set_maximized(true);
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    let measured = frame(ctx);
    if !was_max {
        ctx.set_maximized(false);
        tokio::time::sleep(Duration::from_millis(500)).await;
        place(ctx, start);
    }
    // a window that did not grow (no window manager) says nothing: the whole screen then
    let area = measured.filter(|m| m.2 * 10 >= screen.2 * 7 && m.3 * 10 >= screen.3 * 7).unwrap_or(screen);
    VISIBLE.with(|v| v.borrow_mut().insert(key, area));
    Some(area)
}

thread_local! {
    /// The windows that were minimized, the last one at the end; and when Restore was last handled.
    static MINIMIZED: std::cell::RefCell<Vec<WindowId>> = const { std::cell::RefCell::new(Vec::new()) };
    static RESTORED_AT: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
}

/// Called often by each window: remembers when it is minimized (the yellow button, Cmd+M, Window › Minimize).
pub fn note_minimized() {
    let ctx = dioxus::desktop::window();
    let me = ctx.id();
    let min = ctx.is_minimized();
    MINIMIZED.with(|m| {
        let mut m = m.borrow_mut();
        let known = m.contains(&me);
        if min && !known {
            m.push(me);
        } else if !min && known {
            m.retain(|i| *i != me);
        }
    });
}

/// Window › Restore. Every window hears the menu; the first one that gets here does it all: the window that was
/// minimized last comes back as it was, and without one the window in front goes back to where it was before it was
/// arranged (or is no longer filled).
pub fn restore() {
    let now = std::time::Instant::now();
    if RESTORED_AT.with(|r| r.get()).is_some_and(|t| now.duration_since(t) < Duration::from_millis(300)) {
        return;
    }
    RESTORED_AT.with(|r| r.set(Some(now)));
    let all: Vec<(WindowId, dioxus::desktop::DesktopContext)> =
        OPEN_HERE.with(|w| w.borrow().iter().map(|(i, _, c)| (*i, c.clone())).collect());
    let last = MINIMIZED.with(|m| m.borrow().iter().rev().find(|i| all.iter().any(|(a, c)| a == *i && c.is_minimized())).copied());
    let target = last.or_else(|| all.iter().find(|(_, c)| c.is_minimized()).map(|(i, _)| *i));
    if let Some((id, ctx)) = target.and_then(|t| all.iter().find(|(i, _)| *i == t)) {
        ctx.set_minimized(false);
        ctx.set_visible(true);
        ctx.set_focus();
        MINIMIZED.with(|m| m.borrow_mut().retain(|i| i != id));
        return;
    }
    if let Some((id, ctx)) = all.iter().find(|(_, c)| c.is_focused()) {
        if ctx.is_maximized() {
            ctx.set_maximized(false);
        } else if let Some(r) = BEFORE.with(|b| b.borrow_mut().remove(id)) {
            place(ctx, r);
        }
    }
}

/// Remembers where the window was, for Window › Return to Previous Size (the first place before a series of arrangements).
fn remember(ctx: &dioxus::desktop::DesktopContext) {
    if let (false, Some(f)) = (ctx.is_maximized(), frame(ctx)) {
        BEFORE.with(|b| {
            b.borrow_mut().entry(ctx.id()).or_insert(f);
        });
    }
}

/// Puts the window in the rectangle. A window cannot be smaller than the narrowest ribbon: on the right and at the
/// bottom it then stays inside the screen.
async fn put(ctx: &dioxus::desktop::DesktopContext, r: Rect, area: Rect) {
    remember(ctx);
    if ctx.is_maximized() {
        ctx.set_maximized(false);
        tokio::time::sleep(Duration::from_millis(400)).await;
    }
    place(ctx, r);
    tokio::time::sleep(Duration::from_millis(150)).await;
    if let Some(f) = frame(ctx) {
        let (x, y) =
            (if f.2 > r.2 && r.0 > area.0 { r.0 + r.2 - f.2 } else { r.0 }, if f.3 > r.3 && r.1 > area.1 { r.1 + r.3 - f.3 } else { r.1 });
        if (x, y) != (r.0, r.1) {
            ctx.set_outer_position(dioxus::desktop::tao::dpi::PhysicalPosition::new(x.max(area.0), y.max(area.1)));
        }
    }
}

/// The places of the windows for Move and Resize › Arrange: this window first, then the other windows one by one.
pub fn slots(id: &str) -> Option<&'static [&'static str]> {
    Some(match id {
        "window.arrlr" => &["window.left", "window.right"],
        "window.arrrl" => &["window.right", "window.left"],
        "window.arrtb" => &["window.top", "window.bottom"],
        "window.arrbt" => &["window.bottom", "window.top"],
        "window.arrq" => &["window.topleft", "window.topright", "window.bottomleft", "window.bottomright"],
        _ => return None,
    })
}

/// Window › Fill, Center, Move and Resize.
pub async fn arrange(id: String) {
    let ctx = dioxus::desktop::window();
    if id == "window.fill" {
        remember(&ctx);
        ctx.set_maximized(true);
        return;
    }
    let Some(area) = visible_area(&ctx).await else { return };
    if id == "window.center" {
        if let Some(f) = frame(&ctx) {
            let (x, y) = centred((f.2, f.3), area);
            ctx.set_outer_position(dioxus::desktop::tao::dpi::PhysicalPosition::new(x, y));
        }
        return;
    }
    if let Some(slots) = slots(&id) {
        // this window and the other windows that are in view (one window: only this one takes its place)
        let me = ctx.id();
        let mut all = vec![ctx.clone()];
        all.extend(OPEN_HERE.with(|w| {
            w.borrow().iter().filter(|(i, ..)| *i != me).map(|(_, _, c)| c.clone()).filter(|c| !c.is_minimized()).collect::<Vec<_>>()
        }));
        for (c, slot) in all.iter().zip(slots) {
            if let Some(r) = arranged(slot, area) {
                put(c, r, area).await;
            }
        }
        return;
    }
    if let Some(r) = arranged(&id, area) {
        put(&ctx, r, area).await;
    }
}

#[cfg(test)]
mod arrange_tests {
    use super::*;

    #[test]
    fn halves_and_quarters_fill_the_area() {
        let a = (0, 38, 1600, 800);
        assert_eq!(arranged("window.left", a), Some((0, 38, 800, 800)));
        assert_eq!(arranged("window.right", a), Some((800, 38, 800, 800)));
        assert_eq!(arranged("window.top", a), Some((0, 38, 1600, 400)));
        assert_eq!(arranged("window.bottom", a), Some((0, 438, 1600, 400)));
        assert_eq!(arranged("window.topright", a), Some((800, 38, 800, 400)));
        assert_eq!(arranged("window.bottomleft", a), Some((0, 438, 800, 400)));
        assert_eq!(slots("window.arrlr"), Some(&["window.left", "window.right"][..]));
        assert_eq!(arranged("window.fill", a), None);
    }

    #[test]
    fn centring_uses_the_middle_of_the_area() {
        assert_eq!(centred((1000, 600), (0, 38, 1600, 800)), (300, 138));
    }
}
