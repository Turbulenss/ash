use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct Entry {
    /// SHA-256 hash of file contents (hex)
    pub id: String,

    /// Original absolute or relative path
    pub original_path: String,

    /// Path inside ash object store
    pub stored_path: String,

    /// File size in bytes
    pub size: u64,

    /// When the file was removed
    pub removed_at: DateTime<Utc>,

    /// When the file was restored (if ever)
    pub restored_at: Option<DateTime<Utc>>,

    /// Optional user note
    pub note: Option<String>,
}
