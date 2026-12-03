//! The Diff of one PR: its changed files on the left, the patch of the selected one on the right, and under
//! each line the Line comments already published on it.
//! Contract: ADR 0003 § 4 « Diff » and ADR 0004 § 6 « Diff ». Two requests, each with its own [`RequestId`]:
//! the files ([`Outcome::DiffPage`]) and the Line comments ([`Outcome::LineComments`]), so that a failure of
//! the second leaves the patch readable. Every text from the network goes through [`text::clean`]; the patch is
//! split with `str::lines()` (so `\n` and `\r\n` end a line) and drawn without wrapping, windowed by screen
//! columns (a CJK character or an emoji takes two).
//!
//! `c` writes an Unpublished line comment on the line under the cursor and `s` opens the Review without Verdict
//! (ADR 0004 § 6), both in the PR's [`UnpublishedSet`], lent by the detail; the actions are recomputed from each
//! load, as on the detail.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::num::NonZeroU32;

use gh_client::{
    Anchor, CommitSha, FileChange, FileStatus, LineComment, PrNumber, PullDetail, RepoName, Side,
    User,
};
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};

use super::compose::{ComposeScreen, Kind, Target};
use super::keys::{self, Binding};
use super::patch::number_lines;
use super::pr_detail::{Actions, actions, allowed, refusal_text};
use super::text::{clean, clusters};
use super::unpublished::{LineKey, UnpublishedSet};
use super::{Flow, HelpRow, Notice, Outcome, RequestId, Shared, Signal, View, error_message};
use crate::{KeyCode, KeyEvent, KeyModifiers};

/// The Diff's load (ADR 0004 § 6): `Client::pull`, then `pull_files`, then `pull` again, in one task
/// ([`Outcome::DiffPage`]).
///
/// `head` is the common `head.sha` of both pulls, or `None` when it moved during the load (then `c` is refused:
/// `The PR changed while loading: press r.`). `pull` is the second answer: the Diff computes its actions from
/// it (state, archived) at each load. Owned by the Diff once received.
#[derive(Debug)]
pub(crate) struct DiffPage {
    /// The head both pulls agree on; `None` when it moved during the load.
    pub(crate) head: Option<gh_client::CommitSha>,
    /// The second `pull` answer.
    pub(crate) pull: gh_client::PullDetail,
    /// The changed files (`pull_files`), GitHub's order.
    pub(crate) files: Vec<gh_client::FileChange>,
}

/// Columns of one `Left` / `Right` step.
const HSTEP: usize = 8;
/// Columns of the margin of a patch row: the mark of a published Line comment (`•`), then that of an
/// Unpublished line comment (`■`).
const MARGIN: usize = 2;
/// Narrowest file list, in columns (borders included).
const MIN_LIST: u16 = 24;

/// What a key does on this screen.
#[derive(Clone, Copy)]
enum Action {
    Up,
    Down,
    PageUp,
    PageDown,
    Left,
    Right,
    Next,
    Previous,
    Refresh,
    Comment,
    Submit,
}

/// The key map of the screen, in the order of the help.
const TABLE: [Binding<Action>; 11] = [
    Binding {
        label: "n",
        what: "Next file",
        action: Action::Next,
        keys: &[(KeyCode::Char('n'), KeyModifiers::NONE)],
    },
    Binding {
        label: "p",
        what: "Previous file",
        action: Action::Previous,
        keys: &[(KeyCode::Char('p'), KeyModifiers::NONE)],
    },
    Binding {
        label: "Up/k",
        what: "Previous line",
        action: Action::Up,
        keys: &[
            (KeyCode::Up, KeyModifiers::NONE),
            (KeyCode::Char('k'), KeyModifiers::NONE),
        ],
    },
    Binding {
        label: "Down/j",
        what: "Next line",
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
        label: "Left/h",
        what: "Scroll left",
        action: Action::Left,
        keys: &[
            (KeyCode::Left, KeyModifiers::NONE),
            (KeyCode::Char('h'), KeyModifiers::NONE),
        ],
    },
    Binding {
        label: "Right/l",
        what: "Scroll right",
        action: Action::Right,
        keys: &[
            (KeyCode::Right, KeyModifiers::NONE),
            (KeyCode::Char('l'), KeyModifiers::NONE),
        ],
    },
    Binding {
        label: "r",
        what: "Reload",
        action: Action::Refresh,
        keys: &[(KeyCode::Char('r'), KeyModifiers::NONE)],
    },
    Binding {
        label: "c",
        what: "Comment this line",
        action: Action::Comment,
        keys: &[(KeyCode::Char('c'), KeyModifiers::NONE)],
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
    /// The changed files; kept while a reload is in flight.
    Loaded(Vec<FileChange>),
    /// The request failed: a message for the user.
    Failed(String),
}

/// The published Line comments of the PR.
enum Comments {
    /// The first answer has not come yet.
    Loading,
    /// Every Line comment of the PR, GitHub's order; kept while a reload is in flight.
    Loaded(Vec<LineComment>),
    /// The request failed: a message for the user, shown under the file header.
    Failed(String),
}

impl Comments {
    /// The Line comments of the file at `path` (in the order of the client, which is GitHub's, ADR 0004 § 1) and
    /// the message of a failed load, if any.
    fn of_file(&self, path: &str) -> (Vec<&LineComment>, Option<&str>) {
        match self {
            Self::Loaded(all) => (all.iter().filter(|c| c.path == path).collect(), None),
            Self::Failed(message) => (Vec::new(), Some(message)),
            Self::Loading => (Vec::new(), None),
        }
    }
}

/// The Diff screen.
pub(crate) struct DiffScreen {
    repo: RepoName,
    number: PrNumber,
    load: Load,
    comments: Comments,
    /// The latest request of each kind; only its answer is applied.
    pending_page: Option<RequestId>,
    pending_comments: Option<RequestId>,
    /// Index of the selected file (always valid for a loaded list, brought back within by every use).
    selected: usize,
    /// The line of the patch the cursor is on (0-based, never a comment row); brought back within the patch by
    /// every use.
    cursor: usize,
    /// First row shown, and first column shown. May exceed the bounds measured by the last render: every use
    /// brings them back within. The render moves `scroll` the least that keeps the cursor row in view.
    scroll: Cell<usize>,
    hscroll: usize,
    /// Measured by the last render (key handling has no frame): largest useful `scroll`, largest useful
    /// `hscroll`, rows of the patch view, first row of the file list shown.
    max_scroll: Cell<usize>,
    max_hscroll: Cell<usize>,
    page: Cell<usize>,
    list_offset: Cell<usize>,
    /// The rows of one file (the index of the file, then its layout): built once, not at every frame. Emptied by
    /// every change of file or of data ([`Self::select`], [`Self::set_files`], [`Self::set_comments`]); built
    /// again when [`UnpublishedSet::version`] changed.
    layout: RefCell<Option<(usize, FileRows)>>,
    /// The signed-in user, as the detail loaded it; `None` while it was not loaded (then `c` and `s` do nothing).
    viewer: Option<User>,
    /// The PR's Unpublished line comments, owned by the detail below.
    unpublished: UnpublishedSet,
    /// The head of the latest [`DiffPage`] (`None`: it moved during that load) and its pull, from which the
    /// actions are computed; `pull` is `None` until the first page.
    head: Option<CommitSha>,
    pull: Option<PullDetail>,
    /// A Review was published from this screen: `Esc` closes it with [`Signal::Published`] (the detail reloads).
    published: bool,
}

/// One row of the right pane under the file header.
enum Row {
    /// What is said about the Line comments of the file: a loading error (red) or the hidden ones.
    Notice { text: String, error: bool },
    /// Line `index` of the patch; `marked` when a published Line comment sits under it, `unpublished` when an
    /// Unpublished line comment does.
    Patch {
        index: usize,
        marked: bool,
        unpublished: bool,
    },
    /// `<author> · <date>` of a Line comment, indented and cleaned.
    CommentHead(String),
    /// A read-only row of an Unpublished line comment written on another version ([`UnpublishedSet::stale_in_file`]).
    Stale(Line<'static>),
    /// One line of the text of a Line comment, indented and cleaned.
    CommentLine(String),
    /// `Not published yet`, the head of an Unpublished line comment (yellow).
    UnpublishedHead,
    /// One line of the text of an Unpublished line comment, indented and cleaned (yellow).
    UnpublishedLine(String),
}

/// What a frame needs to know of a whole file: its rows, in order.
struct FileRows {
    rows: Vec<Row>,
    /// Columns of the longest patch line (once cleaned).
    longest: usize,
    /// Lines in the patch.
    patch_lines: usize,
    /// The width the notices were wrapped to.
    width: usize,
    /// [`UnpublishedSet::version`] when the rows were built.
    version: u64,
}

impl DiffScreen {
    /// Opened by `d` on the detail with what the detail knows: `viewer` (`None` while the detail is not loaded)
    /// and its [`UnpublishedSet`]. Starts loading the files and the Line comments at once.
    pub(crate) fn new(
        repo: RepoName,
        number: PrNumber,
        viewer: Option<User>,
        unpublished: UnpublishedSet,
        shared: &mut Shared,
    ) -> Self {
        let mut screen = Self::empty(repo, number);
        screen.viewer = viewer;
        screen.unpublished = unpublished;
        screen.load(shared);
        screen
    }

    fn empty(repo: RepoName, number: PrNumber) -> Self {
        Self {
            repo,
            number,
            load: Load::Loading,
            comments: Comments::Loading,
            pending_page: None,
            pending_comments: None,
            selected: 0,
            cursor: 0,
            scroll: Cell::new(0),
            hscroll: 0,
            max_scroll: Cell::new(0),
            max_hscroll: Cell::new(0),
            page: Cell::new(0),
            list_offset: Cell::new(0),
            layout: RefCell::new(None),
            viewer: None,
            unpublished: UnpublishedSet::new(),
            head: None,
            pull: None,
            published: false,
        }
    }

    /// A screen already loaded with `files`, for the drawing tests.
    #[cfg(test)]
    fn loaded(repo: RepoName, number: PrNumber, files: Vec<FileChange>) -> Self {
        let mut screen = Self::empty(repo, number);
        screen.load = Load::Loaded(files);
        screen
    }

    /// Requests the files and the Line comments; the content already shown stays until the answers come.
    fn load(&mut self, shared: &mut Shared) {
        let client = shared.client().clone();
        let (repo, number) = (self.repo.clone(), self.number);
        self.pending_page = Some(
            shared.spawn(async move { Outcome::DiffPage(load_page(&client, &repo, number).await) }),
        );
        let client = shared.client().clone();
        let (repo, number) = (self.repo.clone(), self.number);
        self.pending_comments = Some(shared.spawn(async move {
            Outcome::LineComments(client.line_comments(&repo, number).await)
        }));
    }

    fn files(&self) -> &[FileChange] {
        match &self.load {
            Load::Loaded(files) => files,
            Load::Loading | Load::Failed(_) => &[],
        }
    }

    /// Moves the selection by `step` (-1 or 1), stopping at both ends; a move puts the cursor and the view back at
    /// the top.
    fn select(&mut self, step: isize) {
        let last = self.files().len().saturating_sub(1);
        let next = self
            .selected
            .min(last)
            .saturating_add_signed(step)
            .min(last);
        if next != self.selected {
            self.layout.take();
            self.selected = next;
            self.reset_view();
        }
    }

    /// Puts the cursor and the view (both axes) back at the top.
    fn reset_view(&mut self) {
        self.cursor = 0;
        self.scroll.set(0);
        self.hscroll = 0;
    }

    /// Lines in the patch of the selected file (0 without a patch): read from the rows kept by the last frame when
    /// they are those of the file, counted otherwise (before the first frame, or after a change that dropped them).
    fn patch_lines(&self) -> usize {
        if let Some((index, layout)) = &*self.layout.borrow()
            && *index == self.selected
        {
            return layout.patch_lines;
        }
        self.files()
            .get(self.selected)
            .and_then(|file| file.patch.as_deref())
            .map_or(0, |patch| patch.lines().count())
    }

    /// Moves the cursor down by `lines`, stopping at the last line of the patch.
    fn cursor_down(&mut self, lines: usize) {
        let last = self.patch_lines().saturating_sub(1);
        self.cursor = self.cursor.min(last).saturating_add(lines).min(last);
    }

    /// Moves the cursor up by `lines`, stopping at the first line of the patch.
    fn cursor_up(&mut self, lines: usize) {
        let last = self.patch_lines().saturating_sub(1);
        self.cursor = self.cursor.min(last).saturating_sub(lines);
    }

    /// A page of cursor: the rows of the view but one. Only the cursor moves; the next frame scrolls the view to keep
    /// it in sight.
    fn page_rows(&self) -> usize {
        self.page.get().saturating_sub(1).max(1)
    }

    /// Replaces the files after a (re)load: the selection stays on the same path if it is still there.
    fn set_files(&mut self, files: Vec<FileChange>) {
        let path = self
            .files()
            .get(self.selected)
            .map(|file| file.path.clone());
        let same = path.and_then(|path| files.iter().position(|file| file.path == path));
        match same {
            Some(index) => self.selected = index,
            None => {
                self.selected = self.selected.min(files.len().saturating_sub(1));
                self.reset_view();
            }
        }
        self.layout.take();
        self.load = Load::Loaded(files);
    }

    /// `c`: opens the writing of an Unpublished line comment on the line under the cursor, in this order (ADR 0004
    /// § 6): nothing without a page or a viewer; the reason when nothing may be published; nothing on a file
    /// without patch, while loading, or on a line that cannot be commented; a notice when the head moved during
    /// the load, or when the set was written on another version.
    fn comment_line(&mut self, shared: &mut Shared) -> Flow {
        let (Some(pull), Some(viewer)) = (&self.pull, &self.viewer) else {
            return Flow::Handled;
        };
        if let Actions::None(refusal) = actions(pull, viewer) {
            shared.notify(Notice::Error(refusal_text(refusal).to_owned()));
            return Flow::Handled;
        }
        if self.pending_page.is_some() {
            return Flow::Handled;
        }
        let Some(file) = self.files().get(self.selected) else {
            return Flow::Handled;
        };
        let Some(patch) = file.patch.as_deref() else {
            return Flow::Handled;
        };
        let numbered = number_lines(patch);
        let at = self.cursor.min(numbered.len().saturating_sub(1));
        let Some((side, line)) = numbered.get(at).and_then(|line| line.anchor()) else {
            return Flow::Handled;
        };
        let Some(head) = &self.head else {
            shared.notify(Notice::Error(
                "The PR changed while loading: press r.".to_owned(),
            ));
            return Flow::Handled;
        };
        if let Err(stale) = self.unpublished.check_writable(head) {
            shared.notify(Notice::Error(stale.message()));
            return Flow::Handled;
        }
        let key = LineKey {
            path: file.path.clone(),
            side,
            line,
        };
        let target = self.target(head);
        Flow::Push(Box::new(ComposeScreen::line_comment(
            target,
            key,
            self.unpublished.clone(),
        )))
    }

    /// `s`: the Review without Verdict, as on the detail: at least one Unpublished line comment and a PR that
    /// may receive a Review (an Own PR included); nothing otherwise.
    fn submit(&mut self) -> Flow {
        let (Some(pull), Some(viewer)) = (&self.pull, &self.viewer) else {
            return Flow::Handled;
        };
        let kind = Kind::Review(None);
        if !allowed(actions(pull, viewer), kind, &self.unpublished) {
            return Flow::Handled;
        }
        let target = self.target(&pull.head_sha);
        let draft = self.unpublished.take_draft(kind);
        Flow::Push(Box::new(ComposeScreen::new(
            target,
            kind,
            draft,
            self.unpublished.clone(),
        )))
    }

    /// The PR of this screen, at `head`, for a compose screen.
    fn target(&self, head: &CommitSha) -> Target {
        Target {
            repo: self.repo.clone(),
            number: self.number,
            head: head.clone(),
        }
    }

    /// Replaces the Line comments after a (re)load or a failure.
    fn set_comments(&mut self, comments: Comments) {
        self.layout.take();
        self.comments = comments;
    }
}

/// The Diff's load: `pull`, `pull_files`, `pull` again; `head` is kept only when both pulls agree on it.
async fn load_page(
    client: &gh_client::Client,
    repo: &RepoName,
    number: PrNumber,
) -> gh_client::Result<DiffPage> {
    let before = client.pull(repo, number).await?;
    let files = client.pull_files(repo, number).await?;
    let pull = client.pull(repo, number).await?;
    let head = (before.head_sha == pull.head_sha).then(|| pull.head_sha.clone());
    Ok(DiffPage { head, pull, files })
}

impl View for DiffScreen {
    /// `<owner/name> · #<n> · Diff`.
    fn title(&self) -> String {
        format!("{} · {} · Diff", self.repo, self.number)
    }

    fn help(&self) -> Vec<HelpRow> {
        keys::help_rows(&TABLE)
    }

    fn key(&mut self, key: KeyEvent, shared: &mut Shared) -> Flow {
        // After a publication from here, going back reloads the detail (ADR 0004 § 6, story 36).
        if self.published && key.code == KeyCode::Esc && key.modifiers == KeyModifiers::NONE {
            shared.pop(Some(Signal::Published));
            return Flow::Handled;
        }
        match keys::lookup(&TABLE, key) {
            Some(Action::Comment) => return self.comment_line(shared),
            Some(Action::Submit) => return self.submit(),
            Some(Action::Next) => self.select(1),
            Some(Action::Previous) => self.select(-1),
            Some(Action::Up) => self.cursor_up(1),
            Some(Action::Down) => self.cursor_down(1),
            Some(Action::PageUp) => self.cursor_up(self.page_rows()),
            Some(Action::PageDown) => self.cursor_down(self.page_rows()),
            Some(Action::Left) => {
                self.hscroll = self
                    .hscroll
                    .min(self.max_hscroll.get())
                    .saturating_sub(HSTEP)
            }
            Some(Action::Right) => {
                self.hscroll = self
                    .hscroll
                    .saturating_add(HSTEP)
                    .min(self.max_hscroll.get());
            }
            Some(Action::Refresh) => self.load(shared),
            None => return Flow::Ignored,
        }
        Flow::Handled
    }

    fn apply(&mut self, id: RequestId, outcome: Outcome, _shared: &mut Shared) -> Option<Outcome> {
        if self.pending_page == Some(id) {
            self.pending_page = None;
            match outcome {
                Outcome::DiffPage(Ok(page)) => {
                    tracing::debug!(files = page.files.len(), "changed files loaded");
                    if let Some(head) = &page.head {
                        self.unpublished.seen_head(head);
                    }
                    self.head = page.head;
                    self.pull = Some(page.pull);
                    self.set_files(page.files);
                }
                Outcome::DiffPage(Err(error)) => {
                    tracing::warn!(%error, "loading the changed files failed");
                    self.load = Load::Failed(error_message("load the changed files", &error));
                }
                Outcome::TaskFailed => self.load = Load::Failed(super::TASK_FAILED.to_owned()),
                other => return Some(other),
            }
        } else if self.pending_comments == Some(id) {
            self.pending_comments = None;
            match outcome {
                Outcome::LineComments(Ok(comments)) => {
                    tracing::debug!(comments = comments.len(), "line comments loaded");
                    self.set_comments(Comments::Loaded(comments));
                }
                Outcome::LineComments(Err(error)) => {
                    tracing::warn!(%error, "loading the line comments failed");
                    let message = error_message("load the line comments", &error);
                    self.set_comments(Comments::Failed(message));
                }
                Outcome::TaskFailed => {
                    self.set_comments(Comments::Failed(super::TASK_FAILED.to_owned()));
                }
                other => return Some(other),
            }
        } else {
            return Some(outcome);
        }
        None
    }

    /// [`Signal::Published`] (a Review published from here): reloads both requests, and `Esc` will reload the
    /// detail. [`Signal::Kept`]: the text goes to the set, given back by the next Review opened on this PR.
    fn signal(&mut self, signal: Signal, shared: &mut Shared) {
        match signal {
            Signal::Published => {
                self.published = true;
                self.load(shared);
            }
            Signal::Kept(draft) => self.unpublished.keep_draft(draft),
        }
    }

    fn render(&self, frame: &mut Frame<'_>, area: Rect) {
        match &self.load {
            Load::Loading => frame.render_widget(Block::bordered(), area),
            Load::Failed(message) => frame.render_widget(
                Paragraph::new(Line::from(format!(" {message}")).red())
                    .wrap(Wrap { trim: false })
                    .block(Block::bordered()),
                area,
            ),
            Load::Loaded(files) if files.is_empty() => frame.render_widget(
                Paragraph::new(" No changed files.").block(Block::bordered()),
                area,
            ),
            Load::Loaded(files) => self.render_files(frame, area, files),
        }
    }
}

impl DiffScreen {
    /// The two panes: the file list (a third of the width, at least [`MIN_LIST`] columns) and the selected file.
    fn render_files(&self, frame: &mut Frame<'_>, area: Rect, files: &[FileChange]) {
        let list_width = (area.width / 3).max(MIN_LIST).min(area.width);
        let [left, right] =
            Layout::horizontal([Constraint::Length(list_width), Constraint::Min(0)]).areas(area);
        let selected = self.selected.min(files.len() - 1);
        self.render_list(frame, left, files, selected);
        self.render_patch(frame, right, selected, &files[selected]);
    }

    fn render_list(
        &self,
        frame: &mut Frame<'_>,
        area: Rect,
        files: &[FileChange],
        selected: usize,
    ) {
        let block = Block::bordered().title(format!(" Files ({}) ", files.len()));
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let rows = usize::from(inner.height);
        let width = usize::from(inner.width);
        // Keep the selected file in view, moving the window as little as possible.
        let mut offset = self.list_offset.get().min(files.len().saturating_sub(1));
        if selected < offset {
            offset = selected;
        }
        if rows > 0 && selected >= offset + rows {
            offset = selected + 1 - rows;
        }
        self.list_offset.set(offset);
        let lines: Vec<Line<'static>> = files
            .iter()
            .enumerate()
            .skip(offset)
            .take(rows)
            .map(|(index, file)| {
                let unpublished = self.unpublished.count_in(&file.path);
                list_line(file, index == selected, unpublished, width)
            })
            .collect();
        frame.render_widget(Paragraph::new(lines), inner);
    }

    /// The rows of file `index`: built by the first frame that draws it, then kept.
    fn layout_of(&self, file: &FileChange, width: usize, version: u64) -> FileRows {
        let (comments, load_error) = self.comments.of_file(&file.path);
        let mut layout = build_layout(
            file.patch.as_deref().unwrap_or(""),
            &comments,
            load_error,
            self.unpublished.in_file(&file.path, self.head.as_ref()),
            self.unpublished
                .stale_in_file(&file.path, self.head.as_ref()),
            width,
        );
        layout.version = version;
        layout
    }

    fn render_patch(&self, frame: &mut Frame<'_>, area: Rect, index: usize, file: &FileChange) {
        let block = Block::bordered();
        let inner = block.inner(area);
        frame.render_widget(block, area);
        let banner = self.unpublished.banner();
        let [banner_area, header, body] = Layout::vertical([
            Constraint::Length(u16::from(banner.is_some())),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .areas(inner);
        if let Some(banner) = banner {
            frame.render_widget(banner, banner_area);
        }
        let width = usize::from(inner.width);
        frame.render_widget(
            Line::from(truncate_cols(&header_text(file), width)).bold(),
            header,
        );
        let rows = usize::from(body.height);
        self.page.set(rows);
        let mut cache = self.layout.borrow_mut();
        // The notices wrap to the width: the rows are built again when the width changes, and when the
        // Unpublished line comments changed.
        let version = self.unpublished.version();
        if !matches!(&*cache, Some((kept, rows)) if *kept == index && rows.width == width && rows.version == version)
        {
            *cache = None;
        }
        let (_, layout) =
            cache.get_or_insert_with(|| (index, self.layout_of(file, width, version)));
        let Some(patch) = file.patch.as_deref() else {
            self.max_scroll.set(0);
            self.max_hscroll.set(0);
            let mut lines: Vec<Line<'static>> = layout
                .rows
                .iter()
                .map(|row| row_line(row, "", 0, width))
                .collect();
            lines.extend(
                clean(&missing_patch_message(file))
                    .lines()
                    .map(|line| Line::from(line.to_owned())),
            );
            frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), body);
            return;
        };
        let text_width = width.saturating_sub(MARGIN);
        let max_scroll = layout.rows.len().saturating_sub(rows);
        let max_hscroll = layout.longest.saturating_sub(text_width);
        self.max_scroll.set(max_scroll);
        self.max_hscroll.set(max_hscroll);
        let cursor = self.cursor.min(layout.patch_lines.saturating_sub(1));
        let mut scroll = self.scroll.get().min(max_scroll);
        let cursor_row = layout
            .rows
            .iter()
            .position(|row| matches!(row, Row::Patch { index, .. } if *index == cursor));
        if let Some(at) = cursor_row {
            if at < scroll {
                // The first line shows the notices above it too.
                scroll = if cursor == 0 { 0 } else { at };
            } else if at >= scroll + rows {
                scroll = (at + 1 - rows).min(max_scroll);
            }
        }
        self.scroll.set(scroll);
        let hscroll = self.hscroll.min(max_hscroll);
        let window = || layout.rows.iter().skip(scroll).take(rows);
        // The patch rows of the window are consecutive lines of the patch: walk the patch once from the first.
        let first_line = window().find_map(|row| match row {
            Row::Patch { index, .. } => Some(*index),
            _ => None,
        });
        let mut raw_lines = patch.lines().skip(first_line.unwrap_or(0));
        let lines: Vec<Line<'static>> = window()
            .map(|row| match row {
                Row::Patch { index, .. } => {
                    let line = row_line(row, raw_lines.next().unwrap_or(""), hscroll, width);
                    if *index == cursor {
                        highlighted(line, width)
                    } else {
                        line
                    }
                }
                _ => row_line(row, "", hscroll, width),
            })
            .collect();
        frame.render_widget(Paragraph::new(lines), body);
    }
}

/// `line` reversed over the whole `width` of the pane, not just over its text.
fn highlighted(mut line: Line<'static>, width: usize) -> Line<'static> {
    let pad = width.saturating_sub(line.width());
    line.spans.push(Span::raw(" ".repeat(pad)));
    line.reversed()
}

/// The rows of a file: its notices, the read-only rows of `stale` (Unpublished line comments of another version),
/// then each line of `patch` followed by the published Line comments under it (`comments` are those of the file,
/// in the order of the client) and by its Unpublished line comment (`unpublished`, from
/// [`UnpublishedSet::in_file`]; one that holds no line of the patch is not drawn). `load_error` is the message of
/// a failed Line comments load. The notices are wrapped to `width` columns: one logical row, several rows on
/// screen. `version` is left at 0 (set by the caller).
fn build_layout(
    patch: &str,
    comments: &[&LineComment],
    load_error: Option<&str>,
    unpublished: Vec<(Side, NonZeroU32, String)>,
    stale: Vec<Line<'static>>,
    width: usize,
) -> FileRows {
    let numbered = number_lines(patch);
    let mut under: HashMap<usize, Vec<&LineComment>> = HashMap::new();
    let (mut outdated, mut whole_file) = (0_usize, 0_usize);
    for comment in comments {
        match comment.anchor {
            Anchor::Line { side, line } => {
                match numbered.iter().position(|at| at.holds(side, line)) {
                    Some(at) => under.entry(at).or_default().push(comment),
                    None => outdated += 1,
                }
            }
            Anchor::Outdated => outdated += 1,
            Anchor::File => whole_file += 1,
        }
    }
    let mut rows = Vec::new();
    if let Some(message) = load_error {
        push_notice(&mut rows, message, true, width);
    }
    if let Some(text) = hidden_notice(outdated, whole_file) {
        push_notice(&mut rows, &text, false, width);
    }
    let mut unpublished_at: HashMap<usize, String> = HashMap::new();
    for (side, line, text) in unpublished {
        if let Some(at) = numbered.iter().position(|at| at.holds(side, line)) {
            unpublished_at.insert(at, text);
        }
    }
    rows.extend(stale.into_iter().map(Row::Stale));
    let mut longest = 0;
    let mut patch_lines = 0;
    for (index, raw) in patch.lines().enumerate() {
        patch_lines += 1;
        longest = longest.max(cols_of(&clean(raw)));
        let here = under.get(&index);
        rows.push(Row::Patch {
            index,
            marked: here.is_some(),
            unpublished: unpublished_at.contains_key(&index),
        });
        for comment in here.into_iter().flatten() {
            rows.push(Row::CommentHead(format!(
                "    @{} · {}",
                clean(&comment.author),
                comment.created_at.date()
            )));
            rows.extend(indented(&comment.body).map(Row::CommentLine));
        }
        if let Some(text) = unpublished_at.get(&index) {
            rows.push(Row::UnpublishedHead);
            rows.extend(indented(text).map(Row::UnpublishedLine));
        }
    }
    FileRows {
        rows,
        longest,
        patch_lines,
        width,
        version: 0,
    }
}

/// The lines of a comment text (as `str::lines()` cuts them), each cleaned and indented by 6 spaces.
fn indented(text: &str) -> impl Iterator<Item = String> + '_ {
    text.lines().map(|line| format!("      {}", clean(line)))
}

/// The rows of a notice: `text` cleaned and wrapped to `width` columns, one row per line.
fn push_notice(rows: &mut Vec<Row>, text: &str, error: bool, width: usize) {
    rows.extend(
        wrap_cols(&clean(text), width)
            .into_iter()
            .map(|text| Row::Notice { text, error }),
    );
}

/// `text` cut into lines of at most `width` columns (at least 1), at spaces when it can; a word wider than a
/// line is cut at the width.
fn wrap_cols(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = Vec::new();
    let mut line = String::new();
    let mut used = 0;
    for word in text.split(' ') {
        let word_cols = cols_of(word);
        if used > 0 && used + 1 + word_cols <= width {
            line.push(' ');
            line.push_str(word);
            used += 1 + word_cols;
            continue;
        }
        if used > 0 {
            lines.push(std::mem::take(&mut line));
            used = 0;
        }
        for (cluster, cols) in clusters(word) {
            if used + cols > width && used > 0 {
                lines.push(std::mem::take(&mut line));
                used = 0;
            }
            line.push_str(cluster);
            used += cols;
        }
    }
    lines.push(line);
    lines
}

/// `<k> outdated line comments not shown.` and `<f> comments on the whole file not shown.` (singular for 1),
/// joined by a space; `None` when both are 0.
fn hidden_notice(outdated: usize, whole_file: usize) -> Option<String> {
    let mut parts = Vec::new();
    match outdated {
        0 => {}
        1 => parts.push("1 outdated line comment not shown.".to_owned()),
        k => parts.push(format!("{k} outdated line comments not shown.")),
    }
    match whole_file {
        0 => {}
        1 => parts.push("1 comment on the whole file not shown.".to_owned()),
        f => parts.push(format!("{f} comments on the whole file not shown.")),
    }
    (!parts.is_empty()).then(|| parts.join(" "))
}

/// One drawn row. `raw` is the patch line of a [`Row::Patch`]; the margin stays, the text is windowed from
/// column `hscroll`. The other rows do not scroll sideways; they are cut to `width` with `…`.
fn row_line(row: &Row, raw: &str, hscroll: usize, width: usize) -> Line<'static> {
    match row {
        Row::Patch {
            marked,
            unpublished,
            ..
        } => {
            let margin = format!(
                "{}{}",
                if *marked { '•' } else { ' ' },
                if *unpublished { '■' } else { ' ' }
            );
            Line::from(vec![
                Span::raw(margin),
                Span::styled(
                    window_cols(&clean(raw), hscroll, width.saturating_sub(MARGIN)),
                    patch_style(raw),
                ),
            ])
        }
        Row::Notice { text, error } => {
            let text = truncate_cols(&clean(text), width);
            if *error {
                Line::from(text).red()
            } else {
                Line::from(text).add_modifier(Modifier::DIM)
            }
        }
        Row::CommentHead(text) => Line::from(Span::styled(
            truncate_cols(text, width),
            Style::new().add_modifier(Modifier::BOLD | Modifier::DIM),
        )),
        Row::CommentLine(text) => Line::from(truncate_cols(text, width)),
        Row::Stale(line) => truncate_line(line, width),
        Row::UnpublishedHead => Line::from(Span::styled(
            truncate_cols("    Not published yet", width),
            Style::new().fg(Color::Yellow),
        )),
        Row::UnpublishedLine(text) => Line::from(Span::styled(
            truncate_cols(text, width),
            Style::new().fg(Color::Yellow),
        )),
    }
}

/// `line` cut to `width` columns with `…` (in the style of its last kept span) when it is wider.
fn truncate_line(line: &Line<'static>, width: usize) -> Line<'static> {
    if line.width() <= width {
        return line.clone();
    }
    let mut room = width.saturating_sub(1);
    let mut spans = Vec::new();
    let mut style = Style::new();
    for span in &line.spans {
        style = span.style;
        let mut kept = String::new();
        for (cluster, cols) in clusters(&span.content) {
            if cols > room {
                room = 0;
                break;
            }
            kept.push_str(cluster);
            room -= cols;
        }
        spans.push(Span::styled(kept, span.style));
        if room == 0 {
            break;
        }
    }
    spans.push(Span::styled("…", style));
    Line::from(spans)
}

/// The status letter of a file in the list.
fn status_letter(status: FileStatus) -> char {
    match status {
        FileStatus::Added => 'A',
        FileStatus::Removed => 'D',
        FileStatus::Modified | FileStatus::Changed => 'M',
        FileStatus::Renamed => 'R',
        FileStatus::Copied => 'C',
        FileStatus::Unchanged => ' ',
    }
}

/// One row of the file list: `> M +2 -1 path`, or `> M +2 -1 ■3 path` with `unpublished` = 3 Unpublished line
/// comments; the path cut with `…` to fit `width` columns.
fn list_line(file: &FileChange, selected: bool, unpublished: usize, width: usize) -> Line<'static> {
    let mark = if selected { '>' } else { ' ' };
    let count = if unpublished > 0 {
        format!("■{unpublished} ")
    } else {
        String::new()
    };
    let prefix = format!(
        "{mark} {} +{} -{} {count}",
        status_letter(file.status),
        file.additions,
        file.deletions
    );
    let room = width.saturating_sub(cols_of(&prefix));
    let text = format!("{prefix}{}", truncate_cols(&clean(&file.path), room));
    let line = Line::from(truncate_cols(&text, width));
    if selected { line.bold() } else { line }
}

/// `<path>`, or `<previous> → <path>` when the file has a previous name.
fn header_text(file: &FileChange) -> String {
    match &file.previous_path {
        Some(previous) => format!("{} → {}", clean(previous), clean(&file.path)),
        None => clean(&file.path).into_owned(),
    }
}

/// Why there is no patch to show.
fn missing_patch_message(file: &FileChange) -> String {
    match (
        &file.previous_path,
        file.status,
        file.additions,
        file.deletions,
    ) {
        (Some(previous), FileStatus::Renamed, 0, 0) => {
            format!("Renamed from {previous}, no content change.")
        }
        _ => "No diff from GitHub: binary file, or too large to show.".to_owned(),
    }
}

/// The colour of a patch line, from its first character: `+` green, `-` red, `@@` cyan, `` dimmed.
fn patch_style(line: &str) -> Style {
    if line.starts_with("@@") {
        Style::new().fg(Color::Cyan)
    } else if line.starts_with('+') {
        Style::new().fg(Color::Green)
    } else if line.starts_with('-') {
        Style::new().fg(Color::Red)
    } else if line.starts_with('\\') {
        Style::new().add_modifier(Modifier::DIM)
    } else {
        Style::new()
    }
}

/// Screen columns taken by `text`, cluster by cluster (the one cutting rule of [`text::clusters`]).
fn cols_of(text: &str) -> usize {
    clusters(text).map(|(_, cols)| cols).sum()
}

/// `text` cut to at most `width` columns; when it does not fit, the last column holds `…`.
fn truncate_cols(text: &str, width: usize) -> String {
    if cols_of(text) <= width {
        return text.to_owned();
    }
    let mut out = String::new();
    let mut used = 0;
    for (cluster, cols) in clusters(text) {
        if used + cols + 1 > width {
            break;
        }
        out.push_str(cluster);
        used += cols;
    }
    if width > 0 {
        out.push('…');
    }
    out
}

/// The part of `text` from column `skip` on, at most `width` columns. A wide cluster cut by the left edge becomes
/// spaces for its visible columns (nothing is dropped without a trace); one that does not fit at the right edge
/// is left out.
fn window_cols(text: &str, skip: usize, width: usize) -> String {
    let mut out = String::new();
    let mut position = 0;
    let mut used = 0;
    for (cluster, cols) in clusters(text) {
        if position < skip {
            position += cols;
            if position > skip {
                let visible = (position - skip).min(width);
                out.extend(std::iter::repeat_n(' ', visible));
                used += visible;
            }
            continue;
        }
        if used + cols > width {
            break;
        }
        out.push_str(cluster);
        position += cols;
        used += cols;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::text::Rng;
    use super::*;
    use gh_client::{ApiBase, Client, Token};
    use gh_fake::{FakeGitHub, Pull, PullFile, Repo, State, User};
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::buffer::Buffer;

    /// The files of PR #1 of `alice/notes` as the client reads them from the fake: the model types are built by
    /// `gh-client` only.
    async fn fetch(files: Vec<PullFile>) -> Vec<FileChange> {
        let mut state = State::new(User {
            login: "alice".into(),
            id: 1,
        });
        state.repos = vec![Repo::new("alice", "notes")];
        let mut pull = Pull::new("alice", "notes", 1, "Title", "bob");
        pull.files = files;
        state.pulls = vec![pull];
        let token = state.token.clone();
        let fake = FakeGitHub::start(state).await.expect("fake server");
        let client = Client::new(
            ApiBase::parse(&fake.base_url()).expect("base url"),
            Token::new(token).expect("token"),
        )
        .expect("client");
        let name = RepoName::new("alice", "notes").expect("repo name");
        let number = PrNumber::new(1).expect("number");
        client.pull_files(&name, number).await.expect("files")
    }

    async fn screen_with(files: Vec<PullFile>) -> DiffScreen {
        let files = fetch(files).await;
        DiffScreen::loaded(
            RepoName::new("alice", "notes").expect("repo name"),
            PrNumber::new(1).expect("number"),
            files,
        )
    }

    #[tokio::test]
    async fn c_while_the_head_moved_during_the_load_says_to_reload_and_opens_nothing() {
        let mut state = State::new(User {
            login: "alice".into(),
            id: 1,
        });
        state.repos = vec![Repo::new("alice", "notes")];
        let mut pull = Pull::new("alice", "notes", 1, "Title", "bob");
        pull.files = vec![PullFile::modified("a.rs", "@@ -1 +1 @@\n+new")];
        state.pulls = vec![pull];
        let token = state.token.clone();
        let fake = FakeGitHub::start(state).await.expect("fake server");
        let client = Client::new(
            ApiBase::parse(&fake.base_url()).expect("base url"),
            Token::new(token).expect("token"),
        )
        .expect("client");
        let name = RepoName::new("alice", "notes").expect("repo name");
        let number = PrNumber::new(1).expect("number");
        let files = client.pull_files(&name, number).await.expect("files");
        let pull = client.pull(&name, number).await.expect("pull");
        let viewer = client.current_user().await.expect("user");
        let mut screen = DiffScreen::loaded(name, number, files);
        screen.pull = Some(pull);
        screen.viewer = Some(viewer);
        screen.head = None;
        screen.cursor = 1;
        let mut shared = super::super::text_area::test_shared();
        assert!(matches!(
            screen.key(
                KeyEvent::new(KeyCode::Char('c'), KeyModifiers::NONE),
                &mut shared
            ),
            Flow::Handled
        ));
        assert_eq!(
            shared.notice,
            Some(Notice::Error(
                "The PR changed while loading: press r.".to_owned()
            ))
        );
        assert!(shared.pushed.is_empty());
    }

    /// Draws `screen` on a `width` x `height` terminal and returns the buffer.
    fn draw(screen: &DiffScreen, width: u16, height: u16) -> Buffer {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("terminal");
        terminal
            .draw(|frame| screen.render(frame, frame.area()))
            .expect("draw");
        terminal.backend().buffer().clone()
    }

    /// The cell where `needle` starts in a row of `buffer` (cells joined; the file list is skipped by starting
    /// at column `from`).
    fn find(buffer: &Buffer, needle: &str, from: u16) -> (u16, u16) {
        for y in 0..buffer.area.height {
            let row: Vec<&str> = (from..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect();
            for start in 0..row.len() {
                if row[start..].concat().starts_with(needle) {
                    return (from + u16::try_from(start).expect("column"), y);
                }
            }
        }
        panic!("{needle:?} not in the buffer: {buffer:?}");
    }

    fn patch_file(patch: &str) -> PullFile {
        PullFile::modified("a.rs", patch)
    }

    #[tokio::test]
    async fn patch_lines_are_coloured_in_the_buffer() {
        let screen = screen_with(vec![patch_file(
            "@@ -1,3 +1,3 @@\n context\n+added\n-removed\n\\ No newline at end of file",
        )])
        .await;
        let buffer = draw(&screen, 100, 20);
        let style_of = |needle: &str| {
            let (x, y) = find(&buffer, needle, 34);
            let cell = &buffer[(x, y)];
            (cell.fg, cell.modifier)
        };
        assert_eq!(style_of("@@ -1,3").0, Color::Cyan);
        assert_eq!(style_of("+added").0, Color::Green);
        assert_eq!(style_of("-removed").0, Color::Red);
        assert_eq!(style_of("\\ No newline").1, Modifier::DIM);
        let context = style_of(" context");
        assert_eq!(context, (Color::Reset, Modifier::empty()));
        // The whole line has the colour, to its last character.
        let (x, y) = find(&buffer, "+added", 34);
        assert_eq!(buffer[(x + 5, y)].fg, Color::Green);
    }

    #[tokio::test]
    async fn the_colour_follows_the_line_not_its_visible_start() {
        let long = format!("+{}", "x".repeat(120));
        let mut screen = screen_with(vec![patch_file(&format!(
            "@@ -1 +1 @@\n{long}\n-{}",
            "y".repeat(120)
        ))])
        .await;
        screen.hscroll = 8;
        let buffer = draw(&screen, 100, 20);
        let (x, y) = find(&buffer, "xxxx", 34);
        assert_eq!(buffer[(x, y)].fg, Color::Green);
        let (x, y) = find(&buffer, "yyyy", 34);
        assert_eq!(buffer[(x, y)].fg, Color::Red);
    }

    #[tokio::test]
    async fn only_the_selected_file_is_bold_in_the_list() {
        let mut screen =
            screen_with(vec![patch_file("+a"), PullFile::modified("b.rs", "+b")]).await;
        let buffer = draw(&screen, 100, 20);
        let (x, y) = find(&buffer, "> M", 0);
        assert!(buffer[(x, y)].modifier.contains(Modifier::BOLD));
        let (x, y) = find(&buffer, "M +1 -0 b.rs", 0);
        assert!(!buffer[(x, y)].modifier.contains(Modifier::BOLD));
        screen.select(1);
        let buffer = draw(&screen, 100, 20);
        let (x, y) = find(&buffer, "> M +1 -0 b.rs", 0);
        assert!(buffer[(x, y)].modifier.contains(Modifier::BOLD));
    }

    #[tokio::test]
    async fn a_reload_keeps_the_selection_on_the_same_path() {
        let files = fetch(vec![
            PullFile::modified("a.rs", "+a"),
            PullFile::modified("b.rs", "+b"),
            PullFile::modified("c.rs", "+c"),
        ])
        .await;
        let mut screen = DiffScreen::loaded(
            RepoName::new("alice", "notes").expect("repo name"),
            PrNumber::new(1).expect("number"),
            files,
        );
        screen.select(1);
        screen.scroll.set(3);
        // "b.rs" moved to the end: still selected, scroll kept.
        let reordered = fetch(vec![
            PullFile::modified("a.rs", "+a"),
            PullFile::modified("c.rs", "+c"),
            PullFile::modified("b.rs", "+b"),
        ])
        .await;
        screen.set_files(reordered);
        assert_eq!((screen.selected, screen.scroll.get()), (2, 3));
        // "b.rs" is gone: the index stays within the list and the scroll is reset.
        let shorter = fetch(vec![PullFile::modified("a.rs", "+a")]).await;
        screen.set_files(shorter);
        assert_eq!((screen.selected, screen.scroll.get()), (0, 0));
        screen.set_files(Vec::new());
        assert_eq!(screen.selected, 0);
    }

    #[test]
    fn the_key_table_uses_no_reserved_key_and_its_help_fits() {
        assert!(!keys::uses_reserved_key(&TABLE));
        for row in keys::help_rows(&TABLE) {
            assert!(row.label.chars().count() <= 8, "{}", row.label);
            assert!(row.what.chars().count() <= 26, "{}", row.what);
        }
    }

    fn press(code: KeyCode, modifiers: KeyModifiers) -> KeyEvent {
        KeyEvent::new(code, modifiers)
    }

    #[test]
    fn the_help_names_the_cursor_keys_c_and_s_and_they_trigger_their_action() {
        let rows = keys::help_rows(&TABLE);
        let row = |label: &str| rows.iter().find(|row| row.label == label).copied();
        // The cursor (ADR 0004 § 6): the help rows of the keys that move it.
        for (label, what) in [
            ("Up/k", "Previous line"),
            ("Down/j", "Next line"),
            ("PgUp", "Page up"),
            ("PgDn", "Page down"),
            ("c", "Comment this line"),
            ("s", "Submit review"),
        ] {
            assert_eq!(row(label).map(|row| row.what), Some(what), "{label}");
        }
        let at = |code, modifiers| keys::lookup(&TABLE, press(code, modifiers));
        let none = KeyModifiers::NONE;
        assert!(matches!(
            at(KeyCode::Char('c'), none),
            Some(Action::Comment)
        ));
        assert!(matches!(at(KeyCode::Char('s'), none), Some(Action::Submit)));
        assert!(matches!(at(KeyCode::Up, none), Some(Action::Up)));
        assert!(matches!(at(KeyCode::Char('j'), none), Some(Action::Down)));
        assert!(matches!(at(KeyCode::PageUp, none), Some(Action::PageUp)));
        assert!(matches!(
            at(KeyCode::PageDown, none),
            Some(Action::PageDown)
        ));
        // `Ctrl-S` belongs to the writing screens, never to the Diff: no Line comment is published from here.
        assert!(at(KeyCode::Char('s'), KeyModifiers::CONTROL).is_none());
    }

    #[test]
    fn the_key_table_binds_no_key_twice_and_its_help_fits_with_the_global_rows() {
        assert!(!keys::binds_a_key_twice(&TABLE));
        let mut rows = keys::help_rows(&TABLE);
        rows.extend(keys::help_rows(&keys::GLOBAL));
        for row in rows {
            assert!(keys::help_row_fits(&row), "{row:?}");
        }
    }

    #[test]
    fn the_hidden_notice_counts_with_singular_and_plural() {
        assert_eq!(hidden_notice(0, 0), None);
        assert_eq!(
            hidden_notice(1, 0).as_deref(),
            Some("1 outdated line comment not shown.")
        );
        assert_eq!(
            hidden_notice(3, 0).as_deref(),
            Some("3 outdated line comments not shown.")
        );
        assert_eq!(
            hidden_notice(0, 1).as_deref(),
            Some("1 comment on the whole file not shown.")
        );
        assert_eq!(
            hidden_notice(0, 2).as_deref(),
            Some("2 comments on the whole file not shown.")
        );
        assert_eq!(
            hidden_notice(2, 1).as_deref(),
            Some("2 outdated line comments not shown. 1 comment on the whole file not shown.")
        );
    }

    #[test]
    fn window_cols_cuts_by_columns() {
        assert_eq!(window_cols("abcdef", 0, 4), "abcd");
        assert_eq!(window_cols("abcdef", 2, 3), "cde");
        assert_eq!(window_cols("abc", 5, 3), "");
        assert_eq!(window_cols("abc", 0, 0), "");
        // A wide character takes two columns: it is left out when only one is left.
        assert_eq!(window_cols("a日b", 0, 2), "a");
        assert_eq!(window_cols("a日b", 0, 3), "a日");
        assert_eq!(window_cols("日本語", 0, 5), "日本");
        // Cut by the left edge: its visible column becomes a space, the rest keeps its place.
        assert_eq!(window_cols("日本語", 1, 6), " 本語");
        assert_eq!(window_cols("日本語", 2, 6), "本語");
        assert_eq!(window_cols("日本語", 3, 6), " 語");
        // A combining mark follows its base character, and is dropped with it.
        assert_eq!(window_cols("e\u{301}x", 0, 2), "e\u{301}x");
        assert_eq!(window_cols("e\u{301}x", 1, 2), "x");
    }

    #[test]
    fn truncate_cols_marks_the_cut_and_fits_the_width() {
        assert_eq!(truncate_cols("abc", 3), "abc");
        assert_eq!(truncate_cols("abcd", 3), "ab…");
        assert_eq!(truncate_cols("abcd", 1), "…");
        assert_eq!(truncate_cols("abcd", 0), "");
        assert_eq!(truncate_cols("", 0), "");
        // Columns, not characters: 3 wide characters are 6 columns.
        assert_eq!(truncate_cols("日本語", 6), "日本語");
        assert_eq!(truncate_cols("日本語", 5), "日本…");
        assert_eq!(truncate_cols("日本語", 4), "日…");
        assert_eq!(truncate_cols("日本語", 2), "…");
    }

    #[tokio::test]
    async fn the_rows_of_the_patch_are_kept_until_the_file_changes() {
        let mut screen = screen_with(vec![
            patch_file("+one\n+two\n+three"),
            PullFile::modified("b.rs", "+b"),
        ])
        .await;
        draw(&screen, 100, 20);
        {
            let cache = screen.layout.borrow();
            let (index, rows) = cache.as_ref().expect("built by the first frame");
            assert_eq!((*index, rows.rows.len(), rows.longest), (0, 3, 6));
        }
        // Same file: the kept rows are used, not computed again (a marker put in the cache shows).
        screen
            .layout
            .borrow_mut()
            .as_mut()
            .expect("cached")
            .1
            .longest = 500;
        draw(&screen, 100, 20);
        assert!(
            screen.max_hscroll.get() > 400,
            "{}",
            screen.max_hscroll.get()
        );
        // Another file, then new data, then new Line comments: built again.
        screen.select(1);
        assert!(screen.layout.borrow().is_none());
        draw(&screen, 100, 20);
        assert_eq!(screen.max_hscroll.get(), 0);
        for change in 0..2 {
            screen
                .layout
                .borrow_mut()
                .as_mut()
                .expect("cached")
                .1
                .longest = 500;
            if change == 0 {
                let again = fetch(vec![
                    PullFile::modified("a.rs", "+a"),
                    PullFile::modified("b.rs", "+b\n+c"),
                ])
                .await;
                screen.set_files(again);
            } else {
                screen.set_comments(Comments::Loaded(Vec::new()));
            }
            assert!(screen.layout.borrow().is_none());
            draw(&screen, 100, 20);
            assert_eq!(screen.max_hscroll.get(), 0);
        }
    }

    #[test]
    fn a_cluster_is_measured_and_cut_as_a_whole() {
        let family = "👨\u{200d}\u{1f469}\u{200d}\u{1f467}";
        let accent = "e\u{301}";
        assert_eq!(cols_of(family), 2);
        assert_eq!(cols_of(accent), 1);
        assert_eq!(cols_of(&format!("a{family}b")), 4);
        // The cluster fits whole, or is left out whole.
        assert_eq!(
            window_cols(&format!("a{family}b"), 0, 3),
            format!("a{family}")
        );
        assert_eq!(window_cols(&format!("a{family}b"), 0, 2), "a");
        assert_eq!(
            truncate_cols(&format!("a{family}bc"), 4),
            format!("a{family}…")
        );
        // Cut by the left edge: its visible columns become spaces, nothing of it is left.
        assert_eq!(window_cols(&format!("{family}b"), 1, 3), " b");
    }

    #[test]
    fn column_helpers_never_overflow_their_width_nor_panic() {
        const POOL: [&str; 9] = ["a", "é", "日", "😀", " ", "\u{301}", "…", "\u{200d}", "x"];
        let mut rng = Rng(0x2545_f491_4f6c_dd1d);
        for _ in 0..2000 {
            let text: String = (0..rng.below(12))
                .map(|_| POOL[rng.below(POOL.len())])
                .collect();
            let (skip, width) = (rng.below(16), rng.below(16));
            assert!(
                cols_of(&window_cols(&text, skip, width)) <= width,
                "{text:?} {skip} {width}"
            );
            let cut = truncate_cols(&text, width);
            assert!(cols_of(&cut) <= width, "{text:?} {width} -> {cut:?}");
            if cols_of(&text) <= width {
                assert_eq!(cut, text);
            } else if width > 0 {
                assert!(cut.ends_with('…'), "{text:?} {width} -> {cut:?}");
            }
        }
    }

    #[tokio::test]
    async fn drawing_never_panics_whatever_the_size_and_the_content() {
        let mut renamed = PullFile::modified("ren\u{1b}amed", "");
        renamed.patch = None;
        renamed.previous_filename = Some("old\u{202e}".to_owned());
        renamed.status = gh_fake::FileStatus::Renamed;
        let mut screen = screen_with(vec![
            PullFile::modified(
                "日本語/😀.rs",
                "@@\n+日本語😀\r\n-\u{1b}[31m\n\\\n+a\rb\n+\t\u{202e}",
            ),
            renamed,
            PullFile::modified("empty.rs", ""),
        ])
        .await;
        for (selected, scroll, hscroll) in [(0, 0, 0), (1, 5, 5), (2, 1000, 1000), (99, 99, 99)] {
            (screen.selected, screen.hscroll) = (selected, hscroll);
            screen.scroll.set(scroll);
            screen.cursor = scroll;
            for width in [0, 1, 2, 5, 23, 24, 25, 40, 100] {
                for height in [0, 1, 2, 3, 4, 10, 30] {
                    draw(&screen, width, height);
                }
            }
        }
        let loading = DiffScreen::empty(
            RepoName::new("alice", "notes").expect("repo name"),
            PrNumber::new(1).expect("number"),
        );
        draw(&loading, 0, 0);
        draw(&loading, 30, 5);
    }

    #[test]
    fn the_rows_of_an_unpublished_line_comment_are_yellow_and_cut_to_the_width() {
        let head = row_line(&Row::UnpublishedHead, "", 0, 40);
        assert_eq!(head.to_string(), "    Not published yet");
        assert_eq!(head.spans[0].style.fg, Some(Color::Yellow));
        let text = row_line(&Row::UnpublishedLine("      note".to_owned()), "", 0, 40);
        assert_eq!(text.spans[0].style.fg, Some(Color::Yellow));
        let cut = row_line(&Row::UnpublishedHead, "", 0, 8);
        assert_eq!(cut.to_string(), "    Not…");
    }

    #[test]
    fn the_margin_tells_published_from_unpublished_marks() {
        let margin = |marked, unpublished| {
            let row = Row::Patch {
                index: 0,
                marked,
                unpublished,
            };
            row_line(&row, "+x", 0, 40).spans[0].content.to_string()
        };
        assert_eq!(margin(true, false), "• ");
        assert_eq!(margin(false, true), " ■");
        assert_eq!(margin(true, true), "•■");
        assert_eq!(margin(false, false), "  ");
    }

    #[test]
    fn a_stale_row_is_cut_with_an_ellipsis_keeping_its_style() {
        let line = Line::from(vec![
            Span::styled("Written on ", Style::new().fg(Color::Yellow)),
            Span::styled("abcdef, line 3:", Style::new().add_modifier(Modifier::DIM)),
        ]);
        assert_eq!(row_line(&Row::Stale(line.clone()), "", 0, 40), line);
        let cut = row_line(&Row::Stale(line), "", 0, 15);
        assert_eq!(cut.to_string(), "Written on abc…");
        assert_eq!(cut.spans[0].style.fg, Some(Color::Yellow));
        assert!(cut.spans[1].style.add_modifier.contains(Modifier::DIM));
        assert_eq!(cut.width(), 15);
    }
}
