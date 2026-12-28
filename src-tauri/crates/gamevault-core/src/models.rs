//! Data transfer objects shared with the frontend.
//! Mirrored in `src/types/api.ts` – keep both in sync.

use serde::{Deserialize, Deserializer, Serialize};

/// Distinguishes "field missing" (None) from "field set to null" (Some(None)).
fn double_option<'de, D, T>(de: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(de).map(Some)
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Platform {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NamedItem {
    pub id: i64,
    pub name: String,
    pub game_count: i64,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum CompletionStatus {
    #[default]
    None,
    /// "Will ich noch spielen".
    Backlog,
    /// "Noch am Spielen".
    Playing,
    /// "Noch nicht abgeschlossen" – started, put aside, not finished yet.
    Unfinished,
    Completed,
    /// "Abschließen nicht möglich" – endless / multiplayer games without an end.
    Endless,
    Abandoned,
}

impl CompletionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            CompletionStatus::None => "none",
            CompletionStatus::Backlog => "backlog",
            CompletionStatus::Playing => "playing",
            CompletionStatus::Unfinished => "unfinished",
            CompletionStatus::Completed => "completed",
            CompletionStatus::Endless => "endless",
            CompletionStatus::Abandoned => "abandoned",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "backlog" => CompletionStatus::Backlog,
            "playing" => CompletionStatus::Playing,
            "unfinished" => CompletionStatus::Unfinished,
            "completed" => CompletionStatus::Completed,
            "endless" => CompletionStatus::Endless,
            "abandoned" => CompletionStatus::Abandoned,
            _ => CompletionStatus::None,
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameSummary {
    pub id: i64,
    pub title: String,
    pub platform_id: String,
    pub is_installed: bool,
    pub is_favorite: bool,
    pub playtime_seconds: i64,
    pub last_played_at: Option<String>,
    pub added_at: String,
    pub cover_path: Option<String>,
    pub genres: Vec<String>,
    pub completion_status: CompletionStatus,
    /// Wide store image, used when no cover exists.
    pub banner_path: Option<String>,
    /// The Roblox app entry, under which all Roblox experiences are grouped.
    #[serde(default)]
    pub is_roblox_app: bool,
    /// Mods that are switched on right now (0 = not modded).
    pub mods_active: i64,
    /// How long the main story takes, if entered.
    pub beat_minutes: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LaunchSettings {
    pub executable_path: String,
    #[serde(default)]
    pub arguments: Option<String>,
    #[serde(default)]
    pub working_dir: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameDetails {
    #[serde(flatten)]
    pub summary: GameSummary,
    pub description: Option<String>,
    pub developer: Option<String>,
    pub publisher: Option<String>,
    pub release_date: Option<String>,
    pub install_path: Option<String>,
    pub size_bytes: Option<i64>,
    pub launch: Option<LaunchSettings>,
    /// Launcher link (e.g. `steam://rungameid/359550`). Preferred over the executable for starting.
    pub launch_uri: Option<String>,
    pub tags: Vec<String>,
    pub rating: Option<i64>,
    pub notes: Option<String>,
    pub background_path: Option<String>,
    pub logo_path: Option<String>,
    pub collection_ids: Vec<i64>,
    /// Playtime tracking for this game (on by default).
    pub tracking_enabled: bool,
    /// Extra process names mapped to this game by the user.
    pub process_names: Vec<String>,
    pub session_count: i64,
    pub updated_at: String,
    /// Playtime recorded by GAMEVAULT itself.
    pub tracked_seconds: i64,
    /// Playtime the launcher reports (e.g. Steam), if known.
    pub external_playtime_seconds: Option<i64>,
    pub external_last_played_at: Option<String>,
    /// ID on the platform (Steam App ID …) for imported games.
    pub platform_game_id: Option<String>,
}

/// Input for manually adding a game or editing its library data.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GameInput {
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub developer: Option<String>,
    #[serde(default)]
    pub publisher: Option<String>,
    /// ISO date `YYYY-MM-DD` or year `YYYY`.
    #[serde(default)]
    pub release_date: Option<String>,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub launch: Option<LaunchSettings>,
    #[serde(default)]
    pub launch_uri: Option<String>,
}

/// Personal values – never overwritten by imports.
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PersonalUpdate {
    #[serde(default, deserialize_with = "double_option")]
    pub rating: Option<Option<i64>>,
    #[serde(default, deserialize_with = "double_option")]
    pub notes: Option<Option<String>>,
    #[serde(default)]
    pub completion_status: Option<CompletionStatus>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub tracking_enabled: Option<bool>,
    #[serde(default)]
    pub process_names: Option<Vec<String>>,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum SortField {
    #[default]
    Title,
    LastPlayed,
    Playtime,
    Added,
    Platform,
    Installed,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq, Default)]
#[serde(rename_all = "camelCase")]
pub enum SortDir {
    #[default]
    Asc,
    Desc,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct GameQuery {
    #[serde(default)]
    pub search: Option<String>,
    /// `Some(true)` installed only, `Some(false)` not installed only.
    #[serde(default)]
    pub installed: Option<bool>,
    #[serde(default)]
    pub favorites_only: bool,
    /// Played within the last 14 days.
    #[serde(default)]
    pub recently_played: bool,
    /// Added within the last 14 days.
    #[serde(default)]
    pub recently_added: bool,
    #[serde(default)]
    pub platforms: Vec<String>,
    #[serde(default)]
    pub genre_ids: Vec<i64>,
    #[serde(default)]
    pub tag_ids: Vec<i64>,
    #[serde(default)]
    pub collection_id: Option<i64>,
    #[serde(default)]
    pub min_playtime_minutes: Option<i64>,
    #[serde(default)]
    pub max_playtime_minutes: Option<i64>,
    #[serde(default)]
    pub sort: SortField,
    #[serde(default)]
    pub sort_dir: SortDir,
    #[serde(default)]
    pub limit: Option<i64>,
    /// Shows Roblox experiences only under the Roblox app (unless searched or filtered for Roblox).
    #[serde(default)]
    pub group_roblox: bool,
    /// Only games with one of these statuses (empty = all).
    #[serde(default)]
    pub statuses: Vec<CompletionStatus>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MostPlayed {
    pub game_id: i64,
    pub title: String,
    pub playtime_seconds: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LibraryOverview {
    pub total_games: i64,
    pub installed_games: i64,
    pub favorite_games: i64,
    pub total_playtime_seconds: i64,
    pub games_played_this_week: i64,
    pub most_played: Option<MostPlayed>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Collection {
    pub id: i64,
    pub name: String,
    pub sort_order: i64,
    pub game_count: i64,
    pub cover_game_id: Option<i64>,
    /// Cover of the chosen (or first) game, used as collection artwork.
    pub cover_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Notification {
    pub id: i64,
    pub kind: String,
    pub params: serde_json::Value,
    pub is_read: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ExecutableCheck {
    pub path: String,
    pub suggested_title: String,
    pub working_dir: Option<String>,
    pub existing_game_id: Option<i64>,
    /// Set when the executable belongs to a Steam game: start it through Steam instead.
    pub suggested_uri: Option<String>,
    pub launcher_title: Option<String>,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ArtworkKind {
    Cover,
    Background,
}

impl ArtworkKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ArtworkKind::Cover => "cover",
            ArtworkKind::Background => "background",
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: i64,
    pub game_id: i64,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub duration_seconds: Option<i64>,
    /// running | completed | recovered | corrected
    pub status: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RunningGame {
    pub game_id: i64,
    pub session_id: i64,
    pub started_at_unix: i64,
}
