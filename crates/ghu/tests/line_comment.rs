//! Writing Line comments in the Diff and publishing them in one Review without Verdict (#18, ADR 0004 § 5-7),
//! through the harness only, against the fake GitHub. The signed-in user is `alice`; the PR is #1 of
//! `alice/notes`, by `bob` unless said otherwise.

mod support;

use gh_fake::{Failure, FailureResponse, Method, Pull, PullFile, PullState};
use ghu::KeyCode;
use support::{Harness, notes_state};

const REVIEWS: &str = "/repos/alice/notes/pulls/1/reviews";

/// `a.rs`: context (1/1), removed (left 2), added (right 2), context (3/3).
const A_PATCH: &str = "@@ -1,3 +1,3 @@\n context\n-removed\n+added\n tail";
/// `b.rs`: context (10/10), added (right 11), context (11/12).
const B_PATCH: &str = "@@ -10,2 +10,3 @@\n keep\n+new line\n end";

/// PR #1 of `alice/notes` by `author`, changing `a.rs` and `b.rs`.
fn pull_by(author: &str) -> Pull {
    let mut pull = Pull::new("alice", "notes", 1, "Two files", author);
    pull.files = vec![
        PullFile::modified("a.rs", A_PATCH),
        PullFile::modified("b.rs", B_PATCH),
    ];
    pull
}

/// The head of PR #1 in the fake (`Pull::new`: the number as 40 hex digits).
fn head() -> String {
    format!("{:040x}", 1)
}

/// The Diff of PR #1 open on `a.rs`.
async fn diff_of(pull: Pull) -> Harness {
    let mut app = Harness::start(notes_state(vec![pull])).await;
    app.open_first_detail().await;
    app.open_diff_at("+added").await;
    app
}

/// On the Diff: cursor to `line`, `c`, types `text`, `Ctrl-S`; waits for the notice of a kept comment.
async fn keep_line_comment(app: &mut Harness, line: &str, text: &str) {
    app.cursor_to(line);
    app.press(KeyCode::Char('c'));
    app.wait_for("Ctrl-S keep").await;
    app.type_text(text);
    app.ctrl('s');
    app.wait_for("Line comment saved, not published yet.").await;
}

/// `s`, types `text`, `Ctrl-S`: the confirmation of the Review without Verdict.
async fn submit_review(app: &mut Harness, text: &str) {
    app.press(KeyCode::Char('s'));
    app.wait_for("Review: no verdict").await;
    app.type_text(text);
    app.ctrl('s');
    app.wait_for("Publish this Review on alice/notes #1?").await;
}

#[tokio::test]
async fn two_line_comments_on_two_files_then_s_y_publish_one_review_without_verdict() {
    let mut app = diff_of(pull_by("bob")).await;
    app.cursor_to("+added");
    app.press(KeyCode::Char('c'));
    app.wait_for("alice/notes · #1 · Line comment · a.rs:2")
        .await;
    app.type_text("first remark");
    app.ctrl('s');
    app.wait_for("Line comment saved, not published yet.").await;
    assert!(app.screen().contains("· Diff"), "{}", app.screen());
    app.press(KeyCode::Char('n'));
    app.wait_for("+new line").await;
    keep_line_comment(&mut app, "+new line", "second remark").await;
    app.assert_no_write();

    submit_review(&mut app, "Overall fine").await;
    let screen = app.screen();
    assert!(screen.contains("Verdict: none"), "{screen}");
    assert!(screen.contains("2 line comments in 2 files"), "{screen}");
    assert!(screen.contains("Overall fine"), "{screen}");
    app.assert_no_write();

    app.press(KeyCode::Char('y'));
    app.wait_for("Review published: 2 line comments.").await;
    let posts = app.posts_to(REVIEWS);
    assert_eq!(posts.len(), 1, "one request: {posts:?}");
    let body = posts[0].body.clone().expect("a JSON body");
    assert_eq!(body["event"], "COMMENT");
    assert_eq!(body["body"], "Overall fine");
    assert_eq!(body["commit_id"], head().as_str());
    let comments = body["comments"].as_array().expect("comments[]");
    assert_eq!(comments.len(), 2, "{body}");
    for (comment, (path, line, text)) in comments
        .iter()
        .zip([("a.rs", 2, "first remark"), ("b.rs", 11, "second remark")])
    {
        assert_eq!(comment["path"], path, "{body}");
        assert_eq!(comment["side"], "RIGHT", "{body}");
        assert_eq!(comment["line"], line, "{body}");
        assert_eq!(comment["body"], text, "{body}");
    }
    // Back on the Diff, reloaded: the comments are published now, under their line.
    app.settle().await;
    let screen = app.screen();
    assert!(screen.contains("· Diff"), "{screen}");
    assert!(screen.contains("second remark"), "{screen}");
    // Esc after a publication: the detail reloads and shows the Review with its Line comments.
    app.press(KeyCode::Esc);
    app.wait_for("· 2 line comments").await;
    assert_eq!(app.posts_to(REVIEWS).len(), 1, "never sent again");
}

#[tokio::test]
async fn a_removed_line_is_commented_on_the_left_side() {
    let mut app = diff_of(pull_by("bob")).await;
    app.cursor_to("-removed");
    app.press(KeyCode::Char('c'));
    app.wait_for("Line comment · a.rs:2 (removed line)").await;
    app.type_text("why removed?");
    app.ctrl('s');
    app.wait_for("Line comment saved, not published yet.").await;
    submit_review(&mut app, "A question").await;
    assert!(
        app.screen().contains("1 line comment in 1 file"),
        "{}",
        app.screen()
    );
    app.press(KeyCode::Enter);
    app.wait_for("Review published: 1 line comment.").await;
    let posts = app.posts_to(REVIEWS);
    assert_eq!(posts.len(), 1);
    let body = posts[0].body.clone().expect("a JSON body");
    let comment = &body["comments"][0];
    assert_eq!(comment["path"], "a.rs", "{body}");
    assert_eq!(comment["side"], "LEFT", "{body}");
    assert_eq!(comment["line"], 2, "{body}");
    assert_eq!(comment["body"], "why removed?", "{body}");
}

#[tokio::test]
async fn a_context_line_is_commented_on_the_right_side_with_its_new_number() {
    let mut app = diff_of(pull_by("bob")).await;
    app.cursor_to(" tail");
    app.press(KeyCode::Char('c'));
    app.wait_for("Line comment · a.rs:3").await;
    assert!(!app.screen().contains("removed line"), "{}", app.screen());
}

#[tokio::test]
async fn a_blank_line_comment_is_refused_and_the_screen_stays() {
    let mut app = diff_of(pull_by("bob")).await;
    app.cursor_to("+added");
    app.press(KeyCode::Char('c'));
    app.wait_for("Ctrl-S keep").await;
    for blank in ["", "  \n "] {
        app.paste(blank);
        app.ctrl('s');
        assert_eq!(app.footer(), "Write a text first.");
        assert!(
            app.screen().contains("Line comment · a.rs:2"),
            "{}",
            app.screen()
        );
    }
    // A blank text closes at the first Esc.
    app.press(KeyCode::Esc);
    app.wait_for("· Diff").await;
    // Nothing kept: `s` has nothing to submit.
    app.press(KeyCode::Char('s'));
    assert!(app.screen().contains("· Diff"), "{}", app.screen());
    app.assert_no_write();
}

#[tokio::test]
async fn a_too_long_line_comment_is_refused_with_the_message_of_the_0_1() {
    let mut app = diff_of(pull_by("bob")).await;
    app.cursor_to("+added");
    app.press(KeyCode::Char('c'));
    app.wait_for("Ctrl-S keep").await;
    app.paste(&"x".repeat(65_537));
    app.ctrl('s');
    assert_eq!(
        app.footer(),
        "The text is too long: 65537 characters (GitHub allows 65536)."
    );
    assert!(
        app.screen().contains("Line comment · a.rs:2"),
        "{}",
        app.screen()
    );
    app.assert_no_write();
}

#[tokio::test]
async fn c_on_a_commented_line_starts_from_its_text_and_a_blank_text_removes_it() {
    let mut app = diff_of(pull_by("bob")).await;
    keep_line_comment(&mut app, "+added", "x").await;
    app.press(KeyCode::Char('c'));
    app.wait_for("Ctrl-S keep").await;
    assert!(
        app.screen().contains("│x"),
        "the kept text: {}",
        app.screen()
    );
    app.press(KeyCode::Backspace);
    app.ctrl('s');
    app.wait_for("Line comment removed.").await;
    assert!(app.screen().contains("· Diff"), "{}", app.screen());
    app.press(KeyCode::Char('s'));
    assert!(
        app.screen().contains("· Diff"),
        "s without Line comment: {}",
        app.screen()
    );
    app.assert_no_write();
}

#[tokio::test]
async fn a_double_esc_drops_the_change_and_keeps_the_comment_as_it_was() {
    let mut app = diff_of(pull_by("bob")).await;
    keep_line_comment(&mut app, "+added", "kept text").await;
    app.press(KeyCode::Char('c'));
    app.wait_for("Ctrl-S keep").await;
    app.type_text(" changed");
    app.press(KeyCode::Esc);
    app.press(KeyCode::Esc);
    app.wait_for("· Diff").await;
    submit_review(&mut app, "Done").await;
    app.press(KeyCode::Char('y'));
    app.wait_for("Review published: 1 line comment.").await;
    let body = app.posts_to(REVIEWS)[0].body.clone().expect("a JSON body");
    assert_eq!(body["comments"][0]["body"], "kept text", "{body}");
}

#[tokio::test]
async fn c_on_a_hunk_header_does_nothing() {
    let mut app = diff_of(pull_by("bob")).await;
    app.press(KeyCode::Char('c'));
    let screen = app.screen();
    assert!(screen.contains("· Diff"), "{screen}");
    assert_eq!(app.footer(), "? help · q quit");
}

#[tokio::test]
async fn s_without_line_comment_does_nothing_on_the_detail() {
    let mut app = Harness::start(notes_state(vec![pull_by("bob")])).await;
    app.open_first_detail().await;
    let screen = app.screen();
    assert!(
        screen.contains("c Comment · a Approve · x Request changes · d Diff"),
        "{screen}"
    );
    app.press(KeyCode::Char('s'));
    assert!(
        app.screen().starts_with(" ghu · alice/notes · #1\n"),
        "{}",
        app.screen()
    );
    app.assert_no_write();
}

#[tokio::test]
async fn s_on_the_detail_submits_the_line_comments_written_in_the_diff() {
    let mut app = diff_of(pull_by("bob")).await;
    keep_line_comment(&mut app, "+added", "from the diff").await;
    app.press(KeyCode::Esc);
    app.wait_for("1 unpublished line comment").await;
    let screen = app.screen();
    assert!(
        screen.contains("c Comment · a Approve · x Request changes · s Submit review · d Diff"),
        "{screen}"
    );
    submit_review(&mut app, "From the detail").await;
    app.press(KeyCode::Char('y'));
    app.wait_for("Review published: 1 line comment.").await;
    // Back on the detail, reloaded: the set is empty, the Review is in the conversation.
    app.wait_for("· 1 line comment").await;
    let screen = app.screen();
    assert!(!screen.contains("unpublished line comment"), "{screen}");
    assert!(!screen.contains("s Submit review"), "{screen}");
    let body = app.posts_to(REVIEWS)[0].body.clone().expect("a JSON body");
    assert_eq!(body["event"], "COMMENT");
    assert_eq!(body["comments"][0]["body"], "from the diff", "{body}");
}

#[tokio::test]
async fn a_review_without_verdict_needs_a_text() {
    let mut app = diff_of(pull_by("bob")).await;
    keep_line_comment(&mut app, "+added", "remark").await;
    app.press(KeyCode::Char('s'));
    app.wait_for("Review: no verdict").await;
    app.ctrl('s');
    assert_eq!(app.footer(), "A review without verdict needs a text.");
    assert!(
        app.screen().contains("Review: no verdict"),
        "{}",
        app.screen()
    );
    app.assert_no_write();
}

#[tokio::test]
async fn nothing_is_sent_before_y_and_n_goes_back_to_the_text() {
    let mut app = diff_of(pull_by("bob")).await;
    keep_line_comment(&mut app, "+added", "remark").await;
    submit_review(&mut app, "Text").await;
    for code in [KeyCode::Char('q'), KeyCode::Char('x'), KeyCode::Left] {
        app.press(code);
    }
    app.assert_no_write();
    app.press(KeyCode::Char('n'));
    app.wait_for("Ctrl-S publish").await;
    app.press(KeyCode::Esc);
    app.press(KeyCode::Esc);
    app.wait_for("· Diff").await;
    app.assert_no_write();
}

#[tokio::test]
async fn on_an_own_pr_c_and_s_are_allowed() {
    let mut app = Harness::start(notes_state(vec![pull_by("alice")])).await;
    app.open_first_detail().await;
    app.open_diff_at("+added").await;
    keep_line_comment(&mut app, "+added", "note to self").await;
    app.press(KeyCode::Esc);
    app.wait_for("1 unpublished line comment").await;
    assert!(
        app.screen().contains(
            "c Comment · s Submit review · d Diff · Verdicts are not offered on your own PR."
        ),
        "{}",
        app.screen()
    );
    app.open_diff_at("+added").await;
    submit_review(&mut app, "Notes").await;
    app.press(KeyCode::Char('y'));
    app.wait_for("Review published: 1 line comment.").await;
    let body = app.posts_to(REVIEWS)[0].body.clone().expect("a JSON body");
    assert_eq!(body["event"], "COMMENT");
}

#[tokio::test]
async fn archived_closed_or_merged_since_the_load_c_gives_the_reason_and_s_does_nothing_after_r() {
    type Change = fn(&mut gh_fake::State);
    let changes: [(Change, &str); 3] = [
        (
            |s| s.repos[0].archived = true,
            "This repo is archived: read-only.",
        ),
        (
            |s| s.pulls[0].state = PullState::Closed,
            "This PR is closed: no comment or review.",
        ),
        (
            |s| s.pulls[0].state = PullState::Merged,
            "This PR is merged: no comment or review.",
        ),
    ];
    for (change, reason) in changes {
        let mut app = diff_of(pull_by("bob")).await;
        // Written while the PR was open: `s` would be offered.
        keep_line_comment(&mut app, "+added", "remark").await;
        app.fake.with_state(change);
        // Nothing changes before the reload of the Diff.
        app.press(KeyCode::Char('r'));
        app.settle().await;
        app.cursor_to("+added");
        app.press(KeyCode::Char('c'));
        assert_eq!(app.footer(), reason);
        assert!(app.screen().contains("· Diff"), "{}", app.screen());
        app.press(KeyCode::Char('s'));
        assert!(app.screen().contains("· Diff"), "s: {}", app.screen());
        // The detail, refreshed, offers nothing either.
        app.press(KeyCode::Esc);
        app.wait_for("Description").await;
        app.press(KeyCode::Char('r'));
        app.wait_for(&format!("d Diff · {reason}")).await;
        app.press(KeyCode::Char('s'));
        assert!(
            app.screen().starts_with(" ghu · alice/notes · #1\n"),
            "{}",
            app.screen()
        );
        app.assert_no_write();
    }
}

#[tokio::test]
async fn a_422_with_line_comments_says_so_and_keeps_them_and_the_text() {
    let mut app = diff_of(pull_by("bob")).await;
    keep_line_comment(&mut app, "+added", "remark").await;
    // After the opening of the detail and the Diff (they read other routes; this one is used once).
    app.fake.with_state(|s| {
        s.failures.push(Failure {
            method: Method::Post,
            path: REVIEWS.into(),
            response: FailureResponse::Unprocessable {
                message: "Validation Failed".into(),
            },
            remaining: Some(1),
        });
    });
    submit_review(&mut app, "Overall").await;
    app.press(KeyCode::Char('y'));
    app.wait_for("A commented line may no longer be in the PR")
        .await;
    let screen = app.screen();
    assert!(
        screen.contains("GitHub refused the review (422)."),
        "{screen}"
    );
    assert!(screen.contains("Your line comments are kept"), "{screen}");
    assert_eq!(app.posts_to(REVIEWS).len(), 1, "never sent again by itself");
    app.press(KeyCode::Esc);
    app.wait_for("· Diff").await;
    assert_eq!(
        app.footer(),
        "Text kept: open the review again to get it back."
    );
    // The text comes back with the Review, the Line comment is still there.
    app.press(KeyCode::Char('s'));
    app.wait_for("Review: no verdict").await;
    assert!(app.screen().contains("Overall"), "{}", app.screen());
    app.ctrl('s');
    app.wait_for("1 line comment in 1 file").await;
    app.press(KeyCode::Char('y'));
    app.wait_for("Review published: 1 line comment.").await;
    let posts = app.posts_to(REVIEWS);
    assert_eq!(posts.len(), 2, "one request per y");
    let body = posts[1].body.clone().expect("a JSON body");
    assert_eq!(body["comments"][0]["body"], "remark", "{body}");
}

#[tokio::test]
async fn c_on_another_version_than_the_line_comments_is_refused_with_how_to_get_out() {
    let mut app = diff_of(pull_by("bob")).await;
    keep_line_comment(&mut app, "+added", "on the first version").await;
    app.fake.with_state(|s| {
        let pull = &mut s.pulls[0];
        let files = pull.files.clone();
        pull.push(&format!("{:040x}", 2), files);
    });
    app.press(KeyCode::Char('r'));
    app.settle().await;
    app.cursor_to(" tail");
    app.press(KeyCode::Char('c'));
    // The footer is one row of 100 columns: the start of the notice.
    let footer = app.footer();
    assert!(
        footer.starts_with(
            "The PR changed since you wrote 1 line comment: publish it with s, or go back to the PR list"
        ),
        "{footer}"
    );
    assert!(app.screen().contains("· Diff"), "{}", app.screen());
    app.assert_no_write();
}

#[tokio::test]
async fn the_help_of_a_line_comment_says_ctrl_s_keeps_it() {
    let mut app = diff_of(pull_by("bob")).await;
    app.cursor_to("+added");
    app.press(KeyCode::Char('c'));
    app.wait_for("Ctrl-S keep · Ctrl-E editor · Esc cancel · F1 help")
        .await;
    app.press(KeyCode::F(1));
    let screen = app.screen();
    assert!(screen.contains("Ctrl-S  Keep, publish later"), "{screen}");
    assert!(
        screen.contains("Ctrl-E  Open $VISUAL / $EDITOR"),
        "{screen}"
    );
    // F1 again closes the help; the text field is still there.
    app.press(KeyCode::F(1));
    app.type_text("t");
    app.ctrl('s');
    app.wait_for("Line comment saved, not published yet.").await;
}
