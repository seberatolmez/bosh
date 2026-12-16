//! Mid-path beam search resolver (`K = 3`) with safe shell quoting.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use crate::engine::distance;
use crate::fs_cache::{DirReader, SnapshotCompleteness};
use crate::parser::roles::ArgRole;

/// Beam width per path segment.
pub const DEFAULT_BEAM_WIDTH: usize = 3;

/// Maximum number of candidates returned for double-Tab selection.
pub const MAX_PATH_CANDIDATES: usize = 5;

/// Result of resolving a local path token against cached directory listings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathResolution {
    /// Ranked shell-ready path candidates (best first, up to [`MAX_PATH_CANDIDATES`]).
    pub candidates: Vec<String>,
    /// `true` if the best match required a typo fix (rather than pure prefix/exact).
    pub is_typo_fix: bool,
    /// `true` if the raw token already matches an existing path with no completion needed.
    pub exact_match_exists: bool,
}

#[derive(Debug, Clone)]
struct BeamNode {
    fs_path: PathBuf,
    display_segments: Vec<String>,
    total_cost: f64,
    used_typo: bool,
    had_incomplete: bool,
}

#[derive(Debug, Clone)]
enum PrefixStyle {
    Root,
    Home,
    DotSlash,
    Relative,
}

/// Resolves `raw_token` against `virtual_cwd` (or `home_dir` for `~/`) using
/// mid-path beam search (`K = beam_width`).
#[must_use]
pub fn resolve_path_candidates(
    raw_token: &str,
    virtual_cwd: &Path,
    home_dir: Option<&Path>,
    role: ArgRole,
    reader: &dyn DirReader,
    beam_width: usize,
) -> PathResolution {
    let beam_k = beam_width.max(1);
    let (style, start_fs, segments, trailing_slash) =
        split_token_segments(raw_token, virtual_cwd, home_dir);

    // Handle bare `~` or empty token with no segments cleanly.
    if raw_token == "~" {
        return PathResolution {
            candidates: vec!["~/".to_string()],
            is_typo_fix: false,
            exact_match_exists: false,
        };
    }

    let mut beam = vec![BeamNode {
        fs_path: start_fs,
        display_segments: Vec::new(),
        total_cost: 0.0,
        used_typo: false,
        had_incomplete: false,
    }];

    // If trailing slash was typed (`cd /opt/dsoace9/`), all segments are directory segments
    // and we want the corrected directory itself (or prefix matches if empty final).
    let dir_segment_count = if trailing_slash {
        segments.len()
    } else {
        segments.len().saturating_sub(1)
    };

    for seg in segments.iter().take(dir_segment_count) {
        beam = advance_dir_segment(&beam, seg, reader, beam_k);
        if beam.is_empty() {
            return PathResolution {
                candidates: Vec::new(),
                is_typo_fix: false,
                exact_match_exists: false,
            };
        }
    }

    if trailing_slash {
        return finish_trailing_slash(&beam, &style);
    }

    let final_seg = segments.last().map_or("", String::as_str);

    // For NewTarget (`mkdir`, `touch`, `>`): NEVER typo-fix the final segment;
    // only return a fix if an intermediate parent directory had a typo.
    if role == ArgRole::NewTarget {
        return finish_new_target(&beam, &style, final_seg);
    }

    if final_seg == "." || final_seg == ".." {
        let mut exact_exists = false;
        let mut candidates = Vec::new();
        for node in &beam {
            let candidate_fs = node.fs_path.join(final_seg);
            if candidate_fs.exists() {
                exact_exists = true;
            }
            let mut segs = node.display_segments.clone();
            segs.push(final_seg.to_string());
            candidates.push(format_display_path(&style, &segs, true));
        }
        return PathResolution {
            candidates,
            is_typo_fix: beam.first().is_some_and(|n| n.used_typo),
            exact_match_exists: exact_exists,
        };
    }

    finish_final_segment(&beam, &style, final_seg, role, reader)
}

fn split_token_segments(
    raw_token: &str,
    virtual_cwd: &Path,
    home_dir: Option<&Path>,
) -> (PrefixStyle, PathBuf, Vec<String>, bool) {
    let trailing_slash = raw_token.ends_with('/') && raw_token != "/";
    let (style, start_fs, rest) = if let Some(after) = raw_token.strip_prefix('/') {
        (PrefixStyle::Root, PathBuf::from("/"), after)
    } else if let Some(after) = raw_token.strip_prefix("~/") {
        let home = home_dir.map_or_else(|| virtual_cwd.to_path_buf(), Path::to_path_buf);
        (PrefixStyle::Home, home, after)
    } else if let Some(after) = raw_token.strip_prefix("./") {
        (PrefixStyle::DotSlash, virtual_cwd.to_path_buf(), after)
    } else {
        (PrefixStyle::Relative, virtual_cwd.to_path_buf(), raw_token)
    };

    let segments: Vec<String> = rest
        .split('/')
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .collect();

    (style, start_fs, segments, trailing_slash)
}

fn advance_dir_segment(
    beam: &[BeamNode],
    seg: &str,
    reader: &dyn DirReader,
    beam_k: usize,
) -> Vec<BeamNode> {
    let mut next_nodes = Vec::new();

    for node in beam {
        if seg == "." || seg == ".." {
            let mut next_segs = node.display_segments.clone();
            next_segs.push(seg.to_string());
            let next_fs = if seg == ".." {
                node.fs_path
                    .parent()
                    .map_or_else(|| node.fs_path.clone(), Path::to_path_buf)
            } else {
                node.fs_path.clone()
            };
            next_nodes.push(BeamNode {
                fs_path: next_fs,
                display_segments: next_segs,
                total_cost: node.total_cost,
                used_typo: node.used_typo,
                had_incomplete: node.had_incomplete,
            });
            continue;
        }

        let snapshot = reader.read_dir(&node.fs_path);
        let is_complete = snapshot.completeness == SnapshotCompleteness::Complete;
        let mut exact_matched = false;

        for entry in snapshot.entries {
            if !entry.is_dir {
                continue;
            }
            if entry.name.starts_with('.') && !seg.starts_with('.') {
                continue;
            }
            if let Some((cost, is_typo)) = score_segment(seg, &entry.name, is_complete, false) {
                if cost == 0.0 {
                    exact_matched = true;
                }
                let mut next_segs = node.display_segments.clone();
                next_segs.push(entry.name.clone());
                next_nodes.push(BeamNode {
                    fs_path: node.fs_path.join(&entry.name),
                    display_segments: next_segs,
                    total_cost: node.total_cost + cost,
                    used_typo: node.used_typo || is_typo,
                    had_incomplete: node.had_incomplete || !is_complete,
                });
            }
        }

        // Allow traversing `0711` or truncated directories when the exact segment exists.
        if !is_complete && !exact_matched {
            let exact_child = node.fs_path.join(seg);
            if reader.dir_exists(&exact_child) {
                let mut next_segs = node.display_segments.clone();
                next_segs.push(seg.to_string());
                next_nodes.push(BeamNode {
                    fs_path: exact_child,
                    display_segments: next_segs,
                    total_cost: node.total_cost,
                    used_typo: node.used_typo,
                    had_incomplete: false,
                });
            }
        }
    }

    sort_and_truncate_beam(&mut next_nodes, beam_k);
    next_nodes
}

fn finish_trailing_slash(beam: &[BeamNode], style: &PrefixStyle) -> PathResolution {
    let mut candidates = Vec::new();
    let mut best_typo = false;
    let mut exact = false;

    for (idx, node) in beam.iter().take(MAX_PATH_CANDIDATES).enumerate() {
        if node.used_typo && node.had_incomplete {
            continue;
        }
        if idx == 0 {
            best_typo = node.used_typo;
            exact = !node.used_typo;
        }
        candidates.push(format_display_path(style, &node.display_segments, true));
    }

    PathResolution {
        candidates,
        is_typo_fix: best_typo,
        exact_match_exists: exact,
    }
}

fn finish_new_target(beam: &[BeamNode], style: &PrefixStyle, final_seg: &str) -> PathResolution {
    let mut candidates = Vec::new();
    for node in beam.iter().take(MAX_PATH_CANDIDATES) {
        if !node.used_typo || node.had_incomplete {
            continue;
        }
        let mut segs = node.display_segments.clone();
        if !final_seg.is_empty() {
            segs.push(final_seg.to_string());
        }
        candidates.push(format_display_path(style, &segs, final_seg.is_empty()));
    }

    PathResolution {
        is_typo_fix: !candidates.is_empty(),
        candidates,
        exact_match_exists: false,
    }
}

fn finish_final_segment(
    beam: &[BeamNode],
    style: &PrefixStyle,
    final_seg: &str,
    role: ArgRole,
    reader: &dyn DirReader,
) -> PathResolution {
    let mut scored: Vec<(f64, bool, bool, String)> = Vec::new();
    let mut exact_exists = false;

    for node in beam {
        let snapshot = reader.read_dir(&node.fs_path);
        let is_complete = snapshot.completeness == SnapshotCompleteness::Complete;
        let node_incomplete = node.had_incomplete || !is_complete;

        for entry in snapshot.entries {
            if entry.name.starts_with('.') && !final_seg.starts_with('.') {
                continue;
            }
            if role == ArgRole::ExistingDir && !entry.is_dir {
                continue;
            }
            if final_seg.is_empty() {
                if role == ArgRole::Executable
                    && !entry.is_dir
                    && !reader.is_executable_file(&node.fs_path.join(&entry.name))
                {
                    continue;
                }
                let mut segs = node.display_segments.clone();
                segs.push(entry.name.clone());
                let display = format_display_path(style, &segs, entry.is_dir);
                scored.push((node.total_cost + 0.1, node.used_typo, false, display));
                continue;
            }

            let allow_typo = match role {
                ArgRole::ExistingDir
                | ArgRole::ExistingPath
                | ArgRole::EditTarget
                | ArgRole::Executable => is_complete,
                ArgRole::CopyMove => is_complete && entry.is_dir,
                ArgRole::NewTarget | ArgRole::RemoteOrOpaque | ArgRole::Unknown => false,
            };

            if let Some((seg_cost, seg_typo)) =
                score_segment(final_seg, &entry.name, allow_typo, true)
            {
                if role == ArgRole::Executable
                    && !entry.is_dir
                    && !reader.is_executable_file(&node.fs_path.join(&entry.name))
                {
                    continue;
                }
                let total_typo = node.used_typo || seg_typo;
                // Suppress typo corrections whenever any directory on the path was incomplete.
                if total_typo && node_incomplete {
                    continue;
                }
                let is_exact = seg_cost == 0.0 && !node.used_typo;
                if is_exact {
                    exact_exists = true;
                }
                let mut segs = node.display_segments.clone();
                segs.push(entry.name.clone());
                let display = format_display_path(style, &segs, entry.is_dir);
                scored.push((node.total_cost + seg_cost, total_typo, is_exact, display));
            }
        }
    }

    scored.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.3.cmp(&b.3))
    });
    scored.dedup_by(|a, b| a.3 == b.3);

    // If an exact match already exists with no typo on parent segments, check if there are
    // also longer prefix completions (e.g. `app` when both `app` and `app_prod` exist).
    let first_is_typo = scored.first().is_some_and(|item| item.1);
    let candidates: Vec<String> = scored
        .into_iter()
        .take(MAX_PATH_CANDIDATES)
        .map(|item| item.3)
        .collect();

    PathResolution {
        candidates,
        is_typo_fix: first_is_typo,
        exact_match_exists: exact_exists,
    }
}

fn score_segment(
    query: &str,
    candidate: &str,
    allow_typo: bool,
    allow_prefix: bool,
) -> Option<(f64, bool)> {
    if query == candidate {
        return Some((0.0, false));
    }
    if allow_prefix && candidate.starts_with(query) {
        return Some((0.1, false));
    }
    if !allow_typo {
        return None;
    }
    let cost = distance::score(query, candidate)?;
    let is_typo = cost > 0.1;
    Some((cost, is_typo))
}

fn sort_and_truncate_beam(nodes: &mut Vec<BeamNode>, beam_k: usize) {
    nodes.sort_by(|a, b| {
        a.total_cost
            .partial_cmp(&b.total_cost)
            .unwrap_or(Ordering::Equal)
            .then_with(|| a.fs_path.cmp(&b.fs_path))
    });
    nodes.truncate(beam_k);
}

fn format_display_path(style: &PrefixStyle, segments: &[String], trailing_slash: bool) -> String {
    let mut joined = match style {
        PrefixStyle::Root => String::from("/"),
        PrefixStyle::Home => String::from("~/"),
        PrefixStyle::DotSlash => String::from("./"),
        PrefixStyle::Relative => String::new(),
    };

    let body = segments.join("/");
    joined.push_str(&body);

    // Keep `~/` unquoted so Bash still performs tilde expansion when the suffix is quoted.
    let quoted = if matches!(style, PrefixStyle::Home) {
        let suffix = joined.strip_prefix("~/").unwrap_or(&joined);
        if needs_shell_quoting(suffix) {
            format!("~/{}", shell_quote_if_needed(suffix))
        } else {
            joined
        }
    } else {
        shell_quote_if_needed(&joined)
    };

    if trailing_slash && !quoted.ends_with('/') {
        format!("{quoted}/")
    } else {
        quoted
    }
}

fn needs_shell_quoting(value: &str) -> bool {
    value.is_empty()
        || value.chars().any(|ch| {
            ch.is_whitespace()
                || matches!(
                    ch,
                    '$' | ';'
                        | '&'
                        | '|'
                        | '!'
                        | '*'
                        | '?'
                        | '['
                        | ']'
                        | '('
                        | ')'
                        | '{'
                        | '}'
                        | '<'
                        | '>'
                        | '\''
                        | '"'
                        | '\\'
                        | '`'
                )
        })
}

/// Safely quotes a shell argument when it contains whitespace or shell
/// metacharacters (`$`, `;`, `!`, `*`, quotes, etc.).
#[must_use]
pub fn shell_quote_if_needed(value: &str) -> String {
    if !needs_shell_quoting(value) {
        return value.to_string();
    }

    let mut quoted = String::with_capacity(value.len() + 2);
    quoted.push('\'');
    for ch in value.chars() {
        if ch == '\'' {
            quoted.push_str("'\\''");
        } else {
            quoted.push(ch);
        }
    }
    quoted.push('\'');
    quoted
}

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, HashSet};

    use super::*;
    use crate::fs_cache::{DirEntryMeta, DirSnapshot, IncompleteReason};

    struct MockDirReader {
        dirs: HashMap<PathBuf, DirSnapshot>,
        non_executables: HashSet<PathBuf>,
    }

    impl MockDirReader {
        fn new() -> Self {
            Self {
                dirs: HashMap::new(),
                non_executables: HashSet::new(),
            }
        }

        fn mark_non_executable(&mut self, path: &str) {
            self.non_executables.insert(PathBuf::from(path));
        }

        fn insert(&mut self, path: &str, entries: &[(&str, bool)], comp: SnapshotCompleteness) {
            let p = PathBuf::from(path);
            let metas = entries
                .iter()
                .map(|(name, is_dir)| DirEntryMeta {
                    name: (*name).to_string(),
                    is_dir: *is_dir,
                })
                .collect();
            self.dirs.insert(
                p.clone(),
                DirSnapshot {
                    path: p,
                    entries: metas,
                    completeness: comp,
                },
            );
        }
    }

    impl DirReader for MockDirReader {
        fn read_dir(&self, dir: &Path) -> DirSnapshot {
            self.dirs.get(dir).cloned().unwrap_or_else(|| DirSnapshot {
                path: dir.to_path_buf(),
                entries: Vec::new(),
                completeness: SnapshotCompleteness::Incomplete(IncompleteReason::IoError),
            })
        }

        fn is_executable_file(&self, path: &Path) -> bool {
            !self.non_executables.contains(path)
        }
    }

    #[test]
    fn resolves_mid_path_typo_with_beam_search() {
        let mut fs = MockDirReader::new();
        fs.insert("/", &[("opt", true)], SnapshotCompleteness::Complete);
        fs.insert(
            "/opt",
            &[("dspace9", true), ("nginx", true)],
            SnapshotCompleteness::Complete,
        );
        fs.insert(
            "/opt/dspace9",
            &[("repos", true), ("logs", true)],
            SnapshotCompleteness::Complete,
        );
        fs.insert(
            "/opt/dspace9/repos",
            &[("config", true), ("README.md", false)],
            SnapshotCompleteness::Complete,
        );

        let res = resolve_path_candidates(
            "/opt/dsoace9/reps/confg",
            Path::new("/home/user"),
            None,
            ArgRole::ExistingDir,
            &fs,
            DEFAULT_BEAM_WIDTH,
        );

        assert!(res.is_typo_fix);
        assert_eq!(
            res.candidates.first().map(String::as_str),
            Some("/opt/dspace9/repos/config/")
        );
    }

    #[test]
    fn mkdir_fixes_parent_typos_without_touching_new_target_name() {
        let mut fs = MockDirReader::new();
        fs.insert("/", &[("opt", true)], SnapshotCompleteness::Complete);
        fs.insert("/opt", &[("dspace9", true)], SnapshotCompleteness::Complete);
        fs.insert(
            "/opt/dspace9",
            &[("repos", true)],
            SnapshotCompleteness::Complete,
        );

        let res = resolve_path_candidates(
            "/opt/dsoace9/reops",
            Path::new("/opt"),
            None,
            ArgRole::NewTarget,
            &fs,
            DEFAULT_BEAM_WIDTH,
        );

        assert!(res.is_typo_fix);
        // `reops` is the new directory being created; only `/opt/dsoace9` is corrected!
        assert_eq!(
            res.candidates.first().map(String::as_str),
            Some("/opt/dspace9/reops")
        );

        let clean = resolve_path_candidates(
            "/opt/dspace9/reops",
            Path::new("/opt"),
            None,
            ArgRole::NewTarget,
            &fs,
            DEFAULT_BEAM_WIDTH,
        );
        assert_eq!(clean.candidates, Vec::<String>::new());
    }

    #[test]
    fn suppresses_typo_fixes_on_incomplete_directories() {
        let mut fs = MockDirReader::new();
        fs.insert("/", &[("opt", true)], SnapshotCompleteness::Complete);
        fs.insert(
            "/opt",
            &[("dspace9", true)],
            SnapshotCompleteness::Incomplete(IncompleteReason::Truncated),
        );

        // Typo must be suppressed when directory is Incomplete.
        let typo = resolve_path_candidates(
            "/opt/dsoace9",
            Path::new("/"),
            None,
            ArgRole::ExistingDir,
            &fs,
            DEFAULT_BEAM_WIDTH,
        );
        assert_eq!(typo.candidates, Vec::<String>::new());

        // Prefix match on visible entries is still allowed.
        let prefix = resolve_path_candidates(
            "/opt/dsp",
            Path::new("/"),
            None,
            ArgRole::ExistingDir,
            &fs,
            DEFAULT_BEAM_WIDTH,
        );
        assert!(!prefix.is_typo_fix);
        assert_eq!(prefix.candidates, vec!["/opt/dspace9/"]);
    }

    #[test]
    fn quotes_special_characters_and_keeps_tilde_expandable() {
        assert_eq!(shell_quote_if_needed("normal/path"), "normal/path");
        assert_eq!(shell_quote_if_needed("my $dir;!.txt"), "'my $dir;!.txt'");
        assert_eq!(shell_quote_if_needed("it's"), "'it'\\''s'");

        let mut fs = MockDirReader::new();
        fs.insert(
            "/home/user",
            &[("my docs", true)],
            SnapshotCompleteness::Complete,
        );
        let res = resolve_path_candidates(
            "~/my ",
            Path::new("/opt"),
            Some(Path::new("/home/user")),
            ArgRole::ExistingDir,
            &fs,
            DEFAULT_BEAM_WIDTH,
        );
        assert_eq!(res.candidates, vec!["~/'my docs'/"]);
    }

    #[test]
    fn hides_dotfiles_unless_leading_dot_and_filters_non_executable_commands() {
        let mut fs = MockDirReader::new();
        fs.insert(
            "/home/user",
            &[
                (".bashrc", false),
                (".bash_history", false),
                ("run.sh", false),
                ("scripts", true),
            ],
            SnapshotCompleteness::Complete,
        );
        fs.mark_non_executable("/home/user/.bashrc");
        fs.mark_non_executable("/home/user/.bash_history");

        // `./bas` must NOT suggest `.bashrc` or `.bash_history`.
        let cmd_no_dot = resolve_path_candidates(
            "./bas",
            Path::new("/home/user"),
            None,
            ArgRole::Executable,
            &fs,
            DEFAULT_BEAM_WIDTH,
        );
        assert!(cmd_no_dot.candidates.is_empty(), "{cmd_no_dot:?}");

        // `./.bas` in Executable position still rejects non-executable dotfiles.
        let cmd_dot_non_exec = resolve_path_candidates(
            "./.bas",
            Path::new("/home/user"),
            None,
            ArgRole::Executable,
            &fs,
            DEFAULT_BEAM_WIDTH,
        );
        assert!(
            cmd_dot_non_exec.candidates.is_empty(),
            "{cmd_dot_non_exec:?}"
        );

        // `./ru` and `./sc` suggest executable scripts and directories.
        let exec_script = resolve_path_candidates(
            "./ru",
            Path::new("/home/user"),
            None,
            ArgRole::Executable,
            &fs,
            DEFAULT_BEAM_WIDTH,
        );
        assert_eq!(exec_script.candidates, vec!["./run.sh"]);

        // ExistingPath with explicit `.` (`cat .bas`) DOES suggest `.bash_history`/`.bashrc`.
        let cat_dot = resolve_path_candidates(
            ".bas",
            Path::new("/home/user"),
            None,
            ArgRole::ExistingPath,
            &fs,
            DEFAULT_BEAM_WIDTH,
        );
        assert!(cat_dot.candidates.contains(&".bashrc".to_string()));
    }
}
