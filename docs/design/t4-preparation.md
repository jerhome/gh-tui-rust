# Préparation du ticket #18 (T4)

Préparé le 2026-12-03 (17:33) par `architecte`, sur `main` = 8b63883 (T3 fusionné) et la copie de travail
`wip-23` (T9 en relecture, non commité). Ce document ne change pas l'ADR 0004, qui fait autorité : il donne au lot
T4 la liste exacte de ce qu'il retire, une proposition de forme (facultative) et les outils de harnais à poser
avant lui. Les numéros de ligne sont ceux de `main` (8b63883) ; `compose.rs`, `diff.rs`, `patch.rs`,
`unpublished.rs` et `ui.rs` ne sont pas touchés par `wip-23`.

## 0. Constat : le travail « vague 1 » de T4 n'est pas fait

L'ADR 0004 (§ Lots) faisait faire **une seule fois, en vague 1**, le faux serveur et le client des tickets T2, T4
et T8. Le commit 7ee892f (#16) n'a fait que la partie T2 (route de lecture, `Client::line_comments`,
numérotation). Restent, et le ticket #18 les demande (« Le faux serveur accepte `comments[]` … ») :

- **client** : `crates/gh-client/src/client.rs:330-332`, `if !comments.is_empty() { todo!(…) }` dans
  `post_review` : corps `comments: [{"path", "side", "line", "body"}]` (ADR § 1), dans l'ordre donné, omis si
  vide. Aucun test de `gh-client/tests/http.rs` n'envoie de Line comment (tous passent `&[]`).
- **faux serveur** : `crates/gh-fake/src/routes.rs:830-917` (`create_review`) ne lit ni `comments` ni
  `previous_heads` : manquent les règles nouvelles du § 2 de l'ADR (1 : `commit_id` ni `head_sha` ni un
  `previous_heads` ; 2 : `comments` pas un tableau d'objets ; 3 : par entrée, chemin, corps, ligne, côté,
  fichier sans patch, ligne absente du patch numéroté par le faux) et la création des `PullReviewComment` (ids,
  `review_id`, servis au `GET` suivant).
- **aller-retour** : `gh-client/tests/fake_roundtrip.rs` (`qa`) : Review `COMMENT` avec deux Line comments puis
  relue ; 422 ligne hors patch.

`Pull::push` / `force_push` (`crates/gh-fake/src/state.rs:442`, `:448`) restent `todo!()` : ils servent à T8
(#22), pas à T4 (la règle 1 se teste en remplissant `previous_heads` à la main, champ public).

**Découpage recommandé** (au lieu d'un seul lot T4 sur trois crates) :

| Lot | Modèle | Fichiers | Dépend de | Terminé quand |
|---|---|---|---|---|
| T4-fake (`dev[fake]`) | sonnet | `gh-fake/src/routes.rs`, `gh-fake/tests/routes.rs` | rien | règles 1 à 3 du § 2, dans l'ordre, chacune en 422 avec son message ; `COMMENT` + Line comments sur une Own PR accepté ; contexte accepté des deux côtés ; Line comments créés et relus ; `cargo clippy -p gh-fake --all-targets -- -D warnings` et `cargo test -p gh-fake` verts |
| T4-client (`dev[client]`) | sonnet | `gh-client/src/client.rs` (et `wire.rs` si besoin), `gh-client/tests/http.rs` | rien | corps lu dans `requests()` : `comments` omis si vide, ordre gardé, `path` / `side` (`LEFT` / `RIGHT`) / `line` / `body` ; 422 → `Unprocessable` ; jeton absent ; clippy et tests de `gh-client` verts |
| T4-qa | sonnet | `gh-client/tests/fake_roundtrip.rs` | les deux | aller-retour client ↔ faux (ci-dessus) |
| T4-tui (`dev[tui]`) | **opus** (ADR) | `ghu/src/ui/{unpublished,compose,diff,pr_detail}.rs`, `ghu/src/ui/patch.rs` si la proposition § 2 est prise, `ghu/tests/line_comment.rs` (nouveau), `ghu/tests/secrecy.rs` (un cas) | T4-qa, #23 fusionné, outils § 3 posés | critères de #18 et de la ligne T4 de l'ADR ; contrôle de fin du § 1 |

T4-fake et T4-client n'ont aucun fichier commun avec #23 (`pr_detail.rs`, `tests/diff.rs`, `tests/pr_detail.rs`) :
ils peuvent partir avant la fusion de #23, dans un worktree depuis `main`, **mais** trois agents travaillent déjà
sur #23 (`qa`, deux relecteurs) : au plus un des deux tout de suite (règle « 4e seulement temporairement »), ou
les deux après les relectures. Choix réversible, à trancher par la session principale.

## 1. Ce que T4 retire (`#[expect(dead_code)]` et `todo!()`)

### `crates/ghu/src/ui/unpublished.rs`

- `:18` `#![expect(dead_code, reason = "ADR 0004: first used by T4 (#18)")]` : retiré (module branché).
- `:52` `struct Inner {}` : champs au choix de T4 (ADR § 5).
- `todo!()` à écrire : `:64` (`Debug`, par `try_borrow`), `:71` `new`, `:76` `len`, `:81` `is_empty`, `:86`
  `files`, `:91` `count_in`, `:96` `commit`, `:101` `check_writable`, `:106` `text`, `:117` `put`, `:122`
  `remove`, `:128` `clear`, `:139` `in_file`, `:153` `to_publish`, `:158` `seen_head`, `:164` `changed`,
  `:169` `version`, `:176` `keep_draft`, `:181` `take_draft`, `:187` `detail_lines` (ligne
  `<n> unpublished line comments` seule), `:201` `confirm_lines` (ligne `<n> line comments in <f> files` seule).
- Corps provisoires (T8 les remplace) : `:148` `stale_in_file` → `Vec::new()` ; `:194` `banner` → `None`.
  T4 écrit leurs appels (Diff : `stale_in_file` sous l'en-tête et `banner` ; détail : `detail_lines`).

### `crates/ghu/src/ui/compose.rs`

- `:46` `#[expect(dead_code, reason = "ADR 0004: first built by T4 (#18)")]` sur `Kind::LineComment` : retiré.
- `todo!()` : `:173` (`what`), `:309` (`publish`, `(None, _)` → `ReviewRequest::Comment`), `:332`
  (`publish`, `Kind::LineComment` : inatteignable, cet écran ne publie pas un Line comment), `:392` (en-tête de
  Confirm), `:406` (`Verdict: none`), `:449` (`title`), `:503` (notice de succès).
- Hors `todo!()`, à changer aussi : `ComposeScreen::new` (`:181`) gagne `unpublished` (ADR § 6) ; `line_comment`
  (nouveau) ; `publish` passe `to_publish()` et `commit()` (sinon `target.head`) au lieu de `&[]` et
  `target.head` (`:316-322`) ; `check_text` : `A review without verdict needs a text.` ; message 422 avec Line
  comments (ADR § 6, « Échecs ») à côté de `REVIEW_REFUSED` (`:147`) ; ligne d'indication et aide de `Ctrl-S` du
  Line comment.

### `crates/ghu/src/ui/diff.rs` et `patch.rs`

- `diff.rs:34-37` et `:40-43` : `#[expect(dead_code)]` sur `DiffPage::head` et `DiffPage::pull` : retirés (`c`,
  actions recalculées, `seen_head`).
- `patch.rs:40-46` : `#[cfg_attr(not(test), expect(dead_code, …))]` sur `PatchLine::anchor` : retiré au premier
  appel par `c` (posé par T2, absent du tableau de l'ADR).
- `DiffScreen::new` (`diff.rs:226`) gagne `viewer` et `unpublished` (ADR § 6) ; son appelant est
  `pr_detail.rs:261` (numéro de `main`).

### Ne pas toucher

- `ui.rs:301-304` `View::unpublished` (`cfg_attr(not(test), expect(dead_code))`) : **T7** le retire ; T4 redéfinit
  la méthode dans `pr_detail.rs` et peut la tester en unitaire (l'attribut le permet).
- `gh-fake/src/state.rs:442`, `:448` : T8.
- `gh-client/src/client.rs:331` : lot T4-client (§ 0), pas T4-tui.

Contrôle de fin de lot : `rg -n 'T4 \(#18\)|first used by T4|first built by T4' crates/` ne rend plus rien ;
`rg -n 'todo!' crates/ghu` ne rend rien (T4 a mis les corps provisoires de T8). Les commentaires de code qui
renvoient aux lots (« T4 writes… ») sont réécrits sans le renvoi (note de #15).

## 2. Proposition : `LinePos` et méthodes sur `Kind`

**Statut : proposition.** L'ADR ne change pas ; T4 peut la prendre en tout, en partie ou pas du tout, et dit son
choix dans son rapport (écart accepté à la relecture, noté dans l'ADR à la fermeture de #18).

### 2.1 `LinePos { side, line }`

Le couple (côté, numéro) revient en paquet dans `PatchLine::anchor` (`patch.rs:47`), `PatchLine::holds`
(`patch.rs:58`, appelé à `diff.rs:621`), `LineKey` (`unpublished.rs:32-39`), `in_file` (`unpublished.rs:134`) et
le titre de la saisie (`<path>:<line>` ou `… (removed line)`), plus tard dans `stale_in_file` (T8). Les types
publics de `gh-client` (`Anchor::Line`, `NewLineComment`) ne changent pas.

```rust
// ghu/src/ui/patch.rs (next to PatchLine)

/// One line of one side of a file (ADR 0004 § 4): `Left` numbers the base version, `Right` the head version.
/// Ordered by side, then line (`Left < Right`), the order of `UnpublishedSet::to_publish` within a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct LinePos {
    pub(crate) side: gh_client::Side,
    pub(crate) line: NonZeroU32,
}

impl LinePos {
    /// `Anchor::Line` → Some; `Outdated`, `File` → None.
    pub(crate) fn of_anchor(anchor: gh_client::Anchor) -> Option<Self>;
    /// `<line>` (Right) or `<line> (removed line)` (Left): the titles of T4 and the rows of T8 share it.
    pub(crate) fn label(self) -> String;
}

impl PatchLine {
    /// CHANGED: same rule, returns a LinePos.
    pub(crate) fn anchor(self) -> Option<LinePos>;
    /// CHANGED: same rule, takes a LinePos.
    pub(crate) fn holds(self, pos: LinePos) -> bool;
}
```

```rust
// ghu/src/ui/unpublished.rs

/// CHANGED: `pos` replaces `side` and `line`; the derived Ord still sorts by path, side, line.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct LineKey {
    pub(crate) path: String,
    pub(crate) pos: LinePos,
}

impl UnpublishedSet {
    /// CHANGED: (LinePos, text) instead of (Side, NonZeroU32, text).
    pub(crate) fn in_file(&self, path: &str, head: Option<&CommitSha>) -> Vec<(LinePos, String)>;
}
```

Coût : `patch.rs` entre dans la liste de T4 (aucun lot de la vague 5 n'y touche) ; ses tests unitaires
(`patch.rs:297-337`) et l'appel `diff.rs:621` changent mécaniquement. `gh_client::Side` dérive déjà `Ord`
(`model.rs:533-535`). Variante minimale si T4 ne veut pas toucher `patch.rs` : `LinePos` dans `unpublished.rs`
avec `impl From<(Side, NonZeroU32)> for LinePos`, `anchor` et `holds` inchangés.

### 2.2 Méthodes sur `Kind` (au lieu des `match` répartis)

Aujourd'hui `compose.rs` décide selon `Kind` en sept endroits (`:170-175` ; `:269-288`, règles du texte blanc ;
`:297-300`, corps facultatif d'Approve ; `:388-394` ; `:401-408` ; `:445-451` ; `:500-505`) ; T4 y ajoute deux
sortes. Proposition : des méthodes privées au module, testées en unitaire une fois pour toutes.

```rust
// ghu/src/ui/compose.rs (private to the module)

/// What Ctrl-S does with a blank text.
enum Blank {
    /// Sent without `body` (Approve only).
    Allowed,
    /// Refused with this notice: `Request changes needs a text.`, `A review without verdict needs a text.`,
    /// `Write a text first.` (Comment, Line comment).
    Refused(&'static str),
}

impl Kind {
    /// The word of the messages: `comment`, `review`, `line comment`.
    const fn noun(self) -> &'static str;
    /// Title after `<owner/name> · #<n> · `: `Comment`, `Review: Approve`, `Review: Request changes`,
    /// `Review: no verdict`, `Line comment` (the screen appends ` · <path>:<LinePos::label>`).
    const fn title(self) -> &'static str;
    /// Confirm header word (`Comment`, `Review`); None for LineComment (no Confirm phase).
    const fn confirm_noun(self) -> Option<&'static str>;
    /// ` Verdict: Approve`, ` Verdict: Request changes`, ` Verdict: none`; None for Comment and LineComment.
    const fn verdict_line(self) -> Option<&'static str>;
    /// What a blank text gets.
    const fn blank(self) -> Blank;
    /// The ReviewRequest for a body; None for Comment and LineComment, and for a missing body unless Approve
    /// (the caller keeps its "cannot happen" branch).
    fn review_request(self, body: Option<MessageBody>) -> Option<ReviewRequest>;
    /// The success notice: `Comment published.`, `Review published: Approve.`, `Review published: Request
    /// changes.`, `Review published: <n> line comments.` (T6 adds `<verdict>, <n> line comments`).
    fn published(self, line_comments: usize) -> String;
}
```

Effet sur la vague 5 : T6 (`compose.rs`) complète `published` pour Approve / Request changes avec Line comments ;
la méthode lui donne un seul endroit à changer. Si T4 garde les `match`, rien ne casse.

## 3. Outils de harnais pour T4 (et réutilisables par T5 à T8)

À ajouter par la **session principale** à `crates/ghu/tests/support/mod.rs` **avant** T4-tui (note de #17 :
jamais pendant un lot). Aucun ne demande d'API nouvelle de `ghu` ni de dépendance : `RecordedRequest::body` est
un `serde_json::Value` lu par indexation (`body["comments"][0]["path"]`), sans nommer `serde_json`, qui n'est pas
`dev-dependency` de `ghu`. Aujourd'hui chaque fichier de test recopie `state_with`, `open_detail`, `open_diff`,
`ctrl_s`, `posts` (`tests/review.rs:19-110`, `tests/diff.rs:26-60`, `tests/diff_cursor.rs:13-60`) : ces outils
évitent cinq copies de plus (T4 à T8).

```rust
// crates/ghu/tests/support/mod.rs (additions)

/// A state signed in as `alice`, with the single repo `alice/notes` and `pulls` (no demo data).
pub fn notes_state(pulls: Vec<gh_fake::Pull>) -> gh_fake::State;

impl Harness {
    /// Like `start`, on a `cols` x `rows` test terminal (SIZE stays the default). For notices longer than 100
    /// columns: the footer is one row (render.rs:15-38), and the refusal of `c` on another version
    /// (`The PR changed since you wrote <n> line comments: publish them with s, or go back…`) is cut at 100.
    pub async fn start_sized(state: gh_fake::State, cols: u16, rows: u16) -> Self;

    /// Ctrl + `c` (`ctrl('s')`, `ctrl('e')`), through press_with (runs the editor like it).
    pub fn ctrl(&mut self, c: char);

    /// From the Repo list: Enter on the first repo, waits `Pull requests (open)`, settles, Enter on the first
    /// PR, waits `Description`, settles. Panics with the screen after WAIT.
    pub async fn open_first_detail(&mut self);

    /// From the detail: `d`, waits for `needle` (a text of the patch), settles.
    pub async fn open_diff_at(&mut self, needle: &str);

    /// Presses Down until the highlighted row (reversed_rows) contains `needle`. Panics with the screen when
    /// the highlighted row stops changing (end of the patch) or after 500 presses.
    pub fn cursor_to(&mut self, needle: &str);

    /// The recorded requests with method POST on `path` (`/repos/alice/notes/pulls/1/reviews`), in order.
    pub fn posts_to(&self, path: &str) -> Vec<gh_fake::RecordedRequest>;

    /// Asserts that the fake recorded no request other than GET (no publication). Panics with the list.
    pub fn assert_no_write(&self);

    /// The last row of the screen (the footer: notice, or `? help · q quit`), trimmed.
    pub fn footer(&mut self) -> String;
}
```

Pour `secrecy.rs` (un cas T4) : `LogCapture` existe déjà (`support/mod.rs:104-148`). Le test « `Debug` sans
panique pendant un emprunt » se fait en unitaire dans `unpublished.rs` (champ privé), pas au harnais.

Effet de #23 sur les tests de T4 : après la fusion, le détail lit aussi `GET …/pulls/1/comments`. Une panne
injectée sur cette route avant l'ouverture du détail est consommée par lui (cas déjà corrigé sur `wip-23` dans
`tests/diff.rs:793-816`) : les tests de T4 injectent leurs pannes après l'ouverture du détail.

## 4. Conflits avec #23 (`pr_detail.rs`)

`wip-23` modifie `ghu/src/ui/pr_detail.rs` (+107 / −7), `ghu/tests/pr_detail.rs` et `ghu/tests/diff.rs`. T4
touche `pr_detail.rs` ; l'ADR impose « T4 après la fusion de T9 » : la règle tient, et **T4-tui part d'un `main`
qui contient #23**. Zones communes, numéros de `main` :

| Zone de `pr_detail.rs` | #23 | T4 | Risque |
|---|---|---|---|
| `use gh_client::{…}` (l. 9-12) | ajoute `LineComment` | peut ajouter `CommitSha` | conflit textuel d'une ligne |
| `PrPage` (l. 27-37) | champ `line_comments` | aucun (lit `pull.head_sha` pour `seen_head`) | nul |
| `load` (l. 171-195) | `tokio::join!` | aucun | nul |
| `apply` (l. 279-311) | aucun | `seen_head`, cache invalidé par `version()` | nul |
| `conversation`, `Entry` (l. 439-490) | réécrits | aucun | nul |
| `content_lines` (l. 357), cache des rangées | aucun | `detail_lines()` sous la ligne d'actions | faible : même rendu que la conversation |
| `actions_text` (l. 429-436) | aucun | variantes avec `s Submit review` | nul |
| `PrDetailScreen` (`draft`, l. 147-148), `new`, `take_draft`, `open_compose`, `key`, `signal` | aucun | remplacés ou étendus | nul |
| module `tests` | aide `fake_line_comment` et un test après `fetch` (l. ~730) | littéral `PrDetailScreen { … draft: None }` (l. 1037), test `a_kept_draft…` (l. 1058) | faible ; le littéral perd `draft` et gagne l'ensemble |

Parade : (1) T4-tui ne démarre qu'après le commit de #23 sur `main` (worktree neuf depuis ce `main`) ; (2) si les
corrections de relecture de #23 touchent `content_lines` ou le cache des rangées, le dire dans la consigne de T4 ;
(3) `git diff --stat main...` avant fusion ; (4) `rustfmt --edition 2024` par fichier, jamais `cargo fmt --all`.
`ghu/tests/diff.rs` : T4 n'y touche pas (nouveau fichier `tests/line_comment.rs`).

## Risques propres à T4

- **Notice coupée à 100 colonnes** (refus de `c` sur une autre version) : un test qui affirme le texte entier
  échoue ; parade : `Harness::start_sized` (§ 3), ou affirmation du début seulement.
- **`BorrowMutError`** : règle des emprunts de l'ADR § 5 ; un `Debug` appelé pendant un `borrow_mut` est testé
  en unitaire (`try_borrow`).
- **Ordre de `comments[]`** : `to_publish` trié (path, side, line) ; le test de bout en bout lit `comments[]` dans
  l'ordre attendu.
- **Disque** : 25 Go libres (90 %) le 2026-12-03 à 17:33 : au-dessus du seuil de 20 Go, mais à l'alerte de 90 %.
