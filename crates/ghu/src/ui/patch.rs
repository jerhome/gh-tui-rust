//! Numbering the lines of a patch (ADR 0004 § 4, T2): which line of which side each row of
//! [`gh_client::FileChange::patch`] is, to place published Line comments under their line and to know where a
//! new one is written. Pure functions, no I/O.
//!
//! Signatures from the wave 0 of ADR 0004; bodies by T2 (#16).

#![expect(dead_code, reason = "ADR 0004: first used by T2 (#16)")]

use std::num::NonZeroU32;

use gh_client::Side;

/// What one line of a patch is (one entry per `str::lines()` item of `FileChange::patch`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PatchLine {
    /// A valid `@@ -a[,b] +c[,d] @@…` header.
    Hunk,
    /// `+…`: line `right` of the head version.
    Added {
        /// 1-based line number in the head version.
        right: NonZeroU32,
    },
    /// `-…`: line `left` of the base version.
    Removed {
        /// 1-based line number in the base version.
        left: NonZeroU32,
    },
    /// ` …` (or an empty line inside a hunk): both numbers.
    Context {
        /// 1-based line number in the base version.
        left: NonZeroU32,
        /// 1-based line number in the head version.
        right: NonZeroU32,
    },
    /// `\ No newline at end of file`, any line before the first valid header, after a broken header, or whose
    /// number would be 0 or overflow: not commentable.
    Other,
}

impl PatchLine {
    /// Where ghu writes a Line comment on this line: `Removed` → (`Left`, left); `Added` → (`Right`, right);
    /// `Context` → (`Right`, right) (GitHub's doc: RIGHT for context lines). `None` for `Hunk` and `Other`.
    /// Pure, never panics.
    pub(crate) fn anchor(self) -> Option<(Side, NonZeroU32)> {
        todo!("ADR 0004 § 4, T2 (#16)")
    }

    /// Whether a published comment anchored on (`side`, `line`) belongs under this line: `Removed`: `Left` and
    /// left; `Added`: `Right` and right; `Context`: (`Left`, left) or (`Right`, right) (the website comments
    /// either side). Always `false` for `Hunk` and `Other`. Pure, never panics.
    pub(crate) fn holds(self, side: Side, line: NonZeroU32) -> bool {
        todo!("ADR 0004 § 4, T2 (#16): {side:?} {line}")
    }
}

/// One [`PatchLine`] per line of `patch` (split with `str::lines()`, as the Diff draws it), same length.
/// Counters start at `a` (left) and `c` (right) of each valid header; `b` / `d` default to 1 and are not
/// checked. A broken header (starts with `@@` but does not parse) makes it and every line up to the next valid
/// header `Other`. Pure, never panics, O(n).
pub(crate) fn number_lines(patch: &str) -> Vec<PatchLine> {
    todo!("ADR 0004 § 4, T2 (#16): {} bytes", patch.len())
}
