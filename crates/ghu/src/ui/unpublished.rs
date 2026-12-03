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
//! When the PR changed since the comments were written (`UnpublishedSet::changed`), `banner`, `stale_in_file` and
//! the changed-PR line of `confirm_lines` say so (T8, #22).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt;
use std::num::NonZeroU32;
use std::rc::Rc;

use gh_client::{CommitSha, MessageBody, NewLineComment, Side};
use ratatui::style::Stylize;
use ratatui::text::Line;

use super::Draft;
use super::compose::Kind;
use super::text::clean;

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

impl Stale {
    /// Why a Line comment cannot be written on this version of the PR (ADR 0004 § 6, refusal of `c` in the
    /// Diff, and of `Ctrl-S` on a Line comment).
    pub(crate) fn message(self) -> String {
        match self.count {
            1 => "The PR changed since you wrote 1 line comment: publish it with s, or go back to the PR list to \
                  discard it."
                .to_owned(),
            n => format!(
                "The PR changed since you wrote {n} line comments: publish them with s, or go back to the PR list \
                 to discard them."
            ),
        }
    }
}

/// The state behind the handle. Every method here is called by one public method of [`UnpublishedSet`], inside
/// its single borrow.
#[derive(Default)]
struct Inner {
    /// The comments, by key (so sorted by path, side, line).
    comments: BTreeMap<LineKey, MessageBody>,
    /// The commit they were written on; `Some` exactly when `comments` is not empty.
    commit: Option<CommitSha>,
    /// The head of the latest load of the detail or the Diff.
    seen: Option<CommitSha>,
    /// Incremented by every change.
    version: u64,
    /// The text kept after a failed publication.
    draft: Option<Draft>,
}

impl Inner {
    fn bump(&mut self) {
        self.version = self.version.wrapping_add(1);
    }

    fn files(&self) -> usize {
        let mut paths: Vec<&str> = self.comments.keys().map(|key| key.path.as_str()).collect();
        // Keys are sorted by path first: equal paths are adjacent.
        paths.dedup();
        paths.len()
    }

    fn check_writable(&self, head: &CommitSha) -> Result<(), Stale> {
        match &self.commit {
            Some(commit) if commit != head => Err(Stale {
                count: self.comments.len(),
            }),
            _ => Ok(()),
        }
    }

    fn put(&mut self, key: LineKey, text: MessageBody, head: &CommitSha) -> Result<(), Stale> {
        self.check_writable(head)?;
        self.comments.insert(key, text);
        self.commit = Some(head.clone());
        self.bump();
        Ok(())
    }

    fn remove(&mut self, key: &LineKey) -> bool {
        let removed = self.comments.remove(key).is_some();
        if removed {
            if self.comments.is_empty() {
                self.commit = None;
            }
            self.bump();
        }
        removed
    }

    fn clear(&mut self) {
        self.comments.clear();
        self.commit = None;
        self.bump();
    }

    /// `Some(len)` when not empty and the latest seen head differs from the commit of the comments.
    fn changed(&self) -> Option<usize> {
        match (&self.commit, &self.seen) {
            (Some(commit), Some(seen)) if commit != seen => Some(self.comments.len()),
            _ => None,
        }
    }

    fn stale_in_file(&self, path: &str, head: Option<&CommitSha>) -> Vec<Line<'static>> {
        let Some(commit) = self.commit.as_ref().filter(|commit| Some(*commit) != head) else {
            return Vec::new();
        };
        let mut rows = Vec::new();
        for (key, text) in self.comments.iter().filter(|(key, _)| key.path == path) {
            let removed = match key.side {
                Side::Left => " (removed line)",
                Side::Right => "",
            };
            rows.push(
                Line::from(format!(
                    "Written on {}, line {}{removed}:",
                    commit.short(),
                    key.line
                ))
                .yellow()
                .dim(),
            );
            rows.extend(
                text.as_str()
                    .lines()
                    .map(|line| Line::from(format!("      {}", clean(line))).yellow()),
            );
        }
        rows
    }

    fn take_draft(&mut self, kind: Kind) -> Option<String> {
        if self.draft.as_ref()?.kind != kind {
            return None;
        }
        self.draft.take().map(|draft| draft.text)
    }
}

/// The banner of a PR that changed since `count` (>= 1) Line comments were written.
fn banner_line(count: usize) -> Line<'static> {
    let text = format!(
        "The PR changed since you wrote {}.",
        plural(count, "line comment", "line comments")
    );
    Line::from(text).yellow().bold()
}

/// `1 <one>` or `<n> <many>`.
fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

/// The Unpublished line comments of the PR open in ghu (glossary). `Clone` = the same set (a handle).
///
/// `Debug` (by `try_borrow`, never panics; `UnpublishedSet { <borrowed> }` if the borrow fails): length, files,
/// short commit; never a text.
#[derive(Clone)]
pub(crate) struct UnpublishedSet(Rc<RefCell<Inner>>);

impl fmt::Debug for UnpublishedSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Ok(inner) = self.0.try_borrow() else {
            return f.write_str("UnpublishedSet { <borrowed> }");
        };
        f.debug_struct("UnpublishedSet")
            .field("len", &inner.comments.len())
            .field("files", &inner.files())
            .field("commit", &inner.commit.as_ref().map(CommitSha::short))
            .finish()
    }
}

impl UnpublishedSet {
    /// An empty set, with no commit, no seen head, no kept draft, version 0.
    pub(crate) fn new() -> Self {
        Self(Rc::new(RefCell::new(Inner::default())))
    }

    /// Number of comments.
    pub(crate) fn len(&self) -> usize {
        self.0.borrow().comments.len()
    }

    /// `true` when there is no comment (a kept draft does not count).
    pub(crate) fn is_empty(&self) -> bool {
        self.0.borrow().comments.is_empty()
    }

    /// Number of distinct paths.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "ADR 0004 § 5: no screen reads it alone yet (confirm_lines counts the files itself)"
        )
    )]
    pub(crate) fn files(&self) -> usize {
        self.0.borrow().files()
    }

    /// Comments on `path` (any side).
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "ADR 0004: read by the file list of the Diff, T5 (#19)"
        )
    )]
    pub(crate) fn count_in(&self, path: &str) -> usize {
        self.0
            .borrow()
            .comments
            .keys()
            .filter(|key| key.path == path)
            .count()
    }

    /// The commit they were written on; `None` when empty.
    pub(crate) fn commit(&self) -> Option<CommitSha> {
        self.0.borrow().commit.clone()
    }

    /// `Ok` when empty or written on `head`; else `Err(Stale)`.
    pub(crate) fn check_writable(&self, head: &CommitSha) -> Result<(), Stale> {
        self.0.borrow().check_writable(head)
    }

    /// The text at `key`, if any (cloned).
    pub(crate) fn text(&self, key: &LineKey) -> Option<String> {
        self.0
            .borrow()
            .comments
            .get(key)
            .map(|text| text.as_str().to_owned())
    }

    /// Adds or replaces the comment at `key`, written on `head` (which becomes [`UnpublishedSet::commit`] when
    /// the set was empty). `Err(Stale)`, nothing changed, when not writable ([`UnpublishedSet::check_writable`]).
    pub(crate) fn put(
        &self,
        key: LineKey,
        text: MessageBody,
        head: &CommitSha,
    ) -> Result<(), Stale> {
        self.0.borrow_mut().put(key, text, head)
    }

    /// Removes the comment at `key`; `true` if there was one. Empty afterwards: the commit is forgotten.
    pub(crate) fn remove(&self, key: &LineKey) -> bool {
        self.0.borrow_mut().remove(key)
    }

    /// After a published Review: removes every line comment (the commit is forgotten). The kept draft is left as
    /// it is: it may be the text of a Comment, which the Review did not publish.
    pub(crate) fn clear(&self) {
        self.0.borrow_mut().clear();
    }

    /// The comments of `path` to draw under their lines: empty unless `head` is `Some` and equals
    /// [`UnpublishedSet::commit`] (comments of another version are not placed on this one; the banner counts
    /// them). Sorted by side, line. Texts as typed: the caller cleans them when drawing.
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "ADR 0004: drawn under their lines by the Diff, T5 (#19)"
        )
    )]
    pub(crate) fn in_file(
        &self,
        path: &str,
        head: Option<&CommitSha>,
    ) -> Vec<(Side, NonZeroU32, String)> {
        let inner = self.0.borrow();
        if head.is_none() || inner.commit.as_ref() != head {
            return Vec::new();
        }
        inner
            .comments
            .iter()
            .filter(|(key, _)| key.path == path)
            .map(|(key, text)| (key.side, key.line, text.as_str().to_owned()))
            .collect()
    }

    /// The comments of `path` written on another version than `head` (`commit() != head`, or `head` `None`
    /// while the set is not empty), as read-only rows for the Diff under the file header: per comment,
    /// `Written on <short>, line <n>:` or `Written on <short>, line <n> (removed line):` (yellow, dim), then its
    /// text lines preceded by 6 spaces, each line through `text::clean`. Sorted by side, line.
    pub(crate) fn stale_in_file(&self, path: &str, head: Option<&CommitSha>) -> Vec<Line<'static>> {
        self.0.borrow().stale_in_file(path, head)
    }

    /// What `post_review` sends, sorted by path, side, line.
    pub(crate) fn to_publish(&self) -> Vec<NewLineComment> {
        self.0
            .borrow()
            .comments
            .iter()
            .map(|(key, text)| NewLineComment::new(&key.path, key.side, key.line, text.clone()))
            .collect()
    }

    /// Records the head of the latest load of the detail or the Diff (whichever answered last).
    pub(crate) fn seen_head(&self, head: &CommitSha) {
        let mut inner = self.0.borrow_mut();
        inner.seen = Some(head.clone());
        inner.bump();
    }

    /// `Some(len)` when not empty and the latest seen head differs from [`UnpublishedSet::commit`]: the PR
    /// changed since.
    pub(crate) fn changed(&self) -> Option<usize> {
        self.0.borrow().changed()
    }

    /// Incremented by every change (`put`, `remove`, `clear`, `seen_head`): screens that cache rows compare it.
    pub(crate) fn version(&self) -> u64 {
        self.0.borrow().version
    }

    /// Keeps the text of a compose screen closed after a failed publication (`Signal::Kept`), for this PR; the
    /// latest wins. Replaces the `draft` field of `PrDetailScreen` (ADR 0003 § 4): a review sent from the Diff
    /// keeps its text the same way.
    pub(crate) fn keep_draft(&self, draft: Draft) {
        self.0.borrow_mut().draft = Some(draft);
    }

    /// The kept text for `kind`, moved out; `None` when the draft is of another kind (then kept) or absent.
    pub(crate) fn take_draft(&self, kind: Kind) -> Option<String> {
        self.0.borrow_mut().take_draft(kind)
    }

    /// Lines under the actions line of the detail: `<n> unpublished line comments` (`1 unpublished line
    /// comment`; yellow), then the banner (T8). Empty when the set is empty.
    pub(crate) fn detail_lines(&self) -> Vec<Line<'static>> {
        let inner = self.0.borrow();
        let count = inner.comments.len();
        if count == 0 {
            return Vec::new();
        }
        let mut lines = vec![
            Line::from(plural(
                count,
                "unpublished line comment",
                "unpublished line comments",
            ))
            .yellow(),
        ];
        lines.extend(inner.changed().map(banner_line));
        lines
    }

    /// The banner, also the last line of `detail_lines`: `Some` when [`UnpublishedSet::changed`], exactly
    /// `The PR changed since you wrote <n> line comments.` (`… you wrote 1 line comment.`), yellow and bold.
    pub(crate) fn banner(&self) -> Option<Line<'static>> {
        self.changed().map(banner_line)
    }

    /// Lines of a Review's confirmation when the set is not empty: `<n> line comments in <f> files`, then
    /// `Written on <short>; the PR changed since.` when [`UnpublishedSet::changed`] (T8). Empty when the set is
    /// empty.
    pub(crate) fn confirm_lines(&self) -> Vec<String> {
        let inner = self.0.borrow();
        let (count, files) = (inner.comments.len(), inner.files());
        if count == 0 {
            return Vec::new();
        }
        let mut lines = vec![format!(
            "{} in {}",
            plural(count, "line comment", "line comments"),
            plural(files, "file", "files")
        )];
        if let (Some(_), Some(commit)) = (inner.changed(), &inner.commit) {
            lines.push(format!(
                "Written on {}; the PR changed since.",
                commit.short()
            ));
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gh_client::Verdict;

    fn sha(c: char) -> CommitSha {
        CommitSha::parse(&c.to_string().repeat(40)).expect("sha")
    }

    fn key(path: &str, side: Side, line: u32) -> LineKey {
        LineKey {
            path: path.to_owned(),
            side,
            line: NonZeroU32::new(line).expect("non-zero line"),
        }
    }

    fn body(text: &str) -> MessageBody {
        MessageBody::new(text).expect("a valid text")
    }

    #[test]
    fn a_new_set_is_empty_without_commit_and_says_nothing() {
        let set = UnpublishedSet::new();
        assert_eq!((set.len(), set.files(), set.is_empty()), (0, 0, true));
        assert_eq!(set.commit(), None);
        assert_eq!(set.version(), 0);
        assert_eq!(set.changed(), None);
        assert!(set.to_publish().is_empty());
        assert!(set.detail_lines().is_empty());
        assert!(set.confirm_lines().is_empty());
        assert_eq!(set.check_writable(&sha('a')), Ok(()));
    }

    #[test]
    fn one_comment_per_key_the_latest_text_wins() {
        let set = UnpublishedSet::new();
        let at = key("a.rs", Side::Right, 3);
        set.put(at.clone(), body("first"), &sha('a')).expect("put");
        set.put(at.clone(), body("second"), &sha('a')).expect("put");
        assert_eq!(set.len(), 1);
        assert_eq!(set.text(&at).as_deref(), Some("second"));
        // The same line number on the other side is another key.
        set.put(key("a.rs", Side::Left, 3), body("left"), &sha('a'))
            .expect("put");
        assert_eq!((set.len(), set.files(), set.count_in("a.rs")), (2, 1, 2));
        assert_eq!(set.text(&key("a.rs", Side::Right, 4)), None);
    }

    #[test]
    fn one_commit_per_set_another_head_is_stale_and_changes_nothing() {
        let set = UnpublishedSet::new();
        set.put(key("a.rs", Side::Right, 1), body("one"), &sha('a'))
            .expect("put");
        set.put(key("b.rs", Side::Right, 1), body("two"), &sha('a'))
            .expect("put");
        let version = set.version();
        assert_eq!(set.commit(), Some(sha('a')));
        assert_eq!(set.check_writable(&sha('a')), Ok(()));
        assert_eq!(set.check_writable(&sha('b')), Err(Stale { count: 2 }));
        assert_eq!(
            set.put(key("c.rs", Side::Right, 1), body("three"), &sha('b')),
            Err(Stale { count: 2 })
        );
        assert_eq!((set.len(), set.commit()), (2, Some(sha('a'))));
        assert_eq!(set.version(), version, "a refused put changes nothing");
    }

    #[test]
    fn remove_down_to_empty_forgets_the_commit() {
        let set = UnpublishedSet::new();
        let (one, two) = (key("a.rs", Side::Right, 1), key("b.rs", Side::Left, 2));
        set.put(one.clone(), body("one"), &sha('a')).expect("put");
        set.put(two.clone(), body("two"), &sha('a')).expect("put");
        assert!(set.remove(&one));
        assert!(!set.remove(&one), "already removed");
        assert_eq!(set.commit(), Some(sha('a')), "one left");
        assert!(set.remove(&two));
        assert!(set.is_empty());
        assert_eq!(set.commit(), None);
        // Another version may be written now.
        set.put(one, body("again"), &sha('b')).expect("put on b");
        assert_eq!(set.commit(), Some(sha('b')));
    }

    #[test]
    fn in_file_gives_the_comments_of_the_same_version_only_sorted_by_side_and_line() {
        let set = UnpublishedSet::new();
        set.put(key("a.rs", Side::Right, 9), body("r9"), &sha('a'))
            .expect("put");
        set.put(key("a.rs", Side::Left, 20), body("l20"), &sha('a'))
            .expect("put");
        set.put(key("a.rs", Side::Right, 2), body("r2"), &sha('a'))
            .expect("put");
        set.put(key("b.rs", Side::Right, 1), body("b"), &sha('a'))
            .expect("put");
        let line = |n| NonZeroU32::new(n).expect("line");
        assert_eq!(
            set.in_file("a.rs", Some(&sha('a'))),
            vec![
                (Side::Left, line(20), "l20".to_owned()),
                (Side::Right, line(2), "r2".to_owned()),
                (Side::Right, line(9), "r9".to_owned()),
            ]
        );
        assert!(set.in_file("a.rs", Some(&sha('b'))).is_empty());
        assert!(set.in_file("a.rs", None).is_empty());
        assert!(set.in_file("c.rs", Some(&sha('a'))).is_empty());
    }

    #[test]
    fn to_publish_is_sorted_by_path_side_and_line_whatever_the_order_of_writing() {
        let set = UnpublishedSet::new();
        for (path, side, line) in [
            ("b.rs", Side::Right, 1),
            ("a.rs", Side::Right, 10),
            ("a.rs", Side::Left, 30),
            ("a.rs", Side::Right, 2),
        ] {
            set.put(
                key(path, side, line),
                body(&format!("{path}{line}")),
                &sha('a'),
            )
            .expect("put");
        }
        let sent: Vec<(String, Side, u32, String)> = set
            .to_publish()
            .into_iter()
            .map(|c| (c.path, c.side, c.line.get(), c.body.as_str().to_owned()))
            .collect();
        let expected = [
            ("a.rs", Side::Left, 30, "a.rs30"),
            ("a.rs", Side::Right, 2, "a.rs2"),
            ("a.rs", Side::Right, 10, "a.rs10"),
            ("b.rs", Side::Right, 1, "b.rs1"),
        ]
        .map(|(p, s, l, t)| (p.to_owned(), s, l, t.to_owned()));
        assert_eq!(sent, expected);
    }

    #[test]
    fn take_draft_gives_the_text_to_the_same_kind_once_and_the_latest_wins() {
        let set = UnpublishedSet::new();
        set.keep_draft(Draft {
            kind: Kind::Review(None),
            text: "first".to_owned(),
        });
        set.keep_draft(Draft {
            kind: Kind::Review(None),
            text: "second".to_owned(),
        });
        assert_eq!(set.take_draft(Kind::Comment), None, "another kind");
        assert_eq!(
            set.take_draft(Kind::Review(Some(Verdict::Approve))),
            None,
            "a Review with a Verdict is another kind"
        );
        assert_eq!(
            set.take_draft(Kind::Review(None)).as_deref(),
            Some("second")
        );
        assert_eq!(set.take_draft(Kind::Review(None)), None, "moved out");
        // A draft does not count as a comment.
        assert!(set.is_empty());
    }

    #[test]
    fn clear_removes_every_comment_and_the_commit_but_keeps_the_draft() {
        let set = UnpublishedSet::new();
        set.put(key("a.rs", Side::Right, 1), body("one"), &sha('a'))
            .expect("put");
        set.keep_draft(Draft {
            kind: Kind::Comment,
            text: "a comment".to_owned(),
        });
        let version = set.version();
        set.clear();
        assert!(set.is_empty());
        assert_eq!(set.commit(), None);
        assert!(set.version() > version);
        assert_eq!(set.take_draft(Kind::Comment).as_deref(), Some("a comment"));
    }

    #[test]
    fn every_change_moves_the_version_and_a_read_does_not() {
        let set = UnpublishedSet::new();
        let at = key("a.rs", Side::Right, 1);
        let mut last = set.version();
        let mut moved = |set: &UnpublishedSet, what: &str| {
            let now = set.version();
            assert!(now > last, "{what} did not move the version");
            last = now;
        };
        set.put(at.clone(), body("one"), &sha('a')).expect("put");
        moved(&set, "put");
        set.seen_head(&sha('a'));
        moved(&set, "seen_head");
        assert!(set.remove(&at));
        moved(&set, "remove");
        set.clear();
        moved(&set, "clear");
        let _ = (set.len(), set.commit(), set.to_publish(), set.text(&at));
        assert_eq!(set.version(), last);
    }

    #[test]
    fn changed_counts_the_comments_when_the_seen_head_differs_from_their_commit() {
        let set = UnpublishedSet::new();
        set.seen_head(&sha('b'));
        assert_eq!(set.changed(), None, "empty");
        set.put(key("a.rs", Side::Right, 1), body("one"), &sha('a'))
            .expect("put");
        assert_eq!(set.changed(), Some(1));
        set.seen_head(&sha('a'));
        assert_eq!(set.changed(), None);
    }

    #[test]
    fn detail_and_confirm_lines_count_comments_and_files_with_singulars() {
        let set = UnpublishedSet::new();
        set.put(key("a.rs", Side::Right, 1), body("one"), &sha('a'))
            .expect("put");
        let text = |lines: Vec<Line<'static>>| -> Vec<String> {
            lines.iter().map(ToString::to_string).collect()
        };
        assert_eq!(text(set.detail_lines()), ["1 unpublished line comment"]);
        assert_eq!(set.confirm_lines(), ["1 line comment in 1 file"]);
        set.put(key("a.rs", Side::Left, 1), body("two"), &sha('a'))
            .expect("put");
        set.put(key("b.rs", Side::Right, 1), body("three"), &sha('a'))
            .expect("put");
        assert_eq!(text(set.detail_lines()), ["3 unpublished line comments"]);
        assert_eq!(set.confirm_lines(), ["3 line comments in 2 files"]);
    }

    fn text_of(lines: &[Line<'static>]) -> Vec<String> {
        lines.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn the_banner_counts_the_comments_when_the_pr_changed_with_singular_and_plural() {
        let set = UnpublishedSet::new();
        set.seen_head(&sha('b'));
        assert_eq!(set.banner(), None, "empty set");
        set.put(key("a.rs", Side::Right, 1), body("one"), &sha('a'))
            .expect("put");
        let banner = set.banner().expect("the PR changed");
        assert_eq!(
            banner.to_string(),
            "The PR changed since you wrote 1 line comment."
        );
        assert_eq!(banner.style.fg, Some(ratatui::style::Color::Yellow));
        assert!(
            banner
                .style
                .add_modifier
                .contains(ratatui::style::Modifier::BOLD)
        );
        set.put(key("b.rs", Side::Left, 2), body("two"), &sha('a'))
            .expect("put");
        assert_eq!(
            set.banner().map(|b| b.to_string()).as_deref(),
            Some("The PR changed since you wrote 2 line comments.")
        );
        set.seen_head(&sha('a'));
        assert_eq!(set.banner(), None, "same head again");
    }

    #[test]
    fn detail_lines_end_with_the_banner_and_confirm_lines_name_the_commit_when_the_pr_changed() {
        let set = UnpublishedSet::new();
        set.put(key("a.rs", Side::Right, 1), body("one"), &sha('a'))
            .expect("put");
        set.seen_head(&sha('a'));
        assert_eq!(text_of(&set.detail_lines()), ["1 unpublished line comment"]);
        assert_eq!(set.confirm_lines(), ["1 line comment in 1 file"]);
        set.seen_head(&sha('b'));
        assert_eq!(
            text_of(&set.detail_lines()),
            [
                "1 unpublished line comment",
                "The PR changed since you wrote 1 line comment."
            ]
        );
        assert_eq!(
            set.confirm_lines(),
            [
                "1 line comment in 1 file",
                "Written on aaaaaaa; the PR changed since."
            ]
        );
    }

    #[test]
    fn stale_in_file_lists_the_comments_of_another_version_of_that_file_sorted_by_side_and_line() {
        let set = UnpublishedSet::new();
        let (a, b) = (sha('a'), sha('b'));
        assert!(set.stale_in_file("a.rs", Some(&b)).is_empty(), "empty set");
        set.put(key("a.rs", Side::Right, 9), body("r9"), &a)
            .expect("put");
        set.put(key("a.rs", Side::Left, 20), body("l20\nsecond line"), &a)
            .expect("put");
        set.put(key("a.rs", Side::Right, 2), body("r2"), &a)
            .expect("put");
        set.put(key("b.rs", Side::Right, 1), body("other file"), &a)
            .expect("put");
        let expected = [
            "Written on aaaaaaa, line 20 (removed line):",
            "      l20",
            "      second line",
            "Written on aaaaaaa, line 2:",
            "      r2",
            "Written on aaaaaaa, line 9:",
            "      r9",
        ];
        assert_eq!(text_of(&set.stale_in_file("a.rs", Some(&b))), expected);
        assert_eq!(
            text_of(&set.stale_in_file("a.rs", None)),
            expected,
            "head unknown: not placeable"
        );
        assert!(
            set.stale_in_file("a.rs", Some(&a)).is_empty(),
            "same version"
        );
        assert!(
            set.stale_in_file("c.rs", Some(&b)).is_empty(),
            "no comment there"
        );
        let header = &set.stale_in_file("b.rs", Some(&b))[0];
        assert_eq!(header.style.fg, Some(ratatui::style::Color::Yellow));
        assert!(
            header
                .style
                .add_modifier
                .contains(ratatui::style::Modifier::DIM)
        );
    }

    #[test]
    fn stale_in_file_cleans_each_text_line() {
        let set = UnpublishedSet::new();
        set.put(
            key("a.rs", Side::Right, 1),
            body("evil \u{202e}gnp.exe\n\ttabbed"),
            &sha('a'),
        )
        .expect("put");
        let rows = text_of(&set.stale_in_file("a.rs", Some(&sha('b'))));
        assert_eq!(rows[1], "      evil \u{fffd}gnp.exe");
        assert_eq!(rows[2], "          tabbed");
    }

    #[test]
    fn debug_shows_counts_and_the_short_commit_never_a_text() {
        let set = UnpublishedSet::new();
        set.put(
            key("a.rs", Side::Right, 1),
            body("secret remark"),
            &sha('a'),
        )
        .expect("put");
        set.keep_draft(Draft {
            kind: Kind::Review(None),
            text: "secret draft".to_owned(),
        });
        for shown in [format!("{set:?}"), format!("{set:#?}")] {
            assert!(!shown.contains("secret"), "{shown}");
            assert!(
                shown.contains("len: 1") && shown.contains("files: 1"),
                "{shown}"
            );
            assert!(shown.contains("aaaaaaa"), "{shown}");
        }
    }

    #[test]
    fn the_stale_message_is_exact_in_the_singular_and_the_plural() {
        assert_eq!(
            Stale { count: 1 }.message(),
            "The PR changed since you wrote 1 line comment: publish it with s, or go back to the PR list to discard it."
        );
        assert_eq!(
            Stale { count: 3 }.message(),
            "The PR changed since you wrote 3 line comments: publish them with s, or go back to the PR list to discard them."
        );
    }

    #[test]
    fn debug_never_panics_while_the_set_is_borrowed() {
        let set = UnpublishedSet::new();
        let handle = set.clone();
        let _held = set.0.borrow_mut();
        assert_eq!(format!("{handle:?}"), "UnpublishedSet { <borrowed> }");
    }
}
