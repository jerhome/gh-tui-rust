//! The HTTP client.

use std::collections::HashSet;
use std::hash::Hash;
use std::sync::Arc;
use std::time::Duration;

use reqwest::StatusCode;
use reqwest::header::{ACCEPT, AUTHORIZATION, HeaderMap, HeaderValue, LINK};
use url::Url;

use crate::link::next_link;
use crate::status::{classify, redact};
use crate::wire::{
    decode_comment, decode_comments, decode_files, decode_line_comments, decode_pull_detail,
    decode_pulls, decode_repo, decode_repos, decode_review, decode_reviews, decode_user,
};
use crate::{
    Affiliation, ApiBase, Comment, CommitSha, Error, FileChange, LineComment, MessageBody,
    NewLineComment, PrNumber, PullDetail, PullFilter, PullRequest, Repo, RepoName, Result, Review,
    ReviewRequest, Side, Token, User,
};

/// Largest body read from one answer: a page of 100 repos is far below it; the limit only bounds memory.
const MAX_BODY_BYTES: usize = 32 * 1024 * 1024;
/// Most pages followed for one list; stops a server that loops through different `next` links.
const MAX_PAGES: usize = 1000;
/// Most bytes read over all the pages of one list (the per-answer limit alone allows 1000 x 32 MiB).
const MAX_TOTAL_BYTES: usize = 128 * 1024 * 1024;

/// GitHub REST v3 client.
///
/// Ownership and threads: owns its base URL and token; `Clone` is cheap (shared connection pool) and the type is
/// `Send + Sync`, so `ghu` clones it into each background task. Methods are `async`, need a running tokio
/// runtime, never block the calling thread, and may run concurrently.
///
/// Every request sends `Authorization: Bearer <token>`, `Accept: application/vnd.github+json`,
/// `X-GitHub-Api-Version: 2022-11-28` and `User-Agent: ghu/<crate version>`. Redirects are not followed;
/// proxies from the environment are ignored for loopback bases (tests). Timeouts: connect 10 s, request 30 s.
/// TLS: rustls with the ring provider and the OS trust store (`rustls-platform-verifier`).
#[derive(Clone, Debug)]
pub struct Client {
    http: reqwest::Client,
    base: ApiBase,
    token: Token,
}

impl Client {
    /// Builds the client. No request is sent.
    ///
    /// Errors: [`crate::Error::ClientSetup`] if TLS or the HTTP stack cannot be initialised.
    pub fn new(base: ApiBase, token: Token) -> Result<Self> {
        use rustls_platform_verifier::BuilderVerifierExt;

        let setup = |message: String| Error::ClientSetup { message };

        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let tls = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .and_then(|builder| builder.with_platform_verifier())
            .map_err(|e| setup(format!("TLS: {e}")))?
            .with_no_client_auth();

        let mut authorization = HeaderValue::from_str(&format!("Bearer {}", token.expose()))
            .map_err(|_| {
                setup(
                    "the token contains characters that cannot be sent in an HTTP header"
                        .to_owned(),
                )
            })?;
        authorization.set_sensitive(true);
        let mut headers = HeaderMap::new();
        headers.insert(AUTHORIZATION, authorization);
        headers.insert(
            ACCEPT,
            HeaderValue::from_static("application/vnd.github+json"),
        );
        headers.insert(
            "x-github-api-version",
            HeaderValue::from_static("2022-11-28"),
        );

        let mut builder = reqwest::Client::builder()
            .tls_backend_preconfigured(tls)
            .user_agent(concat!("ghu/", env!("CARGO_PKG_VERSION")))
            .default_headers(headers)
            .connect_timeout(Duration::from_secs(10))
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none());
        if base.is_loopback() {
            // Tests must reach the local fake server even when the environment sets a proxy.
            builder = builder.no_proxy();
        }
        let http = builder.build().map_err(|e| {
            redact(
                Error::ClientSetup {
                    message: error_chain(&e),
                },
                token.expose(),
            )
        })?;
        Ok(Self { http, base, token })
    }

    /// The base URL this client talks to.
    pub fn base(&self) -> &ApiBase {
        &self.base
    }

    /// `GET /user/repos?affiliation=…&per_page=100`, following every `next` page.
    ///
    /// `affiliations` is sent as a comma-separated list, deduplicated; an empty slice sends all three (GitHub's
    /// own default). Order: as GitHub returns it (by `full_name`), pages concatenated; a repo seen twice (same
    /// name by [`RepoName::same_repo`], for example after pagination drift) is kept once, at its first position
    /// (#3). Archived repos and forks are included; filtering is the caller's job.
    ///
    /// Errors: [`crate::Error::Unauthorized`], [`crate::Error::RateLimited`], [`crate::Error::Forbidden`],
    /// [`crate::Error::Network`], [`crate::Error::UnexpectedResponse`] (also for a `next` link outside the base
    /// origin, or a `next` link equal to the page just read), [`crate::Error::Api`]. The pages together may not exceed 128 MiB (else `UnexpectedResponse`).
    pub async fn user_repos(&self, affiliations: &[Affiliation]) -> Result<Vec<Repo>> {
        let mut url = self.route("/user/repos")?;
        url.query_pairs_mut()
            .append_pair("affiliation", &affiliation_list(affiliations))
            .append_pair("per_page", "100");

        let secret = self.token.expose();
        self.paginate(
            url,
            |body| decode_repos(body, secret),
            |repo| repo.name.repo_key(),
        )
        .await
    }

    /// `GET /repos/{owner}/{repo}`: one repo by name (glossary: Pinned repo; opening `owner/name`, #4).
    ///
    /// The path is built from [`RepoName`]'s parts, whose characters need no escaping. The returned
    /// [`Repo::name`] is GitHub's `full_name` (canonical case), which may differ in case from `name`.
    ///
    /// Errors: [`crate::Error::NotFound`] for a missing repo or one this token cannot see (GitHub answers 404 for
    /// both), [`crate::Error::Unauthorized`], [`crate::Error::RateLimited`], [`crate::Error::Forbidden`],
    /// [`crate::Error::Network`], [`crate::Error::UnexpectedResponse`], [`crate::Error::Api`]. A redirect (3xx, GitHub's
    /// answer for a renamed repo) is not followed and is an [`crate::Error::Api`] with its status.
    pub async fn repo(&self, name: &RepoName) -> Result<Repo> {
        let url = self.route(&format!("/repos/{}/{}", name.owner(), name.name()))?;
        let (_, body) = self.get(url, MAX_BODY_BYTES).await?;
        decode_repo(&body, self.token.expose()).map_err(|e| redact(e, self.token.expose()))
    }

    /// `GET /repos/{owner}/{repo}/pulls?state=open|closed&sort=updated&direction=desc&per_page=100`, following
    /// every `next` page (#5).
    ///
    /// Order: most recently updated first, as GitHub returns it, pages concatenated; a PR seen twice (pagination
    /// drift) is kept once, at its first position. [`PullFilter::Closed`] returns closed and merged PRs together.
    ///
    /// Errors: as [`Client::user_repos`], plus [`crate::Error::NotFound`] when the repo is missing or invisible.
    pub async fn pulls(&self, repo: &RepoName, filter: PullFilter) -> Result<Vec<PullRequest>> {
        let mut url = self.route(&format!("/repos/{}/{}/pulls", repo.owner(), repo.name()))?;
        url.query_pairs_mut()
            .append_pair(
                "state",
                match filter {
                    PullFilter::Open => "open",
                    PullFilter::Closed => "closed",
                },
            )
            .append_pair("sort", "updated")
            .append_pair("direction", "desc")
            .append_pair("per_page", "100");

        let secret = self.token.expose();
        self.paginate(url, |body| decode_pulls(body, secret), |pull| pull.number)
            .await
    }

    /// `GET /user`: the signed-in user, to tell an Own PR (#6).
    ///
    /// Errors: [`crate::Error::Unauthorized`], [`crate::Error::RateLimited`], [`crate::Error::Forbidden`],
    /// [`crate::Error::Network`], [`crate::Error::UnexpectedResponse`], [`crate::Error::Api`].
    pub async fn current_user(&self) -> Result<User> {
        let url = self.route("/user")?;
        let (_, body) = self.get(url, MAX_BODY_BYTES).await?;
        decode_user(&body, self.token.expose()).map_err(|e| redact(e, self.token.expose()))
    }

    /// `GET /repos/{owner}/{repo}/pulls/{number}`: one PR with its detail fields (#6).
    ///
    /// Errors: as [`Client::pulls`]; [`crate::Error::NotFound`] for a missing PR or repo;
    /// [`crate::Error::UnexpectedResponse`] also for an invalid `head.sha`, number 0, a bad timestamp or an
    /// unknown state.
    pub async fn pull(&self, repo: &RepoName, number: PrNumber) -> Result<PullDetail> {
        let url = self.route(&format!(
            "/repos/{}/{}/pulls/{}",
            repo.owner(),
            repo.name(),
            number.get()
        ))?;
        let (_, body) = self.get(url, MAX_BODY_BYTES).await?;
        decode_pull_detail(&body, self.token.expose()).map_err(|e| redact(e, self.token.expose()))
    }

    /// `GET /repos/{owner}/{repo}/pulls/{number}/reviews?per_page=100`, every page, chronological order; `PENDING`
    /// entries are dropped; a page entry seen twice (same `id`) is kept once.
    ///
    /// Errors: as [`Client::pull`]; an unknown `state` is [`crate::Error::UnexpectedResponse`].
    pub async fn reviews(&self, repo: &RepoName, number: PrNumber) -> Result<Vec<Review>> {
        let url = self.list_route(repo, number, "pulls", "reviews")?;
        let secret = self.token.expose();
        self.paginate(url, |body| decode_reviews(body, secret), |review| review.id)
            .await
    }

    /// `GET /repos/{owner}/{repo}/issues/{number}/comments?per_page=100`: the conversation Comments of the PR,
    /// every page, oldest first (deduplicated by `id`).
    ///
    /// Errors: as [`Client::pull`].
    pub async fn comments(&self, repo: &RepoName, number: PrNumber) -> Result<Vec<Comment>> {
        let url = self.list_route(repo, number, "issues", "comments")?;
        let secret = self.token.expose();
        self.paginate(
            url,
            |body| decode_comments(body, secret),
            |comment| comment.id,
        )
        .await
    }

    /// `GET /repos/{owner}/{repo}/pulls/{number}/files?per_page=100`, every page, GitHub's order (deduplicated by
    /// `filename`) (#7).
    ///
    /// Errors: as [`Client::pull`]; an unknown `status` is [`crate::Error::UnexpectedResponse`].
    pub async fn pull_files(&self, repo: &RepoName, number: PrNumber) -> Result<Vec<FileChange>> {
        let url = self.list_route(repo, number, "pulls", "files")?;
        let secret = self.token.expose();
        self.paginate(
            url,
            |body| decode_files(body, secret),
            |file| file.path.clone(),
        )
        .await
    }

    /// `POST /repos/{owner}/{repo}/issues/{number}/comments` with `{"body": body}` (#8). Expects 201 and returns
    /// the created Comment. Never retried.
    ///
    /// Errors: as [`Client::pull`], plus [`crate::Error::Forbidden`] (no rights, archived repo: 403) and
    /// [`crate::Error::Unprocessable`] (422). A [`crate::Error::Network`] error does not tell whether GitHub
    /// created the Comment. Another 2xx status is [`crate::Error::UnexpectedResponse`].
    pub async fn post_comment(
        &self,
        repo: &RepoName,
        number: PrNumber,
        body: &MessageBody,
    ) -> Result<Comment> {
        let url = self.route(&format!(
            "/repos/{}/{}/issues/{}/comments",
            repo.owner(),
            repo.name(),
            number.get()
        ))?;
        let json = serde_json::json!({ "body": body.as_str() });
        let answer = self.post(url, &json, StatusCode::CREATED).await?;
        decode_comment(&answer, self.token.expose()).map_err(|e| redact(e, self.token.expose()))
    }

    /// `GET /repos/{owner}/{repo}/pulls/{number}/comments?per_page=100`: the published Line comments of the PR,
    /// every page, GitHub's order (`id` increasing), deduplicated by `id` (ADR 0004 § 1).
    ///
    /// Lenient decoding (a Line comment never makes the list fail for a field ghu can do without): `side` absent
    /// or null → [`crate::Side::Right`] (the schema's default); `line` absent, null, 0 or above `u32::MAX` →
    /// [`crate::Anchor::Outdated`] (a JSON number that is not an integer is
    /// [`crate::Error::UnexpectedResponse`]); `subject_type` absent or null → `"line"`, any value but `"line"` →
    /// [`crate::Anchor::File`]; `user` null → `ghost`; `body` absent or null → empty string.
    ///
    /// Errors: as [`Client::pull`]; [`crate::Error::UnexpectedResponse`] also for a bad `created_at`, a missing
    /// `id` or `path`, or a `side` string other than `LEFT` / `RIGHT`.
    pub async fn line_comments(
        &self,
        repo: &RepoName,
        number: PrNumber,
    ) -> Result<Vec<LineComment>> {
        let url = self.list_route(repo, number, "pulls", "comments")?;
        let secret = self.token.expose();
        self.paginate(
            url,
            |body| decode_line_comments(body, secret),
            |comment| comment.id,
        )
        .await
    }

    /// `POST /repos/{owner}/{repo}/pulls/{number}/reviews` with
    /// `{"event": "APPROVE" | "REQUEST_CHANGES" | "COMMENT", "body": … (omitted when None), "commit_id": commit,
    /// "comments": [{"path", "side", "line", "body"}, …] (omitted when `comments` is empty)}` (#10; ADR 0004 § 1).
    /// `comments` are sent in the given order; `side` as `"LEFT"` / `"RIGHT"`, never a `position`. `event` is
    /// always sent: no Pending review is ever created. With `comments` empty the body is byte for byte the one of
    /// the 0.1. Expects 200 and a non-`PENDING` state (else [`crate::Error::UnexpectedResponse`]). Never retried.
    ///
    /// `commit`: the commit the user read: the commit of the Line comments when there are some (their lines were
    /// numbered on it), else [`PullDetail::head_sha`].
    ///
    /// Errors: as [`Client::post_comment`]; [`crate::Error::Unprocessable`] for a review GitHub refuses (own PR
    /// with a Verdict, pending review of this user, closed PR, commit not in the PR, a path or a line GitHub
    /// cannot place…).
    pub async fn post_review(
        &self,
        repo: &RepoName,
        number: PrNumber,
        commit: &CommitSha,
        review: &ReviewRequest,
        comments: &[NewLineComment],
    ) -> Result<Review> {
        let url = self.route(&format!(
            "/repos/{}/{}/pulls/{}/reviews",
            repo.owner(),
            repo.name(),
            number.get()
        ))?;
        let mut json = serde_json::Map::new();
        let (event, text) = match review {
            ReviewRequest::Approve { body } => ("APPROVE", body.as_ref()),
            ReviewRequest::RequestChanges { body } => ("REQUEST_CHANGES", Some(body)),
            ReviewRequest::Comment { body } => ("COMMENT", Some(body)),
        };
        json.insert("event".to_owned(), event.into());
        if let Some(text) = text {
            json.insert("body".to_owned(), text.as_str().into());
        }
        json.insert("commit_id".to_owned(), commit.as_str().into());
        if !comments.is_empty() {
            let entries = comments
                .iter()
                .map(|c| {
                    serde_json::json!({
                        "path": c.path,
                        "side": match c.side {
                            Side::Left => "LEFT",
                            Side::Right => "RIGHT",
                        },
                        "line": c.line.get(),
                        "body": c.body.as_str(),
                    })
                })
                .collect();
            json.insert("comments".to_owned(), serde_json::Value::Array(entries));
        }
        let answer = self
            .post(url, &serde_json::Value::Object(json), StatusCode::OK)
            .await?;
        decode_review(&answer, self.token.expose()).map_err(|e| redact(e, self.token.expose()))
    }

    /// Reads a list route page after page, following `next` links, and keeps the first of the items that share a
    /// `key` (pagination drift can show one twice). `decode` turns one page body into items.
    async fn paginate<T, K: Hash + Eq>(
        &self,
        first: Url,
        decode: impl Fn(&[u8]) -> Result<Vec<T>>,
        key: impl Fn(&T) -> K,
    ) -> Result<Vec<T>> {
        let mut url = first;
        let mut items = Vec::new();
        let mut keys = HashSet::new();
        let mut seen = HashSet::new();
        let mut total_bytes = 0usize;
        loop {
            if !seen.insert(url.clone()) || seen.len() > MAX_PAGES {
                return Err(
                    self.unexpected("the pagination does not end (repeated or too many pages)")
                );
            }
            let (headers, body) = self.get(url.clone(), body_limit(total_bytes)).await?;
            total_bytes += body.len();
            let page = decode(&body).map_err(|e| redact(e, self.token.expose()))?;
            items.extend(page.into_iter().filter(|item| keys.insert(key(item))));
            let Some(next) = headers
                .get(LINK)
                .and_then(|v| v.to_str().ok())
                .and_then(next_link)
            else {
                return Ok(items);
            };
            url = self.next_page_url(&url, next)?;
        }
    }

    /// `/repos/{owner}/{repo}/{section}/{number}/{list}?per_page=100`, the first page of a list route.
    fn list_route(
        &self,
        repo: &RepoName,
        number: PrNumber,
        section: &str,
        list: &str,
    ) -> Result<Url> {
        let mut url = self.route(&format!(
            "/repos/{}/{}/{section}/{}/{list}",
            repo.owner(),
            repo.name(),
            number.get()
        ))?;
        url.query_pairs_mut().append_pair("per_page", "100");
        Ok(url)
    }

    /// `{base}{path}`.
    fn route(&self, path: &str) -> Result<Url> {
        Url::parse(&format!("{}{path}", self.base.as_str()))
            .map_err(|_| self.unexpected("cannot build the request URL"))
    }

    /// Resolves a `next` link against the page it came from and refuses any other origin than the base's.
    fn next_page_url(&self, current: &Url, next: &str) -> Result<Url> {
        let target = current
            .join(next)
            .map_err(|_| self.unexpected("a pagination link is not a valid URL"))?;
        let base = self.route("")?;
        if target.origin() != base.origin() {
            return Err(self.unexpected("a pagination link points outside the API origin"));
        }
        Ok(target)
    }

    /// One GET; a non-2xx answer becomes the matching [`Error`].
    async fn get(&self, url: Url, limit: usize) -> Result<(HeaderMap, Vec<u8>)> {
        let response = self
            .http
            .get(url)
            .send()
            .await
            .map_err(|e| self.network(&e))?;
        let (status, headers, body) = self.read(response, limit).await?;
        if status.is_success() {
            Ok((headers, body))
        } else {
            Err(self.classified(status, &headers, &body))
        }
    }

    /// One POST of a JSON body, never retried. Only `expected` is a success: any other 2xx status is an
    /// [`Error::UnexpectedResponse`], a non-2xx one the matching [`Error`]. Returns the answer body.
    async fn post(
        &self,
        url: Url,
        json: &serde_json::Value,
        expected: StatusCode,
    ) -> Result<Vec<u8>> {
        let response = self
            .http
            .post(url)
            .json(json)
            .send()
            .await
            .map_err(|e| self.network(&e))?;
        let (status, headers, body) = self.read(response, MAX_BODY_BYTES).await?;
        if status == expected {
            Ok(body)
        } else if status.is_success() {
            Err(self.unexpected(&format!("expected HTTP {expected}, got {status}")))
        } else {
            Err(self.classified(status, &headers, &body))
        }
    }

    /// Reads a whole answer, at most `limit` bytes.
    async fn read(
        &self,
        mut response: reqwest::Response,
        limit: usize,
    ) -> Result<(StatusCode, HeaderMap, Vec<u8>)> {
        let status = response.status();
        let headers = response.headers().clone();
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|e| self.network(&e))? {
            if body.len().saturating_add(chunk.len()) > limit {
                return Err(self.unexpected("the answer is too large"));
            }
            body.extend_from_slice(&chunk);
        }
        Ok((status, headers, body))
    }

    fn classified(&self, status: StatusCode, headers: &HeaderMap, body: &[u8]) -> Error {
        redact(
            classify(status, headers, body, self.token.expose()),
            self.token.expose(),
        )
    }

    fn unexpected(&self, message: &str) -> Error {
        Error::UnexpectedResponse {
            message: message.to_owned(),
        }
    }

    fn network(&self, error: &reqwest::Error) -> Error {
        redact(
            Error::Network {
                message: error_chain(error),
            },
            self.token.expose(),
        )
    }
}

/// The comma-separated `affiliation` value: deduplicated, in the caller's order; all three when empty.
fn affiliation_list(affiliations: &[Affiliation]) -> String {
    const ALL: [Affiliation; 3] = [
        Affiliation::Owner,
        Affiliation::Collaborator,
        Affiliation::OrganizationMember,
    ];
    let list = if affiliations.is_empty() {
        &ALL[..]
    } else {
        affiliations
    };
    let mut seen = Vec::new();
    for affiliation in list {
        if !seen.contains(affiliation) {
            seen.push(*affiliation);
        }
    }
    let names: Vec<&str> = seen
        .iter()
        .map(|a| match a {
            Affiliation::Owner => "owner",
            Affiliation::Collaborator => "collaborator",
            Affiliation::OrganizationMember => "organization_member",
        })
        .collect();
    names.join(",")
}

/// Per-answer byte limit given the bytes already read for this list: never above [`MAX_BODY_BYTES`], and the
/// total over all pages never above [`MAX_TOTAL_BYTES`].
fn body_limit(total_read: usize) -> usize {
    MAX_BODY_BYTES.min(MAX_TOTAL_BYTES.saturating_sub(total_read))
}

/// A transport error as text, with its causes (reqwest's `Display` may include the request URL; the token is
/// never in it, and callers still pass the result through `redact`).
fn error_chain(error: &reqwest::Error) -> String {
    use std::error::Error as _;

    let mut text = error.to_string();
    let mut source = error.source();
    while let Some(cause) = source {
        text.push_str(": ");
        text.push_str(&cause.to_string());
        source = cause.source();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{MAX_BODY_BYTES, MAX_TOTAL_BYTES, affiliation_list, body_limit};
    use crate::Affiliation::{Collaborator, Owner};

    #[test]
    fn body_limit_caps_each_answer_and_the_total() {
        assert_eq!(body_limit(0), MAX_BODY_BYTES);
        assert_eq!(body_limit(MAX_TOTAL_BYTES - 10), 10);
        assert_eq!(body_limit(MAX_TOTAL_BYTES), 0);
        assert_eq!(body_limit(usize::MAX), 0);
    }

    #[test]
    fn affiliation_list_deduplicates_and_defaults_to_all() {
        assert_eq!(
            affiliation_list(&[]),
            "owner,collaborator,organization_member"
        );
        assert_eq!(affiliation_list(&[Owner]), "owner");
        assert_eq!(
            affiliation_list(&[Collaborator, Owner, Collaborator]),
            "collaborator,owner"
        );
    }
}
