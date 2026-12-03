//! The detail of one PR (#6). ADR 0003 § 4 « Détail (#6) » (texts, keys, errors, reload after `Signal::Published`).
//!
//! Opened by `Enter` on the PR list. Loads a [`PrPage`] (four requests joined with `tokio::try_join!`, the first
//! error wins) as one [`Outcome::PrPage`]. Opens [`super::diff::DiffScreen`] (`d`) and
//! [`super::compose::ComposeScreen`] (`c`, `a`, `x`, `s`, only as [`actions`] allows).
//!
//! Owns the PR's [`UnpublishedSet`] (ADR 0004 § 5): created here, lent to the Diff and the compose screens, dropped
//! with the screen.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use gh_client::{
    Comment, LineComment, Mergeable, PrNumber, PrState, PullDetail, RepoName, Review, ReviewState,
    Timestamp, User, Verdict,
};
use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};

use super::compose::{ComposeScreen, Kind, Target};
use super::diff::DiffScreen;
use super::keys::{self, Binding, HelpRow};
use super::text::{self, clean, markdown};
use super::unpublished::UnpublishedSet;
use super::{Flow, Outcome, RequestId, Shared, Signal, View, error_message};
use crate::{KeyCode, KeyEvent, KeyModifiers};

/// Everything the detail shows, loaded together.
#[derive(Clone, Debug)]
pub(crate) struct PrPage {
    /// `Client::pull`.
    pub(crate) pull: PullDetail,
    /// `Client::reviews` (never pending).
    pub(crate) reviews: Vec<Review>,
    /// `Client::comments`.
    pub(crate) comments: Vec<Comment>,
    /// `Client::current_user`, to tell an Own PR.
    pub(crate) viewer: User,
    /// `Client::line_comments`. Its failure alone does not fail the page: the conversation says so.
    pub(crate) line_comments: Result<Vec<LineComment>, gh_client::Error>,
}

/// Actions of this screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Up,
    Down,
    PageUp,
    PageDown,
    Refresh,
    Diff,
    Comment,
    Approve,
    RequestChanges,
    Submit,
}

/// Key table of this screen (help order). The publishing keys are offered only as [`actions`] allows.
const TABLE: [Binding<Action>; 10] = [
    Binding {
        label: "Up/k",
        what: "Scroll up",
        action: Action::Up,
        keys: &[
            (KeyCode::Up, KeyModifiers::NONE),
            (KeyCode::Char('k'), KeyModifiers::NONE),
        ],
    },
    Binding {
        label: "Down/j",
        what: "Scroll down",
        action: Action::Down,
        keys: &[
            (KeyCode::Down, KeyModifiers::NONE),
            (KeyCode::Char('j'), KeyModifiers::NONE),
        ],
    },
    Binding {
        label: "PgUp",
        what: "Page up",
        action: Action::PageUp,
        keys: &[(KeyCode::PageUp, KeyModifiers::NONE)],
    },
    Binding {
        label: "PgDn",
        what: "Page down",
        action: Action::PageDown,
        keys: &[(KeyCode::PageDown, KeyModifiers::NONE)],
    },
    Binding {
        label: "r",
        what: "Refresh",
        action: Action::Refresh,
        keys: &[(KeyCode::Char('r'), KeyModifiers::NONE)],
    },
    Binding {
        label: "d",
        what: "Diff",
        action: Action::Diff,
        keys: &[(KeyCode::Char('d'), KeyModifiers::NONE)],
    },
    Binding {
        label: "c",
        what: "Comment",
        action: Action::Comment,
        keys: &[(KeyCode::Char('c'), KeyModifiers::NONE)],
    },
    Binding {
        label: "a",
        what: "Approve",
        action: Action::Approve,
        keys: &[(KeyCode::Char('a'), KeyModifiers::NONE)],
    },
    Binding {
        label: "x",
        what: "Request changes",
        action: Action::RequestChanges,
        keys: &[(KeyCode::Char('x'), KeyModifiers::NONE)],
    },
    Binding {
        label: "s",
        what: "Submit review",
        action: Action::Submit,
        keys: &[(KeyCode::Char('s'), KeyModifiers::NONE)],
    },
];

/// What the screen has to show.
enum Load {
    /// The first answer has not come yet.
    Loading,
    /// The page; kept while a reload is in flight.
    Loaded(Box<PrPage>),
    /// The request failed: a message for the user.
    Failed(String),
}

/// The PR detail screen.
pub(crate) struct PrDetailScreen {
    repo: RepoName,
    number: PrNumber,
    load: Load,
    /// The latest request; only its answer is applied.
    pending: Option<RequestId>,
    /// First row shown. May exceed `max_scroll` (after a reload that shortened the content, or after
    /// `Published`, which asks for the end): every use brings it back within.
    scroll: usize,
    /// Largest useful `scroll` and rows per screen, measured by the last render (key handling has no frame).
    max_scroll: Cell<usize>,
    page: Cell<usize>,
    /// The wrapped rows of the content and the width they were wrapped to; emptied by each new `Load`.
    rows: RefCell<Option<(usize, Vec<Line<'static>>)>>,
    /// [`UnpublishedSet::version`] when `rows` were built: another version builds them again.
    rows_version: Cell<u64>,
    /// Scroll to the end when the next answer arrives (after a published Comment or Review).
    to_end: bool,
    /// The Unpublished line comments of this PR, and the text kept after a failed publication.
    unpublished: UnpublishedSet,
}

impl PrDetailScreen {
    /// Opened by `Enter` on the PR list (which passes `repo.name.clone()`); starts loading the [`PrPage`] at once.
    pub(crate) fn new(repo: RepoName, number: PrNumber, shared: &mut Shared) -> Self {
        let mut screen = Self {
            repo,
            number,
            load: Load::Loading,
            pending: None,
            scroll: 0,
            max_scroll: Cell::new(0),
            page: Cell::new(0),
            rows: RefCell::new(None),
            rows_version: Cell::new(0),
            to_end: false,
            unpublished: UnpublishedSet::new(),
        };
        screen.load(shared);
        screen
    }

    /// Requests the page: four parts of the 0.1 (all or nothing) and the published Line comments, whose failure
    /// alone is shown in the conversation. The content already shown stays until the answer comes.
    fn load(&mut self, shared: &mut Shared) {
        let client = shared.client().clone();
        let repo = self.repo.clone();
        let number = self.number;
        self.pending = Some(shared.spawn(async move {
            let (page, line_comments) = tokio::join!(
                async {
                    tokio::try_join!(
                        client.pull(&repo, number),
                        client.reviews(&repo, number),
                        client.comments(&repo, number),
                        client.current_user(),
                    )
                },
                client.line_comments(&repo, number),
            );
            Outcome::PrPage(page.map(|(pull, reviews, comments, viewer)| {
                Box::new(PrPage {
                    pull,
                    reviews,
                    comments,
                    viewer,
                    line_comments,
                })
            }))
        }));
    }

    fn scroll_down(&mut self, rows: usize) {
        self.scroll = self.scroll.saturating_add(rows).min(self.max_scroll.get());
    }

    fn scroll_up(&mut self, rows: usize) {
        self.scroll = self.scroll.min(self.max_scroll.get()).saturating_sub(rows);
    }

    /// A page of scrolling: the rows of the screen but one, so the last line stays in view.
    fn page_rows(&self) -> usize {
        self.page.get().saturating_sub(1).max(1)
    }

    /// The compose screen for `kind`, if the loaded PR allows it; nothing otherwise. A Review without Verdict
    /// (`s`) needs at least one Unpublished line comment.
    fn open_compose(&mut self, kind: Kind) -> Flow {
        let Load::Loaded(page) = &self.load else {
            return Flow::Handled;
        };
        if !allowed(actions(&page.pull, &page.viewer), kind, &self.unpublished) {
            return Flow::Handled;
        }
        let target = Target {
            repo: self.repo.clone(),
            number: self.number,
            head: page.pull.head_sha.clone(),
        };
        let draft = self.unpublished.take_draft(kind);
        Flow::Push(Box::new(ComposeScreen::new(
            target,
            kind,
            draft,
            self.unpublished.clone(),
        )))
    }
}

impl View for PrDetailScreen {
    /// `<owner/name> · #<n>`.
    fn title(&self) -> String {
        format!("{} · {}", self.repo, self.number)
    }

    fn help(&self) -> Vec<HelpRow> {
        keys::help_rows(&TABLE)
    }

    fn key(&mut self, key: KeyEvent, shared: &mut Shared) -> Flow {
        match keys::lookup(&TABLE, key) {
            Some(Action::Up) => self.scroll_up(1),
            Some(Action::Down) => self.scroll_down(1),
            Some(Action::PageUp) => self.scroll_up(self.page_rows()),
            Some(Action::PageDown) => self.scroll_down(self.page_rows()),
            Some(Action::Refresh) => self.load(shared),
            Some(Action::Diff) => {
                let viewer = match &self.load {
                    Load::Loaded(page) => Some(page.viewer.clone()),
                    Load::Loading | Load::Failed(_) => None,
                };
                return Flow::Push(Box::new(DiffScreen::new(
                    self.repo.clone(),
                    self.number,
                    viewer,
                    self.unpublished.clone(),
                    shared,
                )));
            }
            Some(Action::Comment) => return self.open_compose(Kind::Comment),
            Some(Action::Approve) => {
                return self.open_compose(Kind::Review(Some(Verdict::Approve)));
            }
            Some(Action::RequestChanges) => {
                return self.open_compose(Kind::Review(Some(Verdict::RequestChanges)));
            }
            Some(Action::Submit) => return self.open_compose(Kind::Review(None)),
            None => return Flow::Ignored,
        }
        Flow::Handled
    }

    fn apply(&mut self, id: RequestId, outcome: Outcome, _shared: &mut Shared) -> Option<Outcome> {
        if self.pending != Some(id) {
            return Some(outcome);
        }
        self.pending = None;
        match outcome {
            Outcome::PrPage(Ok(page)) => {
                tracing::debug!(
                    comments = page.comments.len(),
                    reviews = page.reviews.len(),
                    "pull request loaded"
                );
                self.unpublished.seen_head(&page.pull.head_sha);
                self.load = Load::Loaded(page);
                self.rows.take();
                if std::mem::take(&mut self.to_end) {
                    self.scroll = usize::MAX;
                }
            }
            Outcome::PrPage(Err(error)) => {
                tracing::warn!(%error, "loading the pull request failed");
                self.to_end = false;
                self.load = Load::Failed(error_message("load the pull request", &error));
                self.rows.take();
            }
            Outcome::TaskFailed => {
                self.to_end = false;
                self.load = Load::Failed(super::TASK_FAILED.to_owned());
                self.rows.take();
            }
            other => return Some(other),
        }
        None
    }

    /// [`Signal::Published`]: reloads, then scrolls to the end once the answer arrives. [`Signal::Kept`]: keeps
    /// the text for the next compose screen of the same kind; nothing is reloaded (the user refreshes with `r`).
    fn signal(&mut self, signal: Signal, shared: &mut Shared) {
        match signal {
            Signal::Published => {
                self.load(shared);
                self.to_end = true;
            }
            Signal::Kept(draft) => self.unpublished.keep_draft(draft),
        }
    }

    /// The detail owns the PR's Unpublished line comments: closing it drops them.
    fn unpublished(&self) -> usize {
        self.unpublished.len()
    }

    fn render(&self, frame: &mut Frame<'_>, area: Rect) {
        let width = usize::from(area.width.saturating_sub(2));
        let height = usize::from(area.height.saturating_sub(2));
        let mut cache = self.rows.borrow_mut();
        let version = self.unpublished.version();
        if self.rows_version.replace(version) != version {
            *cache = None;
        }
        if cache
            .as_ref()
            .is_none_or(|(wrapped_to, _)| *wrapped_to != width)
        {
            let lines = match &self.load {
                Load::Loading => Vec::new(),
                Load::Loaded(page) => content_lines(page, &self.unpublished),
                Load::Failed(message) => vec![Line::from(message.clone()).red()],
            };
            let rows = lines.iter().flat_map(|line| wrap(line, width)).collect();
            *cache = Some((width, rows));
        }
        let rows = &cache.as_ref().expect("filled above").1;
        let max = rows.len().saturating_sub(height);
        self.max_scroll.set(max);
        self.page.set(height);
        let visible: Vec<Line<'static>> = rows
            .iter()
            .skip(self.scroll.min(max))
            .take(height)
            .cloned()
            .collect();
        frame.render_widget(Paragraph::new(visible).block(Block::bordered()), area);
    }
}

/// Whether `kind` may be written on a PR with these `actions`: a Comment unless refused, a Verdict only on
/// `All`, a Review without Verdict (`s`) unless refused and only with at least one Unpublished line comment. A
/// Line comment is written from the Diff only. The one rule of the detail and the Diff.
pub(crate) fn allowed(actions: Actions, kind: Kind, unpublished: &UnpublishedSet) -> bool {
    match (actions, kind) {
        (Actions::None(_), _) | (_, Kind::LineComment) => false,
        (_, Kind::Review(None)) => !unpublished.is_empty(),
        (Actions::All, _) | (Actions::CommentOnly, Kind::Comment) => true,
        (Actions::CommentOnly, Kind::Review(Some(_))) => false,
    }
}

/// The lines of the detail (ADR 0003 § 4), before wrapping. Every text from the network goes through `clean`
/// (here or in `markdown`). Under the actions line, what `unpublished` says (ADR 0004 § 6).
fn content_lines(page: &PrPage, unpublished: &UnpublishedSet) -> Vec<Line<'static>> {
    let pull = &page.pull;
    let mut lines = vec![
        Line::from(format!("{} {}", pull.number, clean(&pull.title))).bold(),
        Line::from(summary(pull)),
        Line::from(format!(
            "Created {} · updated {} · {} files · +{} -{}",
            pull.created_at.date(),
            pull.updated_at.date(),
            pull.changed_files,
            pull.additions,
            pull.deletions
        ))
        .dim(),
        Line::from(verdicts_text(&page.reviews)),
        Line::from(actions_text(
            actions(pull, &page.viewer),
            !unpublished.is_empty(),
        )),
    ];
    lines.extend(unpublished.detail_lines());
    lines.push(Line::default());
    lines.push(Line::from("Description").bold());
    match pull.body.as_deref().filter(|body| !body.is_empty()) {
        Some(body) => lines.extend(markdown(body, 0)),
        None => lines.push(Line::from("No description.")),
    }
    lines.push(Line::default());
    lines.extend(conversation(page));
    lines
}

/// `<state> · @<author> · <head> → <base>`, then the mergeability of an open PR.
fn summary(pull: &PullDetail) -> String {
    let state = match pull.state {
        PrState::Open { draft: true } => "draft",
        PrState::Open { draft: false } => "open",
        PrState::Closed => "closed",
        PrState::Merged => "merged",
    };
    let mut text = format!(
        "{state} · @{} · {} → {}",
        clean(&pull.author),
        clean(&pull.head_label),
        clean(&pull.base_ref)
    );
    if pull.state.is_open() {
        text.push_str(match pull.mergeable {
            Mergeable::Yes => " · mergeable",
            Mergeable::Conflicts => " · conflicts",
            Mergeable::Unknown => " · mergeability unknown",
        });
    }
    text
}

/// `Verdicts: @carol Approve · @dave Request changes`, or `Verdicts: none`.
fn verdicts_text(reviews: &[Review]) -> String {
    let given: Vec<String> = verdicts(reviews)
        .into_iter()
        .map(|(author, verdict)| {
            let what = match verdict {
                Verdict::Approve => "Approve",
                Verdict::RequestChanges => "Request changes",
            };
            format!("@{} {what}", clean(&author))
        })
        .collect();
    if given.is_empty() {
        "Verdicts: none".to_owned()
    } else {
        format!("Verdicts: {}", given.join(" · "))
    }
}

/// The line of actions (and, when something is refused, why); `s Submit review` when `unpublished` (at least one
/// Unpublished line comment) and something may be published.
fn actions_text(actions: Actions, unpublished: bool) -> String {
    match (actions, unpublished) {
        (Actions::All, false) => "c Comment · a Approve · x Request changes · d Diff".to_owned(),
        (Actions::All, true) => {
            "c Comment · a Approve · x Request changes · s Submit review · d Diff".to_owned()
        }
        (Actions::CommentOnly, false) => {
            "c Comment · d Diff · Verdicts are not offered on your own PR.".to_owned()
        }
        (Actions::CommentOnly, true) => {
            "c Comment · s Submit review · d Diff · Verdicts are not offered on your own PR."
                .to_owned()
        }
        (Actions::None(refusal), _) => format!("d Diff · {}", refusal_text(refusal)),
    }
}

/// Why nothing can be published: `This repo is archived: read-only.`, `This PR is closed: no comment or
/// review.`, `This PR is merged: no comment or review.` (the detail's actions line and the Diff's notice).
pub(crate) fn refusal_text(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::Archived => "This repo is archived: read-only.",
        Refusal::Closed => "This PR is closed: no comment or review.",
        Refusal::Merged => "This PR is merged: no comment or review.",
    }
}

/// One item of the conversation: a Comment, or a Review that has a text or Line comments.
struct Entry<'a> {
    at: Option<&'a Timestamp>,
    author: &'a str,
    /// `None` for a Comment.
    label: Option<&'static str>,
    text: &'a str,
    /// Published Line comments of this Review; always 0 for a Comment.
    line_comments: usize,
}

/// How many published Line comments each Review (by id) has; those without a Review are not counted.
fn line_comment_counts(comments: &[LineComment]) -> HashMap<u64, usize> {
    let mut counts = HashMap::new();
    for review_id in comments.iter().filter_map(|comment| comment.review_id) {
        *counts.entry(review_id).or_insert(0) += 1;
    }
    counts
}

/// `Conversation (<k>)` and its entries in chronological order (a Review without date last).
fn conversation(page: &PrPage) -> Vec<Line<'static>> {
    let comments = page.comments.iter().map(|comment| Entry {
        at: Some(&comment.created_at),
        author: &comment.author,
        label: None,
        text: &comment.body,
        line_comments: 0,
    });
    // A failed route gives no counts: the Reviews are filtered by their text alone, as before Line comments.
    let counts = page
        .line_comments
        .as_ref()
        .map(|published| line_comment_counts(published))
        .unwrap_or_default();
    let reviews = page.reviews.iter().filter_map(|review| {
        let text = review.body.as_deref().unwrap_or_default();
        let line_comments = counts.get(&review.id).copied().unwrap_or(0);
        if text.is_empty() && line_comments == 0 {
            return None;
        }
        Some(Entry {
            at: review.submitted_at.as_ref(),
            author: &review.author,
            label: Some(match review.state {
                ReviewState::Approved => "Approve",
                ReviewState::ChangesRequested => "Request changes",
                ReviewState::Commented => "review",
                ReviewState::Dismissed => "dismissed",
            }),
            text,
            line_comments,
        })
    });
    let mut entries: Vec<Entry<'_>> = comments.chain(reviews).collect();
    // Stable: a Comment and a Review of the same second keep their order of listing.
    entries.sort_by(|a, b| {
        a.at.is_none()
            .cmp(&b.at.is_none())
            .then_with(|| a.at.cmp(&b.at))
    });
    let mut lines = vec![Line::from(format!("Conversation ({})", entries.len())).bold()];
    if let Err(error) = &page.line_comments {
        let message = error_message("load the line comments", error);
        lines.push(Line::from(message).red());
    }
    if entries.is_empty() {
        lines.push(Line::from("No comments."));
    }
    for (index, entry) in entries.iter().enumerate() {
        if index > 0 {
            lines.push(Line::default());
        }
        let mut header = format!("@{}", clean(entry.author));
        if let Some(at) = entry.at {
            header.push_str(&format!(" · {}", at.date()));
        }
        if let Some(label) = entry.label {
            header.push_str(&format!(" · {label}"));
        }
        match entry.line_comments {
            0 => {}
            1 => header.push_str(" · 1 line comment"),
            count => header.push_str(&format!(" · {count} line comments")),
        }
        lines.push(Line::from(header).bold());
        lines.extend(markdown(entry.text, 2));
    }
    lines
}

/// One grapheme-like cluster of a line: a character with the zero-width ones that follow it (combining marks,
/// variation selectors) and, after a zero-width joiner, the next character. Never cut in two.
struct Cluster {
    text: String,
    style: Style,
    /// Display width in columns (`Span::width`, i.e. unicode-width of the whole cluster).
    width: usize,
}

/// The clusters of `line`, each with the style of its first character.
fn clusters(line: &Line<'_>) -> Vec<Cluster> {
    let mut cells: Vec<Cluster> = Vec::new();
    for span in &line.spans {
        let style = line.style.patch(span.style);
        for c in span.content.chars() {
            let mut buf = [0; 4];
            let one = &*c.encode_utf8(&mut buf);
            match cells.last_mut() {
                Some(last) if text::continues(&last.text, c) => {
                    last.text.push(c);
                    last.width = text::width(&last.text);
                }
                _ => cells.push(Cluster {
                    text: one.to_owned(),
                    style,
                    width: text::width(one),
                }),
            }
        }
    }
    cells
}

/// `line` cut into rows of at most `width` columns: at the last space that fits, else inside the word. Styles are
/// kept. Always at least one row. A cluster wider than `width` (a wide character at width 1) gets a row of its
/// own and overflows it: nothing narrower exists, and nothing is lost.
fn wrap(line: &Line<'_>, width: usize) -> Vec<Line<'static>> {
    let width = width.max(1);
    let cells = clusters(line);
    let mut rows: Vec<&[Cluster]> = Vec::new();
    let mut rest = cells.as_slice();
    loop {
        let total: usize = rest.iter().map(|cell| cell.width).sum();
        if total <= width || rest.len() == 1 {
            rows.push(rest);
            break;
        }
        // The clusters that fit (at least one, to make progress).
        let mut used = 0;
        let fit = rest
            .iter()
            .take_while(|cell| {
                used += cell.width;
                used <= width
            })
            .count()
            .max(1);
        // A space at index 0..=fit ends a row (the space is dropped), unless the row would be only spaces.
        let at = rest[..=fit]
            .iter()
            .rposition(|cell| cell.text == " ")
            .filter(|&at| rest[..at].iter().any(|cell| cell.text != " "));
        match at {
            Some(at) => {
                rows.push(&rest[..at]);
                rest = &rest[at + 1..];
            }
            None => {
                rows.push(&rest[..fit]);
                rest = &rest[fit..];
            }
        }
        if rest.is_empty() {
            break;
        }
    }
    rows.into_iter().map(row_line).collect()
}

/// A row of clusters as a `Line`, consecutive clusters of the same style in one span.
fn row_line(row: &[Cluster]) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut current = String::new();
    let mut style = Style::new();
    for cell in row {
        if !current.is_empty() && cell.style != style {
            spans.push(Span::styled(std::mem::take(&mut current), style));
        }
        style = cell.style;
        current.push_str(&cell.text);
    }
    if !current.is_empty() {
        spans.push(Span::styled(current, style));
    }
    Line::from(spans)
}

/// What the user may do on this PR (pure, unit-tested).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Actions {
    /// Open, not archived, not own: Comment and both Verdicts.
    All,
    /// Own PR: Comment only.
    CommentOnly,
    /// Nothing that publishes; the reason is shown.
    None(Refusal),
}

/// Why nothing can be published on a PR.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// [`PullDetail::archived`].
    Archived,
    /// Closed without merge.
    Closed,
    /// Merged.
    Merged,
}

/// Archived (`PullDetail::archived`, fresh at each load) beats Closed / Merged, which beat Own PR.
/// Own PR: author == viewer login, ASCII case-insensitive. The Repo loaded at start-up is not used (it may be
/// stale). Pure, never panics.
pub(crate) fn actions(pull: &PullDetail, viewer: &User) -> Actions {
    if pull.archived {
        return Actions::None(Refusal::Archived);
    }
    match pull.state {
        PrState::Closed => Actions::None(Refusal::Closed),
        PrState::Merged => Actions::None(Refusal::Merged),
        PrState::Open { .. } if pull.author.eq_ignore_ascii_case(&viewer.login) => {
            Actions::CommentOnly
        }
        PrState::Open { .. } => Actions::All,
    }
}

/// Current verdict per reviewer: the latest Approved / ChangesRequested / Dismissed review of each author, in the
/// order of those latest reviews; an author whose latest is Dismissed is left out; Commented is not a verdict.
/// Pure, never panics.
pub(crate) fn verdicts(reviews: &[Review]) -> Vec<(String, Verdict)> {
    // One entry per author, moved to the end by each of their later verdict reviews; `None`: dismissed.
    let mut latest: Vec<(&str, Option<Verdict>)> = Vec::new();
    for review in reviews {
        let verdict = match review.state {
            ReviewState::Approved => Some(Verdict::Approve),
            ReviewState::ChangesRequested => Some(Verdict::RequestChanges),
            ReviewState::Dismissed => None,
            ReviewState::Commented => continue,
        };
        latest.retain(|(author, _)| !author.eq_ignore_ascii_case(&review.author));
        latest.push((&review.author, verdict));
    }
    latest
        .into_iter()
        .filter_map(|(author, verdict)| Some((author.to_owned(), verdict?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gh_client::{ApiBase, Client, Token};
    use gh_fake::{FakeGitHub, PullReview, PullState, ReviewState, State};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::style::Modifier;
    use tokio::sync::mpsc;

    use crate::ui::Draft;
    use crate::ui::text::Rng;

    /// A fake server holding PR #1 of `alice/notes` (signed-in user `alice`) and a client for it; the server
    /// stops when it is dropped.
    async fn fake_client(pull: gh_fake::Pull, archived: bool) -> (FakeGitHub, Client) {
        let mut state = State::new(gh_fake::User {
            login: "alice".into(),
            id: 1,
        });
        let mut repo = gh_fake::Repo::new("alice", "notes");
        repo.archived = archived;
        state.repos = vec![repo];
        state.pulls = vec![pull];
        let token = state.token.clone();
        let fake = FakeGitHub::start(state).await.expect("fake server");
        let client = Client::new(
            ApiBase::parse(&fake.base_url()).expect("base url"),
            Token::new(token).expect("token"),
        )
        .expect("client");
        (fake, client)
    }

    /// The detail, the reviews and the signed-in user (`alice`) of PR #1 of `alice/notes` as the client reads
    /// them from the fake: the model types are built by `gh-client` only.
    async fn fetch(pull: gh_fake::Pull, archived: bool) -> (PullDetail, Vec<Review>, User) {
        let (_fake, client) = fake_client(pull, archived).await;
        let name = RepoName::new("alice", "notes").expect("repo name");
        let number = PrNumber::new(1).expect("number");
        let detail = client.pull(&name, number).await.expect("pull");
        let reviews = client.reviews(&name, number).await.expect("reviews");
        let viewer = client.current_user().await.expect("user");
        (detail, reviews, viewer)
    }

    /// A published Line comment of the fake, on `review` (None: without a Review).
    fn fake_line_comment(
        id: u64,
        review: Option<u64>,
        line: Option<u32>,
    ) -> gh_fake::PullReviewComment {
        gh_fake::PullReviewComment {
            id,
            review_id: review,
            in_reply_to_id: None,
            author: Some("carol".to_owned()),
            body: "A remark.".to_owned(),
            path: "README.md".to_owned(),
            subject_type: gh_fake::SubjectType::Line,
            side: gh_fake::Side::Right,
            line,
            original_line: Some(2),
            commit_id: format!("{:040x}", 1),
            original_commit_id: format!("{:040x}", 1),
            created_at: "2026-03-01T10:00:00Z".to_owned(),
        }
    }

    #[tokio::test]
    async fn line_comment_counts_group_the_published_line_comments_by_review() {
        let mut one = pull("bob", PullState::Open);
        one.line_comments = vec![
            fake_line_comment(1, Some(11), Some(2)),
            fake_line_comment(2, Some(12), Some(1)),
            fake_line_comment(3, Some(11), Some(3)),
            // Outdated still belongs to its Review; one without a Review belongs to none.
            fake_line_comment(4, Some(11), None),
            fake_line_comment(5, None, Some(2)),
        ];
        // A File comment (no line) with a Review is counted too.
        let mut file_comment = fake_line_comment(6, Some(12), None);
        file_comment.subject_type = gh_fake::SubjectType::File;
        one.line_comments.push(file_comment);
        let (_fake, client) = fake_client(one, false).await;
        let name = RepoName::new("alice", "notes").expect("repo name");
        let number = PrNumber::new(1).expect("number");
        let published = client
            .line_comments(&name, number)
            .await
            .expect("line comments");
        assert_eq!(published.len(), 6);
        let expected: HashMap<u64, usize> = HashMap::from([(11, 3), (12, 2)]);
        assert_eq!(line_comment_counts(&published), expected);
        assert!(line_comment_counts(&[]).is_empty());
    }

    fn pull(author: &str, state: PullState) -> gh_fake::Pull {
        let mut pull = gh_fake::Pull::new("alice", "notes", 1, "Title", author);
        pull.state = state;
        pull
    }

    fn review(id: u64, author: &str, state: ReviewState) -> PullReview {
        PullReview {
            id,
            author: Some(author.to_owned()),
            state,
            body: String::new(),
            submitted_at: (state != ReviewState::Pending)
                .then(|| format!("2026-03-01T10:00:{id:02}Z")),
            commit_id: format!("{:040x}", 1),
        }
    }

    async fn verdicts_of(reviews: Vec<PullReview>) -> Vec<(String, Verdict)> {
        let mut pull = pull("bob", PullState::Open);
        pull.reviews = reviews;
        let (_, reviews, _) = fetch(pull, false).await;
        verdicts(&reviews)
    }

    fn approve(author: &str) -> (String, Verdict) {
        (author.to_owned(), Verdict::Approve)
    }

    fn changes(author: &str) -> (String, Verdict) {
        (author.to_owned(), Verdict::RequestChanges)
    }

    #[tokio::test]
    async fn an_open_pr_of_someone_else_offers_comment_and_both_verdicts() {
        let (detail, _, viewer) = fetch(pull("bob", PullState::Open), false).await;
        assert_eq!(actions(&detail, &viewer), Actions::All);
        let mut draft = pull("bob", PullState::Open);
        draft.draft = true;
        let (detail, _, viewer) = fetch(draft, false).await;
        assert_eq!(actions(&detail, &viewer), Actions::All);
    }

    #[tokio::test]
    async fn an_own_pr_offers_the_comment_only_whatever_the_case_of_the_login() {
        for author in ["alice", "ALICE", "Alice"] {
            let (detail, _, viewer) = fetch(pull(author, PullState::Open), false).await;
            assert_eq!(actions(&detail, &viewer), Actions::CommentOnly, "{author}");
        }
    }

    #[tokio::test]
    async fn a_closed_or_merged_pr_offers_nothing_even_when_it_is_own() {
        for (author, state, refusal) in [
            ("bob", PullState::Closed, Refusal::Closed),
            ("alice", PullState::Closed, Refusal::Closed),
            ("bob", PullState::Merged, Refusal::Merged),
            ("alice", PullState::Merged, Refusal::Merged),
        ] {
            let (detail, _, viewer) = fetch(pull(author, state), false).await;
            assert_eq!(
                actions(&detail, &viewer),
                Actions::None(refusal),
                "{author} {state:?}"
            );
        }
    }

    #[tokio::test]
    async fn an_archived_repo_beats_closed_merged_and_own() {
        for (author, state) in [
            ("bob", PullState::Open),
            ("alice", PullState::Open),
            ("bob", PullState::Closed),
            ("alice", PullState::Merged),
        ] {
            let (detail, _, viewer) = fetch(pull(author, state), true).await;
            assert!(detail.archived);
            assert_eq!(
                actions(&detail, &viewer),
                Actions::None(Refusal::Archived),
                "{author} {state:?}"
            );
        }
    }

    #[tokio::test]
    async fn verdicts_list_the_latest_verdict_of_each_reviewer_in_the_order_of_those_reviews() {
        let got = verdicts_of(vec![
            review(1, "carol", ReviewState::Approved),
            review(2, "dave", ReviewState::ChangesRequested),
            review(3, "carol", ReviewState::ChangesRequested),
            review(4, "dave", ReviewState::Approved),
            review(5, "erin", ReviewState::Approved),
        ])
        .await;
        // Latest reviews: carol (3), dave (4), erin (5).
        assert_eq!(got, [changes("carol"), approve("dave"), approve("erin")]);
    }

    #[tokio::test]
    async fn verdicts_ignore_comments_pending_reviews_and_dismissed_verdicts() {
        let got = verdicts_of(vec![
            review(1, "carol", ReviewState::Approved),
            review(2, "carol", ReviewState::Commented),
            review(3, "dave", ReviewState::ChangesRequested),
            review(4, "dave", ReviewState::Dismissed),
            review(5, "alice", ReviewState::Pending),
            review(6, "erin", ReviewState::Commented),
        ])
        .await;
        // A comment after an approval does not take it back; a dismissed verdict leaves the reviewer out.
        assert_eq!(got, [approve("carol")]);
        assert!(verdicts_of(Vec::new()).await.is_empty());
    }

    #[tokio::test]
    async fn a_verdict_given_again_after_a_dismissal_counts() {
        let got = verdicts_of(vec![
            review(1, "dave", ReviewState::ChangesRequested),
            review(2, "dave", ReviewState::Dismissed),
            review(3, "dave", ReviewState::Approved),
        ])
        .await;
        assert_eq!(got, [approve("dave")]);
    }

    #[tokio::test]
    async fn reviewers_are_told_apart_without_regard_to_the_case_of_their_login() {
        let got = verdicts_of(vec![
            review(1, "Carol", ReviewState::Approved),
            review(2, "carol", ReviewState::ChangesRequested),
        ])
        .await;
        assert_eq!(got, [changes("carol")]);
    }

    #[test]
    fn the_table_binds_no_reserved_key() {
        assert!(!keys::uses_reserved_key(&TABLE));
    }

    #[test]
    fn the_help_offers_s_and_it_triggers_the_submit_without_a_verdict() {
        let rows = keys::help_rows(&TABLE);
        let submit = rows
            .iter()
            .find(|row| row.label == "s")
            .expect("a row for s");
        assert_eq!(submit.what, "Submit review");
        let press = |code, modifiers| keys::lookup(&TABLE, KeyEvent::new(code, modifiers));
        assert!(matches!(
            press(KeyCode::Char('s'), KeyModifiers::NONE),
            Some(Action::Submit)
        ));
        // `Ctrl-S` is not a key of this screen.
        assert!(press(KeyCode::Char('s'), KeyModifiers::CONTROL).is_none());
    }

    #[test]
    fn the_table_binds_no_key_twice_and_its_help_fits_with_the_global_rows() {
        assert!(!keys::binds_a_key_twice(&TABLE));
        let mut rows = keys::help_rows(&TABLE);
        rows.extend(keys::help_rows(&keys::GLOBAL));
        for row in rows {
            assert!(keys::help_row_fits(&row), "{row:?}");
        }
    }

    #[test]
    fn every_help_row_fits_the_help_box() {
        for row in keys::help_rows(&TABLE) {
            assert!(row.label.chars().count() <= 8, "{row:?}");
            assert!(row.what.chars().count() <= 26, "{row:?}");
        }
    }

    fn texts(rows: &[Line<'_>]) -> Vec<String> {
        rows.iter()
            .map(|row| row.spans.iter().map(|s| s.content.as_ref()).collect())
            .collect()
    }

    #[test]
    fn wrap_cuts_at_the_last_space_that_fits_or_inside_a_long_word() {
        let wrap_text =
            |text: &str, width: usize| texts(&wrap(&Line::from(text.to_owned()), width));
        assert_eq!(wrap_text("", 5), [""]);
        assert_eq!(wrap_text("abc", 5), ["abc"]);
        assert_eq!(wrap_text("abc def ghi", 7), ["abc def", "ghi"]);
        assert_eq!(wrap_text("abc def ghi", 8), ["abc def", "ghi"]);
        assert_eq!(wrap_text("abc def", 3), ["abc", "def"]);
        assert_eq!(wrap_text("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        // The indent of a long word is not made a row of its own.
        assert_eq!(wrap_text("  abcdefgh", 4), ["  ab", "cdef", "gh"]);
        // A trailing space that would start a row does not leave an empty one.
        assert_eq!(wrap_text("abcd ", 4), ["abcd"]);
        // Width 0 is treated as 1.
        assert_eq!(wrap_text("abc", 0), ["a", "b", "c"]);
    }

    #[test]
    fn wrap_keeps_the_styles_of_the_line_and_of_its_spans() {
        let line = Line::from(vec![Span::raw("ab "), Span::raw("cd").bold()]).dim();
        let rows = wrap(&line, 3);
        assert_eq!(texts(&rows), ["ab", "cd"]);
        let style = |row: &Line<'_>| row.spans[0].style.add_modifier;
        assert!(style(&rows[0]).contains(Modifier::DIM));
        assert!(!style(&rows[0]).contains(Modifier::BOLD));
        assert!(style(&rows[1]).contains(Modifier::DIM | Modifier::BOLD));
    }

    #[test]
    fn wrap_never_loses_a_character_nor_overflows_a_row() {
        const POOL: [&str; 10] = [
            "a",
            "b",
            "é",
            "e\u{301}",
            "日",
            "😀",
            "👨\u{200d}👩",
            "\u{301}",
            " ",
            "  ",
        ];
        // A cluster wider than the row gets a row of its own and overflows: nothing narrower can.
        let widest = POOL
            .iter()
            .map(|c| Span::raw(*c).width())
            .max()
            .expect("pool");
        let mut rng = Rng(0x2545_f491_4f6c_dd1d);
        for _ in 0..3000 {
            let len = rng.below(30);
            let text: String = (0..len).map(|_| POOL[rng.below(POOL.len())]).collect();
            let width = rng.below(9);
            let wrapped = wrap(&Line::from(text.clone()), width);
            let rows = texts(&wrapped);
            assert!(!rows.is_empty());
            for row in &wrapped {
                assert!(
                    row.width() <= width.max(widest),
                    "{text:?} at {width}: {rows:?}"
                );
                if width >= widest {
                    assert!(row.width() <= width, "{text:?} at {width}: {rows:?}");
                }
            }
            let kept: String = rows.concat().chars().filter(|c| *c != ' ').collect();
            let wanted: String = text.chars().filter(|c| *c != ' ').collect();
            assert_eq!(kept, wanted, "{text:?} at {width}: {rows:?}");
        }
    }

    /// What `screen` draws on a 100 × 30 test terminal, one row per line.
    fn drawn(terminal: &mut Terminal<TestBackend>, screen: &PrDetailScreen) -> String {
        terminal
            .draw(|frame| screen.render(frame, frame.area()))
            .expect("draw");
        let buffer = terminal.backend().buffer();
        let area = buffer.area;
        (area.top()..area.bottom())
            .map(|y| {
                (area.left()..area.right())
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn the_wrapped_rows_are_kept_until_the_width_changes() {
        let screen = PrDetailScreen {
            repo: RepoName::new("alice", "notes").expect("repo name"),
            number: PrNumber::new(1).expect("number"),
            load: Load::Failed("a failure".to_owned()),
            pending: None,
            scroll: 0,
            max_scroll: Cell::new(0),
            page: Cell::new(0),
            rows: RefCell::new(None),
            rows_version: Cell::new(0),
            to_end: false,
            unpublished: UnpublishedSet::new(),
        };
        let mut wide = Terminal::new(TestBackend::new(100, 10)).expect("terminal");
        assert!(drawn(&mut wide, &screen).contains("a failure"));
        // Same width: the kept rows are drawn again, not recomputed (a marker put in the cache shows).
        screen.rows.borrow_mut().as_mut().expect("cached").1 = vec![Line::from("kept rows")];
        let again = drawn(&mut wide, &screen);
        assert!(
            again.contains("kept rows") && !again.contains("a failure"),
            "{again}"
        );
        // Another width: wrapped again.
        let mut narrow = Terminal::new(TestBackend::new(40, 10)).expect("terminal");
        let other = drawn(&mut narrow, &screen);
        assert!(
            other.contains("a failure") && !other.contains("kept rows"),
            "{other}"
        );
    }

    #[test]
    fn the_detail_owns_its_unpublished_line_comments_and_counts_them() {
        let screen = PrDetailScreen {
            repo: RepoName::new("alice", "notes").expect("repo name"),
            number: PrNumber::new(1).expect("number"),
            load: Load::Loading,
            pending: None,
            scroll: 0,
            max_scroll: Cell::new(0),
            page: Cell::new(0),
            rows: RefCell::new(None),
            rows_version: Cell::new(0),
            to_end: false,
            unpublished: UnpublishedSet::new(),
        };
        assert_eq!(screen.unpublished(), 0);
        let lent = screen.unpublished.clone();
        let key = crate::ui::unpublished::LineKey {
            path: "a.rs".to_owned(),
            side: gh_client::Side::Right,
            line: std::num::NonZeroU32::new(1).expect("line"),
        };
        let head = gh_client::CommitSha::parse(&"a".repeat(40)).expect("sha");
        lent.put(key, gh_client::MessageBody::new("t").expect("text"), &head)
            .expect("put");
        assert_eq!(screen.unpublished(), 1, "the lent handle is the same set");
    }

    #[tokio::test]
    async fn a_kept_draft_is_stored_without_reload_and_given_back_to_the_same_kind_only() {
        let pull = gh_fake::Pull::new("alice", "notes", 1, "Title", "bob");
        let (_fake, client) = fake_client(pull, false).await;
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut shared = Shared {
            client,
            tx,
            in_flight: 0,
            next_id: 0,
            notice: None,
            pushed: Vec::new(),
            popped: None,
            editor: crate::editor::EditorVars::default(),
            edit: None,
        };
        let mut screen = PrDetailScreen::new(
            RepoName::new("alice", "notes").expect("repo name"),
            PrNumber::new(1).expect("number"),
            &mut shared,
        );
        let in_flight = shared.in_flight;
        let pending = screen.pending;
        screen.signal(
            Signal::Kept(Draft {
                kind: Kind::Comment,
                text: "kept text".to_owned(),
            }),
            &mut shared,
        );
        assert_eq!(shared.in_flight, in_flight, "no reload");
        assert_eq!(screen.pending, pending);
        assert!(!screen.to_end);
        // Another kind leaves it in place; the same kind takes it once.
        assert_eq!(
            screen
                .unpublished
                .take_draft(Kind::Review(Some(Verdict::Approve))),
            None
        );
        assert_eq!(
            screen.unpublished.take_draft(Kind::Comment).as_deref(),
            Some("kept text")
        );
        assert_eq!(screen.unpublished.take_draft(Kind::Comment), None);
        // The latest draft wins.
        for text in ["first", "second"] {
            screen.signal(
                Signal::Kept(Draft {
                    kind: Kind::Review(Some(Verdict::RequestChanges)),
                    text: text.to_owned(),
                }),
                &mut shared,
            );
        }
        assert_eq!(
            screen
                .unpublished
                .take_draft(Kind::Review(Some(Verdict::RequestChanges)))
                .as_deref(),
            Some("second")
        );
    }

    #[tokio::test]
    async fn after_a_published_signal_the_reload_scrolls_to_the_end_once_it_arrives() {
        let mut pull = gh_fake::Pull::new("alice", "notes", 1, "Long", "bob");
        pull.body = Some(
            (1..=100)
                .map(|i| format!("line {i:03}"))
                .collect::<Vec<_>>()
                .join("\n"),
        );
        let (_fake, client) = fake_client(pull, false).await;
        let (tx, mut rx) = mpsc::unbounded_channel();
        let mut shared = Shared {
            client,
            tx,
            in_flight: 0,
            next_id: 0,
            notice: None,
            pushed: Vec::new(),
            popped: None,
            editor: crate::editor::EditorVars::default(),
            edit: None,
        };
        let mut screen = PrDetailScreen::new(
            RepoName::new("alice", "notes").expect("repo name"),
            PrNumber::new(1).expect("number"),
            &mut shared,
        );
        let mut terminal = Terminal::new(TestBackend::new(100, 30)).expect("terminal");
        let (id, outcome) = rx.recv().await.expect("first answer");
        assert!(screen.apply(id, outcome, &mut shared).is_none());
        assert!(
            screen.rows.borrow().is_none(),
            "a new load empties the cache"
        );
        let top = drawn(&mut terminal, &screen);
        assert!(
            top.contains("line 001") && !top.contains("No comments."),
            "{top}"
        );

        screen.signal(Signal::Published, &mut shared);
        // Nothing moves before the answer: the content stays where it was.
        assert_eq!(drawn(&mut terminal, &screen), top);
        let (id, outcome) = rx.recv().await.expect("reload answer");
        assert!(screen.apply(id, outcome, &mut shared).is_none());
        let end = drawn(&mut terminal, &screen);
        assert!(
            end.contains("No comments.") && !end.contains("line 001"),
            "{end}"
        );

        // The request to scroll is spent: a plain reload keeps the position.
        screen.scroll_up(10);
        let before = drawn(&mut terminal, &screen);
        assert_ne!(before, end, "scroll_up did not move the content");
        screen.load(&mut shared);
        let (id, outcome) = rx.recv().await.expect("second reload answer");
        assert!(screen.apply(id, outcome, &mut shared).is_none());
        assert_eq!(drawn(&mut terminal, &screen), before);
    }
}
