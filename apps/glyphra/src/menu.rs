//! The native menu bar, built from `gl_core::menu_bar`. macOS shows it at the top of the
//! screen, Linux and Windows at the top of the window. Item ids are the ids in `gl_core`, so a
//! click arrives in the window as a command.

use dioxus::desktop::muda::{
    CheckMenuItem, Icon, IconMenuItem, Menu, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu, accelerator::Accelerator,
};
use gl_core::menu::{Entry, MenuState, Native, RECENT_IN_MENU, WindowRow, menu_bar};

/// The menu of the Mac (the first menu is the application menu; View and Window are short).
const MAC_MENU: bool = cfg!(target_os = "macos");
use std::cell::RefCell;

/// The items that follow the state of the window in front.
#[derive(Default)]
struct Live {
    items: Vec<(&'static str, MenuItem)>,
    recent: Option<Submenu>,
    /// The Window menu and the items of the open windows in it.
    windows: Option<Submenu>,
    window_items: Vec<CheckMenuItem>,
}

thread_local! {
    static LIVE: RefCell<Live> = RefCell::new(Live::default());
}

/// Enables the items for the document in front and fills Open Recent.
pub fn sync(state: &MenuState) {
    LIVE.with(|l| {
        let l = l.borrow();
        for (id, item) in &l.items {
            item.set_enabled(state.enabled(id));
        }
        if let Some(sub) = &l.recent {
            for old in sub.items() {
                let _ = match old {
                    MenuItemKind::MenuItem(i) => sub.remove(&i),
                    MenuItemKind::Predefined(i) => sub.remove(&i),
                    _ => Ok(()),
                };
            }
            if state.recent.is_empty() {
                let _ = sub.append(&MenuItem::with_id("recent.none", gl_core::t("No recent files"), false, None));
            }
            for (n, (name, exists)) in state.recent.iter().enumerate().take(RECENT_IN_MENU) {
                let _ = sub.append(&MenuItem::with_id(format!("recent.{n}"), name, *exists, None));
            }
            let _ = sub.append(&PredefinedMenuItem::separator());
            let _ = sub.append(&MenuItem::with_id("file.recent", gl_core::t("Open Recent…"), true, None));
        }
    });
}

/// The parts of the little screen in the icon of a window arrangement: x, y, width, height (0 to 1) and how dark.
type Part = (f32, f32, f32, f32, f32);

fn shape(id: &str) -> Option<Vec<Part>> {
    const F: f32 = 1.0;
    const D: f32 = 0.35;
    Some(match id {
        "window.left" => vec![(0.0, 0.0, 0.5, 1.0, F)],
        "window.right" => vec![(0.5, 0.0, 0.5, 1.0, F)],
        "window.top" => vec![(0.0, 0.0, 1.0, 0.5, F)],
        "window.bottom" => vec![(0.0, 0.5, 1.0, 0.5, F)],
        "window.topleft" => vec![(0.0, 0.0, 0.5, 0.5, F)],
        "window.topright" => vec![(0.5, 0.0, 0.5, 0.5, F)],
        "window.bottomleft" => vec![(0.0, 0.5, 0.5, 0.5, F)],
        "window.bottomright" => vec![(0.5, 0.5, 0.5, 0.5, F)],
        "window.arrlr" => vec![(0.0, 0.0, 0.5, 1.0, F), (0.5, 0.0, 0.5, 1.0, D)],
        "window.arrrl" => vec![(0.0, 0.0, 0.5, 1.0, D), (0.5, 0.0, 0.5, 1.0, F)],
        "window.arrtb" => vec![(0.0, 0.0, 1.0, 0.5, F), (0.0, 0.5, 1.0, 0.5, D)],
        "window.arrbt" => vec![(0.0, 0.0, 1.0, 0.5, D), (0.0, 0.5, 1.0, 0.5, F)],
        "window.arrq" => vec![(0.0, 0.0, 0.5, 0.5, F), (0.5, 0.0, 0.5, 0.5, D), (0.0, 0.5, 0.5, 0.5, D), (0.5, 0.5, 0.5, 0.5, D)],
        _ => return None,
    })
}

/// The icon of a window arrangement: a small screen with a frame, and the part that the window takes.
fn icon(id: &str) -> Option<Icon> {
    let parts = shape(id)?;
    let (w, h) = (36usize, 28usize);
    let mut px = vec![0u8; w * h * 4];
    // the colour reads on the light and on the dark menu
    let grey = [150u8, 150, 155];
    let mut put = |x: usize, y: usize, a: f32| {
        let i = (y * w + x) * 4;
        let a = (a * 255.0) as u8;
        if a > px[i + 3] {
            px[i..i + 3].copy_from_slice(&grey);
            px[i + 3] = a;
        }
    };
    let corner = |x: usize, y: usize| (x < 3 || x >= w - 3) && (y < 3 || y >= h - 3) && ((x.min(w - 1 - x) + y.min(h - 1 - y)) < 3);
    for y in 0..h {
        for x in 0..w {
            if corner(x, y) {
                continue;
            }
            let frame = x < 2 || y < 2 || x >= w - 2 || y >= h - 2;
            if frame {
                put(x, y, 1.0);
                continue;
            }
            // inside the frame, with a gap of 2 pixels
            let (fx, fy) = ((x as f32 - 4.0) / (w as f32 - 8.0), (y as f32 - 4.0) / (h as f32 - 8.0));
            for (px0, py0, pw, ph, a) in &parts {
                let gap = 1.0 / (w as f32 - 8.0);
                if x >= 4
                    && y >= 4
                    && x < w - 4
                    && y < h - 4
                    && fx >= *px0 + if *px0 > 0.0 { gap } else { 0.0 }
                    && fx < px0 + pw - if px0 + pw < 1.0 { gap } else { 0.0 }
                    && fy >= *py0 + if *py0 > 0.0 { gap } else { 0.0 }
                    && fy < py0 + ph - if py0 + ph < 1.0 { gap } else { 0.0 }
                {
                    put(x, y, *a);
                }
            }
        }
    }
    Icon::from_rgba(px, w as u32, h as u32).ok()
}

/// A text for a menu item: an & is a letter of the text, not the mark of a shortcut letter (that is && there).
fn literal(s: &str) -> String {
    s.replace('&', "&&")
}

/// Puts the entries of a menu data into a native submenu.
fn fill(sub: &Submenu, entries: Vec<Entry>, live: &mut Live) {
    for entry in entries {
        let _ = match entry {
            Entry::Separator => sub.append(&PredefinedMenuItem::separator()),
            Entry::Native(n) => sub.append(&native(n)),
            Entry::OpenRecent => {
                let recent = Submenu::new(gl_core::t("Open Recent"), true);
                let _ = recent.append(&MenuItem::with_id("recent.none", gl_core::t("No recent files"), false, None));
                live.recent = Some(recent.clone());
                sub.append(&recent)
            }
            Entry::Item { id, label, accel, .. } => {
                let accel = accel.and_then(|a| a.parse::<Accelerator>().ok());
                let enabled = MenuState::default().enabled(id);
                let item = MenuItem::with_id(id, gl_core::t(label), enabled, accel);
                live.items.push((id, item.clone()));
                sub.append(&item)
            }
            Entry::Header(label) => sub.append(&MenuItem::new(literal(&gl_core::t(label)), false, None)),
            Entry::Action { id, label } => match icon(id) {
                Some(i) => sub.append(&IconMenuItem::with_id(id, literal(&gl_core::t(label)), true, Some(i), None)),
                None => sub.append(&MenuItem::with_id(id, literal(&gl_core::t(label)), true, None)),
            },
            Entry::Sub { label, entries } => {
                let inner = Submenu::new(gl_core::t(label), true);
                fill(&inner, entries, live);
                sub.append(&inner)
            }
            // the open windows come after the other items: they are added when the windows are known
            Entry::Windows => {
                live.windows = Some(sub.clone());
                Ok(())
            }
        };
    }
}

/// The list of open windows at the end of the Window menu: one item for each, the one in front checked.
pub fn sync_windows(rows: &[WindowRow]) {
    LIVE.with(|l| {
        let mut l = l.borrow_mut();
        let Some(sub) = l.windows.clone() else { return };
        for old in l.window_items.drain(..) {
            let _ = sub.remove(&old);
        }
        for (n, row) in rows.iter().enumerate() {
            let item = CheckMenuItem::with_id(format!("window.show.{n}"), literal(&row.title), true, row.front, None);
            if sub.append(&item).is_ok() {
                l.window_items.push(item);
            }
        }
    });
}

pub fn build() -> Menu {
    let bar = Menu::new();
    gl_core::menu::set_sync(sync);
    gl_core::menu::set_windows_sync(sync_windows);
    let mut live = Live::default();
    for spec in menu_bar(MAC_MENU) {
        let sub = Submenu::new(gl_core::t(spec.label), true);
        fill(&sub, spec.entries, &mut live);
        let _ = bar.append(&sub);
        // (the Window menu is our own: the list of windows and the arranging are made by the program)
    }
    LIVE.with(|l| *l.borrow_mut() = live);
    bar
}

fn native(n: Native) -> PredefinedMenuItem {
    match n {
        Native::Undo => PredefinedMenuItem::undo(None),
        Native::Redo => PredefinedMenuItem::redo(None),
        Native::Cut => PredefinedMenuItem::cut(None),
        Native::Copy => PredefinedMenuItem::copy(None),
        Native::Paste => PredefinedMenuItem::paste(None),
        Native::SelectAll => PredefinedMenuItem::select_all(None),
        Native::Minimize => PredefinedMenuItem::minimize(None),
        Native::Zoom => PredefinedMenuItem::maximize(None),
        Native::Fullscreen => PredefinedMenuItem::fullscreen(None),
        Native::BringAllToFront => PredefinedMenuItem::bring_all_to_front(None),
        Native::Hide => PredefinedMenuItem::hide(None),
        Native::HideOthers => PredefinedMenuItem::hide_others(None),
        Native::ShowAll => PredefinedMenuItem::show_all(None),
        Native::Services => PredefinedMenuItem::services(None),
        Native::About => PredefinedMenuItem::about(Some("About Glyphra"), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_accelerator_in_the_menu_data_parses() {
        for mac in [true, false] {
            for e in menu_bar(mac).into_iter().flat_map(|m| m.entries) {
                if let Entry::Item { id, accel: Some(a), .. } = e {
                    assert!(a.parse::<Accelerator>().is_ok(), "{id}: {a}");
                }
            }
        }
    }
}
