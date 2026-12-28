//! GAMEVAULT core: database, migrations and services.
//!
//! This crate has no dependency on Tauri or the UI. The desktop layer
//! (`src-tauri/src`) only translates commands into calls to these services.

pub mod db;
pub mod error;
pub mod http;
pub mod integrations;
pub mod launchers;
pub mod models;
pub mod paths;
pub mod tracking;

pub mod services {
    pub mod achievements;
    pub mod archive;
    pub mod artwork;
    pub mod automation;
    pub mod backup;
    pub mod challenges;
    pub mod collections;
    pub mod designs;
    pub mod discord;
    pub mod dlc;
    pub mod downloads;
    pub mod guardian;
    pub mod hardware;
    pub mod import;
    pub mod launch;
    pub mod library;
    pub mod media;
    pub mod mod_detect;
    pub mod mod_import;
    pub mod mod_watch;
    pub mod moments;
    pub mod notifications;
    pub mod platforms;
    pub mod power;
    pub mod provider;
    pub mod remote;
    pub mod remote_log;
    pub mod roblox;
    pub mod saves_mods;
    pub mod screen;
    pub mod series;
    pub mod settings;
    pub mod stats;
    pub mod steam;
    pub mod storage;
    pub mod transfer;
    pub mod year;
}

pub use db::Database;
pub use error::{CoreError, CoreResult, ErrorPayload};
pub use sysinfo;
