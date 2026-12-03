//! Helpers shared by the Line comment tests (#17 to #22): the two-file PR of `alice/notes`, the keys that keep a
//! Line comment and submit a Review, and the recorded Review request. Not every test file uses all of them.

use gh_fake::{Failure, FailureResponse, Method, Pull, PullFile, RecordedRequest};
use ghu::KeyCode;

use super::Harness;

/// Path of the Reviews of PR #1 of `alice/notes`.
pub const REVIEWS: &str = "/repos/alice/notes/pulls/1/reviews";

/// `a.rs`: context (1/1), removed (left 2), added (right 2), context (3/3).
pub const A_PATCH: &str = "@@ -1,3 +1,3 @@\n context\n-removed\n+added\n tail";
/// `b.rs`: context (10/10), added (right 11), context (11/12).
pub const B_PATCH: &str = "@@ -10,2 +10,3 @@\n keep\n+new line\n end";
/// The new commit of the pushes (short form `2222222`).
pub const NEW_HEAD: &str = "2222222222222222222222222222222222222222";

/// PR #1 of `alice/notes` by `author`, changing `a.rs` and `b.rs`.
pub fn pull_by(author: &str) -> Pull {
    let mut pull = Pull::new("alice", "notes", 1, "Two files", author);
    pull.files = vec![
        PullFile::modified("a.rs", A_PATCH),
        PullFile::modified("b.rs", B_PATCH),
    ];
    pull
}

/// The head of PR #1 in the fake (`Pull::new`: the number as 40 hex digits).
pub fn head() -> String {
    format!("{:040x}", 1)
}

/// The head of a PR whose test sets `head_sha` to this value (short form `1111111`).
pub fn old_head() -> String {
    "1".repeat(40)
}

/// On the Diff: cursor to `line`, `c`, types `text`, `Ctrl-S`; waits for the notice of a kept comment.
pub async fn keep_line_comment(app: &mut Harness, line: &str, text: &str) {
    app.cursor_to(line);
    app.press(KeyCode::Char('c'));
    app.wait_for("Ctrl-S keep").await;
    app.type_text(text);
    app.ctrl('s');
    app.wait_for("Line comment saved, not published yet.").await;
}

/// `s`, types `text`, `Ctrl-S`: the confirmation of the Review without Verdict.
pub async fn submit_review(app: &mut Harness, text: &str) {
    app.press(KeyCode::Char('s'));
    app.wait_for("Review: no verdict").await;
    app.type_text(text);
    app.ctrl('s');
    app.wait_for("Publish this Review on alice/notes #1?").await;
}

/// The only POST the fake received: a Review on PR #1, with a JSON body.
pub fn only_review(app: &Harness) -> RecordedRequest {
    let mut posts: Vec<RecordedRequest> = app
        .fake
        .requests()
        .into_iter()
        .filter(|r| r.method == Method::Post)
        .collect();
    assert_eq!(posts.len(), 1, "{posts:?}");
    let post = posts.remove(0);
    assert_eq!(post.path, REVIEWS);
    assert!(post.body.is_some(), "a JSON body");
    post
}

/// Injects `response` once on the POST of the reviews of PR #1.
pub fn fail_once(app: &Harness, response: FailureResponse) {
    app.fake.with_state(|s| {
        s.failures.push(Failure {
            method: Method::Post,
            path: REVIEWS.into(),
            response,
            remaining: Some(1),
        });
    });
}
