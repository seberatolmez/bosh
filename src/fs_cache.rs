//! Non-blocking directory snapshot cache with strict timeouts and truncation markers.
//!
//! Directory reads run on a dedicated background worker so hung network mounts
//! (such as NFS or sshfs) never freeze the interactive terminal.

use std::path::PathBuf;
use std::time::Duration;

/// Default maximum directory entries read per directory snapshot.
pub const MAX_DIR_ENTRIES: usize = 5_000;

/// Default time-to-live for cached directory snapshots.
pub const DEFAULT_CACHE_TTL: Duration = Duration::from_secs(2);

/// Status of a directory snapshot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotCompleteness {
    /// Every entry in the directory was read successfully.
    Complete,
    /// Directory could not be fully read (permission denied, entry cap, or I/O timeout).
    Incomplete(IncompleteReason),
}

/// Reason a directory snapshot is incomplete; suppresses typo correction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IncompleteReason {
    /// `EACCES` / `EPERM` while reading the directory.
    PermissionDenied,
    /// Directory exceeded [`MAX_DIR_ENTRIES`].
    Truncated,
    /// Background `readdir` exceeded the latency budget.
    Timeout,
}

/// Lightweight metadata for a single directory entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntryMeta {
    /// Entry name without parent path.
    pub name: String,
    /// Whether this entry resolves to a directory.
    pub is_dir: bool,
}

/// Cached listing of a single directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirSnapshot {
    /// Canonical or logical path of the directory.
    pub path: PathBuf,
    /// Collected entries (capped at [`MAX_DIR_ENTRIES`]).
    pub entries: Vec<DirEntryMeta>,
    /// Completeness flag; typo correction must be suppressed unless `Complete`.
    pub completeness: SnapshotCompleteness,
}
