//! Glyphra's window, built with Dioxus. All behaviour lives in `gl-core`; these components
//! show the model and turn clicks into commands.

mod ai_panel;
mod ai_tools;
mod collaboration;
mod editor;
mod help;
mod home;
mod icons;
mod open;
mod pick;
mod pipette;
mod settings;
mod shell;
mod templates;
mod windows;

/// The stylesheet (design tokens, layout, dark theme).
pub const CSS: &str = include_str!("../assets/glyphra.css");

pub use editor::{PROTOCOL as EDITOR_PROTOCOL, serve as serve_editor};
pub use shell::{Root, RootProps, run, set_window_config, system_opened};
pub use windows::{all_closing, window_closing};
