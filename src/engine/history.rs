//! Session and `~/.bash_history` prefix matching respecting `HISTCONTROL=ignorespace`.

use std::collections::HashMap;

/// In-memory command history store.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HistoryStore {
    entries: Vec<String>,
}

impl HistoryStore {
    /// Creates an empty history store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses `~/.bash_history` text, skipping `#timestamp` lines, blank lines,
    /// and leading-whitespace lines (`HISTCONTROL=ignorespace` / `ignoreboth`).
    #[must_use]
    pub fn from_bash_history_str(content: &str) -> Self {
        let mut store = Self::new();
        for line in content.lines() {
            if is_history_timestamp(line) {
                continue;
            }
            store.push(line);
        }
        store
    }

    /// Records a command unless it is empty or starts with whitespace
    /// (`HISTCONTROL=ignorespace` protection).
    pub fn push(&mut self, line: &str) {
        if line.trim().is_empty() || line.starts_with(char::is_whitespace) {
            return;
        }
        self.entries.push(line.to_string());
    }

    /// Returns the suffix of the most recent history entry starting with `prefix`
    /// (excluding exact identical matches).
    #[must_use]
    pub fn suggest_prefix(&self, prefix: &str) -> Option<&str> {
        if prefix.is_empty() {
            return None;
        }
        for entry in self.entries.iter().rev() {
            if let Some(suffix) = entry.strip_prefix(prefix) {
                if !suffix.is_empty() {
                    return Some(suffix);
                }
            }
        }
        None
    }

    /// Computes command-name frequencies from the first token of stored history lines.
    #[must_use]
    pub fn command_frequencies(&self) -> HashMap<String, usize> {
        let mut counts = HashMap::new();
        for entry in &self.entries {
            if let Some(first) = entry.split_whitespace().next() {
                if !first.is_empty() {
                    *counts.entry(first.to_string()).or_insert(0) += 1;
                }
            }
        }
        counts
    }

    /// Returns the number of stored commands.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if the history store is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Returns stored history entries from oldest to newest.
    #[must_use]
    pub fn entries(&self) -> &[String] {
        &self.entries
    }
}

fn is_history_timestamp(line: &str) -> bool {
    let Some(rest) = line.strip_prefix('#') else {
        return false;
    };
    !rest.is_empty() && rest.chars().all(|ch| ch.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respects_ignorespace_and_skips_timestamps() {
        let raw = "\
#1700000000
systemctl status nginx
 secret_command --token xyz
#1700000010
  another_secret
systemctl restart nginx
";
        let store = HistoryStore::from_bash_history_str(raw);
        assert_eq!(store.len(), 2);
        assert_eq!(store.suggest_prefix(" secret"), None);
        assert_eq!(store.suggest_prefix("systemctl "), Some("restart nginx"));
        assert_eq!(store.suggest_prefix("systemctl restart nginx"), None);

        let freqs = store.command_frequencies();
        assert_eq!(freqs.get("systemctl").copied(), Some(2));
        assert_eq!(freqs.get("secret_command").copied(), None);
    }
}
