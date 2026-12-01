# ghu

A terminal client for GitHub: browse repos and their pull requests, and review them.

## Repos

**Repo**:
A GitHub repository the user can browse in ghu, identified by `owner/name`.
_Avoid_: Project, repository (in UI text)

**Repo list**:
The repos shown at startup: those the user owns, collaborates on, or reaches through an organization, plus pinned
repos.
Archived repos are hidden unless a filter shows them; forks are shown and marked.
_Avoid_: Dashboard, favorites

**Pinned repo**:
A repo the user opened by typing `owner/name`, kept in the repo list across sessions until unpinned.
_Avoid_: Favorite, bookmark

**Archived repo**:
A read-only repo; its pull requests can be browsed but not reviewed.

## Pull requests

**Pull request (PR)**:
A proposed change to a repo, with a conversation, commits and a diff.
_Avoid_: Merge request, MR

**Draft PR**:
An open PR its author marked as not ready; listed with open PRs and marked as draft.

**PR state**:
Open, closed or merged. Only an open PR can be reviewed or commented on.

**Own PR**:
A PR whose author is the signed-in user; GitHub forbids giving it a verdict.

**Diff**:
The changes of a PR, file by file, as a unified diff.
_Avoid_: Patch, changeset

## Feedback

**Comment**:
A message added to a PR's conversation, carrying no verdict.
_Avoid_: General comment, note, reply

**Line comment**:
A message attached to one line of one file in a PR's diff: an added, removed or context line of a hunk.
It is published only as part of a review.
_Avoid_: Review comment, inline comment, note

**Unpublished line comment**:
A line comment written in ghu and kept there, for the PR open in ghu, until a review publishes it or the user
discards it; GitHub never sees it before.
All the unpublished line comments of a PR are written on the same version of the PR. Once the PR has changed,
they are published (on that version) or discarded before any line comment is written on the new version.
_Avoid_: Pending line comment, draft comment (confusable with Pending review and Draft PR)

**Outdated line comment**:
A published line comment whose line is no longer in the PR's current diff; ghu hides it and only counts it.

**Review**:
What a user publishes on a PR in one go: an optional body, any number of line comments, and at most one verdict.
Request changes needs a body, and so does a review without verdict (GitHub's documented rule).
_Avoid_: Approval (for the whole act), feedback

**Verdict**:
The decision a review carries: Approve or Request changes.
_Avoid_: Status, vote, decision

**Pending review**:
A review started on the GitHub website and not yet published; ghu ignores it.
_Avoid_: Draft review (confusable with Draft PR)
