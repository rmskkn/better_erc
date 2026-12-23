//! The better_erc desktop app: `ve_app`'s shell around the open projects ([`session`]) and the [`views`] of them,
//! which are drawn with the parts in [`draw`].

#![warn(clippy::all, rust_2018_idioms)]

mod app;
pub mod draw;
mod item_findings;
mod open_dialog;
pub mod pages;
mod panels;
pub mod session;
mod summary;
mod task;
pub mod views;

pub use app::{AppOptions, BetterErcApp, shell_options};

/// The app's id: the Wayland app id (the window's class), the launcher's `StartupWMClass` and icon name
/// (`deploy/better_erc.desktop`, installed by `just install`)
pub const APP_ID: &str = "better_erc";

/// The app's name in its bars, its window title and its dialogs
pub const TITLE: &str = "Better ERC";

/// The name eframe kept the saved state under before the app had an id (`~/.local/share/bettererc`), still used so
/// the saved state stays
pub const STORAGE_NAME: &str = "Better ERC";

/// The app's icon, 256 px
pub const ICON_PNG: &[u8] = include_bytes!("../assets/icon-256.png");
