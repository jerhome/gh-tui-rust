---
status: accepted
---

# Line comments, Unpublished line comments et Review élargie (0.2)

Statut : **acceptée** (2026-12-01 18:28). Proposée le 2026-12-01 à 18:04 par `architecte` pour le ticket #15
(T1), sous-issue de la spec #14 ; seconde relecture (`relecteur` opus) OK, 13 constats fermés, trois mineurs
corrigés à l'acceptation (`expect` des champs de `DiffPage`, `text::clean` des textes non publiés, « terminé » de
la vague 0 par clippy et `cfg_attr(not(test), …)`). La vague 0 (§ Lots) peut partir.
**Amendée le 2026-12-01 (18:24)** d'après la première relecture (`relecteur` opus : 0 bloquant, 4 majeurs,
9 mineurs) et les décisions de l'utilisateur du même jour (option A avec affichage en lecture seule des
Unpublished line comments d'une ancienne version ; Q4 : texte obligatoire pour `s`, défaut confirmé). Changent :
fait 3 (champs nullables), § 1 (décodage tolérant), § 2 (faux après un push), § 5 (`clear`, emprunts, `Debug`,
`stale_in_file`), § 6 (actions du Diff recalculées, ancienne version affichée, bandeau, messages qui disent
comment jeter), Conséquences, Lots (T9 avancé, `#[expect(dead_code)]` de la vague 0).

La 0.2 ajoute le **Line comment** : lu sous sa ligne dans le **Diff**, écrit dans `ghu` et gardé comme
**Unpublished line comment**, publié avec les autres en **une seule Review**, avec ou sans **Verdict**
(vocabulaire : `GLOSSARY.md`). Les tickets #16 à #24 (T2 à T10) ajoutent une route de lecture au client et au
faux serveur, élargissent la route de publication des Reviews, donnent un curseur au Diff, une nouvelle sorte de
saisie et un état partagé entre deux écrans. On fige ici ce qui coûterait cher à défaire ou à refaire en
parallèle : les modèles publics de `gh-client` (API entre crates), l'état public de `gh-fake`, les ajouts au socle
`ui.rs`, la propriété des Unpublished line comments, la numérotation des lignes d'un patch, les textes exacts
d'interface et le découpage en lots. Signatures : en blocs de code ci-dessous ; la vague 0 les recopie dans
`crates/` (corps `todo!()` hors plomberie, comme pour l'ADR 0003).

Décisions reprises sans changement : ADR 0001 (crates, faux serveur, harnais unique), ADR 0002 (écrans en pile,
tables de touches), ADR 0003 (règles de publication : Confirm obligatoire, une requête en vol, publication
incertaine, `Debug` sans texte, `text::clean` sur tout texte réseau, `Ctrl-C` quitte toujours).

## Faits GitHub vérifiés

Sources, lues le 2026-12-01 : la doc REST (version d'API `2022-11-28`)
<https://docs.github.com/en/rest/pulls/reviews?apiVersion=2022-11-28#create-a-review-for-a-pull-request>
et <https://docs.github.com/en/rest/pulls/comments?apiVersion=2022-11-28>, et la description OpenAPI dont elle
est tirée, `github/rest-api-description`, fichier `descriptions/api.github.com/api.github.com.json` au commit
`66d1db00bc82dd9b5af7f4d8c5fd56f7c3f56913` (version 1.1.4).

1. **`comments[]` avec `path` / `line` / `side` à la création d'une Review : oui, d'après le schéma.**
   Le corps de `POST /repos/{owner}/{repo}/pulls/{pull_number}/reviews` décrit `comments[]` avec les propriétés
   `path`, `position`, `body`, `line`, `side`, `start_line`, `start_side` ; seules `path` et `body` sont
   `required`. `line` et `side` n'ont **pas de description** sur cette route (seulement des exemples : `28`,
   `"RIGHT"`) ; leur sens est donné par la route sœur « Create a review comment for a pull request » : `line` =
   « The line of the blob in the pull request diff that the comment applies to », `side` = `LEFT` « for
   deletions that appear in red », `RIGHT` « for additions that appear in green or unchanged lines that appear in
   white and are shown for context ». `position` y est « closing down. Use `line` instead » (déprécié le
   2022-11-01). Le texte de la route des Reviews parle encore de `position` (« To comment on a specific line in a
   file, you need to first determine the position of that line in the diff ») : c'est l'ancienne façon. **Choix :
   `ghu` envoie `path`, `side`, `line`, `body`, jamais `position`.** Qu'un vrai GitHub accepte `line` / `side`
   dans `comments[]` d'une Review n'est pas mesurable ici (jamais le vrai GitHub en test) : **à vérifier** à
   l'essai réel (point 1 de « À vérifier »).
2. **`event: COMMENT` : `body` est obligatoire d'après la doc, sans exception pour `comments[]`.** Texte exact
   (propriété `body`) : « **Required** when using `REQUEST_CHANGES` or `COMMENT` for the `event` parameter. »
   Aucune phrase ne dit qu'une Review `COMMENT` faite seulement de Line comments peut s'en passer. Le site, lui,
   crée de telles Reviews (spec #14, user story 6), par un autre chemin. On ne devine pas le comportement réel :
   **défaut appliqué** (§ 7, règle « texte de la Review sans Verdict ») : `ghu` exige un texte pour une Review
   sans Verdict, comme pour Request changes ; il n'écrit jamais de texte à la place de l'utilisateur (règle de la
   0.1). Écart avec la spec (stories 30-31), **Q4**, répondue le 2026-12-01 (`docs/questions-ouvertes.md`) :
   texte obligatoire, défaut confirmé.
3. **Champs de la réponse de `GET /repos/{owner}/{repo}/pulls/{pull_number}/comments`** (schéma
   `pull-request-review-comment`) : « Lists all review comments for a specified pull request. By default, review
   comments are in ascending order by ID. » Paramètres : `sort` (`created` par défaut), `direction`, `since`,
   `per_page`, `page`.
   - `required` : `id`, `pull_request_review_id`, `path`, `commit_id`, `original_commit_id`, `user`, `body`,
     `created_at`, `updated_at`, `diff_hunk` (et des URL) ; `line`, `side`, `original_line`, `in_reply_to_id`,
     `subject_type` ne le sont pas.
   - Champs nullables (liste complète du schéma) : `pull_request_review_id`, `user` (`nullable-simple-user`),
     `start_line`, `original_start_line`, `start_side`, `copilot_code_review_severity` ; `in_reply_to_id` :
     entier, facultatif, non nullable.
   - `line`, `original_line` : entiers, **non marqués nullables** ; `side` : `LEFT` / `RIGHT`, **défaut
     `RIGHT`** ; `original_side` : **absent du schéma** ; `subject_type` : `line` ou `file` (commentaire sur un
     fichier entier).
   - **Outdated** : la doc ne dit nulle part que `line` vaut `null` pour un Line comment devenu obsolète ; seule
     phrase : « Not using the latest commit SHA may render your comment outdated » (description de `commit_id`).
     Non vérifiable ici : **à vérifier** (point 2). Le client lit donc `line` absent, `null`, `0` ou hors `u32` comme
     Outdated, sans supposer lequel GitHub envoie (§ 1).

Les messages exacts des 422 de GitHub pour une ligne hors du diff ne sont pas documentés : le faux écrit les
siens (§ 2), `ghu` ne les lit pas (règle d'`error_message`, ADR 0003).

## Décision

### 1. Client : une route de lecture, la route des Reviews élargie

| Méthode | Route | Réponse (champs lus) | Ticket |
|---|---|---|---|
| `line_comments` (nouvelle) | `GET /repos/{o}/{r}/pulls/{n}/comments?per_page=100`, toutes les pages, dédoublonnage par `id` | tableau, ordre de GitHub (`id` croissant) : `id`, `user` (nullable), `body` (facultatif), `created_at`, `path`, `line` (absent, `null`, `0` ou au-delà de `u32` = Outdated), `side` (absent ou `null` = `RIGHT`), `subject_type` (absent ou `null` = `line` ; autre que `line` = File), `pull_request_review_id` (nullable), `in_reply_to_id` (facultatif) | #16 |
| `post_review` (élargie) | `POST /repos/{o}/{r}/pulls/{n}/reviews`, corps `{"event", "body"?, "commit_id", "comments"?}` | 200, une review (inchangé) | #18, #20 |

`comments` est **omis** quand la liste est vide : une Review de la 0.1 part octet pour octet comme avant (les
tests existants du corps restent verts). Chaque entrée est `{"path", "side", "line", "body"}`, dans l'ordre donné.
`event` est toujours envoyé (jamais de Pending review). Fixture nouvelle : `gh-client/tests/fixtures/
review_comments.json`, copie de l'exemple `pull-request-review-comment-items` de l'OpenAPI (commit ci-dessus).

```rust
// gh-client/src/model.rs (additions and changes). Re-exported by lib.rs: Side, NewLineComment, LineComment,
// Anchor.

/// The side of a diff line (glossary: Line comment). `Left`: a removed line, numbered in the base version;
/// `Right`: an added or context line, numbered in the head version. GitHub's `side`: "LEFT" / "RIGHT".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Side {
    Left,
    Right,
}

/// A Line comment to publish with a Review (an entry of `comments[]`). Built by `new` only (non_exhaustive);
/// fields readable. Debug shows path, side and line, and the body's length only (MessageBody's Debug).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct NewLineComment {
    /// `filename` of the changed file, as GitHub gave it (FileChange::path), unchanged.
    pub path: String,
    pub side: Side,
    /// 1-based line number in that side's version of the file (not a diff `position`).
    pub line: std::num::NonZeroU32,
    /// Same rules as every published text (MessageBody: not blank, at most MAX_BODY_CHARS).
    pub body: MessageBody,
}
impl NewLineComment {
    /// Never fails: every rule is carried by the argument types. The path is not checked here (GitHub answers
    /// 422 for a path or a line outside the PR's diff at the review's commit).
    pub fn new(path: &str, side: Side, line: std::num::NonZeroU32, body: MessageBody) -> Self;
}

/// Where a published Line comment sits in the current diff.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Anchor {
    /// `subject_type` absent or "line", `line` >= 1: on this line of this side. A multi-line comment
    /// (`start_line`) is anchored on its last line.
    Line { side: Side, line: std::num::NonZeroU32 },
    /// `subject_type` absent or "line", `line` absent, null, 0 or above u32::MAX: the line is not in the current
    /// diff (glossary: Outdated line comment). Read leniently: GitHub's schema does not say it.
    Outdated,
    /// `subject_type` "file", or any other value than "line" (a kind ghu does not know): not placed on a line,
    /// counted apart (written on the website; ghu does not write them).
    File,
}

/// A published Line comment (GET /repos/{o}/{r}/pulls/{n}/comments). Built by this crate only.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct LineComment {
    pub id: u64,
    /// `user.login`; `ghost` when `user` is null.
    pub author: String,
    /// Markdown, as sent; empty string when absent.
    pub body: String,
    /// `created_at`.
    pub created_at: Timestamp,
    /// `path`.
    pub path: String,
    pub anchor: Anchor,
    /// `pull_request_review_id`: the Review it was published with; None when null.
    pub review_id: Option<u64>,
    /// `in_reply_to_id`: read, shown like the others (threads: later).
    pub in_reply_to: Option<u64>,
}

/// A Review to publish (Client::post_review). CHANGED: one variant more, and verdict() returns an Option.
/// No variant can be built without what GitHub requires: Request changes and Comment carry a MessageBody.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReviewRequest {
    /// `APPROVE`, optional text (`body` omitted when None).
    Approve { body: Option<MessageBody> },
    /// `REQUEST_CHANGES`, text mandatory.
    RequestChanges { body: MessageBody },
    /// NEW. `COMMENT`: a Review without Verdict; text mandatory (GitHub's documented rule, ADR 0004 fact 2;
    /// question Q4). Line comments are given to post_review.
    Comment { body: MessageBody },
}
impl ReviewRequest {
    /// CHANGED: None for Comment.
    pub fn verdict(&self) -> Option<Verdict>;
}
```

```rust
// gh-client/src/client.rs (additions and changes on Client).

/// GET /repos/{o}/{r}/pulls/{n}/comments?per_page=100, every page, GitHub's order, deduplicated by id.
/// Lenient decoding (a line comment never makes the list fail for a field ghu can do without): `side` absent
/// or null → Right (schema default); `line` absent, null, 0 or above u32::MAX → Anchor::Outdated (a JSON number
/// that is not an integer is UnexpectedResponse); `subject_type` absent or null → "line", any value but "line"
/// → Anchor::File. Errors: as Client::pull; UnexpectedResponse also for a bad created_at, a missing id or path,
/// or a `side` string other than LEFT / RIGHT.
pub async fn line_comments(&self, repo: &RepoName, number: PrNumber) -> Result<Vec<LineComment>>;

/// CHANGED (one argument more). POST .../pulls/{n}/reviews with {"event": "APPROVE" | "REQUEST_CHANGES" |
/// "COMMENT", "body" (omitted when None), "commit_id": commit, "comments": [{"path", "side", "line", "body"}]
/// (omitted when `comments` is empty)}. Expects 200 and a non-PENDING state. Never retried.
/// `commit`: the commit the user read: the commit of the line comments when there are some (they were numbered
/// on it), else PullDetail::head_sha. Errors: as before; Unprocessable also for a path or a line GitHub cannot
/// place, or a commit that is not part of the PR.
pub async fn post_review(
    &self,
    repo: &RepoName,
    number: PrNumber,
    commit: &CommitSha,
    review: &ReviewRequest,
    comments: &[NewLineComment],
) -> Result<Review>;
```

Aucune variante d'`Error` nouvelle : un texte refusé reste `Error::InvalidBody` (par `MessageBody::new`), le reste
est classé comme avant. Pas de borne sur le nombre de Line comments par Review (aucune documentée ; **à
vérifier**).

### 2. Faux serveur : route de lecture, `comments[]`, versions d'une PR

`gh-fake` reste sans dépendance vers le workspace (ADR 0001) ; il numérote lui-même les lignes d'un patch (fonction
privée de `routes.rs`, écrite d'après les règles du § 4 mais indépendante de `ghu` : une erreur d'un côté se voit
dans les tests au lieu d'être recopiée).

```rust
// gh-fake/src/state.rs (additions). Public fields, plain data, as today. Re-exported by lib.rs:
// PullReviewComment, Side, SubjectType, PullHead.

pub struct Pull {
    // ... existing fields ...
    /// Line comments of the PR (JSON of "List review comments on a pull request"), served sorted by id; those of
    /// a Pending review are not served. Pull::new: empty.
    pub line_comments: Vec<PullReviewComment>,
    /// Earlier heads still part of the PR (a normal push keeps them, a force-push does not), oldest first,
    /// each with the files of that version. A Review's commit_id must be head_sha or one of these.
    /// Pull::new: empty.
    pub previous_heads: Vec<PullHead>,
}
impl Pull {
    /// A new commit on the branch: the current (head_sha, files) goes to previous_heads, then head_sha = sha,
    /// files = files. Every line comment with `line: Some` becomes Outdated (`line = None`): the fake does not
    /// map lines across versions (simplification; GitHub keeps a comment whose line did not change). Allowed
    /// under two conditions, both binding: no test asserts that a comment published on the old commit stays
    /// under its line after a push; the 0.2 test guide warns that the real GitHub keeps such a comment on an
    /// unchanged line.
    pub fn push(&mut self, sha: &str, files: Vec<PullFile>);
    /// Same, but the old head is dropped (not kept in previous_heads): a Review on it gets 422.
    pub fn force_push(&mut self, sha: &str, files: Vec<PullFile>);
}

/// One earlier version of a PR.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullHead {
    pub sha: String,
    pub files: Vec<PullFile>,
}

/// A Line comment (JSON of "List review comments on a pull request").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PullReviewComment {
    pub id: u64,
    /// Served as `pull_request_review_id` (null when None).
    pub review_id: Option<u64>,
    /// Served as `in_reply_to_id` when Some (key absent otherwise).
    pub in_reply_to_id: Option<u64>,
    /// None serves "user": null.
    pub author: Option<String>,
    pub body: String,
    pub path: String,
    pub subject_type: SubjectType,
    pub side: Side,
    /// None serves "line": null (Outdated, or a File comment).
    pub line: Option<u32>,
    pub original_line: Option<u32>,
    pub commit_id: String,
    pub original_commit_id: String,
    /// Served as created_at and updated_at.
    pub created_at: String,
}

/// `side`, served "LEFT" / "RIGHT".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side { Left, Right }

/// `subject_type`, served "line" / "file".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubjectType { Line, File }
```

**`GET /repos/{o}/{r}/pulls/{n}/comments`** (nouvelle) : 404 si la PR manque ; sinon `line_comments` triés par
`id`, sans ceux d'une Review `Pending`, pagination commune. JSON servi : `id`, `node_id`, `pull_request_review_id`,
`in_reply_to_id` (si `Some`), `diff_hunk` (`""`), `path`, `position` et `original_position` (`null`), `commit_id`,
`original_commit_id`, `user` (comme les autres routes), `body`, `created_at`, `updated_at`, `html_url`,
`pull_request_url`, `author_association` (`NONE`), `start_line`, `original_start_line`, `start_side` (`null`),
`line`, `original_line`, `side`, `subject_type`.

**`POST …/pulls/{n}/reviews`** : règles de l'ADR 0003 § 2 inchangées et dans le même ordre (PR non ouverte ;
Verdict sur une Own PR ; `REQUEST_CHANGES` ou `COMMENT` sans `body` non blanc ; Pending existante ; `event`
inconnu ; `commit_id` mal formé). Une Review `COMMENT` est donc **permise sur une Own PR** (déjà le cas), et
refusée sans texte (doc, fait 2). Puis, nouvelles, dans cet ordre, toutes en 422 `Unprocessable Entity` avec un
tableau `errors` de chaînes (forme du § 2 de l'ADR 0003) :

1. `commit_id` présent mais ni `head_sha` ni un `sha` de `previous_heads` : `commit_id is not part of the pull
   request` (`commit_id` absent : `head_sha`, comme avant) ;
2. `comments` présent mais pas un tableau d'objets : `comments must be an array of objects` ;
3. pour chaque entrée, dans l'ordre, la première faute gagne : `path` absent ou pas une chaîne, ou `body` absent
   ou blanc : `comments need a path and a body` ; `line` absent ou pas un entier >= 1 : `line is required (the
   fake does not support position)` ; `side` ni absent (= `RIGHT`) ni `LEFT` / `RIGHT` : `side must be LEFT or
   RIGHT` ; `path` absent des fichiers de la version visée (`files` de `head_sha` ou de la `PullHead` du
   `commit_id`), ou fichier sans patch : `Path could not be resolved` ; ligne absente de ce côté du patch (règles
   du § 4 ; une ligne de contexte accepte `LEFT` avec son numéro de gauche et `RIGHT` avec celui de droite) :
   `Line could not be resolved`.

Rien n'est enregistré en cas de refus. Sinon : la `PullReview` est créée comme avant (`id = next_id`), puis un
`PullReviewComment` par entrée, dans l'ordre (`id` suivants, `review_id = Some(id de la Review)`, auteur
`State::user`, `subject_type: Line`, `line = Some(line)` si `commit_id == head_sha`, sinon `None` (Outdated, même
simplification que `push`), `original_line = Some(line)`, `commit_id` et `original_commit_id` = le `commit_id`
reçu, `created_at = now`). Réponse inchangée (la review). L'enregistrement des requêtes ne change pas : un test lit
`requests()` pour vérifier `event`, `body`, `commit_id` et chaque `path` / `side` / `line` / `body`.

**Changer le head entre deux chargements** (T8) : `fake.with_state(|s| s.pull_mut("alice", "notes",
1).unwrap().push(&sha, files))` (ou `force_push`) entre deux touches `r`. Aucun autre mécanisme.

**Données de démo** (`State::demo`, PR #1 de `alice/notes` ; ni PR ni Review ajoutée : les tests qui comptent les
Reviews de la démo restent verts, `gh-client/tests/fake_roundtrip.rs:210`) :

| id | Review | auteur | fichier | côté, ligne | texte |
|---|---|---|---|---|---|
| 301 | 101 (carol, Approved, sans texte) | carol | `README.md` | RIGHT 2 (ligne ajoutée) | `Better.` |
| 302 | 101 | carol | `docs/guide.md` | RIGHT 1 | `Maybe a shorter title?` |
| 303 | 102 (dave, ChangesRequested) | dave | `README.md` | LEFT 2 (ligne supprimée) | `The typo was here.` |
| 304 | 102 | dave | `README.md` | RIGHT 2, `in_reply_to_id` 301 | `Agreed.` |
| 305 | 103 (erin, Commented) | erin | `docs/guide.md` | Outdated (`line: None`, `original_line: 2`) | `Is this still needed?` |

`commit_id` et `original_commit_id` = `head_sha` de la PR ; `created_at` = `submitted_at` de leur Review. Effet sur
la démo de la 0.1 : la Review de carol (sans texte) aura 2 Line comments, donc apparaîtra dans la conversation
après T9 (`Conversation (4)` devient `(5)`, test repris par T9).

### 3. Socle `ghu/src/ui.rs` : ajouts (vague 0)

```rust
pub(crate) enum Outcome {
    // ... existing ...
    /// NEW (T2). The Diff's load: pull, pull_files, pull again (diff::DiffPage). Replaces Files, removed by T2.
    DiffPage(gh_client::Result<diff::DiffPage>),
    /// NEW (T2). Client::line_comments, for the Diff (its own request: a failure leaves the patch readable).
    LineComments(gh_client::Result<Vec<gh_client::LineComment>>),
}

pub(crate) trait View {
    // ... existing ...
    /// NEW. Unpublished line comments this screen owns and would drop when closed. Only the PR detail owns
    /// them (the Diff and the compose screen borrow the same set and answer 0, so the sum over the stack counts
    /// each once). Used by App to confirm before `q` or a Back that would close the owner (§ 6, T7).
    /// Default: 0.
    fn unpublished(&self) -> usize { 0 }
}
```

`compose::Kind` change de forme : `Review(Verdict)` devient `Review(Option<Verdict>)` (`None` : Review sans
Verdict), et gagne `LineComment` ; la vague 0 met à jour mécaniquement les appelants (`compose.rs`, `pr_detail.rs`,
test de `ui.rs:762`). `Signal` ne change pas. `ui.rs` reste gelé après la vague 0, avec deux exceptions
nommées : T2 y retire `Outcome::Files` (devenu inutilisé), T7 y écrit la confirmation de sortie (§ 6).

### 4. Numérotation des lignes d'un patch (fonction pure, T2)

```rust
// ghu/src/ui/patch.rs (new, T2)

/// What one line of a patch is (one entry per `str::lines()` item of FileChange::patch).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PatchLine {
    /// A valid `@@ -a[,b] +c[,d] @@…` header.
    Hunk,
    /// `+…`: line `right` of the head version.
    Added { right: NonZeroU32 },
    /// `-…`: line `left` of the base version.
    Removed { left: NonZeroU32 },
    /// ` …` (or an empty line inside a hunk): both numbers.
    Context { left: NonZeroU32, right: NonZeroU32 },
    /// `\ No newline at end of file`, any line before the first valid header, after a broken header, or whose
    /// number would be 0 or overflow: not commentable.
    Other,
}

impl PatchLine {
    /// Where ghu writes a Line comment on this line: Removed → (Left, left); Added → (Right, right);
    /// Context → (Right, right) (GitHub's doc: RIGHT for context lines). None for Hunk and Other.
    pub(crate) fn anchor(self) -> Option<(gh_client::Side, NonZeroU32)>;
    /// Whether a published comment anchored on (side, line) belongs under this line: Removed: Left and left;
    /// Added: Right and right; Context: (Left, left) or (Right, right) (the website comments either side).
    pub(crate) fn holds(self, side: gh_client::Side, line: NonZeroU32) -> bool;
}

/// One PatchLine per line of `patch` (split with str::lines(), as the Diff draws it), same length. Counters
/// start at `a` (left) and `c` (right) of each valid header, `b` / `d` default to 1 and are not checked. A broken
/// header (starts with `@@` but does not parse) makes it and every line up to the next valid header Other.
/// Pure, never panics, O(n).
pub(crate) fn number_lines(patch: &str) -> Vec<PatchLine>;
```

Tests unitaires (T2) : plusieurs hunks, fichier ajouté (`@@ -0,0 +1,2 @@`), supprimé (`@@ -1,2 +0,0 @@`), `\ No
newline…`, en-tête abîmé puis en-tête valide, ligne avant tout en-tête, numéro à `u32::MAX` puis `+` (Other),
CRLF ; aucune panique sur une entrée quelconque (boucle sur des chaînes tirées du patch de démo coupées partout).

### 5. Unpublished line comments : propriété et partage (T4)

**Décision.** Les Unpublished line comments d'une PR forment **un ensemble**, `UnpublishedSet`, créé par
`PrDetailScreen::new` et **possédé par l'écran de détail** : il vit tant que ce détail est dans la pile (spec #14).
Le Diff ouvert par `d` et les écrans de saisie ouverts depuis le détail ou le Diff en reçoivent un **clone de la
poignée** (`Rc<RefCell<…>>`, même ensemble) ; ils sont toujours au-dessus du détail dans la pile, donc fermés
avant lui : quand le détail est retiré, l'ensemble disparaît (jamais sur disque). L'interface tourne sur un seul
fil et `View` n'est ni `Send` ni `Sync` : `Rc` suffit. **Règle des emprunts** : chaque méthode publique
emprunte une seule fois (`borrow` ou `borrow_mut`), puis délègue à une méthode de `Inner` (type privé, sans
`RefCell`) ; aucune méthode ne rend une référence dans l'ensemble, n'appelle une autre méthode publique de
l'ensemble ni du code extérieur pendant l'emprunt. Un `BorrowMutError` est alors impossible par construction ;
`Debug` utilise `try_borrow` (`UnpublishedSet { <borrowed> }` s'il échouait) et ne panique jamais.

**Une seule version par ensemble.** Tous les Unpublished line comments d'un ensemble ont été écrits sur **le
même commit** (`commit()`), fixé par le premier et oublié quand l'ensemble se vide. Un ensemble mêlant deux
commits ne se construit pas (`put` refuse) : c'est la réponse à la question de la spec (Line comments écrits sur
des commits différents), voir « Décision : la PR a changé » plus bas.

```rust
// ghu/src/ui/unpublished.rs (new; signatures in wave 0, bodies by T4 except banner and the changed line of
// confirm_lines, T8)

/// Where an Unpublished line comment is: one line of one side of one file. At most one comment per key.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct LineKey {
    pub(crate) path: String,
    pub(crate) side: gh_client::Side,
    pub(crate) line: NonZeroU32,
}

/// The Unpublished line comments of the PR open in ghu (glossary). Clone = the same set (a handle).
/// Debug (by try_borrow, never panics): len, files, short commit; never a text.
#[derive(Clone)]
pub(crate) struct UnpublishedSet(/* Rc<RefCell<Inner>> */);

/// `put` or `check_writable` refused: the set was written on another commit than `head`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Stale {
    /// Comments in the set.
    pub(crate) count: usize,
}

impl UnpublishedSet {
    pub(crate) fn new() -> Self;
    pub(crate) fn len(&self) -> usize;
    pub(crate) fn is_empty(&self) -> bool;
    /// Distinct paths.
    pub(crate) fn files(&self) -> usize;
    /// Comments on `path` (any side).
    pub(crate) fn count_in(&self, path: &str) -> usize;
    /// The commit they were written on; None when empty.
    pub(crate) fn commit(&self) -> Option<gh_client::CommitSha>;
    /// Ok when empty or written on `head`; else Err(Stale).
    pub(crate) fn check_writable(&self, head: &gh_client::CommitSha) -> Result<(), Stale>;
    /// The text at `key`, if any (cloned).
    pub(crate) fn text(&self, key: &LineKey) -> Option<String>;
    /// Adds or replaces the comment at `key`, written on `head`. Err(Stale) (nothing changed) when not writable.
    pub(crate) fn put(
        &self,
        key: LineKey,
        text: gh_client::MessageBody,
        head: &gh_client::CommitSha,
    ) -> Result<(), Stale>;
    /// Removes the comment at `key`; true if there was one. Empty afterwards: the commit is forgotten.
    pub(crate) fn remove(&self, key: &LineKey) -> bool;
    /// After a published Review: removes every line comment (the commit is forgotten). The kept draft is left
    /// as it is: it may be the text of a Comment, which the Review did not publish.
    pub(crate) fn clear(&self);
    /// The comments of `path` to draw under their lines: empty unless `head` is Some and equals commit()
    /// (comments of another version are not placed on this one; the banner counts them). Sorted by side, line.
    pub(crate) fn in_file(
        &self,
        path: &str,
        head: Option<&gh_client::CommitSha>,
    ) -> Vec<(gh_client::Side, NonZeroU32, String)>;
    /// T8. The comments of `path` written on another version than `head` (commit() != head, or head None while
    /// the set is not empty), read-only rows for the Diff under the file header: per comment, `Written on
    /// <short>, line <n>:` or `Written on <short>, line <n> (removed line):` (yellow, dim), then its text lines
    /// preceded by 6 spaces, each line through text::clean (the text field drops only is_control characters:
    /// bidi marks such as U+202E pass by paste and by the editor; same rule as compose.rs:401). Sorted by side,
    /// line. T4 writes it returning an empty Vec; T4 writes the call site.
    pub(crate) fn stale_in_file(
        &self,
        path: &str,
        head: Option<&gh_client::CommitSha>,
    ) -> Vec<ratatui::text::Line<'static>>;
    /// What post_review sends, sorted by path, side, line.
    pub(crate) fn to_publish(&self) -> Vec<gh_client::NewLineComment>;
    /// The head of the latest load of the detail or the Diff (whichever answered last).
    pub(crate) fn seen_head(&self, head: &gh_client::CommitSha);
    /// Some(len) when not empty and the latest seen head differs from commit(): the PR changed since.
    pub(crate) fn changed(&self) -> Option<usize>;
    /// Incremented by every change (put, remove, clear, seen_head): screens that cache rows compare it.
    pub(crate) fn version(&self) -> u64;
    /// The text of a compose screen closed after a failed publication (Signal::Kept), for this PR; the latest
    /// wins. Replaces the `draft` field of PrDetailScreen (ADR 0003 § 4): a review sent from the Diff keeps its
    /// text the same way.
    pub(crate) fn keep_draft(&self, draft: super::Draft);
    /// The kept text for `kind`, moved out; None when the draft is of another kind (kept then) or absent.
    pub(crate) fn take_draft(&self, kind: super::compose::Kind) -> Option<String>;
    /// Lines under the actions line of the detail: `<n> unpublished line comments` (yellow, T4) then the banner
    /// (T8). Empty when the set is empty.
    pub(crate) fn detail_lines(&self) -> Vec<ratatui::text::Line<'static>>;
    /// The banner (T8), also the last line of detail_lines: Some when changed(), exactly `The PR changed since
    /// you wrote <n> line comments.` (`… you wrote 1 line comment.`), yellow and bold. T4 writes it returning
    /// None.
    pub(crate) fn banner(&self) -> Option<ratatui::text::Line<'static>>;
    /// Lines of a Review's confirmation when the set is not empty: `<n> line comments in <f> files` (T4), then
    /// `Written on <short>; the PR changed since.` when changed() (T8). Empty when the set is empty.
    pub(crate) fn confirm_lines(&self) -> Vec<String>;
}
```

`detail_lines`, `banner`, `stale_in_file` et `confirm_lines` vivent ici et non dans les écrans pour que T8 n'ait qu'un
fichier à toucher (§ Lots) ; les écrans (T4) appellent déjà ces quatre fonctions.

**Décision : la PR a changé (Line comments sur des commits différents).** Une Review n'a qu'un `commit_id`.
Options comparées :

- **A. Ensemble à un seul commit, écriture refusée sur une autre version (retenue).** Après un rechargement qui montre
  un nouveau head, les Unpublished line comments restent sur leur commit, le bandeau le dit, et `c` est refusé tant
  qu'ils ne sont pas publiés (`s`, `a`, `x` : ils partent avec leur commit, GitHub tranche) ou jetés (retour à la liste
  des PRs, confirmation). Un état mélangé ne se construit pas ; aucun message à la publication. **Relecture (décision de
  l'utilisateur, 2026-12-01)** : tant que la version diffère, le Diff montre ces Unpublished line comments en lecture
  seule sous l'en-tête de leur fichier (`stale_in_file`, § 5 et § 6), pour que l'utilisateur relise ce qu'il publierait
  ou jetterait. Après un push normal, l'ancien commit fait toujours partie de la PR : la publication passe, puis
  l'utilisateur commente la nouvelle version. Après un force-push, GitHub refuse (422) : on jette et on réécrit.
- **B. Mélange permis, publication refusée avec la liste à réécrire ou supprimer (recommandation de la spec).**
  Le message doit nommer des Line comments que le Diff ne sait plus placer (leurs numéros de ligne sont ceux
  d'une autre version) : pour les réécrire ou les supprimer un par un, il faut un écran ou une liste de plus,
  hors spec. Plus de code (un refus de plus, un message long, un état mélangé à dessiner) pour un cas rare.
- **C. Une Review par commit** : plusieurs requêtes et notifications, contraire à la story 35.
- **D. Tout envoyer avec le dernier commit** : déplace des Line comments sans que l'utilisateur le décide,
  contraire à la story 46 et au hors-périmètre de la spec.

A est la plus simple, ne perd ni ne déplace rien, et rend B inutile ; elle diffère de la recommandation de la spec
(écart signalé dans le rapport). Ce qui ferait revenir à B : un besoin de garder des remarques sur deux versions à
la fois (alors il faudra un moyen d'afficher et d'éditer des Line comments hors du Diff courant).

### 6. Écrans (textes exacts entre guillemets ; les tests au harnais les cherchent)

Pluriels : `1 line comment`, `<n> line comments` ; `1 file`, `<n> files` (choix réversible, la spec ne donne que
le pluriel). `<path>` : `text::clean` du chemin. Toute ligne d'aide : libellé de 8 caractères au plus, texte de 25
au plus, aucune touche réservée (règles de `keys.rs`).

#### Diff (T2, T3, T4, T5)

```rust
// ghu/src/ui/diff.rs (changes)

/// The Diff's load (T2): Client::pull, then pull_files, then pull again. `head` is the common head.sha of
/// both pulls, or None when it moved during the load (then `c` is refused: "The PR changed while loading…").
/// `pull` is the second answer: the Diff computes its actions from it (state, archived) at each load.
#[derive(Debug)]
pub(crate) struct DiffPage {
    pub(crate) head: Option<gh_client::CommitSha>,
    pub(crate) pull: gh_client::PullDetail,
    pub(crate) files: Vec<gh_client::FileChange>,
}

impl DiffScreen {
    /// CHANGED (T4): opened by `d` on the detail with what the detail knows: `viewer` (PrPage::viewer; None
    /// while the detail is not loaded) and its UnpublishedSet. Starts the two loads (DiffPage, LineComments).
    /// Actions = pr_detail::actions(&page.pull, viewer), recomputed at each DiffPage (a PR closed or a repo
    /// archived since the detail's load is seen after `r` in the Diff); `c` and `s` do nothing while there is
    /// no DiffPage or no viewer.
    pub(crate) fn new(
        repo: gh_client::RepoName,
        number: gh_client::PrNumber,
        viewer: Option<gh_client::User>,
        unpublished: UnpublishedSet,
        shared: &mut Shared,
    ) -> Self;
}
```

- **Chargement (T2)** : à l'ouverture et sur `r`, deux requêtes, chacune son `RequestId` (seule la dernière de
  chaque sorte compte) : `Outcome::DiffPage` et `Outcome::LineComments`. Erreur de `DiffPage` : message de la
  0.1 (`Cannot load the changed files: <raison>`). Erreur des Line comments : sous l'en-tête du fichier, en rouge,
  `Cannot load the line comments: <raison>` (`error_message("load the line comments", …)`), le patch reste
  lisible. Un `DiffPage` reçu avec un head appelle `UnpublishedSet::seen_head` (T4).
- **Rangées** (T2, T5) : le panneau de droite est une suite de rangées : bandeau (T8, si `banner()`), en-tête du
  fichier (0.1), une rangée d'information si des Line comments du fichier ne sont pas placés (voir plus bas),
  les rangées de `stale_in_file(path, head)` (T8 : Unpublished line comments d'une ancienne version, en lecture
  seule, jamais sous une ligne ni sous le curseur ; appel écrit par T4), puis
  chaque ligne du patch suivie de ses Line comments publiés (ordre des `id`) puis de son Unpublished line comment.
  Le défilement vertical compte en rangées.
  - Ligne du patch : marge de 2 colonnes, `•` en colonne 1 si un Line comment publié est sous la ligne, `■` en
    colonne 2 si un Unpublished line comment y est, espaces sinon ; puis le texte du patch (couleurs de la 0.1),
    seul à défiler en horizontal.
  - Line comment publié : 4 espaces puis `@<auteur> · <AAAA-MM-JJ>` (gras atténué), puis chaque ligne du texte
    (découpée comme `str::lines()`, `text::clean`, sans Markdown) précédée de 6 espaces ; rangée coupée à la
    largeur avec `…`.
  - Unpublished line comment (T5) : 4 espaces puis `Not published yet` (jaune), puis ses lignes précédées de
    6 espaces (jaune), chacune passée par `text::clean` au rendu (la zone de texte ne retire que les caractères
    `is_control` : une marque bidi comme U+202E passe au collage et par l'éditeur ; même règle que la
    confirmation, `compose.rs:401`). Test de T5 (et de T8 pour `stale_in_file`) : un texte collé avec
    `\u{202e}` s'affiche avec `�`.
  - Placement : un Line comment publié `Anchor::Line { side, line }` va sous la première ligne dont
    `PatchLine::holds(side, line)` ; s'il n'y en a pas, ou si `Anchor::Outdated`, il n'est pas affiché et compte
    comme Outdated ; `Anchor::File` n'est pas affiché et compte à part. Rangée d'information (une seule, si l'un
    des deux nombres est non nul) : `<k> outdated line comments not shown.` puis, séparé par une espace,
    `<f> comments on the whole file not shown.` (`1 outdated line comment not shown.`, `1 comment on the whole
    file not shown.`).
- **Curseur (T3)** : un index de ligne du patch (jamais une rangée de commentaire), surligné (`REVERSED` sur toute
  la rangée). `Up/k`, `Down/j` : ±1 ligne ; `PgUp`, `PgDn` : ± (rangées visibles − 1) lignes ; bornés au patch.
  La vue bouge le moins possible pour garder la rangée du curseur visible. `n` / `p` : curseur et vues remis en
  haut. `Left/h`, `Right/l` : défilement horizontal inchangé. Fichier sans patch : pas de curseur. Libellés d'aide :
  `Up/k` `Previous line`, `Down/j` `Next line`, `PgUp` `Page up`, `PgDn` `Page down`.
- **Liste des fichiers (T5)** : `■<n>` et une espace insérés avant le chemin d'un fichier qui a `n >= 1`
  Unpublished line comments (`count_in`), par exemple `> M +1 -1 ■2 README.md`.
- **`c` Comment this line (T4)**, dans cet ordre : pas de `DiffPage` ou pas de `viewer` → rien ;
  `Actions::None(raison)` → notice du motif de la 0.1 (`This repo is archived: read-only.`,
  `This PR is closed: no comment or review.`, `This PR is merged: no comment or review.`) ; fichier sans patch, liste
  vide, chargement en cours ou ligne dont `anchor()` est `None` → rien (`Flow::Handled`) ; `DiffPage.head` `None` →
  notice `The PR changed while loading: press r.` ; `check_writable(head)` refusé → notice
  `The PR changed since you wrote <n> line comments: publish them with s, or go back to the PR list to discard them.`
  (`1 line comment: publish it with s, or go back to the PR list to discard it.`) ; sinon ouvre la saisie d'un Line
  comment sur la clé de la ligne, avec le texte existant s'il y en a un (story 18). Une Own PR peut recevoir des Line
  comments (`Actions::CommentOnly`).
- **`s` Submit review (T4)** : comme sur le détail (ci-dessous), cible = commit de l'ensemble.
- **Signaux (T4)** : `Signal::Published` (Review publiée depuis le Diff) → recharge les deux requêtes et retient
  qu'une publication a eu lieu ; alors `Esc` dans le Diff ferme l'écran par `Shared::pop(Some(Signal::Published))`
  (le détail se recharge, story 36) au lieu du retour simple. `Signal::Kept(draft)` → `keep_draft`.
- `View::unpublished` : 0 (le détail possède l'ensemble).

#### Saisie (T4, T6)

```rust
// ghu/src/ui/compose.rs (changes)

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Comment,
    /// CHANGED: None = a Review without Verdict (`s`, event COMMENT).
    Review(Option<gh_client::Verdict>),
    /// NEW: an Unpublished line comment (its key is given to ComposeScreen::line_comment).
    LineComment,
}

impl ComposeScreen {
    /// CHANGED (T4): `unpublished` is the PR's set; a Review takes its comments and commit from it (commit():
    /// else target.head) and clears it after success. Kind::LineComment is refused here (debug_assert; use
    /// line_comment).
    pub(crate) fn new(
        target: Target,
        kind: Kind,
        draft: Option<String>,
        unpublished: UnpublishedSet,
    ) -> Self;
    /// NEW (T4): writes the Unpublished line comment at `key`, written on `target.head` (the Diff's head),
    /// starting from its current text if any. Never publishes.
    pub(crate) fn line_comment(target: Target, key: LineKey, unpublished: UnpublishedSet) -> Self;
}
```

**Line comment (T4).** Titre : `<owner/name> · #<n> · Line comment · <path>:<line>` (ligne de droite), ou
`… · <path>:<line> (removed line)` (côté gauche). Une seule phase, Writing : ligne d'indication `Ctrl-S keep ·
Ctrl-E editor · Esc cancel · F1 help` ; aide de `Ctrl-S` : `Keep, publish later`. Toute touche est du texte sauf
`Ctrl-C`, `F1`, `Ctrl-E`, `Ctrl-S` et `Esc` (comme la 0.1). `Ctrl-S` :

- texte blanc, aucun commentaire à cette clé → notice `Write a text first.`, on reste ;
- texte blanc, un commentaire existait → `remove`, écran fermé (`Shared::pop(None)`), notice `Line comment
  removed.` (story 19) ;
- trop long → notice de la 0.1 `The text is too long: <n> characters (GitHub allows 65536).` ;
- sinon `put` : `Ok` → écran fermé, notice `Line comment saved, not published yet.` ; `Err(Stale)` (impossible
  quand le Diff a vérifié avant, gardé par sûreté) → notice du refus de `c`, on reste.

`Esc` : règles de Writing de la 0.1 (blanc → ferme ; sinon double `Esc`, qui jette la **modification** : un
commentaire existant reste tel qu'il était). Jamais de `Signal::Kept` (rien n'est publié). Aucune requête.

**Review sans Verdict (T4).** Ouverte par `s`. Titre `… · Review: no verdict`. Writing comme la 0.1 ; `Ctrl-S`
sur un texte blanc → notice `A review without verdict needs a text.` (Q4, décision de l'utilisateur : doc GitHub, fait 2).
Confirm : `Publish this Review on <owner/name> #<n>?`, `Verdict: none`, puis `confirm_lines()`, puis `Text:` et le
texte (0.1). Publication : `ReviewRequest::Comment { body }`, `comments = to_publish()`, `commit = commit()`.
Succès : `clear()`, `Shared::pop(Some(Signal::Published))`, notice `Review published: <n> line comments.`

**Approve et Request changes (T6).** Comme la 0.1, plus : si l'ensemble n'est pas vide, `confirm_lines()` après
la ligne `Verdict: …`, `comments = to_publish()`, `commit = commit()`, `clear()` après succès et notice `Review
published: Approve, <n> line comments.` / `Review published: Request changes, <n> line comments.` Ensemble vide :
0.1 inchangée (mêmes textes, même corps de requête, `commit = target.head`).

**Échecs (T4 pour le code, T7 pour les tests)** : l'ensemble n'est vidé qu'au succès ; tout échec le laisse intact, avec
le texte de la Review rendu comme en 0.1 (`Signal::Kept` → `keep_draft`). Jamais de renvoi automatique (une requête par
`y`). Un 422 d'une Review qui porte au moins un Line comment a son message (une seule ligne de
texte, coupée ici pour la lecture) :

```text
GitHub refused the review (422). A commented line may no longer be in the PR, or you started a review on the
website (pending review): press Esc, then r to refresh. Your line comments are kept (go back to the PR list to
discard them); the text comes back when you open the review again.
```

Sans Line comment : message 0.1 inchangé. Publication incertaine : message 0.1 inchangé (`uncertain` inchangée),
ensemble gardé.

#### Détail (T4, T9)

- `PrDetailScreen` possède l'`UnpublishedSet` (créé par `new`), le passe au Diff (`d`, avec le `viewer` du `PrPage`
  chargé, `None` sinon) et aux saisies ; son champ `draft` est remplacé par `keep_draft` / `take_draft` de l'ensemble ;
  `View::unpublished` rend `len()` ; chaque `PrPage` reçu appelle `seen_head(&pull.head_sha)` ; le cache des rangées est
  aussi invalidé quand `version()` a changé.
- **`s` Submit review** (aide `Submit review`) : offerte si l'ensemble n'est pas vide et `actions` vaut `All` ou
  `CommentOnly` (Own PR permise : pas de Verdict, story 32) ; sinon rien.
- Ligne d'actions, ensemble non vide : `c Comment · a Approve · x Request changes · s Submit review · d Diff` ;
  `c Comment · s Submit review · d Diff · Verdicts are not offered on your own PR.` ; `None(_)` et ensemble vide :
  textes 0.1.
- Sous la ligne d'actions, `detail_lines()` : `<n> unpublished line comments` (jaune, T4), puis le bandeau (T8).
- `a` / `x` : comme la 0.1, ensemble passé à la saisie (T6 l'utilise).
- **Conversation (T9)** : `PrPage` gagne `line_comments: Result<Vec<gh_client::LineComment>, gh_client::Error>`,
  chargé dans la même tâche (`tokio::join!` à côté du `try_join!` des quatre requêtes de la 0.1 : son échec seul
  ne fait pas échouer la page). Une Review apparaît si son texte n'est pas vide **ou** si au moins un Line comment
  publié a son `review_id`. En-tête : `@<auteur> · <date> · <label>`, suivi d'une espace et de
  `· <k> line comments` quand `k >= 1` (`1 line comment`). Une Review sans texte n'a pas de corps sous
  l'en-tête. `Conversation (<k>)` compte les entrées affichées. Échec du chargement des Line comments : sous
  `Conversation (<k>)`, en rouge, `Cannot load the line comments: <raison>`, et les Reviews sont filtrées comme
  en 0.1 (sans compte). Compte = fonction pure `line_comment_counts(&[LineComment]) -> HashMap<u64, usize>`
  (tests unitaires). Note de #23 (choix réversible de la session principale) : le compte prend tout Line comment
  publié qui porte le `review_id`, quel que soit son Anchor (Outdated et File compris : ils ont été publiés dans
  cette Review).

#### Confirmation de sortie (T7)

- `q` (table globale, hors saisie, et dans l'aide quand il quitte) : si la somme de `View::unpublished()` sur la
  pile est `n >= 1`, au lieu de quitter, `App` passe en confirmation. Retour (`Esc` global) qui fermerait un écran
  dont `unpublished()` vaut `n >= 1` (le détail) : de même, au lieu de fermer.
- Confirmation : le pied de page montre `Discard <n> unpublished line comments? y / n` (`Discard 1 unpublished
  line comment? y / n`) ; `y` fait l'action retenue (quitter, ou fermer le détail : l'ensemble est jeté) ; `n` ou
  `Esc` l'annule ; toute autre touche est sans effet, `F1` et `?` compris ; le collage est ignoré. `Ctrl-C`
  quitte toujours sans demander (limite écrite dans le guide).
- Code : `App` dans `ui.rs` (un état de confirmation, la décision dans `key`) et `render.rs` (le pied de page).

### 7. Règles de publication (résumé)

- Règles de l'ADR 0003 § 6 inchangées, étendues : aucune requête sans Confirm puis `y` / `Enter` ; une requête en
  vol ; jamais de renvoi seul.
- Une Review emporte **tous** les Unpublished line comments de la PR, et part avec **leur** commit ; sans Line
  comment, avec le head du détail (0.1).
- `s` seulement avec au moins un Unpublished line comment. Texte : facultatif pour Approve, obligatoire pour
  Request changes (0.1) et pour une Review sans Verdict (doc GitHub, fait 2 ; Q4).
- `c` dans le Diff : jamais sur un repo archivé, une PR fermée ou fusionnée, une ligne non commentable, une autre
  version que celle de l'ensemble.
- Aucune Pending review créée (`event` toujours envoyé).

### 8. Sécurité

- **Jeton** : la nouvelle route passe par `get`, `paginate`, `redact`, `truncate` existants ; rien de nouveau.
  Test (T4) : `tests/secrecy.rs` gagne une publication avec Line comments (jeton absent de l'écran et des logs).
- **Texte réseau** : chemins, auteurs et textes des Line comments publiés passent par `text::clean` (marques de
  contrôle et bidi → `�`, story 5) ; test T2 avec `\u{1b}[31m`, `\u{202e}`, `a\rb` dans un Line comment.
- **Texte de l'utilisateur** : jamais journalisé. `Debug` d'`UnpublishedSet` sans texte ; `NewLineComment` porte
  un `MessageBody` (Debug = longueur) ; `Draft` inchangé. Test unitaire (T4) sur le `Debug` d'un ensemble qui
  contient `secret`.

### 9. Dépendances et manifestes

Aucune dépendance nouvelle, aucun langage ajouté : `std::num::NonZeroU32`, `std::rc::Rc`, `std::cell::RefCell`,
`std::collections::BTreeMap` suffisent. `Cargo.toml` et `Cargo.lock` inchangés.

## Options écartées

- **Line comments dans `Shared`** (table par PR, vivant toute la session) : survivraient à la sortie du détail,
  mais la spec veut qu'ils meurent avec lui, et un champ de `Shared` casse ses constructions littérales (raison
  déjà donnée par l'ADR 0003 pour le brouillon).
- **Le Diff possède l'ensemble et le rend au détail par un `Signal` à sa fermeture** : le retour global (`Esc`)
  ferme le Diff sans signal (`App::pop`), et `s` depuis le Diff a besoin de l'ensemble pendant qu'il est ouvert ;
  il faudrait déplacer l'ensemble à chaque empilement. La poignée partagée est plus simple.
- **`ReviewRequest` en structure avec constructeur validant** (`new(verdict, body, comments) -> Result`) : plus
  souple si Q4 est levée, mais une erreur de plus à l'exécution là où l'énumération rend l'état invalide
  inconstructible. Si Q4 est levée : `Comment { body: Option<MessageBody> }` et un refus dans `post_review` d'une
  Review sans texte ni Line comment (`Error::InvalidBody { problem: BodyProblem::Blank }`, sans requête).
- **`position` au lieu de `line` / `side`** : déprécié par GitHub, et dépend du découpage des hunks.
- **Le head du détail pour les Line comments** (pas de `pull` dans le Diff) : le Diff chargé après un push
  numéroterait les lignes d'une version et les enverrait pour une autre ; `r` dans le Diff ne verrait pas le
  changement. Le second `pull` coûte une requête par chargement du Diff et ferme la fenêtre de course.
- **Charger les Line comments avec les fichiers (`try_join!`)** : une erreur sur les Line comments cacherait le
  patch, contraire à la story 8.
- **Un ajout au faux pour « simuler un nouveau head »** autre que `push` / `force_push` : le champ `head_sha` est
  déjà public, mais le changer seul laisserait les anciens commits inconnus (un push normal ne doit pas rendre
  l'ancien commit refusé).
- **Marques de marge emoji ou couleur seule** : largeur incertaine selon le terminal (emoji), illisible sans
  couleur ; `•` et `■` sont des caractères d'une colonne déjà affichés par `ghu` (`•` des listes Markdown).

## Conséquences

Effet sur l'existant (0.1 livrée) :

- `gh-client` : `post_review` gagne `comments` (un seul appelant hors tests, `ghu/src/ui/compose.rs:311` ; dans les
  tests, 9 appels dans `gh-client/tests/fake_roundtrip.rs` et ceux de `gh-client/tests/http.rs`) ;
  `ReviewRequest::verdict()` rend une `Option` (aucun appelant hors tests ; 3 appels dans `http.rs`). Vague 0 : ajout
  mécanique de `&[]` et de `Some(…)`, tests verts. Corps des requêtes de la 0.1 inchangé (`comments` omis).
- `gh-fake` : `Pull` gagne deux champs (remplis par `Pull::new`) ; démo : cinq Line comments sur la PR #1, ni PR
  ni Review ajoutée ; règles 422 existantes inchangées.
- `ghu` : `Kind::Review(Verdict)` → `Review(Option<Verdict>)` (mécanique, vague 0). `Outcome::Files` remplacé
  par `DiffPage` (T2). Diff : `Up/k`, `Down/j`, `PgUp`, `PgDn` déplacent un curseur au lieu de faire défiler (T3
  reprend les tests de défilement de `ghu/tests/diff.rs`) ; rangées de commentaires sous les lignes (les tests de
  `ghu/tests/diff.rs` bâtissent leur propre état, sans Line comment : ils restent verts). Détail : `draft`
  remplacé par l'ensemble (T4 reprend le test unitaire
  `a_kept_draft_is_stored_without_reload_and_given_back_to_the_same_kind_only`) ; conversation de la démo à 5
  entrées (T9). `q` et le retour au-dessus du détail : rien de changé sans Unpublished line comment.
- Fichiers de l'utilisateur : aucun (rien sur disque). Fichier des Pinned repos : rien.
- Requêtes : ouverture du Diff = 3 + 1 requêtes au lieu de 1 ; ouverture du détail = 5 au lieu de 4.
- Réversibilité : modèles du client additifs, `#[non_exhaustive]` ; le changement de `post_review` et de
  `verdict()` est le seul cassant (un appelant hors tests, `compose.rs:311`, dans le workspace). Le reste est interne à `ghu`.
  Lever Q4 : une variante, deux règles (client, faux) et un texte (saisie).

## Lots

Règles des lots de l'ADR 0003 reprises : un `dev` par périmètre, fichiers disjoints, `tdd` au point de test
(harnais clavier contre `gh-fake`, rouge d'abord, contre-épreuve), `rustfmt --edition 2024 <ses fichiers>` (jamais
`cargo fmt --all` ni `-p ghu` quand plusieurs lots touchent `ghu`), `CARGO_TARGET_DIR` commun, jamais de `gh` ni de
jeton réels. « Terminé » de chaque lot : `cargo clippy -p <crate> --all-targets -- -D warnings` et `cargo test -p
<crate>` verts, plus la vérification complète du `CLAUDE.md` par `qa`. Aucun `todo!()` atteignable au clavier dans
un commit. `ghu/tests/support/mod.rs` : personne (un lot qui a besoin d'un outil l'écrit dans son fichier de test,
ou le demande dans son rapport). Chaque lot de tests au harnais écrit **son propre** fichier de test nouveau.

Le travail du faux serveur et du client des tickets T2, T4 et T8 est fait **une seule fois**, en vague 1, avant
toute interface (comme la vague 1 de la 0.1) : les tickets d'interface s'appuient ensuite sur des routes finies.

**`#[expect(dead_code)]` posés par la vague 0** (sinon `unfulfilled_lint_expectations` casse clippy le jour où
l'élément sert) ; le lot nommé retire l'attribut dans le même commit que le premier usage :

| Élément (fichier) | Forme de l'attribut | Retiré par |
|---|---|---|
| `Outcome::DiffPage`, `Outcome::LineComments` (`ui.rs`) | sur chaque variante | T2 (qui retire aussi `Outcome::Files`) |
| `DiffPage` (`ui/diff.rs`) | sur le type | T2 |
| champs de `DiffPage` que T2 ne lit pas (`pull`, et `head` s'il ne le lit pas) | sur chaque champ, posé par T2 | T4 (actions recalculées, `c`) |
| module `ui/patch.rs` | `#![expect(dead_code)]` en tête | T2 |
| module `ui/unpublished.rs` | `#![expect(dead_code)]` en tête | T4 |
| `Kind::LineComment` (`ui/compose.rs`) | sur la variante | T4 |
| `Kind::Review(None)` : rien (une variante d'`Option` n'est pas signalée) | — | — |
| `View::unpublished` (`ui.rs`) | sur la méthode du trait | T7 (premier appel, dans `App`) ; T4 le redéfinit dans `pr_detail.rs` sans l'appeler |

Rien dans `gh-client` ni `gh-fake` (éléments `pub` d'une bibliothèque, jamais signalés).

**Note de la vague 0 (2026-12-01 18:38, `architecte`)** : un seul écart au tableau. `View::unpublished` porte dès
la vague 0 `#[cfg_attr(not(test), expect(dead_code, …))]` (et non `#[expect(dead_code)]`), avec un test unitaire
dans `ui.rs` (`a_screen_owns_no_unpublished_line_comment_by_default`, qui vérifie le défaut 0) : sans appel dans le
build de test, la méthode y est signalée (`method unpublished is never used`, mesuré), et `ui.rs` est gelé pour T4.
T4 n'a donc rien à changer dans `ui.rs` ; T7 retire l'attribut au premier appel depuis `App`.

**Piège de `--all-targets`** : un élément appelé par un test unitaire (`#[cfg(test)]`) est utilisé dans le build
de test, où l'`expect` n'est plus rempli (`unfulfilled_lint_expectations`), alors qu'il l'est dans le build
normal. Règle : tout élément du tableau qu'un test unitaire appelle avant le lot qui le branche porte
`#[cfg_attr(not(test), expect(dead_code, reason = "…"))]` au lieu de `#[expect(dead_code)]` ; sinon, ne le
tester qu'au harnais. Cas connu : `View::unpublished`, que T4 redéfinit et teste en unitaire dans `pr_detail.rs`
avant que T7 ne l'appelle depuis `App`.

| Vague | Lot (modèle) | Ticket | Fichiers | Dépend de | Terminé quand |
|---|---|---|---|---|---|
| 0 | architecte (opus) : signatures | #15 | `gh-client/src/{model,client,lib}.rs` ; `gh-client/tests/{http,fake_roundtrip}.rs` (appelants) ; `gh-fake/src/{state,lib}.rs` ; `ghu/src/ui.rs` (`Outcome`, `View::unpublished`, `mod patch; mod unpublished;`), `ghu/src/ui/diff.rs` (type `DiffPage` seul), `ghu/src/ui/{compose,pr_detail}.rs` (`Kind` et ses appelants), `ghu/src/ui/{patch,unpublished}.rs` (nouveaux, `#![expect(dead_code)]`) | ADR acceptée | `cargo clippy --workspace --all-targets -- -D warnings` vert (pas seulement `cargo check`) ; tests existants verts ; corps `todo!()` jamais atteints au clavier : `line_comments`, `post_review` avec `comments` non vide (`if !comments.is_empty() { todo!() }`), `Pull::push` / `force_push`, `patch.rs`, `unpublished.rs`, arms `Review(None)` et `LineComment` de `compose.rs` ; écrits : `Pull::new`, `verdict()`, arm `Comment` de `post_review`. `DiffScreen::new` et `ComposeScreen::new` ne changent qu'en T4 |
| 1 | dev[fake] (sonnet) | #16, #18, #22 | `gh-fake/src/{routes,state}.rs` (corps : route, règles, `push`, `force_push`, démo), `gh-fake/tests/routes.rs` | 0 | route de lecture (tri, pagination, 404, Pending exclue, `null` servis) ; chaque 422 nouveau (commit inconnu, après `force_push`, `comments` mal formé, chemin, ligne, côté, fichier sans patch) ; contexte accepté des deux côtés ; Review `COMMENT` avec Line comments sur une Own PR acceptée ; `COMMENT` sans texte refusé ; Line comments créés (ids, `review_id`, Outdated si ancien commit) et servis au `GET` suivant ; `push` garde l'ancien commit, `force_push` non ; démo : tests existants verts |
| 1 | dev[client] (sonnet) | #16, #18 | `gh-client/src/{client,wire,model}.rs` (corps), `gh-client/tests/http.rs`, `gh-client/tests/fixtures/review_comments.json` | 0 | teste seul (`scripted_server`, comme en 0.1) : exemple OpenAPI décodé ; `line` absent, `null`, `0`, au-delà de `u32` → Outdated ; `side` absent ou `null` → Right ; `subject_type` `file` ou inconnu → File ; `side` chaîne inconnue → `UnexpectedResponse` ; `user` null → `ghost` ; `pull_request_review_id` null ; pagination ; corps du POST lu dans `requests()` (`comments` omis si vide, `path` / `side` / `line` / `body`, `COMMENT`) ; jeton absent des erreurs |
| 1+ | qa (sonnet) | — | `gh-client/tests/fake_roundtrip.rs` | 1 (fusionnée) | un test par chemin client ↔ faux : `line_comments` de la démo ; Review `COMMENT` avec 2 Line comments puis relue ; 422 ligne hors patch ; 422 après `force_push` ; conditionne la vague 2 |
| 2 | dev[tui] T2 (sonnet) | #16 | `ghu/src/ui/patch.rs`, `ghu/src/ui/diff.rs`, `ghu/src/ui.rs` (retrait de `Outcome::Files` seulement), `ghu/tests/diff.rs` (seulement si une rangée nouvelle change un test existant), `ghu/tests/line_comments_read.rs` (nouveau) | qa vague 1 | critères de #16 ; unitaires de `number_lines` (§ 4) ; Line comment sous une ligne ajoutée, supprimée, de contexte, avec `•` ; Outdated et File comptés ; erreur des Line comments (panne injectée sur la route) : message, patch lisible ; `r` recharge les deux ; texte piégé nettoyé |
| 2 ou 3 | dev[tui] T9 (sonnet) | #23 | `ghu/src/ui/pr_detail.rs` (`PrPage`, conversation), `ghu/tests/pr_detail.rs` | qa vague 1 ; en parallèle de T2 ou de T3 (fichiers disjoints) ; fusionné avant T4 | critères de #23 ; `line_comment_counts` unitaire ; échec de la route seule : détail lisible et message |
| 3 | dev[tui] T3 (sonnet) | #17 | `ghu/src/ui/diff.rs`, `ghu/tests/diff.rs` (tests de défilement repris), `ghu/tests/diff_cursor.rs` (nouveau) | 2 | critères de #17 ; curseur jamais sur une rangée de commentaire ; vue qui suit avec des commentaires sous les lignes |
| 4 | dev[tui] T4 (**opus**) | #18 | `ghu/src/ui/{unpublished,compose,diff,pr_detail}.rs`, `ghu/tests/line_comment.rs` (nouveau), `ghu/tests/secrecy.rs` (un cas) | 3 et T9 (fusionnés) | critères de #18, avec l'écart Q4 (texte requis pour `s`) ; Diff ↔ saisie ↔ Diff ; `c` refusé (archivé, fermé, fusionné : motif ; ligne `@@` : rien ; autre version : message) ; `Ctrl-S` blanc nouveau / existant ; `s` sans Line comment : rien ; Own PR : `c` et `s` permis ; `Esc` du Diff après publication : détail rechargé ; 422 avec Line comments : message ; unitaires d'`UnpublishedSet` (clé unique, commit unique, `Stale`, `remove` jusqu'à vide, `in_file` d'une autre version vide, `to_publish` trié, `take_draft`, `clear` qui garde le brouillon) ; `Debug` sans texte, et sans panique pendant un emprunt ; actions du Diff recalculées (PR fermée puis `r` dans le Diff : `c` donne le motif) |
| 5 | dev[tui] T5 (sonnet) | #19 | `ghu/src/ui/diff.rs`, `ghu/tests/unpublished.rs` (nouveau) | 4 | critères de #19 : `■` et texte sous la ligne, `■<n>` dans la liste, `•` et `■` sur une même ligne, modifier (texte repris), supprimer (vider), aller-retour Diff ↔ détail, ligne `<n> unpublished line comments` du détail |
| 5 | dev[tui] T6 (sonnet) | #20 | `ghu/src/ui/compose.rs`, `ghu/tests/review_line_comments.rs` (nouveau) | 4 | critères de #20 : `a`, `x` avec Line comments → `APPROVE` / `REQUEST_CHANGES` avec `comments[]` et le commit de l'ensemble ; confirmation et succès exacts ; `ghu/tests/review.rs` vert sans modification |
| 5 | dev[tui] T7 (sonnet) | #21 | `ghu/src/ui.rs` (`App` : confirmation), `ghu/src/ui/render.rs`, `ghu/tests/discard.rs` (nouveau) | 4 | critères de #21 : `q` et retour vers la liste (`y` jette, `n` et `Esc` restent, autres touches sans effet), aucune confirmation sans Line comment ni depuis le Diff vers le détail ; 422, 500, réseau coupé : tout gardé, une requête par `y` |
| 5 | dev[tui] T8 (sonnet) | #22 | `ghu/src/ui/unpublished.rs` (`banner`, `detail_lines`, `stale_in_file`, `confirm_lines`), `ghu/tests/pr_changed.rs` (nouveau) | 4 | critères de #22 : `push` puis `r` (détail, puis Diff) → bandeau exact sur les deux (pluriel et singulier) ; Line comments plus affichés sous les lignes mais relus en lecture seule sous l'en-tête (`Written on <short>, line <n>:`, côté gauche compris) ; `c` refusé avec le message ; `s` → ancien `commit_id` reçu, ligne `Written on…` à la confirmation ; `force_push` → 422 et message ; publier puis commenter la nouvelle version |
| 6 | dev[tui] T10 (sonnet) | #24 | `README.md`, `docs/guide-essai-0.2.md` (nouveau), tables d'aide de `ghu/src/ui/{diff,pr_detail,compose}.rs` et leurs tests unitaires | 5 | critères de #24 ; markdownlint ; limites écrites (`Ctrl-C`, rien sur disque, ni plages ni fils, texte obligatoire pour `s`, version unique : « jeter » = revenir à la liste des PRs ; le faux rend Outdated tout Line comment après un push alors que le vrai GitHub garde ceux dont la ligne n'a pas changé) |

Modèles : `sonnet` (tableau « Agents ») sauf **T4 en opus** : il pose l'état partagé (`Rc<RefCell>`), la première
publication avec Line comments et touche quatre fichiers d'interface dont dépendent cinq lots ; une erreur y coûte
cinq reprises.

**Ordre** : relecture de cette ADR (`relecteur` opus) → acceptation → vague 0 → vague 1 (fake ‖ client) → `qa`
(vérification + `fake_roundtrip.rs`) + `relecteur` d'office (réseau, parsing, jeton) → commit → T2 ‖ T9 (ou T9 en
parallèle de T3) → `qa` + `relecteur` (Standards, Spec) par lot → commits `Closes #16`, `Closes #23` → T3 → …
`Closes #17` → T4 (après la fusion de T3 et de T9) → `qa` + `relecteur` ×2 (d'office : publication) → commit
`Closes #18` → vague 5 (T5 ‖ T6 ‖ T7 ‖ T8, quatre worktrees ; au plus 3 à 4 agents à la fois selon la règle
d'agents-home) → `qa` + `relecteur` par lot → commits `Closes #19` … `#22` → T10 → `qa` + `relecteur` → `Closes #24` →
essai réel (fiche en artifact, Linux/WSL).

**T9 avancé** (choix de la session, 2026-12-01) : T9 ne touche que `pr_detail.rs` et `tests/pr_detail.rs`, que
T2 et T3 ne touchent pas ; il part dès la vague 1 vérifiée, en parallèle de T2 ou de T3, et il est fusionné avant
T4 (qui modifie `pr_detail.rs`). Sur GitHub, #23 reste « blocked-by #16 » : l'ordre réel est celui-ci.

**Fichiers en vague 5, disjoints** : T5 `diff.rs` ; T6 `compose.rs` ; T7 `ui.rs`, `render.rs` ; T8
`unpublished.rs` ; un fichier de test nouveau chacun.
Recouvrements restants et parade :

- **Textes à l'écran croisés** : la confirmation (T6) affiche `confirm_lines()` que T8 complète ; le détail (T5
  teste sa ligne de compte) affiche `detail_lines()` que T8 complète. Parade : T8 n'ajoute que des lignes
  conditionnées par `changed()`, jamais vrai dans les tests de T5 et T6 ; un test de T5 ou T6 n'affirme jamais
  l'absence de toute autre ligne.
- **Démo** : T9 (avancé) change ce que montre la conversation de la démo (`Conversation (5)`) ; seul
  `tests/pr_detail.rs` le lit (`comment.rs:592` et `pr_detail.rs:329` construisent leur propre état). Note de #23 :
  le détail lit aussi la route des Line comments, donc une panne à usage unique injectée avant son ouverture y est
  consommée ; un test de `tests/diff.rs` l'injecte maintenant après l'ouverture du détail. Parade :
  `git diff --stat` par lot avant fusion ; `qa` lance `cargo test --workspace` après chaque fusion.
- **`ui.rs`** (T7) : seul lot à y toucher en vague 5 ; il y retire le `#[expect(dead_code)]` de
  `View::unpublished` (premier appel) sans changer sa signature.

**Goulots** : `ghu/src/ui/diff.rs` (T2 → T3 → T4 → T5, en séquence ; T4 n'ajoute que `c`, `s`, signaux et appels de
`banner` et `stale_in_file`) ; `ghu/src/ui/unpublished.rs` (T4 puis T8). Le chemin critique est T2 → T3 → T4.

**Fichiers partagés** : `Cargo.toml` racine et `Cargo.lock` → personne ; `lib.rs` des deux bibliothèques → vague 0 ;
`gh-fake/src/state.rs` → vague 0 (types) puis dev[fake] (corps) ; `gh-client/tests/fake_roundtrip.rs` → vague 0
(appelants) puis `qa` ; `ghu/src/ui.rs` → vague 0, puis T2 (retrait), puis T7 ; `ghu/tests/diff.rs` → T2 puis T3 ;
`ghu/src/ui/pr_detail.rs` → vague 0 (`Kind`), T9, puis T4 ; `docs/` → architecte et session principale (T10 :
`docs/guide-essai-0.2.md` seulement).

**Note de #17 (2026-12-02, T3, session principale)** : deux décisions de la session principale (choix réversibles,
signalés à l'utilisateur).

- **Écart accepté aux règles des lots** (`ghu/tests/support/mod.rs` : personne) : T3 y a ajouté
  `Harness::reversed_rows` (rangées surlignées), impossible ailleurs car le champ `ui` du harnais est privé. Pour
  les lots suivants (T4, puis T5 ‖ T6 ‖ T7 ‖ T8) : un outil de harnais reste **demandé dans le rapport**, et la
  session principale l'ajoute à `support/mod.rs` entre deux lots, jamais un lot en parallèle d'un autre ;
  `reversed_rows` est disponible.
- **Curseur (§ 6, précision)** : quand le curseur arrive sur la première ligne du patch, la vue remonte tout en haut,
  pour montrer les rangées d'information au-dessus du patch (et plus tard celles de T8) ; ailleurs, la vue bouge le
  moins possible pour garder la rangée du curseur visible.

**Note de #18 (2026-12-03, T4, session principale)** : écarts jugés acceptables par les relectures Standards et Spec.

- **Découpage** : T4 a été fait en quatre lots (`docs/design/t4-preparation.md`) : T4-fake et T4-client, puis
  l'aller-retour par `qa`, puis T4-tui (opus). Le travail « vague 1 » du faux serveur et du client pour T4 n'avait
  pas été fait avec T2. T4-tui a ajouté lui-même les outils de harnais du § 3 de la préparation, avec l'accord de
  la session principale, parce qu'il était seul dans `ghu`.
- **Approve et Request changes** emportent déjà les Line comments de l'ensemble (`comments[]`, commit de
  l'ensemble, ensemble vidé après succès, `confirm_lines()` à la confirmation), conformément au § 7. Il reste
  pour **T6** la notice de succès avec le compte (`Review published: Approve, <n> line comments.`) et
  `tests/review_line_comments.rs`.
- **Bandeau** (§ 6, « Rangées ») : `banner()` est dessiné en rangée fixe au-dessus de l'en-tête du fichier, qui
  est lui-même fixe depuis la 0.1, et non dans les rangées qui défilent. **T8** : la rangée `Row::Stale`
  (`diff.rs`) est dessinée sans `truncate_cols` ; la couper avec `…` comme les rangées de commentaire.
- **Sans lecteur en T4** (`cfg_attr(not(test), expect(dead_code))`) : `count_in` et `in_file` (T5), `changed`
  (T8), `files` (aucun lecteur prévu : `confirm_lines` compte les fichiers lui-même ; à retirer s'il n'en a
  toujours pas à la fin de la 0.2).
- **Proposition `LinePos` et méthodes sur `Kind`** (préparation § 2) : non prise ; à revoir avec T6, qui ajoute
  des cas selon `Kind` dans `compose.rs`.
- **Refus de `c`** (motif, autre version, tête inconnue) : `Notice::Error`, comme les autres refus de saisie.
- **Test de l'autre version** (`tests/line_comment.rs`) : il change `head_sha` directement dans l'état du faux ;
  **T8** le réécrit avec `Pull::push` (l'ancien commit reste alors connu, comme sur GitHub).
- **Faux serveur** : un `line` entier `>= 1` trop grand pour u32 reçoit `Line could not be resolved` (ligne absente
  du patch). La règle 1 du § 2 vaut pour toute Review, même sans Line comment.

**Note de #19 (2026-12-03, T5, session principale)** : un Unpublished line comment dont la clé ne tient sur aucune
ligne du patch (même head, autre patch : base de la PR changée) n'est pas dessiné, mais il reste compté (`■<n>`,
détail) et part avec la Review. Écart accepté (cas rare, rien n'est perdu) ; limite à écrire au guide d'essai
(T10), piste : une rangée `<n> unpublished line comments not shown.`. `Row::Stale` est coupée avec `…` dès T5
(`diff.rs` était dans ce lot).

**Note de #20 (2026-12-03, T6, session principale)** : T6 n'a ajouté que la notice de succès avec le compte
(`review_done`) et un libellé unique du Verdict (`verdict_label`) ; l'envoi venait de T4. Le test des échecs 500 et
422 avec Line comments (`tests/review_line_comments.rs`) fait doublon avec ceux de T7 (`tests/discard.rs`) : à
dédoublonner à la fusion de T7. Les aides de test copiées de `tests/line_comment.rs` et `tests/review.rs` (patchs,
`pull_by`, `keep_line_comment`, `fail_once`…) vont dans `tests/support/` après la vague 5 (session principale).

**Note de #21 (2026-12-03, T7, session principale)** : le ticket parle d'un échec 502 ; le faux serveur n'a que 500
(`ServerError`), traité comme tout 5xx (publication incertaine). Le doublon de la note de #20 est réglé : les
échecs 500 et 422 avec Line comments sont testés dans `tests/discard.rs` seulement (texte et Verdict qui reviennent,
deuxième `y` publié). Le test du réseau coupé ne peut pas compter les requêtes (le client vise l'ancienne adresse).
Après T8 : `discard_question` (`render.rs`) reprend `plural` d'`unpublished.rs`, rendu `pub(crate)`.

**Note de #22 (2026-12-03, T8, session principale)** : `plural` est `pub(crate)` et repris par `discard_question`
(fait avec T8). `Pull::push` du faux ne change pas `updated_at` (le vrai GitHub le change ; rien ne le lit en 0.2).
Les rangées Stale : en-tête jaune et atténué (§ 5), texte jaune. Les tests de T8 partent d'un head `1111111…` pour
que la forme courte se distingue. Méthode : rouge non vu avant le code pour `unpublished.rs` et
`tests/pr_changed.rs`, compensé par des mutations (`dev`, puis `qa` sur OVH) ; noté pour la rétro.

**Note de #24 (2026-12-03, T10, session principale)** : la règle de largeur d'une ligne d'aide est de **25**
caractères (boîte de 36 colonnes : 2 de bordure, 1 espace, 8 de libellé), amendée ici, au § 6 et dans l'ADR 0003 ;
`HELP_WIDTH` et `HELP_LABEL_WIDTH` sont partagés par `render.rs` et `keys.rs`. Guide d'essai 0.2 réduit à
10 vérifications (vrai GitHub, vrai terminal, éditeur), avec le compte personnel fixé par `GH_TOKEN` ; l'étape 10
vérifie « À vérifier » n° 6 (publication sur l'ancien commit). `UnpublishedSet::files`, sans lecteur, est retiré
à la livraison de la 0.2.

## Risques

| Risque | Déclencheur | Détection | Parade | Retour arrière |
|---|---|---|---|---|
| GitHub refuse `line` / `side` dans `comments[]` d'une Review | doc muette sur cette route | essai réel (point 1 d'« À vérifier ») | `position` reste documenté sur cette route | calculer `position` depuis `number_lines` (même fonction, un compteur de plus) |
| GitHub accepte `COMMENT` sans texte | doc plus stricte que le serveur | essai réel avec `gh api` (Q4) | défaut : texte exigé, rien de perdu | lever Q4 (§ Options écartées) |
| Line comment placé sur la mauvaise ligne | numérotation fausse, patch abîmé | unitaires de `number_lines` ; faux qui numérote indépendamment ; tests de bout en bout sur lignes ajoutée / supprimée / contexte | `Other` pour tout ce qui ne parse pas | — |
| Outdated envoyé autrement que `line: null` | schéma muet | essai réel (point 2) | client tolérant (absent, `null`, `0`) | ajuster le décodage |
| `BorrowMutError` dans `UnpublishedSet` | référence gardée pendant un appel | revue de T4 ; aucune méthode ne rend de référence | méthodes à valeurs possédées | — |
| Course push / chargement du Diff | push entre `pull` et `pull_files` | `head` à `None` (deux `pull` différents) | `c` refusé, `r` | — |
| Démo modifiée qui casse des tests | Line comments ajoutés à la PR #1 | `cargo test --workspace` en vague 1 | ni PR ni Review ajoutée | — |
| Conflits en vague 5 | fichier hors liste, `cargo fmt` large | `git diff --stat` par lot | listes ci-dessus, `rustfmt` par fichier | rejouer le lot |
| Marques `•` `■` larges dans un terminal CJK | largeur ambiguë | essai réel | une colonne par marque dans la marge | lettres ASCII |
| Trop de requêtes | Diff = 4 requêtes | — (5000 / h) | — | `pull` du détail réutilisé |

## À vérifier

1. Un vrai GitHub accepte `comments[]` avec `line` / `side` (sans `position`) dans « Create a review for a pull
   request » : à l'essai réel de la 0.2 (Review avec deux Line comments, dont un sur une ligne supprimée).
2. Forme d'un Outdated line comment dans `GET …/pulls/{n}/comments` (`line: null`, absent ?) : à l'essai réel,
   après un push sur une ligne commentée.
3. Q4 : `COMMENT` sans `body` avec `comments[]` non vide (doc : refusé). Mesurable par l'utilisateur sur un repo
   d'essai (`gh api`), hors des tests du repo.
4. Messages 422 de GitHub (ligne hors diff, commit absent de la PR) : sans effet sur `ghu`, utiles au faux.
5. Nombre maximal de Line comments par Review : non documenté.
6. Une Review sur un ancien commit après un push normal : acceptée par GitHub (supposé d'après la description de
   `commit_id`, « may render your review comment outdated »), à l'essai réel.
