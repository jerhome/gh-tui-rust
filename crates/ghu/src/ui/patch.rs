//! Numbering the lines of a patch (ADR 0004 § 4): which line of which side each row of
//! [`gh_client::FileChange::patch`] is, to place published Line comments under their line and to know where a
//! new one is written. Pure functions, no I/O.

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
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "read when a Line comment is written on a line, which the Diff does not do yet"
        )
    )]
    pub(crate) fn anchor(self) -> Option<(Side, NonZeroU32)> {
        match self {
            Self::Removed { left } => Some((Side::Left, left)),
            Self::Added { right } | Self::Context { right, .. } => Some((Side::Right, right)),
            Self::Hunk | Self::Other => None,
        }
    }

    /// Whether a published comment anchored on (`side`, `line`) belongs under this line: `Removed`: `Left` and
    /// left; `Added`: `Right` and right; `Context`: (`Left`, left) or (`Right`, right) (the website comments
    /// either side). Always `false` for `Hunk` and `Other`. Pure, never panics.
    pub(crate) fn holds(self, side: Side, line: NonZeroU32) -> bool {
        match self {
            Self::Removed { left } => side == Side::Left && left == line,
            Self::Added { right } => side == Side::Right && right == line,
            Self::Context { left, right } => match side {
                Side::Left => left == line,
                Side::Right => right == line,
            },
            Self::Hunk | Self::Other => false,
        }
    }
}

/// One [`PatchLine`] per line of `patch` (split with `str::lines()`, as the Diff draws it), same length.
/// Counters start at `a` (left) and `c` (right) of each valid header; `b` / `d` default to 1 and are not
/// checked. A broken header (starts with `@@` but does not parse) makes it and every line up to the next valid
/// header `Other`. Pure, never panics, O(n).
pub(crate) fn number_lines(patch: &str) -> Vec<PatchLine> {
    // The next line numbers of both versions; `None` before a valid header and after a broken one. Kept in u64
    // (a header number is parsed as u64): a number that does not fit a non-zero u32 makes the line `Other`
    // without stopping the count.
    let mut counters: Option<(u64, u64)> = None;
    patch
        .lines()
        .map(|line| {
            if line.starts_with("@@") {
                counters = parse_header(line);
                return if counters.is_some() {
                    PatchLine::Hunk
                } else {
                    PatchLine::Other
                };
            }
            let Some((left, right)) = counters.as_mut() else {
                return PatchLine::Other;
            };
            let number = |value: u64| u32::try_from(value).ok().and_then(NonZeroU32::new);
            match line.as_bytes().first() {
                Some(b'+') => {
                    let at = number(*right);
                    *right = right.saturating_add(1);
                    at.map_or(PatchLine::Other, |right| PatchLine::Added { right })
                }
                Some(b'-') => {
                    let at = number(*left);
                    *left = left.saturating_add(1);
                    at.map_or(PatchLine::Other, |left| PatchLine::Removed { left })
                }
                Some(b' ') | None => {
                    let at = (number(*left), number(*right));
                    *left = left.saturating_add(1);
                    *right = right.saturating_add(1);
                    match at {
                        (Some(left), Some(right)) => PatchLine::Context { left, right },
                        _ => PatchLine::Other,
                    }
                }
                Some(_) => PatchLine::Other,
            }
        })
        .collect()
}

/// `(a, c)` of a valid `@@ -a[,b] +c[,d] @@…` header; `None` when it does not parse.
fn parse_header(line: &str) -> Option<(u64, u64)> {
    let rest = line.strip_prefix("@@ -")?;
    let (old, rest) = rest.split_once(" +")?;
    let (new, _) = rest.split_once(" @@")?;
    Some((range_start(old)?, range_start(new)?))
}

/// The first number of `a[,b]`; both must be plain digits (`b` is not otherwise checked).
fn range_start(range: &str) -> Option<u64> {
    let (start, count) = range.split_once(',').unwrap_or((range, "1"));
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    if !digits(start) || !digits(count) {
        return None;
    }
    start.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::PatchLine::{self, Added, Context, Hunk, Other, Removed};
    use super::*;

    fn n(value: u32) -> NonZeroU32 {
        NonZeroU32::new(value).expect("non-zero")
    }

    fn added(right: u32) -> PatchLine {
        Added { right: n(right) }
    }

    fn removed(left: u32) -> PatchLine {
        Removed { left: n(left) }
    }

    fn context(left: u32, right: u32) -> PatchLine {
        Context {
            left: n(left),
            right: n(right),
        }
    }

    #[test]
    fn several_hunks_restart_the_counters_at_each_header() {
        let patch = "@@ -1,3 +1,4 @@\n a\n-b\n+c\n+d\n e\n@@ -10,2 +11,2 @@ fn tail()\n-f\n+g\n h";
        assert_eq!(
            number_lines(patch),
            [
                Hunk,
                context(1, 1),
                removed(2),
                added(2),
                added(3),
                context(3, 4),
                Hunk,
                removed(10),
                added(11),
                context(11, 12),
            ]
        );
    }

    #[test]
    fn header_without_counts_and_added_or_removed_files() {
        assert_eq!(
            number_lines("@@ -1 +1 @@\n-a\n+b"),
            [Hunk, removed(1), added(1)]
        );
        assert_eq!(
            number_lines("@@ -0,0 +1,2 @@\n+x\n+y"),
            [Hunk, added(1), added(2)]
        );
        assert_eq!(
            number_lines("@@ -1,2 +0,0 @@\n-x\n-y"),
            [Hunk, removed(1), removed(2)]
        );
    }

    #[test]
    fn no_newline_marker_is_other_and_does_not_count() {
        let patch = "@@ -1,2 +1,2 @@\n-a\n\\ No newline at end of file\n+b\n\\ No newline at end of file\n c";
        assert_eq!(
            number_lines(patch),
            [Hunk, removed(1), Other, added(1), Other, context(2, 2)]
        );
    }

    #[test]
    fn a_broken_header_makes_everything_up_to_the_next_valid_header_other() {
        let patch = "@@ -1,2 +1,2 @@\n a\n@@ garbage\n+x\n-y\n @@ -5 +5\n@@ -5 +5 @@\n+z";
        assert_eq!(
            number_lines(patch),
            [
                Hunk,
                context(1, 1),
                Other,
                Other,
                Other,
                Other,
                Hunk,
                added(5)
            ]
        );
        for broken in [
            "@@",
            "@@ -a +1 @@",
            "@@ -1 +1",
            "@@ -1,x +1 @@",
            "@@ -1 +1,y @@",
            "@@ +1 -1 @@",
            "@@ -1 +99999999999999999999999 @@",
            "@@-1 +1 @@",
        ] {
            assert_eq!(
                number_lines(&format!("{broken}\n+a")),
                [Other, Other],
                "{broken}"
            );
        }
    }

    #[test]
    fn lines_before_any_header_are_other() {
        assert_eq!(
            number_lines("+x\n\n@@ -1 +1 @@\n+y"),
            [Other, Other, Hunk, added(1)]
        );
    }

    #[test]
    fn an_empty_line_inside_a_hunk_is_a_context_line() {
        assert_eq!(
            number_lines("@@ -1,3 +1,3 @@\n a\n\n+b\n c"),
            [Hunk, context(1, 1), context(2, 2), added(3), context(3, 4)]
        );
    }

    #[test]
    fn an_unknown_first_character_is_other_and_does_not_count() {
        assert_eq!(
            number_lines("@@ -1 +1 @@\n?what\n+a"),
            [Hunk, Other, added(1)]
        );
    }

    #[test]
    fn crlf_endings_are_split_like_the_diff_draws_them() {
        assert_eq!(
            number_lines("@@ -1 +1 @@\r\n+a\r\n b\r\n"),
            [Hunk, added(1), context(1, 2)]
        );
    }

    #[test]
    fn empty_patch_has_no_line() {
        assert!(number_lines("").is_empty());
    }

    #[test]
    fn a_number_that_is_zero_or_overflows_is_other_but_still_counts() {
        // Line 0 of the base (a header `-0` with removed lines, as a broken tool could write) is not commentable.
        assert_eq!(
            number_lines("@@ -0 +1 @@\n-x\n y"),
            [Hunk, Other, context(1, 1)]
        );
        // The right counter reaches u32::MAX, then goes past it.
        assert_eq!(
            number_lines("@@ -1 +4294967295 @@\n+a\n+b\n c\n-d"),
            [Hunk, added(u32::MAX), Other, Other, removed(2)]
        );
        // A counter that does not fit a u32 at all.
        assert_eq!(number_lines("@@ -1 +4294967296 @@\n+a"), [Hunk, Other]);
    }

    #[test]
    fn anchor_gives_the_side_and_number_where_ghu_writes() {
        assert_eq!(removed(4).anchor(), Some((Side::Left, n(4))));
        assert_eq!(added(7).anchor(), Some((Side::Right, n(7))));
        assert_eq!(context(3, 5).anchor(), Some((Side::Right, n(5))));
        assert_eq!(Hunk.anchor(), None);
        assert_eq!(Other.anchor(), None);
    }

    #[test]
    fn holds_places_a_published_comment_by_side_and_number() {
        let (l, r) = (Side::Left, Side::Right);
        assert!(removed(4).holds(l, n(4)));
        assert!(!removed(4).holds(r, n(4)));
        assert!(!removed(4).holds(l, n(5)));
        assert!(added(7).holds(r, n(7)));
        assert!(!added(7).holds(l, n(7)));
        assert!(!added(7).holds(r, n(8)));
        assert!(context(3, 5).holds(l, n(3)));
        assert!(context(3, 5).holds(r, n(5)));
        assert!(!context(3, 5).holds(l, n(5)));
        assert!(!context(3, 5).holds(r, n(3)));
        for line in [Hunk, Other] {
            assert!(!line.holds(l, n(1)) && !line.holds(r, n(1)));
        }
    }

    #[test]
    fn whatever_the_cut_the_result_has_one_entry_per_line_and_nothing_panics() {
        let patch = "@@ -1,3 +1,4 @@ x\n a\n-b\n+c\n\\ No newline at end of file\n\r\n@@ -9 +10,2 @@\n+日本語\n@@ -x\n 😀";
        let boundaries: Vec<usize> = patch
            .char_indices()
            .map(|(at, _)| at)
            .chain([patch.len()])
            .collect();
        for &start in &boundaries {
            for &end in boundaries.iter().filter(|end| **end >= start) {
                let cut = &patch[start..end];
                let numbered = number_lines(cut);
                assert_eq!(numbered.len(), cut.lines().count(), "{cut:?}");
                for line in numbered {
                    if let Some((side, number)) = line.anchor() {
                        assert!(line.holds(side, number), "{cut:?}");
                    }
                }
            }
        }
    }
}
