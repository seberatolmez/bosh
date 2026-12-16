//! Non-blocking directory snapshot cache with strict timeouts and truncation markers.
//!
//! Directory reads run on a dedicated background worker (Phase 2) so hung
//! network mounts (such as NFS or sshfs) never freeze the interactive terminal.
//! Phase 1 defines the [`DirReader`] abstraction and bounded [`SyncFsDirReader`].

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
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
    /// Directory did not exist or could not be opened.
    IoError,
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

/// Abstraction for listing directory contents, enabling deterministic mock testing.
pub trait DirReader {
    /// Reads a bounded snapshot of `dir`.
    fn read_dir(&self, dir: &Path) -> DirSnapshot;

    /// Checks whether `dir` exists and is traversable (e.g. `0711` parent directories).
    fn dir_exists(&self, dir: &Path) -> bool {
        !matches!(
            self.read_dir(dir).completeness,
            SnapshotCompleteness::Incomplete(IncompleteReason::IoError)
        )
    }
}

/// Synchronous bounded directory reader capped at [`MAX_DIR_ENTRIES`].
#[derive(Debug, Clone, Copy, Default)]
pub struct SyncFsDirReader;

impl DirReader for SyncFsDirReader {
    fn read_dir(&self, dir: &Path) -> DirSnapshot {
        read_dir_bounded(dir, MAX_DIR_ENTRIES)
    }

    fn dir_exists(&self, dir: &Path) -> bool {
        dir.is_dir()
    }
}

/// Reads up to `max_entries` from `dir`, preserving completeness flags.
#[must_use]
pub fn read_dir_bounded(dir: &Path, max_entries: usize) -> DirSnapshot {
    let iter = match fs::read_dir(dir) {
        Ok(it) => it,
        Err(err) => {
            let reason = if err.kind() == ErrorKind::PermissionDenied {
                IncompleteReason::PermissionDenied
            } else {
                IncompleteReason::IoError
            };
            return DirSnapshot {
                path: dir.to_path_buf(),
                entries: Vec::new(),
                completeness: SnapshotCompleteness::Incomplete(reason),
            };
        }
    };

    let mut entries = Vec::new();
    let mut completeness = SnapshotCompleteness::Complete;

    for item in iter {
        let Ok(entry) = item else {
            completeness = SnapshotCompleteness::Incomplete(IncompleteReason::IoError);
            continue;
        };
        if entries.len() >= max_entries {
            completeness = SnapshotCompleteness::Incomplete(IncompleteReason::Truncated);
            break;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_dir = entry.file_type().is_ok_and(|ft| {
            if ft.is_dir() {
                true
            } else if ft.is_symlink() {
                fs::metadata(entry.path()).is_ok_and(|m| m.is_dir())
            } else {
                false
            }
        });
        entries.push(DirEntryMeta { name, is_dir });
    }

    entries.sort_by(|a, b| a.name.cmp(&b.name));

    DirSnapshot {
        path: dir.to_path_buf(),
        entries,
        completeness,
    }
}
