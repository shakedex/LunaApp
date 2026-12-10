//! Luna's desktop window: the one-flow main window and its Settings view.
//!
//! Everything that can be tested without a window lives in plain modules
//! (`flow`, `launch`, `view`, `settings_edit`, `settings_store`, `backend`); `ui` binds
//! them to the Slint components in `ui/`. The text is in one place: `strings`
//! for what Rust builds, `ui/strings.slint` for the window's labels.

pub mod backdrop;
pub mod backend;
pub mod core_backend;
pub mod flow;
pub mod launch;
#[cfg(target_os = "macos")]
mod mac_menu;
pub mod moon;
pub mod settings_edit;
pub mod settings_store;
pub mod strings;
pub mod ui;
pub mod update_state;
pub mod view;
