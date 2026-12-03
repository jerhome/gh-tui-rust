//! Not losing Unpublished line comments by mistake (#21, ADR 0004 § 6 "Confirmation de sortie (T7)"), through the
//! harness only, against the fake GitHub. The signed-in user is alice; the PR is #1 of alice/notes, by bob.

mod support;

use std::time::Duration;

use gh_fake::{Failure, FailureResponse, FakeGitHub, Method, Pull, PullFile};
use ghu::KeyCode;
use support::{Harness, notes_state};

const REVIEWS: &str = "/repos/alice/notes/pulls/1/reviews";
const ONE: &str = "Discard 1 unpublished line comment? y / n";
const TWO: &str = "Discard 2 unpublished line comments? y / n";

/// `a.rs`: context (1/1), removed (left 2), added (right 2), context (3/3).
const A_PATCH: &str = "@@ -1,3 +1,3 @@\n context\n-removed\n+added\n tail";

fn pull() -> Pull {
    let mut pull = Pull::new("alice", "notes", 1, "One file", "bob");
    pull.files = vec![PullFile::modified("a.rs", A_PATCH)];
    pull
}

/// The Diff of PR #1 open on `a.rs`.
async fn diff() -> Harness {
    let mut app = Harness::start(notes_state(vec![pull()])).await;
    app.open_first_detail().await;
    app.open_diff_at("+added").await;
    app
}

/// On the Diff: cursor to `line`, `c`, types `text`, `Ctrl-S`.
async fn keep(app: &mut Harness, line: &str, text: &str) {
    app.cursor_to(line);
    app.press(KeyCode::Char('c'));
    app.wait_for("Ctrl-S keep").await;
    app.type_text(text);
    app.ctrl('s');
    app.wait_for("Line comment saved, not published yet.").await;
}

/// The detail of PR #1 holding one Unpublished line comment.
async fn detail_with_one() -> Harness {
    let mut app = diff().await;
    keep(&mut app, "+added", "remark").await;
    app.press(KeyCode::Esc);
    app.wait_for("1 unpublished line comment").await;
    app
}

/// The detail holding two Unpublished line comments.
async fn detail_with_two() -> Harness {
    let mut app = diff().await;
    keep(&mut app, "-removed", "first").await;
    keep(&mut app, "+added", "second").await;
    app.press(KeyCode::Esc);
    app.wait_for("2 unpublished line comments").await;
    app
}

fn on_detail(screen: &str) -> bool {
    screen.contains("Description") && screen.contains("unpublished line comment")
}

/// Submits a Review without Verdict from the detail and waits for its confirmation.
async fn submit(app: &mut Harness) {
    app.press(KeyCode::Char('s'));
    app.wait_for("Review: no verdict").await;
    app.type_text("Overall");
    app.ctrl('s');
    app.wait_for("Publish this Review on alice/notes #1?").await;
}

fn fail_once(app: &Harness, response: FailureResponse) {
    app.fake.with_state(|s| {
        s.failures.push(Failure {
            method: Method::Post,
            path: REVIEWS.into(),
            response,
            remaining: Some(1),
        });
    });
}

#[tokio::test]
async fn back_to_the_pr_list_asks_and_n_keeps_everything() {
    let mut app = detail_with_one().await;
    app.press(KeyCode::Esc);
    assert_eq!(app.footer(), ONE);
    assert!(on_detail(&app.screen()), "{}", app.screen());
    app.press(KeyCode::Char('n'));
    assert_ne!(app.footer(), ONE, "{}", app.screen());
    assert!(on_detail(&app.screen()), "{}", app.screen());
    // Nothing was lost: the next Back asks again.
    app.press(KeyCode::Esc);
    assert_eq!(app.footer(), ONE);
}

#[tokio::test]
async fn back_to_the_pr_list_then_y_drops_the_line_comments() {
    let mut app = detail_with_one().await;
    app.press(KeyCode::Esc);
    assert_eq!(app.footer(), ONE);
    app.press(KeyCode::Char('y'));
    app.settle().await;
    let screen = app.screen();
    assert!(screen.contains("Pull requests (open)"), "{screen}");
    // The detail opened again starts without them.
    app.press(KeyCode::Enter);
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
async fn esc_cancels_the_confirmation() {
    let mut app = detail_with_one().await;
    app.press(KeyCode::Esc);
    assert_eq!(app.footer(), ONE);
    app.press(KeyCode::Esc);
    assert_ne!(app.footer(), ONE, "{}", app.screen());
    assert!(on_detail(&app.screen()), "{}", app.screen());
}

#[tokio::test]
async fn q_asks_and_n_stays_then_y_quits() {
    let mut app = detail_with_one().await;
    app.press(KeyCode::Char('q'));
    assert_eq!(app.footer(), ONE);
    assert!(!app.is_finished());
    app.press(KeyCode::Char('n'));
    assert!(!app.is_finished());
    assert!(on_detail(&app.screen()), "{}", app.screen());
    app.press(KeyCode::Char('q'));
    app.press(KeyCode::Char('y'));
    assert!(app.is_finished());
    app.assert_no_write();
}

#[tokio::test]
async fn q_from_the_diff_counts_the_line_comments_of_the_detail_below() {
    let mut app = detail_with_two().await;
    app.press(KeyCode::Char('d'));
    app.wait_for("+added").await;
    app.settle().await;
    app.press(KeyCode::Char('q'));
    assert_eq!(app.footer(), TWO);
    assert!(!app.is_finished());
    app.press(KeyCode::Char('y'));
    assert!(app.is_finished());
}

#[tokio::test]
async fn q_in_the_help_asks_too() {
    let mut app = detail_with_one().await;
    app.press(KeyCode::Char('?'));
    assert!(app.screen().contains("Keys"), "{}", app.screen());
    app.press(KeyCode::Char('q'));
    assert!(!app.is_finished());
    assert_eq!(app.footer(), ONE);
    app.press(KeyCode::Char('y'));
    assert!(app.is_finished());
}

#[tokio::test]
async fn the_plural_counts_the_line_comments() {
    let mut app = detail_with_two().await;
    app.press(KeyCode::Esc);
    assert_eq!(app.footer(), TWO);
}

#[tokio::test]
async fn any_other_key_paste_and_the_help_keys_do_nothing_during_the_question() {
    let mut app = detail_with_one().await;
    app.press(KeyCode::Esc);
    assert_eq!(app.footer(), ONE);
    for key in [
        KeyCode::Char('x'),
        KeyCode::Char('a'),
        KeyCode::Char('d'),
        KeyCode::Char('s'),
        KeyCode::Char('Y'),
        KeyCode::Enter,
        KeyCode::Down,
        KeyCode::F(1),
        KeyCode::Char('?'),
    ] {
        app.press(key);
        assert_eq!(app.footer(), ONE, "{key:?}: {}", app.screen());
        assert!(!app.screen().contains("Keys"), "{key:?}");
        assert!(on_detail(&app.screen()), "{key:?}: {}", app.screen());
    }
    app.paste("y");
    assert_eq!(app.footer(), ONE);
    assert!(!app.is_finished());
    app.assert_no_write();
}

#[tokio::test]
async fn ctrl_c_always_quits_without_asking() {
    let mut app = detail_with_one().await;
    app.ctrl('c');
    assert!(app.is_finished());
}

#[tokio::test]
async fn no_question_without_a_line_comment() {
    let mut app = Harness::start(notes_state(vec![pull()])).await;
    app.open_first_detail().await;
    app.press(KeyCode::Esc);
    app.settle().await;
    assert!(
        app.screen().contains("Pull requests (open)"),
        "{}",
        app.screen()
    );
    assert!(!app.footer().contains("Discard"), "{}", app.footer());
    app.press(KeyCode::Char('q'));
    assert!(app.is_finished());
}

#[tokio::test]
async fn the_diff_back_to_the_detail_does_not_ask() {
    let mut app = diff().await;
    keep(&mut app, "+added", "remark").await;
    app.press(KeyCode::Esc);
    app.wait_for("1 unpublished line comment").await;
    assert!(!app.footer().contains("Discard"), "{}", app.footer());
    assert!(on_detail(&app.screen()), "{}", app.screen());
}

/// After a failed publication, back to the detail: everything is still there (the question proves it).
async fn assert_all_kept(app: &mut Harness) {
    // Esc closes the compose screen (text kept) and goes back to the detail.
    app.press(KeyCode::Esc);
    app.wait_for("Text kept").await;
    app.settle().await;
    assert!(on_detail(&app.screen()), "{}", app.screen());
    app.press(KeyCode::Esc);
    assert_eq!(app.footer(), ONE, "{}", app.screen());
}

#[tokio::test]
async fn a_422_keeps_the_line_comment_and_the_text_with_one_request_per_y() {
    let mut app = detail_with_one().await;
    fail_once(
        &app,
        FailureResponse::Unprocessable {
            message: "Validation Failed".into(),
        },
    );
    submit(&mut app).await;
    app.press(KeyCode::Char('y'));
    app.wait_for("GitHub refused the review (422).").await;
    app.settle().await;
    assert!(
        app.screen().contains("Your line comments are kept"),
        "{}",
        app.screen()
    );
    assert!(app.screen().contains("Overall"), "{}", app.screen());
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(app.posts_to(REVIEWS).len(), 1, "never sent again by itself");
    assert_all_kept(&mut app).await;
    assert_eq!(app.posts_to(REVIEWS).len(), 1);
}

#[tokio::test]
async fn a_500_keeps_the_line_comment_and_the_text_with_one_request_per_y() {
    // The fake has no 502 answer: every 5xx goes through the same rule.
    let mut app = detail_with_one().await;
    fail_once(&app, FailureResponse::ServerError);
    submit(&mut app).await;
    app.press(KeyCode::Char('y'));
    app.wait_for("It may have been published anyway").await;
    app.settle().await;
    assert!(app.screen().contains("Overall"), "{}", app.screen());
    tokio::time::sleep(Duration::from_millis(150)).await;
    assert_eq!(app.posts_to(REVIEWS).len(), 1, "never sent again by itself");
    assert_all_kept(&mut app).await;
    assert_eq!(app.posts_to(REVIEWS).len(), 1);
}

#[tokio::test]
async fn a_lost_network_keeps_the_line_comment_and_the_text() {
    // The client talks to the old address, which nobody listens on any more: the replacement fake never sees the
    // request, so "one request per y" cannot be counted on it (it would read 0 whatever ghu did). The count of the
    // 422 and 500 tests covers that rule; here the proof is that the text and the line comment are kept.
    let mut app = detail_with_one().await;
    submit(&mut app).await;
    let old = {
        let placeholder = FakeGitHub::start(notes_state(Vec::new())).await.unwrap();
        std::mem::replace(&mut app.fake, placeholder)
    };
    drop(old);
    tokio::time::sleep(Duration::from_millis(100)).await;
    app.press(KeyCode::Char('y'));
    app.wait_for("It may have been published anyway").await;
    app.settle().await;
    assert!(app.screen().contains("Overall"), "{}", app.screen());
    assert_all_kept(&mut app).await;
}

#[tokio::test]
async fn a_failed_review_with_a_verdict_comes_back_with_it_and_the_next_y_sends_it_again() {
    for (response, message) in [
        (FailureResponse::ServerError, "Cannot publish the review"),
        (
            FailureResponse::Unprocessable {
                message: "Validation Failed".into(),
            },
            "GitHub refused the review (422).",
        ),
    ] {
        let mut app = detail_with_one().await;
        fail_once(&app, response);
        app.press(KeyCode::Char('x'));
        app.wait_for("Review: Request changes").await;
        app.type_text("Fix it");
        app.ctrl('s');
        app.wait_for("1 line comment in 1 file").await;
        app.press(KeyCode::Char('y'));
        app.wait_for(message).await;
        assert_eq!(app.posts_to(REVIEWS).len(), 1, "never sent again by itself");
        app.press(KeyCode::Esc);
        app.wait_for("1 unpublished line comment").await;
        app.settle().await;
        // The text comes back with the same Verdict; the Line comment is still in the Review.
        app.press(KeyCode::Char('x'));
        app.wait_for("Fix it").await;
        app.ctrl('s');
        app.wait_for("1 line comment in 1 file").await;
        app.press(KeyCode::Char('y'));
        app.wait_for("Review published: Request changes, 1 line comment.")
            .await;
        let posts = app.posts_to(REVIEWS);
        assert_eq!(posts.len(), 2, "one request per y");
        let body = posts[1].body.clone().expect("a JSON body");
        assert_eq!(body["comments"][0]["body"], "remark", "{body}");
    }
}

#[tokio::test]
async fn a_published_review_leaves_nothing_to_discard() {
    let mut app = detail_with_one().await;
    submit(&mut app).await;
    app.press(KeyCode::Char('y'));
    app.wait_for("Review published: 1 line comment.").await;
    app.settle().await;
    assert_eq!(app.posts_to(REVIEWS).len(), 1);
    app.press(KeyCode::Esc);
    app.settle().await;
    assert!(!app.footer().contains("Discard"), "{}", app.footer());
    assert!(
        app.screen().contains("Pull requests (open)"),
        "{}",
        app.screen()
    );
}
