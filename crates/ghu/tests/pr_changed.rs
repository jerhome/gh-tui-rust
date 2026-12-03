//! The PR changes while Line comments are being written (#22, ADR 0004 § 2, § 5-7), through the harness only,
//! against the fake GitHub, whose head is changed between two loads with `Pull::push` / `Pull::force_push`. The
//! signed-in user is `alice`; the PR is #1 of `alice/notes`, by `bob`.

mod support;

use gh_fake::{Pull, PullFile};
use ghu::KeyCode;
use support::{Harness, notes_state};

const REVIEWS: &str = "/repos/alice/notes/pulls/1/reviews";
const A_PATCH: &str = "@@ -1,3 +1,3 @@\n context\n-removed\n+added\n tail";
const B_PATCH: &str = "@@ -10,2 +10,3 @@\n keep\n+new line\n end";
/// The new commit of the pushes (short form `2222222`).
const NEW_HEAD: &str = "2222222222222222222222222222222222222222";

fn files() -> Vec<PullFile> {
    vec![
        PullFile::modified("a.rs", A_PATCH),
        PullFile::modified("b.rs", B_PATCH),
    ]
}

/// The head of PR #1 at the start (short form `1111111`).
fn old_head() -> String {
    "1".repeat(40)
}

/// The Diff of PR #1 open on `a.rs`.
async fn diff_of_pr() -> Harness {
    let mut pull = Pull::new("alice", "notes", 1, "Two files", "bob");
    pull.files = files();
    pull.head_sha = old_head();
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

/// A new commit on the branch (same files), as seen by the next load.
fn push(app: &Harness) {
    app.fake.with_state(|s| s.pulls[0].push(NEW_HEAD, files()));
}

fn force_push(app: &Harness) {
    app.fake
        .with_state(|s| s.pulls[0].force_push(NEW_HEAD, files()));
}

#[tokio::test]
async fn a_push_then_r_on_the_detail_shows_the_banner_and_the_diff_shows_it_too() {
    let mut app = diff_of_pr().await;
    keep_line_comment(&mut app, "+added", "first remark").await;
    app.press(KeyCode::Esc);
    app.wait_for("1 unpublished line comment").await;
    assert!(
        !app.screen().contains("The PR changed"),
        "nothing changed yet: {}",
        app.screen()
    );
    push(&app);
    app.press(KeyCode::Char('r'));
    app.wait_for("The PR changed since you wrote 1 line comment.")
        .await;
    app.open_diff_at("+added").await;
    let screen = app.screen();
    assert!(
        screen.contains("The PR changed since you wrote 1 line comment."),
        "{screen}"
    );
    app.assert_no_write();
}

#[tokio::test]
async fn r_in_the_diff_shows_the_banner_with_the_plural_and_reads_the_old_comments_under_the_header()
 {
    let mut app = diff_of_pr().await;
    keep_line_comment(&mut app, "-removed", "on a removed line").await;
    keep_line_comment(&mut app, "+added", "on an added line").await;
    app.press(KeyCode::Char('n'));
    app.wait_for("+new line").await;
    keep_line_comment(&mut app, "+new line", "in the other file").await;
    app.press(KeyCode::Char('p'));
    app.wait_for("+added").await;
    push(&app);
    app.press(KeyCode::Char('r'));
    app.wait_for("The PR changed since you wrote 3 line comments.")
        .await;
    app.settle().await;
    let screen = app.screen();
    // Read-only rows under the header of a.rs, the left side marked; nothing under the lines themselves.
    assert!(screen.contains("Written on 1111111, line 2:"), "{screen}");
    assert!(
        screen.contains("Written on 1111111, line 2 (removed line):"),
        "{screen}"
    );
    assert!(screen.contains("      on an added line"), "{screen}");
    assert!(screen.contains("      on a removed line"), "{screen}");
    assert!(
        !screen.contains("in the other file"),
        "that is b.rs: {screen}"
    );
    assert!(!screen.contains("Not published yet"), "{screen}");
    // No mark on the lines themselves (the file list keeps its own count mark).
    for text in ["+added", "-removed", " context", " tail"] {
        let row = screen.lines().find(|l| l.contains(text)).expect(text);
        assert!(!row.contains('■'), "no mark on {text:?}: {screen}");
    }
    assert!(
        screen.contains("■2 a.rs"),
        "the list keeps its count: {screen}"
    );
    // The other file has its own.
    app.press(KeyCode::Char('n'));
    app.wait_for("+new line").await;
    let screen = app.screen();
    assert!(screen.contains("Written on 1111111, line 11:"), "{screen}");
    assert!(screen.contains("      in the other file"), "{screen}");
    // Back on the detail, which was not reloaded since the Diff did: the banner is there in the plural too.
    app.press(KeyCode::Esc);
    app.wait_for("3 unpublished line comments").await;
    let screen = app.screen();
    assert!(
        screen.contains("The PR changed since you wrote 3 line comments."),
        "{screen}"
    );
    app.assert_no_write();
}

#[tokio::test]
async fn the_old_comments_are_drawn_clean_in_the_diff() {
    let mut app = diff_of_pr().await;
    app.cursor_to("+added");
    app.press(KeyCode::Char('c'));
    app.wait_for("Ctrl-S keep").await;
    app.paste("evil \u{202e}gnp.exe");
    app.ctrl('s');
    app.wait_for("Line comment saved, not published yet.").await;
    push(&app);
    app.press(KeyCode::Char('r'));
    app.wait_for("The PR changed since you wrote 1 line comment.")
        .await;
    app.settle().await;
    let screen = app.screen();
    assert!(screen.contains("      evil \u{fffd}gnp.exe"), "{screen}");
    assert!(!screen.contains('\u{202e}'), "{screen}");
}

#[tokio::test]
async fn c_is_refused_on_the_new_version_and_a_set_never_mixes_two_commits() {
    let mut app = diff_of_pr().await;
    keep_line_comment(&mut app, "+added", "on the first version").await;
    push(&app);
    app.press(KeyCode::Char('r'));
    app.wait_for("The PR changed since you wrote 1 line comment.")
        .await;
    app.settle().await;
    app.cursor_to(" tail");
    app.press(KeyCode::Char('c'));
    let footer = app.footer();
    assert!(
        footer.starts_with(
            "The PR changed since you wrote 1 line comment: publish it with s, or go back to the PR list"
        ),
        "{footer}"
    );
    assert!(app.screen().contains("· Diff"), "{}", app.screen());
    app.assert_no_write();
    // Publication: one Review, one commit (the old one), one comment.
    submit_review(&mut app, "Before the push").await;
    app.press(KeyCode::Char('y'));
    app.wait_for("Review published: 1 line comment.").await;
    let body = app.posts_to(REVIEWS)[0].body.clone().expect("a JSON body");
    assert_eq!(body["commit_id"], old_head().as_str(), "{body}");
    assert_eq!(body["comments"].as_array().map(Vec::len), Some(1), "{body}");
}

#[tokio::test]
async fn s_after_a_push_publishes_on_the_old_commit_and_the_new_version_can_be_commented_after() {
    let mut app = diff_of_pr().await;
    keep_line_comment(&mut app, "+added", "old remark").await;
    app.press(KeyCode::Esc);
    app.wait_for("1 unpublished line comment").await;
    push(&app);
    app.press(KeyCode::Char('r'));
    app.wait_for("The PR changed since you wrote 1 line comment.")
        .await;
    app.settle().await;
    submit_review(&mut app, "Sent after the push").await;
    let screen = app.screen();
    assert!(screen.contains("1 line comment in 1 file"), "{screen}");
    assert!(
        screen.contains("Written on 1111111; the PR changed since."),
        "{screen}"
    );
    app.assert_no_write();
    app.press(KeyCode::Char('y'));
    app.wait_for("Review published: 1 line comment.").await;
    let posts = app.posts_to(REVIEWS);
    assert_eq!(posts.len(), 1, "{posts:?}");
    let body = posts[0].body.clone().expect("a JSON body");
    assert_eq!(body["commit_id"], old_head().as_str(), "{body}");
    assert_eq!(body["comments"][0]["body"], "old remark", "{body}");
    // The fake accepted it: the old commit is still part of the PR after a normal push.
    let kept = app.fake.with_state(|s| s.pulls[0].reviews.last().cloned());
    assert_eq!(kept.expect("a review").commit_id, old_head());

    // The set is empty: no banner, and the new version takes a Line comment on the new commit.
    app.wait_for("· 1 line comment").await;
    app.settle().await;
    assert!(!app.screen().contains("The PR changed"), "{}", app.screen());
    app.open_diff_at("+added").await;
    keep_line_comment(&mut app, "+added", "new remark").await;
    submit_review(&mut app, "On the new commit").await;
    app.press(KeyCode::Char('y'));
    app.wait_for("Review published: 1 line comment.").await;
    let posts = app.posts_to(REVIEWS);
    assert_eq!(posts.len(), 2, "{posts:?}");
    let body = posts[1].body.clone().expect("a JSON body");
    assert_eq!(body["commit_id"], NEW_HEAD, "{body}");
    assert_eq!(body["comments"][0]["body"], "new remark", "{body}");
}

#[tokio::test]
async fn after_a_force_push_the_fake_refuses_with_422_and_the_comments_and_the_banner_stay() {
    let mut app = diff_of_pr().await;
    keep_line_comment(&mut app, "+added", "lost remark").await;
    force_push(&app);
    app.press(KeyCode::Char('r'));
    app.wait_for("The PR changed since you wrote 1 line comment.")
        .await;
    app.settle().await;
    submit_review(&mut app, "Too late").await;
    app.press(KeyCode::Char('y'));
    app.wait_for("A commented line may no longer be in the PR")
        .await;
    let screen = app.screen();
    assert!(
        screen.contains("GitHub refused the review (422)."),
        "{screen}"
    );
    assert!(screen.contains("Your line comments are kept"), "{screen}");
    let posts = app.posts_to(REVIEWS);
    assert_eq!(posts.len(), 1, "never sent again by itself");
    let body = posts[0].body.clone().expect("a JSON body");
    assert_eq!(body["commit_id"], old_head().as_str(), "{body}");
    assert!(
        app.fake.with_state(|s| s.pulls[0].reviews.is_empty()),
        "the fake recorded nothing"
    );
    // The user decides: the comment is still there, with the banner, and `c` is still refused.
    app.press(KeyCode::Esc);
    app.wait_for("· Diff").await;
    let screen = app.screen();
    assert!(
        screen.contains("The PR changed since you wrote 1 line comment."),
        "{screen}"
    );
    assert!(screen.contains("Written on 1111111, line 2:"), "{screen}");
    assert!(screen.contains("      lost remark"), "{screen}");
    app.cursor_to(" tail");
    app.press(KeyCode::Char('c'));
    assert!(
        app.footer()
            .starts_with("The PR changed since you wrote 1 line comment"),
        "{}",
        app.footer()
    );
    assert_eq!(app.posts_to(REVIEWS).len(), 1);
}
