//! Suggestion ranking and combination across history, command, and path engines.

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
