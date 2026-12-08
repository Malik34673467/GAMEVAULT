//! Error types shared by all core services.
//!
//! Every error carries a stable machine-readable `code`. The frontend maps
//! that code to a translated, user-friendly message; technical details are
//! only written to the log.

use serde::Serialize;

pub type CoreResult<T> = Result<T, CoreError>;

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("database error: {0}")]
    Database(#[from] rusqlite::Error),

    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),

    #[error("serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("{entity} {id} not found")]
    NotFound { entity: &'static str, id: String },

    /// Input rejected by validation. `reason` is a stable key, e.g. `title_empty`.
    #[error("invalid {field}: {reason}")]
    Validation {
        field: &'static str,
        reason: &'static str,
    },

    /// An identical record already exists.
    #[error("duplicate of existing record {existing_id}")]
    Duplicate {
        existing_id: i64,
        existing_title: String,
    },

    /// A record that *might* be the same exists; caller may confirm and retry.
    #[error("possible duplicate of record {existing_id}")]
    PossibleDuplicate {
        existing_id: i64,
        existing_title: String,
    },

    #[error("migration failed: {0}")]
    Migration(String),

    #[error(
        "database was created by a newer GAMEVAULT version (schema {found}, supported {supported})"
    )]
    SchemaTooNew { found: i64, supported: i64 },

    #[error("launch failed: {0}")]
    Launch(&'static str),

    #[error("action already in progress")]
    Busy,
}

impl CoreError {
    pub fn not_found(entity: &'static str, id: impl ToString) -> Self {
        CoreError::NotFound {
            entity,
            id: id.to_string(),
        }
    }

    pub fn validation(field: &'static str, reason: &'static str) -> Self {
        CoreError::Validation { field, reason }
    }

    pub fn code(&self) -> &'static str {
        match self {
            CoreError::Database(_) => "database",
            CoreError::Io(e) if e.kind() == std::io::ErrorKind::PermissionDenied => "access_denied",
            CoreError::Io(e) if e.kind() == std::io::ErrorKind::NotFound => "file_not_found",
            CoreError::Io(_) => "io",
            CoreError::Json(_) => "invalid_data",
            CoreError::NotFound { .. } => "not_found",
            CoreError::Validation { .. } => "validation",
            CoreError::Duplicate { .. } => "duplicate",
            CoreError::PossibleDuplicate { .. } => "possible_duplicate",
            CoreError::Migration(_) => "migration",
            CoreError::SchemaTooNew { .. } => "schema_too_new",
            CoreError::Launch(_) => "launch",
            CoreError::Busy => "busy",
        }
    }
}

/// Serializable error payload sent to the frontend.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ErrorPayload {
    pub code: String,
    /// Optional stable sub-key (validation reason, launch reason, ...)
    pub reason: Option<String>,
    pub field: Option<String>,
    pub existing_id: Option<i64>,
    pub existing_title: Option<String>,
    /// Technical message – shown only in the diagnostic area, never as main text.
    pub technical: String,
}

impl From<&CoreError> for ErrorPayload {
    fn from(e: &CoreError) -> Self {
        let mut p = ErrorPayload {
            code: e.code().to_string(),
            reason: None,
            field: None,
            existing_id: None,
            existing_title: None,
            technical: e.to_string(),
        };
        match e {
            CoreError::Validation { field, reason } => {
                p.field = Some((*field).to_string());
                p.reason = Some((*reason).to_string());
            }
            CoreError::Duplicate {
                existing_id,
                existing_title,
            }
            | CoreError::PossibleDuplicate {
                existing_id,
                existing_title,
            } => {
                p.existing_id = Some(*existing_id);
                p.existing_title = Some(existing_title.clone());
            }
            CoreError::Launch(reason) => p.reason = Some((*reason).to_string()),
            _ => {}
        }
        p
    }
}
