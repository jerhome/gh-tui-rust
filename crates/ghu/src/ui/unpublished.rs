//! The Unpublished line comments of the PR open in ghu (glossary: Unpublished line comment; ADR 0004 § 5).
//!
//! Ownership: one [`UnpublishedSet`] per PR detail, created by `PrDetailScreen::new` and owned by it; the Diff
//! opened by `d` and the compose screens opened from the detail or the Diff hold a clone of the handle (the same
//! set). They are always above the detail in the stack, so closed before it: when the detail is removed, the set
//! is dropped (never on disk). Threads: the UI task only; neither `Send` nor `Sync` (`Rc<RefCell<…>>`).
//!
//! Borrow rule: every public method borrows once (`borrow` or `borrow_mut`), then delegates to a method of the
//! private `Inner` (no `RefCell` there); no method returns a reference into the set, nor calls another public
//! method of the set or outside code during the borrow. A `BorrowMutError` is then impossible by construction.
//!
//! One version per set: every comment of a set was written on the same commit ([`UnpublishedSet::commit`]), set
//! by the first one and forgotten when the set becomes empty; [`UnpublishedSet::put`] refuses another one.
//!
//! Signatures from the wave 0 of ADR 0004; bodies by T4 (#18), except `banner`, `stale_in_file` and the
//! changed-PR line of `confirm_lines` and `detail_lines`, by T8 (#22).

#![expect(dead_code, reason = "ADR 0004: first used by T4 (#18)")]

use std::cell::RefCell;
use std::fmt;
use std::num::NonZeroU32;
use std::rc::Rc;

use gh_client::{CommitSha, MessageBody, NewLineComment, Side};
use ratatui::text::Line;

use super::Draft;
use super::compose::Kind;

/// Where an Unpublished line comment is: one line of one side of one file. At most one comment per key.
/// Ordered by path, side, line (the order of [`UnpublishedSet::to_publish`]).
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct LineKey {
    /// `FileChange::path`, as GitHub gave it.
    pub(crate) path: String,
    /// The side of the line (`PatchLine::anchor`).
    pub(crate) side: Side,
    /// 1-based line number in that side's version.
    pub(crate) line: NonZeroU32,
}

/// [`UnpublishedSet::put`] or [`UnpublishedSet::check_writable`] refused: the set was written on another commit
/// than the given head.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stale {
    /// Comments in the set.
    pub(crate) count: usize,
}

/// The state behind the handle. Private: its fields are T4's choice (ADR 0004 § 5 lists what it must answer).
struct Inner {}

/// The Unpublished line comments of the PR open in ghu (glossary). `Clone` = the same set (a handle).
///
/// `Debug` (by `try_borrow`, never panics; `UnpublishedSet { <borrowed> }` if the borrow fails): length, files,
/// short commit; never a text.
#[derive(Clone)]
pub(crate) struct UnpublishedSet(Rc<RefCell<Inner>>);

impl fmt::Debug for UnpublishedSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let _ = f;
        todo!("ADR 0004 § 5, T4 (#18)")
    }
}

impl UnpublishedSet {
    /// An empty set, with no commit, no seen head, no kept draft, version 0.
    pub(crate) fn new() -> Self {
        todo!("ADR 0004 § 5, T4 (#18)")
    }

    /// Number of comments.
    pub(crate) fn len(&self) -> usize {
        todo!("ADR 0004 § 5, T4 (#18)")
    }

    /// `true` when there is no comment (a kept draft does not count).
    pub(crate) fn is_empty(&self) -> bool {
        todo!("ADR 0004 § 5, T4 (#18)")
    }

    /// Number of distinct paths.
    pub(crate) fn files(&self) -> usize {
        todo!("ADR 0004 § 5, T4 (#18)")
    }

    /// Comments on `path` (any side).
    pub(crate) fn count_in(&self, path: &str) -> usize {
        todo!("ADR 0004 § 5, T4 (#18): {path}")
    }

    /// The commit they were written on; `None` when empty.
    pub(crate) fn commit(&self) -> Option<CommitSha> {
        todo!("ADR 0004 § 5, T4 (#18)")
    }

    /// `Ok` when empty or written on `head`; else `Err(Stale)`.
    pub(crate) fn check_writable(&self, head: &CommitSha) -> Result<(), Stale> {
        todo!("ADR 0004 § 5, T4 (#18): {}", head.short())
    }

    /// The text at `key`, if any (cloned).
    pub(crate) fn text(&self, key: &LineKey) -> Option<String> {
        todo!("ADR 0004 § 5, T4 (#18): {key:?}")
    }

    /// Adds or replaces the comment at `key`, written on `head` (which becomes [`UnpublishedSet::commit`] when
    /// the set was empty). `Err(Stale)`, nothing changed, when not writable ([`UnpublishedSet::check_writable`]).
    pub(crate) fn put(
        &self,
        key: LineKey,
        text: MessageBody,
        head: &CommitSha,
    ) -> Result<(), Stale> {
        todo!("ADR 0004 § 5, T4 (#18): {key:?} {text:?} {}", head.short())
    }

    /// Removes the comment at `key`; `true` if there was one. Empty afterwards: the commit is forgotten.
    pub(crate) fn remove(&self, key: &LineKey) -> bool {
        todo!("ADR 0004 § 5, T4 (#18): {key:?}")
    }

    /// After a published Review: removes every line comment (the commit is forgotten). The kept draft is left as
    /// it is: it may be the text of a Comment, which the Review did not publish.
    pub(crate) fn clear(&self) {
        todo!("ADR 0004 § 5, T4 (#18)")
    }

    /// The comments of `path` to draw under their lines: empty unless `head` is `Some` and equals
    /// [`UnpublishedSet::commit`] (comments of another version are not placed on this one; the banner counts
    /// them). Sorted by side, line. Texts as typed: the caller cleans them when drawing.
    pub(crate) fn in_file(
        &self,
        path: &str,
        head: Option<&CommitSha>,
    ) -> Vec<(Side, NonZeroU32, String)> {
        todo!("ADR 0004 § 5, T4 (#18): {path} {head:?}")
    }

    /// T8. The comments of `path` written on another version than `head` (`commit() != head`, or `head` `None`
    /// while the set is not empty), as read-only rows for the Diff under the file header: per comment,
    /// `Written on <short>, line <n>:` or `Written on <short>, line <n> (removed line):` (yellow, dim), then its
    /// text lines preceded by 6 spaces, each line through `text::clean`. Sorted by side, line. T4 writes it
    /// returning an empty `Vec`, and writes the call site.
    pub(crate) fn stale_in_file(&self, path: &str, head: Option<&CommitSha>) -> Vec<Line<'static>> {
        todo!("ADR 0004 § 5, T4 then T8: {path} {head:?}")
    }

    /// What `post_review` sends, sorted by path, side, line.
    pub(crate) fn to_publish(&self) -> Vec<NewLineComment> {
        todo!("ADR 0004 § 5, T4 (#18)")
    }

    /// Records the head of the latest load of the detail or the Diff (whichever answered last).
    pub(crate) fn seen_head(&self, head: &CommitSha) {
        todo!("ADR 0004 § 5, T4 (#18): {}", head.short())
    }

    /// `Some(len)` when not empty and the latest seen head differs from [`UnpublishedSet::commit`]: the PR
    /// changed since.
    pub(crate) fn changed(&self) -> Option<usize> {
        todo!("ADR 0004 § 5, T4 (#18)")
    }

    /// Incremented by every change (`put`, `remove`, `clear`, `seen_head`): screens that cache rows compare it.
    pub(crate) fn version(&self) -> u64 {
        todo!("ADR 0004 § 5, T4 (#18)")
    }

    /// Keeps the text of a compose screen closed after a failed publication (`Signal::Kept`), for this PR; the
    /// latest wins. Replaces the `draft` field of `PrDetailScreen` (ADR 0003 § 4): a review sent from the Diff
    /// keeps its text the same way.
    pub(crate) fn keep_draft(&self, draft: Draft) {
        todo!("ADR 0004 § 5, T4 (#18): {draft:?}")
    }

    /// The kept text for `kind`, moved out; `None` when the draft is of another kind (then kept) or absent.
    pub(crate) fn take_draft(&self, kind: Kind) -> Option<String> {
        todo!("ADR 0004 § 5, T4 (#18): {kind:?}")
    }

    /// Lines under the actions line of the detail: `<n> unpublished line comments` (`1 unpublished line
    /// comment`; yellow, T4), then the banner (T8). Empty when the set is empty.
    pub(crate) fn detail_lines(&self) -> Vec<Line<'static>> {
        todo!("ADR 0004 § 5, T4 then T8")
    }

    /// The banner (T8), also the last line of `detail_lines`: `Some` when [`UnpublishedSet::changed`], exactly
    /// `The PR changed since you wrote <n> line comments.` (`… you wrote 1 line comment.`), yellow and bold.
    /// T4 writes it returning `None`.
    pub(crate) fn banner(&self) -> Option<Line<'static>> {
        todo!("ADR 0004 § 5, T4 then T8")
    }

    /// Lines of a Review's confirmation when the set is not empty: `<n> line comments in <f> files` (T4), then
    /// `Written on <short>; the PR changed since.` when [`UnpublishedSet::changed`] (T8). Empty when the set is
    /// empty.
    pub(crate) fn confirm_lines(&self) -> Vec<String> {
        todo!("ADR 0004 § 5, T4 then T8")
    }
}
