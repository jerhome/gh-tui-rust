//! The line cursor of the Diff (through the harness only, against the fake GitHub). The signed-in user is
//! `alice`; the PR lives in `alice/notes`. The highlighted row is read with `Harness::reversed_rows`.

mod support;

use gh_fake::{
    FileStatus, Pull, PullFile, PullReviewComment, Repo, Side, State, SubjectType, User,
};
use ghu::KeyCode;
use support::Harness;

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

/// The demo data restricted to `alice/notes`.
fn demo_notes() -> State {
    let mut state = State::demo();
    state
        .repos
        .retain(|r| r.owner == "alice" && r.name == "notes");
    state
        .pulls
        .retain(|p| p.owner == "alice" && p.repo == "notes" && p.number == 1);
    state
}

/// A modified file with a patch of added lines `+<prefix> <n>` (n from 1 to `count`, three digits).
fn long_file(path: &str, prefix: &str, count: usize) -> PullFile {
    let patch = (1..=count)
        .map(|n| format!("+{prefix} {n:03}"))
        .collect::<Vec<_>>()
        .join("\n");
    PullFile::modified(path, &patch)
}

/// Opens the PR list, the detail of PR #1 and its Diff, and waits for `needle` (a line of the patch).
async fn open_diff(state: State, needle: &str) -> Harness {
    let mut app = Harness::start(state).await;
    app.wait_for("alice/notes").await;
    app.press(KeyCode::Enter);
    app.wait_for("Pull requests (open)").await;
    app.settle().await;
    app.press(KeyCode::Enter);
    app.wait_for("Description").await;
    app.settle().await;
    app.press(KeyCode::Char('d'));
    app.wait_for(needle).await;
    app.settle().await;
    app
}

fn press_times(app: &mut Harness, code: KeyCode, times: usize) {
    for _ in 0..times {
        app.press(code);
    }
}

/// The text of the single highlighted row, without its margin (2 columns) and trailing spaces.
fn cursor_line(app: &mut Harness) -> String {
    let rows = app.reversed_rows();
    assert_eq!(
        rows.len(),
        1,
        "one highlighted row expected: {rows:?}\n{}",
        app.screen()
    );
    rows[0]
        .chars()
        .skip(2)
        .collect::<String>()
        .trim_end()
        .to_owned()
}

/// How many rows of the screen contain `needle`.
fn count(screen: &str, needle: &str) -> usize {
    screen.lines().filter(|line| line.contains(needle)).count()
}

const CHANGES: &str = "@@ -1,3 +1,3 @@\n context\n-removed\n+added\n tail";

#[tokio::test]
async fn the_cursor_starts_on_the_first_line_and_highlights_the_whole_row() {
    let mut app = open_diff(
        state_with(vec![PullFile::modified("a.rs", CHANGES)]),
        "+added",
    )
    .await;
    assert_eq!(cursor_line(&mut app), "@@ -1,3 +1,3 @@");
    // The pane is 65 columns wide inside its border: the highlight covers all of them, margin included.
    let rows = app.reversed_rows();
    assert_eq!(rows[0].chars().count(), 65, "{rows:?}");
}

#[tokio::test]
async fn up_down_j_k_move_the_cursor_one_line_and_stop_at_both_ends() {
    let mut app = open_diff(
        state_with(vec![PullFile::modified("a.rs", CHANGES)]),
        "+added",
    )
    .await;
    app.press(KeyCode::Char('k'));
    assert_eq!(cursor_line(&mut app), "@@ -1,3 +1,3 @@", "k at the top");
    app.press(KeyCode::Char('j'));
    assert_eq!(cursor_line(&mut app), " context");
    app.press(KeyCode::Down);
    assert_eq!(cursor_line(&mut app), "-removed");
    app.press(KeyCode::Char('j'));
    assert_eq!(cursor_line(&mut app), "+added");
    app.press(KeyCode::Up);
    assert_eq!(cursor_line(&mut app), "-removed");
    app.press(KeyCode::Char('k'));
    app.press(KeyCode::Up);
    assert_eq!(cursor_line(&mut app), "@@ -1,3 +1,3 @@");
    press_times(&mut app, KeyCode::Char('j'), 20);
    assert_eq!(cursor_line(&mut app), " tail", "j at the bottom");
    app.press(KeyCode::Down);
    assert_eq!(cursor_line(&mut app), " tail", "Down at the bottom");
}

#[tokio::test]
async fn the_cursor_stops_on_lines_that_cannot_be_commented() {
    let patch =
        "@@ -1 +1 @@\n-old\n\\ No newline at end of file\n+new\n\\ No newline at end of file";
    let mut app = open_diff(state_with(vec![PullFile::modified("a.rs", patch)]), "+new").await;
    let mut seen = vec![cursor_line(&mut app)];
    for _ in 0..4 {
        app.press(KeyCode::Char('j'));
        seen.push(cursor_line(&mut app));
    }
    assert_eq!(
        seen,
        [
            "@@ -1 +1 @@",
            "-old",
            "\\ No newline at end of file",
            "+new",
            "\\ No newline at end of file"
        ]
    );
}

#[tokio::test]
async fn pages_move_by_the_visible_rows_minus_one_and_the_view_follows() {
    let mut app = open_diff(state_with(vec![long_file("a.rs", "row", 100)]), "+row 001").await;
    let visible = count(&app.screen(), "+row ");
    assert!(visible > 10, "{}", app.screen());
    app.press(KeyCode::PageDown);
    assert_eq!(cursor_line(&mut app), format!("+row {visible:03}"));
    let screen = app.screen();
    assert!(screen.contains("+row 001"), "{screen}");
    app.press(KeyCode::PageUp);
    assert_eq!(cursor_line(&mut app), "+row 001");
    // To the end and back, bounded.
    press_times(&mut app, KeyCode::PageDown, 20);
    assert_eq!(cursor_line(&mut app), "+row 100");
    let screen = app.screen();
    assert!(
        screen.contains("+row 100") && !screen.contains("+row 001"),
        "{screen}"
    );
    app.press(KeyCode::Char('j'));
    assert_eq!(cursor_line(&mut app), "+row 100");
    press_times(&mut app, KeyCode::PageUp, 20);
    assert_eq!(cursor_line(&mut app), "+row 001");
    assert!(app.screen().contains("+row 001"));
}

#[tokio::test]
async fn the_view_moves_only_when_the_cursor_leaves_it() {
    let mut app = open_diff(state_with(vec![long_file("a.rs", "row", 100)]), "+row 001").await;
    let visible = count(&app.screen(), "+row ");
    // Down to the last visible row: nothing scrolls.
    press_times(&mut app, KeyCode::Char('j'), visible - 1);
    let screen = app.screen();
    assert!(screen.contains("+row 001"), "scrolled too early: {screen}");
    // One more line: the view moves by one row, no more.
    app.press(KeyCode::Char('j'));
    let screen = app.screen();
    assert!(
        !screen.contains("+row 001") && screen.contains("+row 002"),
        "{screen}"
    );
    assert_eq!(cursor_line(&mut app), format!("+row {:03}", visible + 1));
    // Back up inside the view: nothing scrolls.
    app.press(KeyCode::Char('k'));
    assert!(app.screen().contains("+row 002"));
    // Up to the first row of the view, then one more: the view follows.
    press_times(&mut app, KeyCode::Char('k'), visible - 2);
    assert_eq!(cursor_line(&mut app), "+row 002");
    assert!(app.screen().contains("+row 002") && !app.screen().contains("+row 001"));
    app.press(KeyCode::Char('k'));
    let screen = app.screen();
    assert!(screen.contains("+row 001"), "{screen}");
    assert_eq!(cursor_line(&mut app), "+row 001");
}

#[tokio::test]
async fn n_and_p_put_the_cursor_back_at_the_top_of_the_new_file() {
    let mut app = open_diff(
        state_with(vec![
            long_file("a.rs", "row", 100),
            long_file("b.rs", "other", 100),
        ]),
        "+row 001",
    )
    .await;
    press_times(&mut app, KeyCode::Char('j'), 60);
    assert_eq!(cursor_line(&mut app), "+row 061");
    app.press(KeyCode::Char('n'));
    assert_eq!(cursor_line(&mut app), "+other 001");
    assert!(app.screen().contains("+other 001"));
    press_times(&mut app, KeyCode::Char('j'), 30);
    app.press(KeyCode::Char('p'));
    assert_eq!(cursor_line(&mut app), "+row 001");
    assert!(app.screen().contains("+row 001"));
}

#[tokio::test]
async fn n_after_the_last_and_p_before_the_first_keep_the_cursor() {
    let mut app = open_diff(
        state_with(vec![
            long_file("a.rs", "row", 100),
            long_file("b.rs", "other", 100),
        ]),
        "+row 001",
    )
    .await;
    press_times(&mut app, KeyCode::Char('j'), 60);
    app.press(KeyCode::Char('p'));
    assert_eq!(cursor_line(&mut app), "+row 061", "p before the first");
    app.press(KeyCode::Char('n'));
    app.wait_for("+other 001").await;
    press_times(&mut app, KeyCode::Char('j'), 60);
    app.press(KeyCode::Char('n'));
    assert_eq!(cursor_line(&mut app), "+other 061", "n after the last");
}

#[tokio::test]
async fn left_right_scroll_sideways_and_leave_the_cursor_where_it_is() {
    let mut wide = String::from("+");
    for n in 0..30 {
        wide.push_str(&format!("{n:02}-"));
    }
    let patch = format!("@@ -1 +1,2 @@\n{wide}\n+tail");
    let mut app = open_diff(
        state_with(vec![PullFile::modified("a.rs", &patch)]),
        "+00-01-02-",
    )
    .await;
    app.press(KeyCode::Char('j'));
    assert_eq!(cursor_line(&mut app), wide[..wide.len().min(63)].trim_end());
    app.press(KeyCode::Char('l'));
    // The text moved by 8 columns, the cursor is still on the same line.
    let line = cursor_line(&mut app);
    assert!(line.starts_with("2-03-04-05-"), "{line}");
    app.press(KeyCode::Right);
    let line = cursor_line(&mut app);
    assert!(line.starts_with("05-06-07-08-"), "{line}");
    app.press(KeyCode::Char('h'));
    app.press(KeyCode::Left);
    app.press(KeyCode::Left);
    assert!(cursor_line(&mut app).starts_with("+00-01-02-"));
    press_times(&mut app, KeyCode::Char('l'), 50);
    assert!(cursor_line(&mut app).contains("27-28-29-"));
    // The cursor still moves, after a sideways scroll.
    app.press(KeyCode::Char('j'));
    assert_eq!(cursor_line(&mut app), "");
    press_times(&mut app, KeyCode::Char('h'), 50);
    assert_eq!(cursor_line(&mut app), "+tail");
}

/// A published Line comment of the fake on `path`.
fn line_comment(id: u64, path: &str, side: Side, line: u32, body: &str) -> PullReviewComment {
    PullReviewComment {
        id,
        review_id: Some(100),
        in_reply_to_id: None,
        author: Some("carol".to_owned()),
        body: body.to_owned(),
        path: path.to_owned(),
        subject_type: SubjectType::Line,
        side,
        line: Some(line),
        original_line: Some(line),
        commit_id: format!("{:040x}", 1),
        original_commit_id: format!("{:040x}", 1),
        created_at: "2026-03-01T10:00:00Z".to_owned(),
    }
}

#[tokio::test]
async fn the_cursor_never_lands_on_the_published_line_comments_of_the_demo_and_does_not_hide_them()
{
    let mut app = open_diff(demo_notes(), "Better.").await;
    let expected = [
        "@@ -1,3 +1,3 @@",
        " # Notes",
        "-Plain-text notess and snippets",
        "+Plain-text notes and snippets",
        " See the guide.",
    ];
    for (at, line) in expected.iter().enumerate() {
        if at > 0 {
            app.press(KeyCode::Char('j'));
        }
        assert_eq!(&cursor_line(&mut app), line, "step {at}");
        let screen = app.screen();
        for text in [
            "@carol · 2026-03-01",
            "Better.",
            "@dave · 2026-03-02",
            "The typo was here.",
            "Agreed.",
        ] {
            assert!(
                screen.contains(text),
                "step {at}, {text:?} hidden:\n{screen}"
            );
        }
        // The mark of the published comments is still in the margin of their line.
        assert!(screen.contains("• +Plain-text notes"), "{screen}");
        assert!(screen.contains("• -Plain-text notess"), "{screen}");
    }
    app.press(KeyCode::Char('j'));
    assert_eq!(cursor_line(&mut app), " See the guide.", "bottom");
    // Going back up crosses the comment rows without stopping on them.
    for line in expected.iter().rev().skip(1) {
        app.press(KeyCode::Char('k'));
        assert_eq!(&cursor_line(&mut app), line);
    }
    // The marked line keeps its mark under the highlight.
    press_times(&mut app, KeyCode::Char('j'), 3);
    let rows = app.reversed_rows();
    assert!(rows[0].starts_with("• +Plain-text notes"), "{rows:?}");
}

#[tokio::test]
async fn the_view_follows_the_cursor_through_long_line_comments() {
    let body = (1..=40)
        .map(|n| format!("remark {n:02}"))
        .collect::<Vec<_>>()
        .join("\n");
    let patch = "@@ -1 +1,3 @@\n+one\n+two\n+three";
    let mut state = state_with(vec![PullFile::modified("a.rs", patch)]);
    state
        .pull_mut("alice", "notes", 1)
        .expect("pr")
        .line_comments = vec![line_comment(1, "a.rs", Side::Right, 1, &body)];
    let mut app = open_diff(state, "remark 15").await;
    assert_eq!(cursor_line(&mut app), "@@ -1 +1,3 @@");
    app.press(KeyCode::Char('j'));
    assert_eq!(cursor_line(&mut app), "+one");
    // The 40 comment rows push the next line below the screen: the view scrolls to it.
    let before = app.screen();
    assert!(!before.contains("+two"), "{before}");
    app.press(KeyCode::Char('j'));
    assert_eq!(cursor_line(&mut app), "+two");
    let screen = app.screen();
    assert!(
        screen.contains("+two") && !screen.contains("@@ -1 +1,3 @@"),
        "{screen}"
    );
    app.press(KeyCode::Char('j'));
    assert_eq!(cursor_line(&mut app), "+three");
    assert!(app.screen().contains("+three"));
    // And back up, through the comment rows, to the first line.
    app.press(KeyCode::Char('k'));
    app.press(KeyCode::Char('k'));
    assert_eq!(cursor_line(&mut app), "+one");
    app.press(KeyCode::Char('k'));
    assert_eq!(cursor_line(&mut app), "@@ -1 +1,3 @@");
    assert!(app.screen().contains("@@ -1 +1,3 @@"));
}

#[tokio::test]
async fn a_file_without_patch_has_no_cursor_and_keys_are_harmless() {
    let mut renamed = PullFile::modified("b.rs", "");
    renamed.patch = None;
    renamed.status = FileStatus::Renamed;
    renamed.previous_filename = Some("a.rs".to_owned());
    let mut app = open_diff(state_with(vec![renamed]), "no content change").await;
    assert!(app.reversed_rows().is_empty());
    for code in [
        KeyCode::Char('j'),
        KeyCode::Char('k'),
        KeyCode::PageDown,
        KeyCode::PageUp,
    ] {
        app.press(code);
    }
    assert!(app.reversed_rows().is_empty());
    assert!(!app.is_finished());
}

#[tokio::test]
async fn the_help_names_the_cursor_keys() {
    let mut app = open_diff(
        state_with(vec![PullFile::modified("a.rs", CHANGES)]),
        "+added",
    )
    .await;
    app.press(KeyCode::Char('?'));
    let screen = app.screen();
    for text in ["Previous line", "Next line", "Page up", "Page down"] {
        assert!(screen.contains(text), "{text}: {screen}");
    }
    assert!(
        !screen.contains("Scroll up") && !screen.contains("Scroll down"),
        "{screen}"
    );
}
