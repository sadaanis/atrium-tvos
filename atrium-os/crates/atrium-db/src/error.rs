//! Error types for `atrium-db`.

use std::path::PathBuf;

use thiserror::Error;

/// Errors returned by [`crate::AtriumDb`] operations.
#[derive(Debug, Error)]
pub enum DbError {
    #[error("unable to resolve XDG_DATA_HOME or HOME for atrium.db")]
    MissingDataDir,

    #[error("filesystem error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("sqlite error: {0}")]
    Sqlite(#[from] rusqlite::Error),

    #[error("database integrity check failed: {0}")]
    IntegrityFailed(String),

    #[error("database mutex poisoned")]
    LockPoisoned,

    #[error("json serialization error: {0}")]
    Json(#[from] serde_json::Error),
}

impl DbError {
    /// Returns `true` when the error indicates SQLite file corruption or a truncated/partial
    /// journal from an unclean shutdown that can be recovered by quarantining and rebuilding.
    #[must_use]
    pub fn is_corruption_or_not_a_db(&self) -> bool {
        match self {
            Self::IntegrityFailed(_) => true,
            Self::Sqlite(err) => {
                if let rusqlite::Error::SqliteFailure(ffi_err, _) = err {
                    matches!(
                        ffi_err.code,
                        rusqlite::ErrorCode::DatabaseCorrupt
                            | rusqlite::ErrorCode::NotADatabase
                            | rusqlite::ErrorCode::SystemIoFailure
                    )
                } else {
                    let msg = err.to_string().to_ascii_lowercase();
                    msg.contains("malformed")
                        || msg.contains("not a database")
                        || msg.contains("corrupt")
                }
            }
            _ => false,
        }
    }
}
