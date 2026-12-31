//! Everything the shell decides without asking Windows. All of it is unit-tested.
pub mod agents;
pub mod battery;
pub mod calc;
pub mod codes;
pub mod config;
pub mod date;
pub mod edit;
pub mod feeds;
pub mod i18n;
pub mod ics;
pub mod layout;
pub mod lock;
pub mod notify_filter;
pub mod quickadd;
pub mod release;
pub mod removal;
pub mod search;
pub mod stash;
pub mod store;
pub mod tasks;
pub mod toast;
pub mod tray_menu;
pub mod usage;

pub use smooth_shapes::{color, geom, rect, Rect};

/// The one place the product name lives.
pub const APP: &str = "Smooth";
/// Own data folder under `%LOCALAPPDATA%`, kept apart from the original Smooth.
pub const DATA_DIR: &str = "SmoothSysbar";
/// Own settings file inside [`DATA_DIR`], kept apart from `config.toml`.
pub const CONFIG_FILE: &str = "smoothSysbar.toml";
/// Environment variable that overrides the data folder, for tests and portable use.
pub const HOME_VAR: &str = "SMOOTHSYSBAR_HOME";
