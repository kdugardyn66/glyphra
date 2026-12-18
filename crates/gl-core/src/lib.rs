//! Glyphra's model. Every user action is a [`Command`] run by [`AppModel::dispatch`], which
//! returns [`Effect`]s (dialogs, quit) for the platform layer to carry out. Nothing in this
//! crate knows about Dioxus.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod chat;
pub mod files;
pub mod i18n;
pub mod menu;
pub mod model;
pub mod models_api;
pub mod preview;
pub mod providers;
pub mod region;

pub use files::{FileTemplate, OPENABLE};
pub use i18n::{LANGUAGES, t, tr, tx};
pub use menu::{command_for_menu_id, menu_bar};
pub use model::{
    AddModelForm, AppModel, Command, ConnectedProvider, CustomProviderForm, Effect, Fresh, GeneralDraft, HelpTopic, McpEditor, ModelChoice,
    Notice, NoticeKind, Page, Row, SettingsSection, Step, TEMPLATES_PER_PAGE, Tab, TemplateView, TemplatesState, init_language,
};
