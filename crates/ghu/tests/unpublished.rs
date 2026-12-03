//! Seeing, correcting and counting the Unpublished line comments in the Diff and on the detail (#19, ADR 0004
//! § 6 `Rangées` and `Liste des fichiers`), through the harness only, against the fake GitHub. The signed-in user is
//! `alice`; the PR is #1 of `alice/notes`, by `bob`.

mod support;

use gh_fake::{Pull, PullFile, PullReviewComment, Side, SubjectType};
use ghu::KeyCode;
use support::{Harness, notes_state};

/// `a.rs`: context (1/1), removed (left 2), added (right 2), context (3/3).
const A_PATCH: &str = "@@ -1,3 +1,3 @@\n context\n-removed\n+added\n tail";
/// `b.rs`: context (10/10), added (right 11), context (11/12).
const B_PATCH: &str = "@@ -10,2 +10,3 @@\n keep\n+new line\n end";

/// A published Line comment of the fake, by `carol` on `path`, on the head of PR #1.
fn published(id: u64, path: &str, side: Side, line: u32, body: &str) -> PullReviewComment {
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

/// PR #1 changing `a.rs` and `b.rs`, with the published `comments`.
fn pull_with(comments: Vec<PullReviewComment>) -> Pull {
    let mut pull = Pull::new("alice", "notes", 1, "Two files", "bob");
    pull.files = vec![
        PullFile::modified("a.rs", A_PATCH),
        PullFile::modified("b.rs", B_PATCH),
    ];
    pull.line_comments = comments;
    pull
}

/// The Diff of PR #1 open on `a.rs`.
async fn diff_of(comments: Vec<PullReviewComment>) -> Harness {
    let mut app = Harness::start(notes_state(vec![pull_with(comments)])).await;
    app.open_first_detail().await;
    app.open_diff_at("+added").await;
    app
}

/// On the Diff: cursor to `line`, `c`, types `text`, `Ctrl-S`; waits for the notice of a kept comment.
async fn keep(app: &mut Harness, line: &str, text: &str) {
    app.cursor_to(line);
    app.press(KeyCode::Char('c'));
    app.wait_for("Ctrl-S keep").await;
    app.type_text(text);
    app.ctrl('s');
    app.wait_for("Line comment saved, not published yet.").await;
    app.settle().await;
}

/// On the Diff: cursor to `line`, `c`, erases the `text` it holds, `Ctrl-S`; waits for the removal notice.
async fn remove(app: &mut Harness, line: &str, text: &str) {
    app.cursor_to(line);
    app.press(KeyCode::Char('c'));
    app.wait_for("Ctrl-S keep").await;
    for _ in 0..text.chars().count() {
        app.press(KeyCode::Backspace);
    }
    app.ctrl('s');
    app.wait_for("Line comment removed.").await;
    app.settle().await;
}

/// The right pane's rows from the first one containing `needle`.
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

/// The row of the file list (left pane) that shows `path`.
fn list_row(screen: &str, path: &str) -> String {
    screen
        .lines()
        .filter_map(|line| line.split("││").next())
        .find(|pane| pane.contains(path) && pane.contains(" +"))
        .unwrap_or_else(|| panic!("{path:?} not in the file list:\n{screen}"))
        .to_owned()
}

#[tokio::test]
async fn an_unpublished_line_comment_shows_a_mark_and_its_text_under_its_line() {
    let mut app = diff_of(vec![]).await;
    app.cursor_to("+added");
    app.press(KeyCode::Char('c'));
    app.wait_for("Ctrl-S keep").await;
    app.paste("first line\nsecond line");
    app.ctrl('s');
    app.wait_for("Line comment saved, not published yet.").await;
    app.settle().await;
    let screen = app.screen();
    let rows = rows_from(&screen, "+added");
    assert!(rows[0].contains(" ■+added"), "{screen}");
    assert!(rows[1].contains("    Not published yet"), "{screen}");
    assert!(rows[2].contains("      first line"), "{screen}");
    assert!(rows[3].contains("      second line"), "{screen}");
    assert!(rows[4].contains(" tail"), "{screen}");
    // No mark on the other lines, and nothing sent.
    assert!(!rows_from(&screen, " tail")[0].contains('■'), "{screen}");
    assert!(!rows_from(&screen, "-removed")[0].contains('■'), "{screen}");
    app.assert_no_write();
}

#[tokio::test]
async fn the_two_marks_tell_published_from_unpublished_and_share_a_line() {
    let mut app = diff_of(vec![
        published(1, "a.rs", Side::Right, 1, "published on context"),
        published(2, "a.rs", Side::Right, 2, "published on added"),
    ])
    .await;
    app.wait_for("published on added").await;
    keep(&mut app, "-removed", "mine on removed").await;
    keep(&mut app, "+added", "mine on added").await;
    let screen = app.screen();
    // Published only: •; unpublished only: ■; both: •■, the published comment first.
    assert!(
        rows_from(&screen, " context")[0].contains("•  context"),
        "{screen}"
    );
    assert!(
        rows_from(&screen, "-removed")[0].contains(" ■-removed"),
        "{screen}"
    );
    let rows = rows_from(&screen, "+added");
    assert!(rows[0].contains("•■+added"), "{screen}");
    assert!(rows[1].contains("@carol · 2026-03-01"), "{screen}");
    assert!(rows[2].contains("      published on added"), "{screen}");
    assert!(rows[3].contains("    Not published yet"), "{screen}");
    assert!(rows[4].contains("      mine on added"), "{screen}");
    assert!(rows[5].contains(" tail"), "{screen}");
}

#[tokio::test]
async fn modifying_an_unpublished_line_comment_replaces_its_text_under_the_line() {
    let mut app = diff_of(vec![]).await;
    keep(&mut app, "+added", "old text").await;
    app.press(KeyCode::Char('c'));
    app.wait_for("Ctrl-S keep").await;
    app.type_text(" and more");
    app.ctrl('s');
    app.wait_for("Line comment saved, not published yet.").await;
    app.settle().await;
    let screen = app.screen();
    let rows = rows_from(&screen, "+added");
    assert!(rows[2].contains("      old text and more"), "{screen}");
    assert!(rows[3].contains(" tail"), "one comment per line: {screen}");
    assert_eq!(screen.matches("Not published yet").count(), 1, "{screen}");
    assert_eq!(screen.matches('■').count(), 2, "line mark + list: {screen}");
}

#[tokio::test]
async fn a_blank_text_removes_the_mark_the_text_and_the_counts() {
    let mut app = diff_of(vec![]).await;
    keep(&mut app, "+added", "x").await;
    remove(&mut app, "+added", "x").await;
    let screen = app.screen();
    assert!(!screen.contains('■'), "{screen}");
    assert!(!screen.contains("Not published yet"), "{screen}");
    app.press(KeyCode::Esc);
    app.wait_for("Description").await;
    app.settle().await;
    assert!(
        !app.screen().contains("unpublished line comment"),
        "{}",
        app.screen()
    );
    app.assert_no_write();
}

#[tokio::test]
async fn the_file_list_counts_the_unpublished_line_comments_per_file() {
    let mut app = diff_of(vec![]).await;
    keep(&mut app, "-removed", "one").await;
    keep(&mut app, "+added", "two").await;
    app.press(KeyCode::Char('n'));
    app.wait_for("+new line").await;
    keep(&mut app, "+new line", "three").await;
    let screen = app.screen();
    assert!(
        list_row(&screen, "a.rs").contains("M +1 -1 ■2 a.rs"),
        "{screen}"
    );
    assert!(list_row(&screen, "b.rs").contains("■1 b.rs"), "{screen}");
    // Removing the only one of b.rs drops its count, then removing one of the two of a.rs counts down.
    remove(&mut app, "+new line", "three").await;
    let screen = app.screen();
    assert!(!screen.contains("■1 b.rs"), "{screen}");
    assert!(
        !rows_from(&screen, "+new line")[0].contains('■'),
        "{screen}"
    );
    assert!(list_row(&screen, "a.rs").contains("■2 a.rs"), "{screen}");
    app.press(KeyCode::Char('p'));
    app.wait_for("+added").await;
    remove(&mut app, "-removed", "one").await;
    let screen = app.screen();
    assert!(list_row(&screen, "a.rs").contains("■1 a.rs"), "{screen}");
}

#[tokio::test]
async fn the_detail_counts_them_and_they_survive_the_trip_back_and_forth() {
    let mut app = diff_of(vec![]).await;
    keep(&mut app, "-removed", "kept one").await;
    keep(&mut app, "+added", "kept two").await;
    app.press(KeyCode::Esc);
    app.wait_for("2 unpublished line comments").await;
    app.press(KeyCode::Char('d'));
    app.wait_for("kept two").await;
    app.settle().await;
    let screen = app.screen();
    assert!(screen.contains("kept one"), "{screen}");
    assert!(
        rows_from(&screen, "+added")[0].contains(" ■+added"),
        "{screen}"
    );
    assert!(list_row(&screen, "a.rs").contains("■2 a.rs"), "{screen}");
    // Remove one in the Diff: the detail says 1 on the way back.
    remove(&mut app, "-removed", "kept one").await;
    app.press(KeyCode::Esc);
    app.wait_for("1 unpublished line comment").await;
    assert!(
        !app.screen().contains("2 unpublished line comments"),
        "{}",
        app.screen()
    );
    app.assert_no_write();
}

#[tokio::test]
async fn a_pasted_bidi_mark_is_shown_as_a_replacement_character() {
    let mut app = diff_of(vec![]).await;
    app.cursor_to("+added");
    app.press(KeyCode::Char('c'));
    app.wait_for("Ctrl-S keep").await;
    app.paste("evil\u{202e}txt");
    app.ctrl('s');
    app.wait_for("Line comment saved, not published yet.").await;
    app.settle().await;
    let screen = app.screen();
    let rows = rows_from(&screen, "+added");
    assert!(rows[2].contains("evil\u{fffd}txt"), "{screen}");
    assert!(!screen.contains('\u{202e}'), "{screen}");
}
