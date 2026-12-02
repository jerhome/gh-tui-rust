//! Tickets #7 and #16: the Diff of one PR and the published Line comments under its lines (through the harness
//! only, against the fake GitHub). The signed-in user is `alice`; the PR lives in `alice/notes`. Colours are
//! checked by the unit tests of `ui/diff.rs`: the harness gives the screen as text, not the styles of the cells.

mod support;

use gh_fake::{
    Failure, FailureResponse, FileStatus, Method, Pull, PullFile, PullReviewComment, Repo, Side,
    State, SubjectType, User,
};
use ghu::KeyCode;
use support::Harness;

/// A file of the fake whose counters are given, not computed.
fn file(
    path: &str,
    status: FileStatus,
    additions: u64,
    deletions: u64,
    patch: Option<&str>,
) -> PullFile {
    PullFile {
        filename: path.to_owned(),
        previous_filename: None,
        status,
        additions,
        deletions,
        patch: patch.map(str::to_owned),
    }
}

/// A modified file with a patch of added lines `+<prefix> <n>` (n from 1 to `count`, three digits).
fn long_file(path: &str, prefix: &str, count: usize) -> PullFile {
    let patch = (1..=count)
        .map(|n| format!("+{prefix} {n:03}"))
        .collect::<Vec<_>>()
        .join("\n");
    PullFile::modified(path, &patch)
}

/// A state with the single repo `alice/notes` and its PR #1 changing `files`.
fn state_with(files: Vec<PullFile>) -> State {
    let mut state = State::new(User {
        login: "alice".into(),
        id: 1,
    });
    state.repos = vec![Repo::new("alice", "notes")];
    let mut pull = Pull::new("alice", "notes", 1, "One", "bob");
    pull.files = files;
    state.pulls = vec![pull];
    state
}

/// Opens the PR list and the detail of PR #1.
async fn open_detail(state: State) -> Harness {
    let mut app = Harness::start(state).await;
    app.wait_for("alice/notes").await;
    app.press(KeyCode::Enter);
    app.wait_for("Pull requests (open)").await;
    app.settle().await;
    app.press(KeyCode::Enter);
    app.wait_for("Description").await;
    app.settle().await;
    app
}

/// Opens the detail of PR #1 and its Diff (`d`); does not wait for the files.
async fn open_diff(state: State) -> Harness {
    let mut app = open_detail(state).await;
    app.press(KeyCode::Char('d'));
    app
}

/// The part of the first row containing `needle` that is right of the file list, without the margin.
fn right_of_list<'a>(screen: &'a str, needle: &str) -> &'a str {
    line_of(screen, needle)
        .split("││")
        .nth(1)
        .unwrap_or_else(|| panic!("no right pane on the row of {needle:?}:\n{screen}"))
        .trim_start()
}

/// The first line of `screen` containing `needle`.
fn line_of<'a>(screen: &'a str, needle: &str) -> &'a str {
    screen
        .lines()
        .find(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("{needle:?} not on screen:\n{screen}"))
}

/// The screen without spaces: the harness reads the cells of a wide character as the character and a space.
fn compact(screen: &str) -> String {
    screen.chars().filter(|c| *c != ' ').collect()
}

fn press_times(app: &mut Harness, code: KeyCode, times: usize) {
    for _ in 0..times {
        app.press(code);
    }
}

#[tokio::test]
async fn the_list_shows_status_letter_counters_and_the_selected_file() {
    let state = state_with(vec![
        file(
            "src/lib.rs",
            FileStatus::Modified,
            2,
            1,
            Some("@@ -1,2 +1,3 @@\n keep\n-old\n+new\n+newer"),
        ),
        file(
            "docs/new.md",
            FileStatus::Added,
            1,
            0,
            Some("@@ -0,0 +1 @@\n+hello"),
        ),
        file(
            "old.txt",
            FileStatus::Removed,
            0,
            3,
            Some("@@ -1,3 +0,0 @@\n-a\n-b\n-c"),
        ),
        file("mode.sh", FileStatus::Changed, 0, 0, None),
        file("same.txt", FileStatus::Unchanged, 0, 0, None),
    ]);
    let mut app = open_diff(state).await;
    app.wait_for("src/lib.rs").await;
    app.settle().await;
    let screen = app.screen();
    assert!(screen.contains("ghu · alice/notes · #1 · Diff"), "{screen}");
    assert!(screen.contains("> M +2 -1 src/lib.rs"), "{screen}");
    assert!(screen.contains("  A +1 -0 docs/new.md"), "{screen}");
    assert!(screen.contains("  D +0 -3 old.txt"), "{screen}");
    assert!(screen.contains("  M +0 -0 mode.sh"), "{screen}");
    assert!(screen.contains("    +0 -0 same.txt"), "{screen}");
    // The patch of the selected file is on the right, the others' are not.
    assert!(screen.contains("@@ -1,2 +1,3 @@"), "{screen}");
    assert!(screen.contains("+newer"), "{screen}");
    assert!(!screen.contains("+hello"), "{screen}");
    assert!(!screen.contains("Not available yet"), "{screen}");
    assert!(!screen.contains("Loading"), "{screen}");
}

#[tokio::test]
async fn n_and_p_move_the_selection_and_stop_at_both_ends() {
    let state = state_with(vec![
        file("a.rs", FileStatus::Modified, 1, 0, Some("+in a")),
        file("b.rs", FileStatus::Modified, 1, 0, Some("+in b")),
        file("c.rs", FileStatus::Modified, 1, 0, Some("+in c")),
    ]);
    let mut app = open_diff(state).await;
    app.wait_for("+in a").await;
    app.press(KeyCode::Char('p'));
    let screen = app.screen();
    assert!(
        screen.contains("> M +1 -0 a.rs"),
        "p before the first: {screen}"
    );
    app.press(KeyCode::Char('n'));
    let screen = app.screen();
    assert!(screen.contains("> M +1 -0 b.rs"), "{screen}");
    assert!(
        screen.contains("+in b") && !screen.contains("+in a"),
        "{screen}"
    );
    press_times(&mut app, KeyCode::Char('n'), 5);
    let screen = app.screen();
    assert!(
        screen.contains("> M +1 -0 c.rs"),
        "n after the last: {screen}"
    );
    assert!(screen.contains("+in c"), "{screen}");
    press_times(&mut app, KeyCode::Char('p'), 5);
    let screen = app.screen();
    assert!(
        screen.contains("> M +1 -0 a.rs") && screen.contains("+in a"),
        "{screen}"
    );
}

#[tokio::test]
async fn changing_file_resets_the_scroll() {
    let state = state_with(vec![
        long_file("a.rs", "row", 100),
        long_file("b.rs", "other", 100),
    ]);
    let mut app = open_diff(state).await;
    app.wait_for("+row 001").await;
    press_times(&mut app, KeyCode::Char('j'), 10);
    assert!(!app.screen().contains("+row 001"));
    app.press(KeyCode::Char('n'));
    let screen = app.screen();
    assert!(screen.contains("+other 001"), "{screen}");
    app.press(KeyCode::Char('p'));
    let screen = app.screen();
    assert!(screen.contains("+row 001"), "{screen}");
}

#[tokio::test]
async fn n_after_the_last_and_p_before_the_first_keep_the_scroll() {
    let state = state_with(vec![
        long_file("a.rs", "row", 100),
        long_file("b.rs", "other", 100),
    ]);
    let mut app = open_diff(state).await;
    app.wait_for("+row 001").await;
    // Before the first file: nothing moves, so the scroll is kept.
    press_times(&mut app, KeyCode::Char('j'), 10);
    app.press(KeyCode::Char('p'));
    let screen = app.screen();
    assert!(
        !screen.contains("+row 001") && screen.contains("+row 011"),
        "p before the first reset the scroll: {screen}"
    );
    // After the last file: same.
    app.press(KeyCode::Char('n'));
    app.wait_for("+other 001").await;
    press_times(&mut app, KeyCode::Char('j'), 10);
    app.press(KeyCode::Char('n'));
    let screen = app.screen();
    assert!(
        !screen.contains("+other 001") && screen.contains("+other 011"),
        "n after the last reset the scroll: {screen}"
    );
    // The selection is still the last file: p goes to the first one.
    app.press(KeyCode::Char('p'));
    let screen = app.screen();
    assert!(screen.contains("+row 001"), "{screen}");
}

#[tokio::test]
async fn vertical_scroll_by_line_and_page_is_bounded() {
    let mut app = open_diff(state_with(vec![long_file("a.rs", "row", 100)])).await;
    app.wait_for("+row 001").await;
    let screen = app.screen();
    assert!(!screen.contains("+row 100"), "{screen}");
    app.press(KeyCode::Char('k'));
    assert!(app.screen().contains("+row 001"), "k at the top");
    app.press(KeyCode::Char('j'));
    let screen = app.screen();
    assert!(
        !screen.contains("+row 001") && screen.contains("+row 002"),
        "{screen}"
    );
    app.press(KeyCode::Down);
    assert!(app.screen().contains("+row 003") && !app.screen().contains("+row 002"));
    app.press(KeyCode::Up);
    assert!(app.screen().contains("+row 002") && !app.screen().contains("+row 001"));
    app.press(KeyCode::PageDown);
    let screen = app.screen();
    assert!(
        !screen.contains("+row 002") && screen.contains("+row 026"),
        "{screen}"
    );
    // To the end: the last row is shown, with the screen full of rows, and one more key changes nothing.
    press_times(&mut app, KeyCode::PageDown, 10);
    let end = app.screen();
    assert!(
        end.contains("+row 100") && end.contains("+row 080"),
        "{end}"
    );
    app.press(KeyCode::Char('j'));
    assert_eq!(app.screen(), end, "j at the end");
    app.press(KeyCode::PageUp);
    let screen = app.screen();
    assert!(
        !screen.contains("+row 100") && screen.contains("+row 076"),
        "{screen}"
    );
    press_times(&mut app, KeyCode::PageUp, 10);
    assert!(app.screen().contains("+row 001"));
}

/// A patch of one long added line: `+00-01-…-29-` (91 columns).
fn wide_line() -> String {
    let mut line = String::from("+");
    for n in 0..30 {
        line.push_str(&format!("{n:02}-"));
    }
    line
}

#[tokio::test]
async fn horizontal_scroll_moves_by_8_columns_and_is_bounded() {
    let patch = format!("@@ -1 +1 @@\n{}", wide_line());
    let state = state_with(vec![file("a.rs", FileStatus::Modified, 1, 0, Some(&patch))]);
    let mut app = open_diff(state).await;
    app.wait_for("+00-01-02-").await;
    app.press(KeyCode::Char('h'));
    assert!(app.screen().contains("+00-01-02-"), "h at the left end");
    app.press(KeyCode::Char('l'));
    let screen = app.screen();
    // Column 8 is the '2' of "02-" (the first column is the '+').
    assert!(
        right_of_list(&screen, "2-03-04-").starts_with("2-03-04-05-"),
        "{screen}"
    );
    app.press(KeyCode::Char('h'));
    assert!(app.screen().contains("+00-01-02-"));
    app.press(KeyCode::Right);
    app.press(KeyCode::Right);
    let screen = app.screen();
    assert!(
        right_of_list(&screen, "05-06-07-").starts_with("05-06-07-08-"),
        "{screen}"
    );
    app.press(KeyCode::Left);
    let screen = app.screen();
    assert!(
        right_of_list(&screen, "2-03-04-").starts_with("2-03-04-05-"),
        "{screen}"
    );
    press_times(&mut app, KeyCode::Char('l'), 50);
    let screen = app.screen();
    assert!(screen.contains("27-28-29-"), "end of the line: {screen}");
    // One step back from the end moves by 8 columns: the end is gone (the bound was the end, not beyond).
    app.press(KeyCode::Char('h'));
    let screen = app.screen();
    assert!(
        screen.contains("25-26-") && !screen.contains("29-"),
        "{screen}"
    );
}

#[tokio::test]
async fn a_rename_without_change_is_said_so() {
    let mut renamed = file("new/name.rs", FileStatus::Renamed, 0, 0, None);
    renamed.previous_filename = Some("old/name.rs".to_owned());
    let mut app = open_diff(state_with(vec![renamed])).await;
    app.wait_for("Renamed from old/name.rs, no content change.")
        .await;
    let screen = app.screen();
    assert!(screen.contains("old/name.rs → new/name.rs"), "{screen}");
    assert!(
        screen.contains("  R +0 -0 new/name.rs") || screen.contains("> R +0 -0 new/name.rs"),
        "{screen}"
    );
    assert!(!screen.contains("No diff from GitHub"), "{screen}");
}

#[tokio::test]
async fn a_file_without_patch_is_signalled_not_shown_empty() {
    let mut renamed_with_changes = file("b.rs", FileStatus::Renamed, 5, 2, None);
    renamed_with_changes.previous_filename = Some("a.rs".to_owned());
    let state = state_with(vec![
        file("logo.png", FileStatus::Added, 0, 0, None),
        renamed_with_changes,
        file("huge.rs", FileStatus::Modified, 9000, 10, None),
    ]);
    let mut app = open_diff(state).await;
    app.wait_for("No diff from GitHub: binary file, or too large to show.")
        .await;
    let screen = app.screen();
    assert!(screen.contains("> A +0 -0 logo.png"), "{screen}");
    app.press(KeyCode::Char('n'));
    let screen = app.screen();
    assert!(
        screen.contains("No diff from GitHub"),
        "renamed with changes: {screen}"
    );
    assert!(screen.contains("a.rs → b.rs"), "{screen}");
    assert!(!screen.contains("no content change"), "{screen}");
    app.press(KeyCode::Char('n'));
    let screen = app.screen();
    assert!(
        screen.contains("No diff from GitHub") && screen.contains("huge.rs"),
        "{screen}"
    );
}

#[tokio::test]
async fn a_pr_without_files_says_so() {
    let mut app = open_diff(state_with(Vec::new())).await;
    app.wait_for("No changed files.").await;
    // Keys on an empty list are harmless.
    for key in ['n', 'p', 'j', 'k', 'h', 'l'] {
        app.press(KeyCode::Char(key));
    }
    app.press(KeyCode::PageDown);
    app.press(KeyCode::Right);
    let screen = app.screen();
    assert!(screen.contains("No changed files."), "{screen}");
    assert!(!app.is_finished());
}

#[tokio::test]
async fn more_than_a_page_of_files_are_all_listed() {
    let files = (1..=120)
        .map(|n| {
            file(
                &format!("f{n:03}.txt"),
                FileStatus::Modified,
                1,
                0,
                Some(&format!("+body {n:03}")),
            )
        })
        .collect();
    let mut app = open_diff(state_with(files)).await;
    app.fake.with_state(|s| s.max_per_page = 40);
    app.wait_for("+body 001").await;
    app.settle().await;
    app.fake.with_state(|s| s.requests.clear());
    app.press(KeyCode::Char('r'));
    app.wait_for("+body 001").await;
    app.settle().await;
    let pages = app
        .fake
        .requests()
        .iter()
        .filter(|r| r.path == "/repos/alice/notes/pulls/1/files")
        .count();
    assert_eq!(pages, 3, "120 files at 40 per page");
    press_times(&mut app, KeyCode::Char('n'), 119);
    let screen = app.screen();
    assert!(screen.contains("> M +1 -0 f120.txt"), "{screen}");
    assert!(screen.contains("+body 120"), "{screen}");
    app.press(KeyCode::Char('n'));
    assert!(app.screen().contains("> M +1 -0 f120.txt"));
}

fn failing(path: &str, response: FailureResponse, remaining: Option<u32>) -> Failure {
    Failure {
        method: Method::Get,
        path: path.into(),
        response,
        remaining,
    }
}

#[tokio::test]
async fn an_error_shows_a_readable_message_and_r_retries() {
    let mut state = state_with(vec![file(
        "a.rs",
        FileStatus::Modified,
        1,
        0,
        Some("+fine"),
    )]);
    state.failures.push(failing(
        "/repos/alice/notes/pulls/1/files",
        FailureResponse::NotFound,
        Some(1),
    ));
    let mut app = open_diff(state).await;
    app.wait_for("Cannot load the changed files").await;
    let screen = app.screen();
    assert!(screen.contains("not found on GitHub (404)"), "{screen}");
    assert!(
        !screen.contains("Loading") && !screen.contains("+fine"),
        "{screen}"
    );
    // Keys on a failed screen are harmless.
    for key in ['n', 'p', 'j', 'l'] {
        app.press(KeyCode::Char(key));
    }
    app.press(KeyCode::Char('r'));
    app.wait_for("+fine").await;
    assert!(!app.screen().contains("Cannot load"), "{}", app.screen());
    app.press(KeyCode::Esc);
    let screen = app.screen();
    assert!(
        screen.contains("Description"),
        "Esc goes back to the detail: {screen}"
    );
}

#[tokio::test]
async fn a_hostile_patch_cannot_reach_the_terminal() {
    let patch = "@@ -1 +1 @@\n+red \u{1b}[31mtext\n+flip \u{202e}live\n+lone a\rb\n+bell \u{7}ring\n+tab\there";
    let state = state_with(vec![file(
        "evil\u{1b}[2J.rs",
        FileStatus::Modified,
        4,
        0,
        Some(patch),
    )]);
    let mut app = open_diff(state).await;
    app.wait_for("+red").await;
    let screen = app.screen();
    for bad in ['\u{1b}', '\u{202e}', '\r', '\u{7}', '\t'] {
        assert!(
            !screen.contains(bad),
            "{bad:?} reached the buffer:\n{screen}"
        );
    }
    assert!(screen.contains("+red \u{fffd}[31mtext"), "{screen}");
    assert!(screen.contains("+flip \u{fffd}live"), "{screen}");
    assert!(screen.contains("+lone a\u{fffd}b"), "{screen}");
    assert!(screen.contains("+tab    here"), "{screen}");
    // The path is made visible in the list (left of the right pane) and in the header.
    let left = line_of(&screen, "> M +4 -0")
        .split("││")
        .next()
        .expect("left pane");
    assert!(left.contains("evil\u{fffd}[2J.rs"), "list: {screen}");
    assert!(
        right_of_list(&screen, "evil").starts_with("evil\u{fffd}[2J.rs"),
        "header: {screen}"
    );
}

#[tokio::test]
async fn a_hostile_previous_name_is_made_visible() {
    let mut renamed = file("new.rs", FileStatus::Renamed, 0, 0, None);
    renamed.previous_filename = Some("old\u{202e}name\u{1b}.rs".to_owned());
    let mut app = open_diff(state_with(vec![renamed])).await;
    app.wait_for("no content change").await;
    let screen = app.screen();
    for bad in ['\u{1b}', '\u{202e}'] {
        assert!(!screen.contains(bad), "{bad:?}: {screen}");
    }
    assert!(
        screen.contains("old\u{fffd}name\u{fffd}.rs → new.rs"),
        "header: {screen}"
    );
    assert!(
        screen.contains("Renamed from old\u{fffd}name\u{fffd}.rs"),
        "message: {screen}"
    );
}

/// How many requests for the files of PR #1 the fake has answered.
fn files_requests(app: &Harness) -> usize {
    app.fake
        .requests()
        .iter()
        .filter(|request| request.path.ends_with("/pulls/1/files"))
        .count()
}

#[tokio::test]
async fn a_slow_answer_to_an_older_request_does_not_overwrite_a_newer_one() {
    let mut app = open_detail(state_with(vec![file(
        "a.rs",
        FileStatus::Modified,
        1,
        0,
        Some("+first content"),
    )]))
    .await;
    // The first request is slow (the fake reads its data after the latency); the user reloads at once and the
    // second request, fast, reads the data as they are now. Then the data change: the late answer of the first
    // request carries the new data, and must be ignored because the screen waits for the second one.
    app.fake
        .with_state(|s| s.latency = std::time::Duration::from_millis(500));
    app.press(KeyCode::Char('d'));
    // Let the first request reach the fake (the runtime is single-threaded) before the latency goes back to 0.
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    app.fake
        .with_state(|s| s.latency = std::time::Duration::ZERO);
    app.press(KeyCode::Char('r'));
    app.wait_for("+first content").await;
    // The scenario needs the first request still waiting (a request is recorded once its latency is over): on a
    // runner so slow that it has answered already, fail loudly rather than pass without testing anything.
    assert_eq!(
        files_requests(&app),
        1,
        "the first request answered before the data changed: the test did not reach its scenario"
    );
    app.fake.with_state(|s| {
        s.pull_mut("alice", "notes", 1).expect("pr").files = vec![file(
            "a.rs",
            FileStatus::Modified,
            1,
            0,
            Some("+second content"),
        )];
    });
    app.settle().await;
    assert_eq!(files_requests(&app), 2, "the late answer was not received");
    let screen = app.screen();
    assert!(
        screen.contains("+first content") && !screen.contains("+second content"),
        "{screen}"
    );
}

#[tokio::test]
async fn a_crlf_patch_shows_two_lines_and_no_replacement_character() {
    let state = state_with(vec![file(
        "crlf.txt",
        FileStatus::Modified,
        2,
        0,
        Some("@@ -0,0 +1,2 @@\r\n+first\r\n+second\r\n"),
    )]);
    let mut app = open_diff(state).await;
    app.wait_for("+second").await;
    let screen = app.screen();
    assert!(!screen.contains('\u{fffd}'), "{screen}");
    let first = screen
        .lines()
        .position(|l| l.contains("+first"))
        .expect("first");
    let second = screen
        .lines()
        .position(|l| l.contains("+second"))
        .expect("second");
    assert_eq!(second, first + 1, "{screen}");
}

#[tokio::test]
async fn widths_are_measured_in_columns_for_cjk_and_emoji() {
    // The list pane is 33 columns wide (31 inside): a long CJK path must be cut with a visible mark.
    let long_path = "ドキュメント/日本語のファイル名がとても長い場合.md";
    // A line of 40 wide characters (80 columns) after the '+': 65 columns are shown at a time.
    let wide: String =
        "一二三四五六七八九十百千万億兆京垓秭穣溝澗正載極恒阿僧祇那由他不可思議無量大数上下"
            .chars()
            .take(40)
            .collect();
    let last: String = wide.chars().last().into_iter().collect();
    assert_eq!(wide.chars().count(), 40);
    let patch = format!("+{wide}\n+😀😀😀 smile");
    let state = state_with(vec![
        file(long_path, FileStatus::Modified, 2, 0, Some(&patch)),
        file("next.rs", FileStatus::Modified, 0, 0, Some("+x")),
    ]);
    let mut app = open_diff(state).await;
    app.wait_until("the wide line", |s| compact(s).contains("一二三"))
        .await;
    let screen = compact(&app.screen());
    let row = line_of(&screen, ">M+2-0");
    let row = row.split("││").next().expect("left pane");
    assert!(row.contains('…'), "the cut path has its mark: {row}");
    assert!(
        !row.contains("とても長い場合.md") && !row.contains("ファイル名"),
        "{row}"
    );
    assert!(screen.contains("😀😀😀smile"), "{screen}");
    assert!(
        !screen.contains(&last),
        "the 40th character does not fit at first: {screen}"
    );
    // Scrolling right reaches it: the bound is the width in columns, not in characters.
    press_times(&mut app, KeyCode::Char('l'), 10);
    let screen = app.screen();
    assert!(
        screen.contains(&last),
        "the end of the line is unreachable: {screen}"
    );
    // The rest of the screen is intact after the wide cells.
    assert!(screen.contains("next.rs"), "{screen}");
}

#[tokio::test]
async fn the_help_lists_the_diff_keys() {
    let mut app = open_diff(state_with(vec![file(
        "a.rs",
        FileStatus::Modified,
        1,
        0,
        Some("+x"),
    )]))
    .await;
    app.wait_for("+x").await;
    app.press(KeyCode::Char('?'));
    let screen = app.screen();
    for text in ["Next file", "Previous file", "Reload"] {
        assert!(screen.contains(text), "{text}: {screen}");
    }
}

/// A published Line comment of the fake on `path`, written by `author` on 2026-03-01.
fn line_comment(
    id: u64,
    author: &str,
    path: &str,
    side: Side,
    line: Option<u32>,
    body: &str,
) -> PullReviewComment {
    PullReviewComment {
        id,
        review_id: Some(100),
        in_reply_to_id: None,
        author: Some(author.to_owned()),
        body: body.to_owned(),
        path: path.to_owned(),
        subject_type: SubjectType::Line,
        side,
        line,
        original_line: line,
        commit_id: format!("{:040x}", 1),
        original_commit_id: format!("{:040x}", 1),
        created_at: "2026-03-01T10:00:00Z".to_owned(),
    }
}

/// `state_with(files)` whose PR #1 carries `comments`.
fn state_with_comments(files: Vec<PullFile>, comments: Vec<PullReviewComment>) -> State {
    let mut state = state_with(files);
    state
        .pull_mut("alice", "notes", 1)
        .expect("pr")
        .line_comments = comments;
    state
}

/// The rows of `screen` from the first one containing `needle`, cut to the right pane (after the list).
fn rows_from(screen: &str, needle: &str) -> Vec<String> {
    let start = screen
        .lines()
        .position(|line| line.contains(needle))
        .unwrap_or_else(|| panic!("{needle:?} not on screen:\n{screen}"));
    screen
        .lines()
        .skip(start)
        .map(|line| {
            let pane = line.split("││").nth(1).unwrap_or("");
            pane.trim_end_matches(['│', ' ']).to_owned()
        })
        .collect()
}

const CHANGES: &str = "@@ -1,3 +1,3 @@\n context\n-removed\n+added\n tail";

#[tokio::test]
async fn a_line_comment_is_shown_under_its_added_removed_or_context_line_with_a_mark() {
    let state = state_with_comments(
        vec![PullFile::modified("a.rs", CHANGES)],
        vec![
            line_comment(1, "carol", "a.rs", Side::Right, Some(2), "on the added"),
            line_comment(2, "dave", "a.rs", Side::Left, Some(2), "on the removed"),
            line_comment(3, "erin", "a.rs", Side::Right, Some(1), "on the context"),
        ],
    );
    let mut app = open_diff(state).await;
    app.wait_for("on the added").await;
    app.settle().await;
    let screen = app.screen();
    let under = |needle: &str| rows_from(&screen, needle);
    // Under the added line: header (author, UTC date), then the text indented by 6 columns.
    let rows = under("+added");
    assert!(rows[0].contains("• +added"), "{screen}");
    assert!(rows[1].contains("    @carol · 2026-03-01"), "{screen}");
    assert!(rows[2].contains("      on the added"), "{screen}");
    assert!(rows[3].contains(" tail"), "{screen}");
    // Under the removed line.
    let rows = under("-removed");
    assert!(rows[0].contains("• -removed"), "{screen}");
    assert!(rows[1].contains("@dave · 2026-03-01"), "{screen}");
    assert!(rows[2].contains("      on the removed"), "{screen}");
    assert!(rows[3].contains("+added"), "{screen}");
    // Under the context line (a comment on the right side of an unchanged line).
    let rows = under(" context");
    assert!(rows[0].contains("•  context"), "{screen}");
    assert!(rows[1].contains("@erin · 2026-03-01"), "{screen}");
    assert!(rows[2].contains("on the context"), "{screen}");
    assert!(rows[3].contains("-removed"), "{screen}");
    // A line without comment has no mark, and there is no notice when nothing is hidden.
    assert!(!rows_from(&screen, " tail")[0].contains('•'), "{screen}");
    assert!(!screen.contains("not shown"), "{screen}");
}

#[tokio::test]
async fn outdated_and_unplaced_comments_are_hidden_and_counted_per_file() {
    let mut whole_file = line_comment(4, "frank", "a.rs", Side::Right, None, "whole-file remark");
    whole_file.subject_type = SubjectType::File;
    let state = state_with_comments(
        vec![
            PullFile::modified("a.rs", CHANGES),
            PullFile::modified("b.rs", "+other"),
        ],
        vec![
            line_comment(1, "carol", "a.rs", Side::Right, None, "outdated text"),
            line_comment(2, "dave", "a.rs", Side::Right, Some(99), "not in the patch"),
            line_comment(3, "erin", "a.rs", Side::Right, Some(2), "placed text"),
            whole_file,
            line_comment(5, "gina", "b.rs", Side::Right, None, "outdated in b"),
        ],
    );
    let mut app = open_diff(state).await;
    app.wait_for("placed text").await;
    app.settle().await;
    let screen = app.screen();
    assert!(
        screen.contains("2 outdated line comments not shown. 1 comment on the whole file"),
        "{screen}"
    );
    for hidden in [
        "outdated text",
        "not in the patch",
        "whole-file remark",
        "outdated in b",
    ] {
        assert!(!screen.contains(hidden), "{hidden:?} is shown: {screen}");
    }
    // The count sits under the file header, above the patch.
    let rows = rows_from(&screen, "a.rs");
    assert!(rows[0].contains("a.rs"), "{screen}");
    assert!(
        rows[1].contains("2 outdated line comments not shown."),
        "{screen}"
    );
    // The notice wraps (65 columns): its end is on the next row, then the patch.
    assert!(rows[2].contains("not shown."), "{screen}");
    assert!(rows[3].contains("@@ -1,3 +1,3 @@"), "{screen}");
    // The other file has its own count, singular, and no whole-file part.
    app.press(KeyCode::Char('n'));
    let screen = app.screen();
    assert!(
        screen.contains("1 outdated line comment not shown."),
        "{screen}"
    );
    assert!(!screen.contains("whole file"), "{screen}");
    assert!(!screen.contains("2 outdated"), "{screen}");
}

#[tokio::test]
async fn a_whole_file_comment_alone_is_counted_in_the_singular() {
    let mut whole_file = line_comment(1, "frank", "a.rs", Side::Right, None, "whole-file remark");
    whole_file.subject_type = SubjectType::File;
    let state = state_with_comments(vec![PullFile::modified("a.rs", CHANGES)], vec![whole_file]);
    let mut app = open_diff(state).await;
    app.wait_for("1 comment on the whole file not shown.").await;
    let screen = app.screen();
    assert!(!screen.contains("outdated"), "{screen}");
    assert!(!screen.contains("whole-file remark"), "{screen}");
}

#[tokio::test]
async fn comments_of_a_file_without_patch_are_counted_not_shown() {
    let state = state_with_comments(
        vec![file("logo.png", FileStatus::Added, 0, 0, None)],
        vec![line_comment(
            1,
            "carol",
            "logo.png",
            Side::Right,
            Some(1),
            "pretty",
        )],
    );
    let mut app = open_diff(state).await;
    app.wait_for("1 outdated line comment not shown.").await;
    let screen = app.screen();
    assert!(screen.contains("No diff from GitHub"), "{screen}");
    assert!(!screen.contains("pretty"), "{screen}");
}

#[tokio::test]
async fn comments_of_the_same_line_come_in_id_order_and_only_for_their_file() {
    let state = state_with_comments(
        vec![
            PullFile::modified("a.rs", CHANGES),
            PullFile::modified("b.rs", "@@ -1 +1 @@\n+only b"),
        ],
        vec![
            line_comment(7, "second", "a.rs", Side::Right, Some(2), "later one"),
            line_comment(
                3,
                "first",
                "a.rs",
                Side::Right,
                Some(2),
                "earlier one\nand more\n\nlast",
            ),
            line_comment(9, "bee", "b.rs", Side::Right, Some(1), "in b"),
        ],
    );
    let mut app = open_diff(state).await;
    app.wait_for("later one").await;
    let screen = app.screen();
    let rows = rows_from(&screen, "+added");
    let texts: Vec<&str> = rows.iter().take(8).map(|row| row.trim()).collect();
    assert_eq!(
        &texts[1..7],
        [
            "@first · 2026-03-01",
            "earlier one",
            "and more",
            "",
            "last",
            "@second · 2026-03-01"
        ],
        "{screen}"
    );
    assert!(!screen.contains("in b"), "{screen}");
    app.press(KeyCode::Char('n'));
    let screen = app.screen();
    assert!(
        screen.contains("in b") && !screen.contains("later one"),
        "{screen}"
    );
    assert!(
        rows_from(&screen, "+only b")[0].contains("• +only b"),
        "{screen}"
    );
}

#[tokio::test]
async fn a_failing_line_comments_request_is_said_and_the_patch_stays_readable() {
    let mut state = state_with_comments(
        vec![PullFile::modified("a.rs", CHANGES)],
        vec![line_comment(
            1,
            "carol",
            "a.rs",
            Side::Right,
            Some(2),
            "after the retry",
        )],
    );
    state.failures.push(failing(
        "/repos/alice/notes/pulls/1/comments",
        FailureResponse::NotFound,
        Some(1),
    ));
    let mut app = open_diff(state).await;
    app.wait_for("Cannot load the line comments").await;
    app.settle().await;
    let screen = app.screen();
    assert!(screen.contains("not found on GitHub (404)"), "{screen}");
    // The patch and the file list are there, the Diff is not replaced by the error.
    assert!(
        screen.contains("+added") && screen.contains("> M +1 -1 a.rs"),
        "{screen}"
    );
    assert!(
        !screen.contains("Cannot load the changed files"),
        "{screen}"
    );
    // The message is under the file header.
    let rows = rows_from(&screen, "a.rs");
    assert!(
        rows[1].contains("Cannot load the line comments"),
        "{screen}"
    );
    // The patch can still be scrolled and the file changed.
    app.press(KeyCode::Char('j'));
    app.press(KeyCode::Char('n'));
    // r reloads both requests: the error goes, the comment comes.
    app.press(KeyCode::Char('r'));
    app.wait_for("after the retry").await;
    assert!(
        !app.screen().contains("Cannot load the line comments"),
        "{}",
        app.screen()
    );
}

#[tokio::test]
async fn a_failing_files_request_is_not_hidden_by_working_line_comments() {
    let mut state = state_with_comments(
        vec![PullFile::modified("a.rs", CHANGES)],
        vec![line_comment(
            1,
            "carol",
            "a.rs",
            Side::Right,
            Some(2),
            "text",
        )],
    );
    state.failures.push(failing(
        "/repos/alice/notes/pulls/1/files",
        FailureResponse::NotFound,
        Some(1),
    ));
    let mut app = open_diff(state).await;
    app.wait_for("Cannot load the changed files").await;
    app.settle().await;
    assert!(!app.screen().contains("@carol"), "{}", app.screen());
}

#[tokio::test]
async fn r_reloads_the_line_comments_with_the_files() {
    let mut app = open_diff(state_with_comments(
        vec![PullFile::modified("a.rs", CHANGES)],
        vec![line_comment(
            1,
            "carol",
            "a.rs",
            Side::Right,
            Some(2),
            "first text",
        )],
    ))
    .await;
    app.wait_for("first text").await;
    app.settle().await;
    app.fake.with_state(|s| {
        s.pull_mut("alice", "notes", 1)
            .expect("pr")
            .line_comments
            .push(line_comment(
                2,
                "dave",
                "a.rs",
                Side::Left,
                Some(2),
                "added since",
            ));
    });
    assert!(!app.screen().contains("added since"));
    app.press(KeyCode::Char('r'));
    app.wait_for("added since").await;
    let screen = app.screen();
    assert!(screen.contains("first text"), "{screen}");
}

#[tokio::test]
async fn hostile_author_and_text_cannot_reach_the_terminal() {
    let state = state_with_comments(
        vec![PullFile::modified("a.rs", CHANGES)],
        vec![line_comment(
            1,
            "al\u{1b}[2Jice\u{202e}",
            "a.rs",
            Side::Right,
            Some(2),
            "red \u{1b}[31mtext\nflip \u{202e}live\nlone a\rb\nbell \u{7}ring",
        )],
    );
    let mut app = open_diff(state).await;
    app.wait_for("red").await;
    let screen = app.screen();
    for bad in ['\u{1b}', '\u{202e}', '\r', '\u{7}'] {
        assert!(
            !screen.contains(bad),
            "{bad:?} reached the buffer:\n{screen}"
        );
    }
    assert!(
        screen.contains("@al\u{fffd}[2Jice\u{fffd} · 2026-03-01"),
        "{screen}"
    );
    assert!(screen.contains("      red \u{fffd}[31mtext"), "{screen}");
    assert!(screen.contains("flip \u{fffd}live"), "{screen}");
    assert!(screen.contains("lone a\u{fffd}b"), "{screen}");
    assert!(screen.contains("bell \u{fffd}ring"), "{screen}");
}

#[tokio::test]
async fn comment_rows_scroll_with_the_patch_and_keep_the_margin_fixed_when_scrolling_right() {
    let patch = format!("@@ -1 +1 @@\n{}\n+tail", wide_line());
    let state = state_with_comments(
        vec![file("a.rs", FileStatus::Modified, 2, 0, Some(&patch))],
        vec![line_comment(
            1,
            "carol",
            "a.rs",
            Side::Right,
            Some(1),
            "stays put",
        )],
    );
    let mut app = open_diff(state).await;
    app.wait_for("stays put").await;
    app.press(KeyCode::Char('l'));
    let screen = app.screen();
    // The comment is not moved by the horizontal scroll, the mark neither; the patch text is.
    assert!(screen.contains("    @carol · 2026-03-01"), "{screen}");
    assert!(screen.contains("      stays put"), "{screen}");
    assert!(
        rows_from(&screen, "2-03-04-")[0].contains("• 2-03-04-"),
        "{screen}"
    );
}

#[tokio::test]
async fn comment_rows_take_part_in_the_vertical_scroll() {
    let body = (1..=40)
        .map(|n| format!("remark {n:02}"))
        .collect::<Vec<_>>()
        .join("\n");
    let state = state_with_comments(
        vec![PullFile::modified(
            "a.rs",
            "@@ -1 +1,2 @@\n+one\n+last line",
        )],
        vec![line_comment(
            1,
            "carol",
            "a.rs",
            Side::Right,
            Some(1),
            &body,
        )],
    );
    let mut app = open_diff(state).await;
    app.wait_for("remark 01").await;
    let screen = app.screen();
    assert!(!screen.contains("+last line"), "{screen}");
    press_times(&mut app, KeyCode::PageDown, 10);
    let end = app.screen();
    assert!(
        end.contains("+last line") && end.contains("remark 40"),
        "{end}"
    );
    assert!(!end.contains("remark 01"), "{end}");
    app.press(KeyCode::Char('j'));
    assert_eq!(app.screen(), end, "j at the end");
}

#[tokio::test]
async fn a_long_line_comments_error_wraps_and_its_end_is_readable_on_a_narrow_pane() {
    for (response, first, end) in [
        (
            FailureResponse::Unauthorized,
            "GitHub rejected",
            "gh auth login",
        ),
        (
            FailureResponse::NotFound,
            "Cannot load the line comments",
            "not found on GitHub (404)",
        ),
    ] {
        let mut state = state_with_comments(vec![PullFile::modified("a.rs", CHANGES)], Vec::new());
        state.failures.push(failing(
            "/repos/alice/notes/pulls/1/comments",
            response,
            None,
        ));
        let mut app = open_diff(state).await;
        app.wait_for(first).await;
        app.settle().await;
        let screen = app.screen();
        let rows = rows_from(&screen, "a.rs");
        let notice = rows[1..5].join(" ");
        assert!(compact(&notice).contains(&compact(end)), "{end}: {screen}");
        assert!(!screen.contains('…'), "{screen}");
        assert!(screen.contains("+added"), "{screen}");
    }
}

#[tokio::test]
async fn the_hidden_comments_notice_wraps_instead_of_being_cut() {
    let mut whole_file = line_comment(3, "frank", "a.rs", Side::Right, None, "whole-file remark");
    whole_file.subject_type = SubjectType::File;
    let state = state_with_comments(
        vec![PullFile::modified("a.rs", CHANGES)],
        vec![
            line_comment(1, "carol", "a.rs", Side::Right, None, "outdated text"),
            line_comment(2, "dave", "a.rs", Side::Right, Some(99), "not in the patch"),
            whole_file,
        ],
    );
    let mut app = open_diff(state).await;
    app.wait_for("2 outdated line comments").await;
    app.settle().await;
    let screen = app.screen();
    assert_eq!(screen.matches("not shown.").count(), 2, "{screen}");
    assert!(!screen.contains('…'), "{screen}");
    assert!(screen.contains("+added"), "{screen}");
}
