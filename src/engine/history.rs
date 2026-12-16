//! Session and `~/.bash_history` prefix matching respecting `HISTCONTROL=ignorespace`.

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

    /// Records a command unless it is empty or starts with whitespace
    /// (`HISTCONTROL=ignorespace` protection).
    pub fn push(&mut self, line: &str) {
        if line.trim().is_empty() || line.starts_with(char::is_whitespace) {
            return;
        }
        self.entries.push(line.to_string());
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
}
