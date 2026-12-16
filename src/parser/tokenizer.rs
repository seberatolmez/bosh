//! Quote-, escape-, pipe-, wrapper-, and redirection-aware shell tokenizer.
//!
//! Also tracks virtual `cwd` across chained `cd a && cat b` segments and
//! flags non-local targets (remote `ssh`/`scp`/`docker exec`, expansions, URLs)
//! so path correction is never applied out of context.

use std::path::PathBuf;

/// Result of analyzing the active token at the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenContext {
    /// Raw token text currently under or preceding the cursor.
    pub token: String,
    /// Effective working directory after evaluating prior `cd ... &&` clauses.
    pub virtual_cwd: PathBuf,
    /// Whether this token is safe to evaluate against the local filesystem.
    pub eligible_for_path_fix: bool,
}
