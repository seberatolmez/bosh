//! Command name indexer (`$PATH` executables, Bash builtins, and aliases).

/// Snapshot of known executable command names and frequency weights.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CommandIndex {
    commands: Vec<String>,
}

impl CommandIndex {
    /// Creates an empty command index.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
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
}
