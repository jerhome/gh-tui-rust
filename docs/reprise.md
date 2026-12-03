# Point de reprise (versionné)

Mis à jour le 2026-12-03 20:08.

## État

- Cadrage fini : `GLOSSARY.md`, `docs/roadmap.md`, ADR 0001 à 0003. Spec 0.1 : issue #1, tickets #2 à #11.
  Méthode : skills mattpocock combinés aux agents d'agents-home (`CLAUDE.md`).
- **Fermés : #2 à #11 (10 sur 10)** : la spec #1 est complète ; reste la livraison de la 0.1 (`docs/version-0.1.md`).
- ADR 0003 acceptée le 2026-11-27 (deux relectures), § 4 amendé après les relectures de #8 : brouillon rendu après un
  échec de publication (`Signal::Kept`), publication incertaine (réseau, réponse illisible, 5xx) =
  « may have been published », `q` sans effet en Confirm et Publishing.
- sccache activé dans les consignes des agents qui compilent (`RUSTC_WRAPPER=sccache`, `SCCACHE_CACHE_SIZE=3G`,
  binaire dans `~/.local/bin`) : environ -35 % sur le build d'un nouveau worktree (essai du 2026-11-27).
- Skills locaux `.claude/skills/retro` (fusion mattpocock + agents-home) et `.claude/skills/handoff` (vers ce
  fichier), lancés par l'utilisateur seulement.
- Essai à la main possible : `cargo run -p gh-fake -- --latency-ms 800`, puis
  `GHU_API_URL=<url affichée> GH_TOKEN=ghu-fake-token cargo run -p ghu` (détail : Enter sur une PR ; d Diff ;
  c Comment, confirmation, publication sur le faux).

## Prochaine action

**2026-12-03 20:08 : `v0.2.0-rc.1` PUBLIÉE** (pré-release, tag sur 866caec, exécution Release 47180631037 ; CI verte 3 OS ;
`ghu` Linux SHA-256 411219f2…4fc4884d, glibc 2.34 au plus). **Essai réel à faire par l'utilisateur** : fiche
<https://claude.ai/artifact/NhsH4atqePpek9YVHAphSV> (db, collection `essais` ; Claude la lit sans y écrire), d'après
`docs/guide-essai-0.2.md`. Ensuite : défauts → corrections et `rc.2` ; sinon tag `v0.2.0` sur 866caec (job `promote`).

**2026-12-03 19:40 : #24 (T10) FERMÉ : les 10 tickets de la 0.2 sont fermés (spec #14).** Aide (curseur, `c`, `s`) testée,
largeur d'aide 25 (ADR 0003 et 0004 amendées), README à jour, `docs/guide-essai-0.2.md` (10 vérifications, compte
perso fixé par `GH_TOKEN`). Ménage : aides de test dans `tests/support/line_comments.rs`. **Ensuite (livraison 0.2)** :
version 0.2.0 (Cargo.toml, README), retrait d'`UnpublishedSet::files`, notes de version, tag `v0.2.0-rc.1` (accord
de l'utilisateur), fiche d'essai en artifact d'après le guide, essai réel par l'utilisateur, puis `v0.2.0`.

**2026-12-03 19:25 : #22 (T8) FERMÉ, fusionné dans `main` : vague 5 finie.** Bandeau « The PR changed since you wrote… »
sur le détail et le Diff, anciens Line comments relus en lecture seule, `s` publie sur l'ancien commit, `force_push`
→ 422 ; `Pull::push` / `force_push` dans le faux. `qa` OK (701 ×2, mutations sur OVH), relectures OK après
corrections ; note de #22 dans l'ADR. **Prochaine action (par l'utilisateur)** : `/mattpocock-skills:implement #24`
(T10 : aide, README, guide d'essai 0.2). En parallèle possible (session principale) : aides de test copiées → `tests/support/`
(notes de #20 et #22) ; `UnpublishedSet::files` sans lecteur à retirer en fin de 0.2.

**2026-12-03 19:18 : #21 (T7) FERMÉ, fusionné dans `main`.** Question `Discard <n> unpublished line comments? y / n` sur `q`
et sur le retour depuis le détail ; `qa` OK (OVH), relectures OK (mineurs corrigés, doublon avec T6 réglé) ; note de
#21 dans l'ADR. Reste en vague 5 : #22 (T8, wt22), puis #24 (T10).

**2026-12-03 19:13 : #20 (T6) FERMÉ, fusionné dans `main`.** Notice « Review published: Approve, <n> line comments. »,
libellé unique du Verdict ; `qa` OK (672 ×2), relectures Standards et Spec OK (mineurs corrigés) ; note de #20 dans
l'ADR 0004 (test doublon avec T7, aides de test à mettre dans `tests/support/` après la vague 5).

**2026-12-03 19:07 : #19 (T5) FERMÉ, fusionné dans `main`.** Marque `■` (non publié) à côté de `•` (publié), texte jaune
sous la ligne, `■<n>` dans la liste des fichiers ; `qa` OK, relectures Standards et Spec OK (mineurs corrigés,
`Row::Stale` coupée avec `…` pour T8) ; note de #19 dans l'ADR 0004. En cours (vague 5) : #20 (T6, wt20),
#21 (T7, wt21), #22 (T8, wt22), compilés sur OVH.

**2026-12-03 18:23 : #18 (T4) FERMÉ, fusionné dans `main`.** Premier parcours complet : `c` dans le Diff → Unpublished
line comment (`Ctrl-S`), `s` → Review sans Verdict avec `comments[]`, une seule requête. Fait en quatre lots
(T4-fake ‖ T4-client, aller-retour `qa`, T4-tui opus) ; relecture d'office réseau OK (2 mineurs corrigés),
`qa` OK (614 tests ×2, mutations sur OVH), relectures Standards (5 mineurs corrigés) et Spec OK. Écarts et consignes
pour T6 et T8 : note de #18 dans l'ADR 0004 (§ Lots). **Prochaine action (par l'utilisateur)** : vague 5,
`/mattpocock-skills:implement` #19 (T5), #20 (T6), #21 (T7), #22 (T8), fichiers disjoints (un worktree chacun).
Compilations en parallèle : la 2e sur OVH (`~/.local/bin/ovh-gh.sh`, demande de l'utilisateur du 2026-12-03).

**2026-12-03 17:38 : #23 (T9) FERMÉ, fusionné dans `main`.** Conversation du détail : Reviews faites de Line comments
affichées avec leur compte (`· <k> line comments`), échec seul de la route : message rouge, Reviews filtrées comme en
0.1. `qa` OK (mutations), relectures Standards et Spec OK, 5 mineurs corrigés (dont 2 notes à l'ADR 0004).
Préparation de T4 par l'architecte : `docs/design/t4-preparation.md`. **Constat : le client (`post_review` avec
Line comments, `todo!()`) et le faux serveur (`comments[]`, `previous_heads`, 422) ne sont pas prêts pour #18** ;
découpage proposé : T4-fake et T4-client (sonnet, en parallèle), `qa` sur `fake_roundtrip.rs`, puis T4-tui (opus).
**Prochaine action (par l'utilisateur)** : `/mattpocock-skills:implement #18`.

**2026-12-02 16:52 : #17 (T3) FERMÉ, fusionné dans `main`.** Curseur de ligne du Diff (`Up/k`, `Down/j`, `PgUp`,
`PgDn`, vue qui suit au rendu, `n` / `p` en haut, défilement horizontal inchangé), tests dans
`tests/diff_cursor.rs`. `qa` OK ; relectures Standards et Spec À CORRIGER puis 2e tour OK. ADR 0004 : note de #17
(`Harness::reversed_rows` accepté dans `tests/support/mod.rs` ; pour T4 à T8, un outil de harnais est demandé dans
le rapport et ajouté par la session principale entre deux lots ; 1re ligne → vue tout en haut). **Prochaine action
(par l'utilisateur)** : `/mattpocock-skills:implement #23` (T9, à fusionner avant #18) ou `#18` (T4).
Branches `wip-16` et `wip-17` fusionnées, à supprimer au prochain ménage.

**2026-12-02 16:14 : #16 (T2) FERMÉ, fusionné dans `main`.** Lancé par l'utilisateur (`/mattpocock-skills:implement #16`) ;
trois `dev` en parallèle, `qa` OK, relectures Standards OK et Spec À CORRIGER (message d'erreur coupé) → corrigé
(rangées d'erreur et d'information à la ligne, choix réversible tranché par la session principale), relecture courte
OK. Suite : #17 (fait). Mineurs notés pour plus tard : fixture `review_comments.json` écrite de mémoire, à recopier
de l'exemple OpenAPI (« List review comments », `in_reply_to_id` attendu) ; tests de bout en bout dans
`tests/diff.rs` au lieu de `tests/line_comments_read.rs` (écart à l'ADR 0004, sans conséquence) ; test de
robustesse de `patch.rs` sur un patch écrit à la main au lieu de celui de la démo ; tests `http` et
`fake_roundtrip` du client sans rouge vu ; pas de test de redimensionnement du Diff ni de test unitaire de
`wrap_cols` (mot plus large que la ligne, grappe double). `anchor`, `DiffPage::head` / `pull` : `expect(dead_code)`
jusqu'à T4. Branche `wip-16` fusionnée, à supprimer avec le prochain ménage.

**2026-12-01 : 0.2 (Line comments) en flux mattpocock.** Grill fini (2 tours, défauts acceptés). Spec #14 ;
tickets #15 à #24 (sous-issues, blocages natifs). **#15 fermé** : ADR 0004 acceptée (2 relectures opus ; décisions
de l'utilisateur : une seule version de la PR pour les Unpublished line comments avec relecture en lecture seule,
texte obligatoire pour `s`) et vague 0 (signatures, `todo!()` non atteignables ; fmt, clippy, 547 tests ; relectures
Standards et Spec OK). **Prochaine action (par l'utilisateur) : `/mattpocock-skills:implement #16`** (T2) ; #23 (T9)
peut aller en parallèle, fusionné avant #18 (T4). Notes pour les lots : chaque lot retire de ses commentaires de code
les renvois aux lots (« T4 writes… », « removed by T2 ») en écrivant les corps ; à proposer à l'architecte en T4 : un
type `LinePos { side, line }` (data clump) et des méthodes sur `Kind` au lieu de 5 `match` dans `compose.rs`.
Disque : 14 Go libres ; l'utilisateur a accordé une exception (build < 1 Go) pour la vague 0 seulement : redemander.

**2026-11-30 17:11 : 0.1 LIVRÉE.** `v0.1.0` publiée (Latest) :
<https://github.com/jerhome/gh-tui-rust/releases/tag/v0.1.0>. Tag sur 840444b = rc.3 ; le job `promote` a republié
les archives de la rc.3 sans recompiler (`SHA256SUMS` identique ; `ghu` Linux SHA-256 55c91506…f04c00dc, glibc 2.34
au plus, construit sur Ubuntu 22.04). Essai réel Linux/WSL fini (fiche ci-dessous, sections P à C puis Z pour la
rc.3) : tout OK sauf A8.7 (VS Code sans `--wait`, mineur) ; A8.8 à A8.10 non remplies ; fichiers `ghu-*.md` restés
une fois dans `/tmp` (cause non trouvée) : limites écrites dans les notes de version. Windows non essayé (décision
de l'utilisateur). PR d'essai : #12 fusionnée (README sans tableaux des touches : l'aide `?` fait foi), #13 fermée.

À faire ensuite :

- ✅ Correctif de CI (2026-11-30) : push limité à `main` et `wip-*` (plus de passage au push d'un tag ni en double
  pour une branche `test/*` avec PR), rien pour une modification de doc seule (`**.md`, `docs/**`, `LICENSE`).
  Une branche `wip-*` avec une PR passe encore deux fois (cas rare, gardé).
- ✅ Ménage (2026-12-01) : worktree `../gh-tui-rust-rc2` retiré, branches `wip-0.1-rc2` et `wip-0.1-rc3-release`
  supprimées (locales et sur origin), puis les 10 autres branches `wip-*` déjà dans `main` (accord de
  l'utilisateur) : il ne reste que `main`, en local comme sur origin. Issue #1 fermée le 2026-11-30.
- Prochaine fiche d'essai : numéro de PR à chaque étape où il change ; dire où apparaît chaque message.
- Ensuite : 0.2 (commentaires sur une ligne du diff, `docs/roadmap.md`) ; rétro si l'utilisateur la demande.

**2026-11-30** : décision de l'utilisateur : préparer la rc.2 d'abord, essai réel plus tard (peut-être sur la rc.2).
f14cfaa (fusionné dans main) : `q` sans effet dans l'aide pendant Publishing (texte rendu après un échec) ; aide de
la liste des repos selon la saisie (filtre, invite `o`) ; ADR 0003 amendée (§ 4, § 10) ; Q3 ouverte (aide globale
pendant une saisie) ; 546 tests, qa OK, relectures Standards et Spec OK. **`v0.1.0-rc.2` publiée** (pré-release, tag
sur 73e55b7, exécution Release 46399283480 ; CI verte 3 OS ; `ghu.exe` SHA-256 77605ed7…488297, `ghu` Linux
SHA-256 e9f440ec…6ed16f). **Essai réel à faire par l'utilisateur** : fiche
<https://claude.ai/artifact/QKH4Si9rzAJHvj9Mw5vBu9> (db, collection `essais`, réécrite : Linux seulement, syntaxe fish ;
Claude la lit sans y écrire ; l'ancienne 8YkoVdAWDoq5JjThCgy4t8, illisible, est abandonnée). La fiche rc.1 n'a pas été
utilisée. **Pas d'essai Windows pour la 0.1** (décision de l'utilisateur, 2026-11-30 14:38) : la version est validée
sur l'essai Linux/WSL ; Q2 reste ouverte ; la ligne « Tested platforms » de `docs/release-notes-0.1.md` annonce
encore Windows essayé → à corriger avant le tag final. SHA du build
dans la pré-release (mineur L7) : reporté (décision de l'utilisateur).

main = 8561fff (poussé) : #9 fusionné, L2 à L7 faits (L6 qa OK : 6 passages sans échec, CI verte sur les 3 OS ;
L7 relecteur : 2 tours, flux de release corrigé). Workflow de release : un tag `vX.Y.Z-rc.N` construit et publie une
pré-release ; le tag final `vX.Y.Z` sur le même commit **republie les archives de la rc sans recompiler** (job
`promote`) ; essai à blanc au push d'une branche `wip-*-release`. Toolchain fixée (`rust-toolchain.toml`,
1.100.0). Plan de livraison : `docs/version-0.1.md` (L8 et L9 restent).

1. **L8 en cours : essai réel complet de la 0.1 par l'utilisateur** sur la pré-release `v0.1.0-rc.1` (commit
   f45230a, exécution Release 46025140810 ; `ghu.exe` SHA-256 bd6282a5…3627c, `ghu` Linux SHA-256
   74e13667…a44fd3). Fiche <https://claude.ai/artifact/RW2bk6EtgFXUvirmbY27dk> (db, collection `essais`, 83 étapes
   tirées de `docs/guide-essai-0.1.md` ; Claude la lit sans y écrire). Elle couvre l'éditeur (A8, B1) : l'ancienne
   fiche de #9 (<https://claude.ai/artifact/6xH9KZCukSRTjnH6YVkBEt>, build d'essai à blanc) devient facultative.
   Constat : `ghu` Linux est reproductible (même SHA-256 que l'essai à blanc), `ghu.exe` non.
2. **F1 fusionné dans main** (décision de l'utilisateur, 16:27 ; 2 relectures, 541 tests) : en saisie, `?` reste un
   caractère et F1 ouvre l'aide (partout) ; `q` sans effet dans l'aide au-dessus d'un texte en cours ; double Esc
   désarmé à l'ouverture de l'aide. ADR 0003 amendée (f14cfaa). Restent : `v0.1.0-rc.2`
   (accord), puis l'essai réel (fiche nouvelle : re-test F1 et mineurs, puis l'essai complet).
3. **L9** : critères de #1 relus, tag `v0.1.0` (promotion), vérification des assets.
4. Rétro quand l'utilisateur la demande (skill local `retro`, retours dans `docs/retours-agents.md`).

## Points ouverts

- Mineur de relecture L7 (reporté) : `promote` compare le commit actuel du tag rc, pas celui du build ; parade
  retenue : une rc ne se déplace jamais (option : inscrire le SHA du build dans la pré-release).
- Constat mineur de relecture de #9 non corrigé : touches tapées très vite juste après `Ctrl-E` (vidange du canal et
  du tampon crossterm faite ; non testable sans pty : étape W7 de la fiche).

- Aide de test pour construire `Shared` (test de `pr_detail.rs`).
- Faux serveur : `commit_id` en majuscules accepté, `commit_id` étranger à la PR accepté (GitHub : 422) ; limites
  notées, sans effet sur le client.
- Guide d'essai de #10 : publier un Verdict sur alice/notes#2 (la #1 porte une Pending d'alice : 422 attendu).
- Q2 (éditeur par défaut sous Windows) dans `docs/questions-ouvertes.md`, à trancher après l'essai réel de #9.
- Largeur : grappes heuristiques (ZWJ, largeur nulle), pas la segmentation Unicode complète.
- `error_message` : le 401 n'a pas le préfixe « Cannot … » des autres cas.
- `RecordedRequest` du faux serveur sans en-têtes.
- Restauration du terminal (et suspension pour l'éditeur) : à essayer par l'utilisateur dans un vrai terminal,
  Windows compris.
- Retours sur les agents pour la rétro : `docs/retours-agents.md`.

## Skills suggérés

- `code-review` (mattpocock) avec `relecteur` pour L7 ; agent `plateforme` si le workflow de release échoue.
- `handoff` (local) en fin de session ; `retro` (local) quand l'utilisateur la demande.
