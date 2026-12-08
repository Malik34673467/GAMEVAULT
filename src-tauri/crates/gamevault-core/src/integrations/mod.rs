//! Platform adapters. Each adapter is read-only and declares what it supports.

pub mod steam;
pub mod vdf;

use serde::Serialize;

/// What a platform adapter can do – the UI never offers unsupported features.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Capabilities {
    pub detection: bool,
    pub install_info: bool,
    pub launching: bool,
    pub metadata: bool,
    pub artwork: bool,
    pub achievements: bool,
    pub external_playtime: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AdapterInfo {
    pub platform_id: &'static str,
    pub available: bool,
    pub capabilities: Capabilities,
}

pub fn adapters() -> Vec<AdapterInfo> {
    vec![AdapterInfo {
        platform_id: "steam",
        available: true,
        capabilities: Capabilities {
            detection: true,
            install_info: true,
            launching: true,
            metadata: false,
            artwork: true,
            achievements: false,
            external_playtime: false,
        },
    }]
}
