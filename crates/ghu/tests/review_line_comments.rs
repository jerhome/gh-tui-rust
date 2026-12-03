//! Approve and Request changes carry the Unpublished line comments of the PR in the same Review (#20, ADR 0004 § 6-7),
//! through the harness only, against the fake GitHub. The signed-in user is `alice`; the PR is #1 of `alice/notes`,
//! by `bob` unless said otherwise.

mod support;

use gh_fake::{Failure, FailureResponse, Method, Pull, PullFile};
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

/// On the Diff: cursor to `line`, `c`, types `text`, `Ctrl-S`; waits for the notice of a kept comment.
async fn keep_line_comment(app: &mut Harness, line: &str, text: &str) {
    app.cursor_to(line);
    app.press(KeyCode::Char('c'));
    app.wait_for("Ctrl-S keep").await;
    app.type_text(text);
    app.ctrl('s');
    app.wait_for("Line comment saved, not published yet.").await;
}

/// The detail of PR #1 (by `author`) with `count` Line comments written in the Diff (one on `a.rs`, then one on
/// `b.rs`), back on the detail, which says how many are unpublished.
async fn detail_with(author: &str, count: usize) -> Harness {
    let mut app = Harness::start(notes_state(vec![pull_by(author)])).await;
    app.open_first_detail().await;
    app.open_diff_at("+added").await;
    keep_line_comment(&mut app, "+added", "first remark").await;
    if count == 2 {
        app.press(KeyCode::Char('n'));
        app.wait_for("+new line").await;
        keep_line_comment(&mut app, "+new line", "second remark").await;
    }
    app.press(KeyCode::Esc);
    let shown = if count == 1 {
        "1 unpublished line comment".to_owned()
    } else {
        format!("{count} unpublished line comments")
    };
    app.wait_for(&shown).await;
    app.settle().await;
    app
}

/// The one Review request recorded by the fake.
fn only_review(app: &Harness) -> gh_fake::RecordedRequest {
    let mut posts = app.posts_to(REVIEWS);
    assert_eq!(posts.len(), 1, "one request: {posts:?}");
    posts.remove(0)
}

/// Fails the next Review of the fake.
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
async fn a_with_two_line_comments_confirms_the_count_and_sends_one_approve_with_comments() {
    let mut app = detail_with("bob", 2).await;
    app.press(KeyCode::Char('a'));
    app.wait_for("Review: Approve").await;
    app.ctrl('s');
    app.wait_for("Publish this Review on alice/notes #1?").await;
    let screen = app.screen();
    assert!(screen.contains("Verdict: Approve"), "{screen}");
    assert!(screen.contains("2 line comments in 2 files"), "{screen}");
    assert!(screen.contains("(no text)"), "{screen}");
    app.assert_no_write();

    app.press(KeyCode::Char('y'));
    app.wait_for("Review published: Approve, 2 line comments.")
        .await;
    app.settle().await;
    let body = only_review(&app).body.expect("a JSON body");
    assert_eq!(body["event"], "APPROVE", "{body}");
    assert_eq!(body["commit_id"], head().as_str(), "{body}");
    assert!(body.get("body").is_none(), "no text, no body: {body}");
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
    // The set was emptied: the detail no longer counts any unpublished comment.
    let screen = app.screen();
    assert!(!screen.contains("unpublished line comment"), "{screen}");
}

#[tokio::test]
async fn x_with_one_line_comment_needs_a_text_then_sends_one_request_changes_with_the_comment() {
    let mut app = detail_with("bob", 1).await;
    app.press(KeyCode::Char('x'));
    app.wait_for("Review: Request changes").await;
    app.ctrl('s');
    app.wait_for("Request changes needs a text.").await;
    app.type_text("Please fix");
    app.ctrl('s');
    app.wait_for("Publish this Review on alice/notes #1?").await;
    let screen = app.screen();
    assert!(screen.contains("Verdict: Request changes"), "{screen}");
    assert!(screen.contains("1 line comment in 1 file"), "{screen}");
    assert!(screen.contains("Please fix"), "{screen}");
    app.assert_no_write();

    app.press(KeyCode::Enter);
    app.wait_for("Review published: Request changes, 1 line comment.")
        .await;
    app.settle().await;
    let body = only_review(&app).body.expect("a JSON body");
    assert_eq!(body["event"], "REQUEST_CHANGES", "{body}");
    assert_eq!(body["body"], "Please fix", "{body}");
    assert_eq!(body["commit_id"], head().as_str(), "{body}");
    let comments = body["comments"].as_array().expect("comments[]");
    assert_eq!(comments.len(), 1, "{body}");
    assert_eq!(comments[0]["path"], "a.rs", "{body}");
    assert_eq!(comments[0]["body"], "first remark", "{body}");
    let screen = app.screen();
    assert!(!screen.contains("unpublished line comment"), "{screen}");
}

#[tokio::test]
async fn a_text_with_a_line_comment_goes_with_the_approve() {
    let mut app = detail_with("bob", 1).await;
    app.press(KeyCode::Char('a'));
    app.wait_for("Review: Approve").await;
    app.type_text("Nice");
    app.ctrl('s');
    app.wait_for("Publish this Review on alice/notes #1?").await;
    app.press(KeyCode::Char('y'));
    app.wait_for("Review published: Approve, 1 line comment.")
        .await;
    let body = only_review(&app).body.expect("a JSON body");
    assert_eq!(body["body"], "Nice", "{body}");
    assert_eq!(body["comments"].as_array().map(Vec::len), Some(1), "{body}");
}

#[tokio::test]
async fn n_on_the_confirmation_goes_back_and_nothing_is_sent_or_emptied() {
    let mut app = detail_with("bob", 1).await;
    app.press(KeyCode::Char('x'));
    app.wait_for("Review: Request changes").await;
    app.type_text("Text");
    app.ctrl('s');
    app.wait_for("1 line comment in 1 file").await;
    app.press(KeyCode::Char('n'));
    app.wait_for("Ctrl-S publish").await;
    app.press(KeyCode::Esc);
    app.press(KeyCode::Esc);
    app.wait_for("1 unpublished line comment").await;
    app.assert_no_write();
}

#[tokio::test]
async fn without_line_comments_a_and_x_are_the_0_1_ones() {
    for (key, verdict, notice, event) in [
        ('a', "Approve", "Review published: Approve.", "APPROVE"),
        (
            'x',
            "Request changes",
            "Review published: Request changes.",
            "REQUEST_CHANGES",
        ),
    ] {
        let mut app = Harness::start(notes_state(vec![pull_by("bob")])).await;
        app.open_first_detail().await;
        app.press(KeyCode::Char(key));
        app.wait_for(&format!("Review: {verdict}")).await;
        app.type_text("Plain");
        app.ctrl('s');
        app.wait_for("Publish this Review on alice/notes #1?").await;
        let screen = app.screen();
        assert!(!screen.contains("line comment"), "{screen}");
        app.press(KeyCode::Char('y'));
        app.wait_for(notice).await;
        let body = only_review(&app).body.expect("a JSON body");
        assert_eq!(body["event"], event, "{body}");
        assert_eq!(body["body"], "Plain", "{body}");
        assert_eq!(body["commit_id"], head().as_str(), "{body}");
        assert!(
            body.get("comments")
                .is_none_or(|c| c.as_array().is_some_and(Vec::is_empty)),
            "{body}"
        );
    }
}

#[tokio::test]
async fn a_failed_review_keeps_the_line_comments_and_the_next_y_sends_them_again() {
    for (response, message) in [
        (FailureResponse::ServerError, "Cannot publish the review"),
        (
            FailureResponse::Unprocessable {
                message: "Validation Failed".into(),
            },
            "GitHub refused the review (422).",
        ),
    ] {
        let mut app = detail_with("bob", 1).await;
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
        assert_eq!(body["comments"][0]["body"], "first remark", "{body}");
    }
}

#[tokio::test]
async fn on_an_own_pr_a_and_x_offer_no_verdict_even_with_line_comments() {
    let mut app = detail_with("alice", 1).await;
    for key in ['a', 'x'] {
        app.press(KeyCode::Char(key));
        let screen = app.screen();
        assert!(
            screen.starts_with(" ghu · alice/notes · #1\n"),
            "{key}: {screen}"
        );
        assert!(!screen.contains("Verdict:"), "{key}: {screen}");
    }
    app.assert_no_write();
}
