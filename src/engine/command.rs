//! Command name indexer (`$PATH` executables, Bash builtins, and aliases).

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap};
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::Path;

use crate::engine::distance;

/// Maximum number of command candidates returned.
pub const MAX_COMMAND_CANDIDATES: usize = 5;

/// Common Bash builtins included in the command index by default.
pub const BASH_BUILTINS: [&str; 33] = [
    ".", "alias", "bg", "bind", "builtin", "cd", "command", "declare", "dirs", "echo", "enable",
    "eval", "exec", "exit", "export", "fg", "hash", "history", "jobs", "kill", "local", "popd",
    "printf", "pushd", "pwd", "read", "readonly", "set", "shift", "source", "type", "ulimit",
    "unset",
];

/// Result of matching a typed command word against [`CommandIndex`].
#[derive(Debug, Clone, PartialEq)]
pub struct CommandMatch {
    /// Matched command name.
    pub name: String,
    /// Weighted edit distance (`0.0` = exact, `0.1` = prefix, `> 0.1` = typo).
    pub score: f64,
    /// `true` when this match corrects a typo rather than completing a prefix.
    pub is_typo: bool,
}

/// Snapshot of known executable command names and history frequency weights.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandIndex {
    commands: Vec<String>,
    frequencies: HashMap<String, usize>,
}

impl CommandIndex {
    /// Creates an empty command index.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds an index from an explicit iterator of command names and frequency map.
    #[must_use]
    pub fn from_parts<I>(commands: I, frequencies: HashMap<String, usize>) -> Self
    where
        I: IntoIterator<Item = String>,
    {
        let set: BTreeSet<String> = commands.into_iter().filter(|c| !c.is_empty()).collect();
        Self {
            commands: set.into_iter().collect(),
            frequencies,
        }
    }

    /// Scans `$PATH` entries combined with Bash builtins, aliases, and history frequencies.
    #[must_use]
    pub fn from_env_path(
        path_var: Option<&OsStr>,
        aliases: &[String],
        frequencies: HashMap<String, usize>,
    ) -> Self {
        let mut names = BTreeSet::new();
        for builtin in BASH_BUILTINS {
            names.insert(builtin.to_string());
        }
        for alias in aliases {
            if !alias.is_empty() {
                names.insert(alias.clone());
            }
        }
        if let Some(raw_path) = path_var {
            for dir in env::split_paths(raw_path) {
                collect_executables_in_dir(&dir, &mut names);
            }
        }
        Self {
            commands: names.into_iter().collect(),
            frequencies,
        }
    }

    /// Updates history frequency weights used to break equal-score ties.
    pub fn set_frequencies(&mut self, frequencies: HashMap<String, usize>) {
        self.frequencies = frequencies;
    }

    /// Increments the frequency weight of a single executed command.
    pub fn record_usage(&mut self, command: &str) {
        if command.is_empty() {
            return;
        }
        let count = self.frequencies.entry(command.to_string()).or_insert(0);
        *count += 1;
    }

    /// Returns the number of indexed commands.
    #[must_use]
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    /// Returns `true` if no commands have been indexed yet.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// Suggests matching commands for `query`, ranked by weighted distance then
    /// descending history frequency.
    #[must_use]
    pub fn suggest(&self, query: &str, max_results: usize) -> Vec<CommandMatch> {
        if query.is_empty() || max_results == 0 {
            return Vec::new();
        }

        let query_chars = query.chars().count();
        let mut matches = Vec::new();
        for cmd in &self.commands {
            if let Some(cost) = distance::score(query, cmd) {
                if cost > 0.1 && query_chars < 2 {
                    continue;
                }
                matches.push(CommandMatch {
                    name: cmd.clone(),
                    score: cost,
                    is_typo: cost > 0.1,
                });
            }
        }

        matches.sort_by(|a, b| {
            a.score
                .partial_cmp(&b.score)
                .unwrap_or(Ordering::Equal)
                .then_with(|| {
                    let fa = self.frequencies.get(&a.name).copied().unwrap_or(0);
                    let fb = self.frequencies.get(&b.name).copied().unwrap_or(0);
                    fb.cmp(&fa)
                })
                .then_with(|| a.name.cmp(&b.name))
        });

        matches.truncate(max_results);
        matches
    }
}

fn collect_executables_in_dir(dir: &Path, out: &mut BTreeSet<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(ft) = entry.file_type() else {
            continue;
        };
        if ft.is_dir() {
            continue;
        }
        if is_executable(&entry.path()) {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.is_empty() {
                out.insert(name);
            }
        }
    }
}

#[cfg(unix)]
fn is_executable(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    fs::metadata(path).is_ok_and(|meta| meta.is_file() && (meta.permissions().mode() & 0o111 != 0))
}

#[cfg(not(unix))]
fn is_executable(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breaks_equal_distance_ties_using_history_frequency() {
        let mut freq = HashMap::new();
        freq.insert("grep".to_string(), 42);
        freq.insert("garp".to_string(), 1);

        let index = CommandIndex::from_parts(
            ["garp", "grep", "gzip", "systemctl"]
                .into_iter()
                .map(ToString::to_string),
            freq,
        );

        let matches = index.suggest("gerp", MAX_COMMAND_CANDIDATES);
        let first = matches.first();
        assert!(first.is_some());
        assert_eq!(first.map(|m| m.name.as_str()), Some("grep"));
        assert!(first.is_some_and(|m| m.is_typo));
    }

    #[test]
    fn prefers_prefix_completion_over_typo() {
        let index = CommandIndex::from_parts(
            ["systemctl", "systemd-analyze"]
                .into_iter()
                .map(ToString::to_string),
            HashMap::new(),
        );

        let matches = index.suggest("systemc", MAX_COMMAND_CANDIDATES);
        assert_eq!(
            matches.first().map(|m| (m.name.as_str(), m.is_typo)),
            Some(("systemctl", false))
        );
    }

    #[test]
    fn single_char_command_query_never_suggests_unrelated_typos() {
        let index = CommandIndex::from_parts(
            [".", "w", "cd", "cat"].into_iter().map(ToString::to_string),
            HashMap::new(),
        );
        let dot_matches = index.suggest(".", MAX_COMMAND_CANDIDATES);
        assert!(!dot_matches.iter().any(|m| m.is_typo));
        assert!(!dot_matches.iter().any(|m| m.name == "w"));

        let q_matches = index.suggest("q", MAX_COMMAND_CANDIDATES);
        assert_eq!(q_matches, Vec::<CommandMatch>::new());
    }

    #[test]
    fn common_linux_admin_typos_resolve_without_history_bias() {
        let index = CommandIndex::from_parts(
            [
                "cat",
                "chmod",
                "chfn",
                "cp",
                "curl",
                "docker",
                "dockerd",
                "dpkg-genbuildinfo",
                "egrep",
                "fgrep",
                "getcap",
                "getconf",
                "getent",
                "getopt",
                "git",
                "git-receive-pack",
                "gperf",
                "gpg-error",
                "grep",
                "gsettings",
                "ls",
                "mkdir",
                "nano",
                "pgrep",
                "pwd",
                "rgrep",
                "sleep",
                "systemctl",
                "systemd-analyze",
                "tail",
                "zgrep",
            ]
            .into_iter()
            .map(ToString::to_string),
            HashMap::new(),
        );

        for (typo, expected) in [
            ("gerp", "grep"),
            ("gti", "git"),
            ("cta", "cat"),
            ("tial", "tail"),
            ("naon", "nano"),
            ("mkdri", "mkdir"),
            ("dokcer", "docker"),
            ("systmectl", "systemctl"),
            ("chmdo", "chmod"),
            ("pdw", "pwd"),
            // Prefix (`sleep`) always outranks transposition (`ls`).
            ("sl", "sleep"),
        ] {
            let matches = index.suggest(typo, MAX_COMMAND_CANDIDATES);
            assert_eq!(
                matches.first().map(|m| m.name.as_str()),
                Some(expected),
                "for {typo:?} got {matches:?}"
            );
        }
    }
}
