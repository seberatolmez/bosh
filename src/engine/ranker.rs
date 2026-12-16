//! Suggestion ranking and combination across history, command, and path engines.

use std::path::Path;

use crate::engine::command::{CommandIndex, MAX_COMMAND_CANDIDATES};
use crate::engine::history::HistoryStore;
use crate::engine::path::{resolve_path_candidates, DEFAULT_BEAM_WIDTH};
use crate::fs_cache::DirReader;
use crate::parser::roles::{is_destructive_command, ArgRole};
use crate::parser::tokenizer::{analyze_line, TokenPosition};

/// Kind of suggestion produced for the active prompt line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SuggestionKind {
    /// Full-line prefix continuation from command history (`→`).
    HistorySuffix(String),
    /// In-place token completion without typo correction (`Tab` / `→`).
    TokenCompletion(String),
    /// In-place typo correction for a command or path (`Tab`).
    TypoFix {
        /// Replacement string for the active token.
        replacement: String,
        /// Whether the command is marked destructive (`⚠`).
        destructive: bool,
    },
}

/// Complete suggestion result returned to the prompt editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    /// Primary suggestion displayed inline as ghost text.
    pub kind: SuggestionKind,
    /// Unicode scalar (`char`) range `(start, end)` in the line to replace for token suggestions.
    pub token_char_range: (usize, usize),
    /// Ranked candidates (up to 5) available for cycling on double `Tab`.
    pub candidates: Vec<String>,
}

/// Computes the best suggestion for `line` at `cursor_chars`.
#[must_use]
pub fn suggest(
    line: &str,
    cursor_chars: usize,
    base_cwd: &Path,
    home_dir: Option<&Path>,
    history: &HistoryStore,
    commands: &CommandIndex,
    reader: &dyn DirReader,
) -> Option<Suggestion> {
    if line.trim().is_empty() {
        return None;
    }

    let at_end = cursor_chars >= line.chars().count();
    let ctx = analyze_line(line, cursor_chars, base_cwd, home_dir);

    let history_suffix = if at_end {
        history.suggest_prefix(line).map(ToString::to_string)
    } else {
        None
    };

    // 1. Command position (when not a slash path).
    if ctx.position == TokenPosition::Command && !ctx.token.contains('/') {
        let matches = commands.suggest(&ctx.token, MAX_COMMAND_CANDIDATES);
        if let Some(best) = matches.first() {
            let best_name = best.name.clone();
            let best_is_typo = best.is_typo;
            let candidates: Vec<String> = matches.into_iter().map(|m| m.name).collect();

            if best_is_typo {
                let destructive = is_destructive_command(&best_name);
                return Some(Suggestion {
                    kind: SuggestionKind::TypoFix {
                        replacement: best_name,
                        destructive,
                    },
                    token_char_range: ctx.char_range,
                    candidates,
                });
            }
            if best_name == ctx.token {
                return history_suffix.map(|suffix| Suggestion {
                    kind: SuggestionKind::HistorySuffix(suffix),
                    token_char_range: ctx.char_range,
                    candidates: Vec::new(),
                });
            }
            if let Some(suffix) = history_suffix {
                return Some(Suggestion {
                    kind: SuggestionKind::HistorySuffix(suffix),
                    token_char_range: ctx.char_range,
                    candidates,
                });
            }
            return Some(Suggestion {
                kind: SuggestionKind::TokenCompletion(best_name),
                token_char_range: ctx.char_range,
                candidates,
            });
        }
    }

    // 2. Local path completion / mid-path typo fix.
    let role_and_destructive = match &ctx.position {
        TokenPosition::Argument {
            role, destructive, ..
        } => Some((*role, *destructive)),
        TokenPosition::Redirection { role } => Some((*role, false)),
        TokenPosition::Command if ctx.eligible_for_path_fix => Some((ArgRole::Executable, false)),
        TokenPosition::Command | TokenPosition::Opaque => None,
    };

    if ctx.eligible_for_path_fix {
        if let Some((role, destructive)) = role_and_destructive {
            let res = resolve_path_candidates(
                &ctx.token,
                &ctx.virtual_cwd,
                home_dir,
                role,
                reader,
                DEFAULT_BEAM_WIDTH,
            );
            if let Some(first) = res.candidates.first() {
                if res.is_typo_fix {
                    return Some(Suggestion {
                        kind: SuggestionKind::TypoFix {
                            replacement: first.clone(),
                            destructive,
                        },
                        token_char_range: ctx.char_range,
                        candidates: res.candidates,
                    });
                }
                if let Some(suffix) = history_suffix {
                    return Some(Suggestion {
                        kind: SuggestionKind::HistorySuffix(suffix),
                        token_char_range: ctx.char_range,
                        candidates: res.candidates,
                    });
                }
                if !res.exact_match_exists || first.trim_end_matches('/') != ctx.token {
                    return Some(Suggestion {
                        kind: SuggestionKind::TokenCompletion(first.clone()),
                        token_char_range: ctx.char_range,
                        candidates: res.candidates,
                    });
                }
                return None;
            }
        }
    }

    // 3. Fallback to pure history prefix ghost when at EOL (e.g. `systemctl status ng`).
    history_suffix.map(|suffix| Suggestion {
        kind: SuggestionKind::HistorySuffix(suffix),
        token_char_range: ctx.char_range,
        candidates: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::PathBuf;

    use super::*;
    use crate::fs_cache::{DirEntryMeta, DirSnapshot, IncompleteReason, SnapshotCompleteness};

    struct MemFs {
        dirs: HashMap<PathBuf, DirSnapshot>,
    }

    impl MemFs {
        fn new() -> Self {
            Self {
                dirs: HashMap::new(),
            }
        }

        fn add(&mut self, dir: &str, entries: &[(&str, bool)]) {
            let p = PathBuf::from(dir);
            self.dirs.insert(
                p.clone(),
                DirSnapshot {
                    path: p,
                    entries: entries
                        .iter()
                        .map(|(n, is_dir)| DirEntryMeta {
                            name: (*n).to_string(),
                            is_dir: *is_dir,
                        })
                        .collect(),
                    completeness: SnapshotCompleteness::Complete,
                },
            );
        }
    }

    impl DirReader for MemFs {
        fn read_dir(&self, dir: &Path) -> DirSnapshot {
            self.dirs.get(dir).cloned().unwrap_or_else(|| DirSnapshot {
                path: dir.to_path_buf(),
                entries: Vec::new(),
                completeness: SnapshotCompleteness::Incomplete(IncompleteReason::IoError),
            })
        }
    }

    #[test]
    fn ranks_typo_fixes_destructive_flags_chained_cd_and_history() {
        let mut fs = MemFs::new();
        fs.add("/", &[("opt", true)]);
        fs.add("/opt", &[("dspace9", true), ("nginx", true)]);
        fs.add("/opt/dspace9", &[("repos", true), ("log_old", false)]);
        fs.add("/opt/dspace9/repos", &[("config", true)]);

        let mut hist = HistoryStore::new();
        hist.push("systemctl status nginx");
        hist.push("grep -i error /var/log/syslog");

        let cmds = CommandIndex::from_parts(
            ["cat", "cd", "grep", "rm", "systemctl"]
                .into_iter()
                .map(ToString::to_string),
            hist.command_frequencies(),
        );

        let base = Path::new("/opt");

        // 1. Mid-path typo fix
        let mid = suggest(
            "cd /opt/dsoace9/reps/confg",
            26,
            base,
            None,
            &hist,
            &cmds,
            &fs,
        );
        assert_eq!(
            mid.as_ref().map(|s| &s.kind),
            Some(&SuggestionKind::TypoFix {
                replacement: "/opt/dspace9/repos/config/".to_string(),
                destructive: false,
            })
        );

        // 2. Destructive rm typo fix carries destructive = true
        let rm_fix = suggest("rm /opt/dspace9/log_od", 22, base, None, &hist, &cmds, &fs);
        assert_eq!(
            rm_fix.as_ref().map(|s| &s.kind),
            Some(&SuggestionKind::TypoFix {
                replacement: "/opt/dspace9/log_old".to_string(),
                destructive: true,
            })
        );

        // 3. Chained `cd` resolves second command's relative path
        let chained = suggest("cd dspace9 && ls reps", 21, base, None, &hist, &cmds, &fs);
        assert_eq!(
            chained.as_ref().map(|s| &s.kind),
            Some(&SuggestionKind::TypoFix {
                replacement: "repos/".to_string(),
                destructive: false,
            })
        );

        // 4. Command typo fix (`gerp` -> `grep`)
        let cmd_fix = suggest("gerp", 4, base, None, &hist, &cmds, &fs);
        assert_eq!(
            cmd_fix.as_ref().map(|s| &s.kind),
            Some(&SuggestionKind::TypoFix {
                replacement: "grep".to_string(),
                destructive: false,
            })
        );

        // 5. History suffix ghost on clean prefix
        let hist_ghost = suggest("systemctl st", 12, base, None, &hist, &cmds, &fs);
        assert_eq!(
            hist_ghost.as_ref().map(|s| &s.kind),
            Some(&SuggestionKind::HistorySuffix("atus nginx".to_string()))
        );

        // 6. Unknown command non-path arg yields nothing (Yield to Bash)
        let yield_git = suggest("git checkout mai", 16, base, None, &hist, &cmds, &fs);
        assert_eq!(yield_git, None);
    }

    #[test]
    fn exact_command_match_does_not_attach_prefix_siblings_to_candidates() {
        let fs = MemFs::new();
        let mut hist = HistoryStore::new();
        hist.push("docker logs -f api");
        let cmds = CommandIndex::from_parts(
            ["docker", "docker-proxy", "dockerd"]
                .into_iter()
                .map(ToString::to_string),
            hist.command_frequencies(),
        );

        let sugg = suggest("docker", 6, Path::new("/"), None, &hist, &cmds, &fs);
        assert_eq!(
            sugg,
            Some(Suggestion {
                kind: SuggestionKind::HistorySuffix(" logs -f api".to_string()),
                token_char_range: (0, 6),
                candidates: Vec::new(),
            })
        );
    }
}
