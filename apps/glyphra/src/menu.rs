//! The native menu bar, built from `gl_core::menu_bar`. macOS shows it at the top of the
//! screen, Linux and Windows at the top of the window. Item ids are the ids in `gl_core`, so a
//! click arrives in the window as a command.

use dioxus::desktop::muda::{Menu, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu, accelerator::Accelerator};
use gl_core::menu::{Entry, MenuState, Native, RECENT_IN_MENU, menu_bar};
use std::cell::RefCell;

/// The items that follow the state of the window in front.
#[derive(Default)]
struct Live {
    items: Vec<(&'static str, MenuItem)>,
    recent: Option<Submenu>,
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

pub fn build() -> Menu {
    let bar = Menu::new();
    gl_core::menu::set_sync(sync);
    let mut live = Live::default();
    for spec in menu_bar(cfg!(target_os = "macos")) {
        let sub = Submenu::new(gl_core::t(spec.label), true);
        for entry in spec.entries {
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
            };
        }
        let _ = bar.append(&sub);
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
