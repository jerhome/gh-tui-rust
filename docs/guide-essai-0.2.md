# Guide d'essai réel — ghu 0.2 (commentaires sur une ligne)

Essai par l'utilisateur sur Linux/WSL, contre le vrai GitHub, sur un dépôt d'essai à lui et une PR d'essai. Il ne
couvre que ce que les tests automatiques ne voient pas : ce que GitHub accepte et affiche, le rendu dans un vrai
terminal, l'éditeur. Les autres cas (refus sur PR fermée, confirmation de sortie, erreurs 422 et 500, Approve avec
des Line comments…) sont vérifiés contre le faux serveur par les tests.

Règles :

- **Cet essai publie sur le vrai GitHub**, seulement sur le dépôt d'essai ci-dessous, jamais sur celui d'un autre.
- Une étape KO est notée dans la fiche (message exact, capture si possible) ; on ne la corrige pas pendant l'essai.
- Un « Line comment » est un commentaire sur une ligne du diff. Il est « gardé » (marque `■`) tant qu'il n'est pas
  publié, « publié » (marque `•`) ensuite.
- Les messages cités apparaissent en **pied de page** (dernière ligne de l'écran), sauf mention contraire.

## 0. Build essayé et préparation

À remplir dans la fiche avant de commencer : lien de l'exécution GitHub Actions, commit, SHA-256 de `ghu` (Linux).
Télécharger l'archive et `SHA256SUMS` dans un dossier vide, puis :

```fish
sha256sum --ignore-missing --check SHA256SUMS   # la ligne de l'archive doit dire : OK
tar -xzf ghu-0.2.0-x86_64-unknown-linux-gnu.tar.gz
sha256sum ghu-0.2.0-x86_64-unknown-linux-gnu/ghu   # à reporter dans la fiche
```

Dépôt et PR d'essai (un dépôt à vous, de préférence vide ou jetable ; `<repo>` est son nom). Remplacer
`ghu-0.2.0-…` par le dossier réel si le numéro de version diffère :

```fish
set -x GH_TOKEN (gh auth token)   # seulement pour git et gh ci-dessous ; ghu lira le jeton de gh lui-même
cd (mktemp -d)
gh repo clone <vous>/<repo>; and cd <repo>
printf 'un\ndeux\ntrois\nquatre\ncinq\nsix\n' > essai-ghu.txt
git add essai-ghu.txt; and git commit -m "Base de l'essai ghu"; and git push origin HEAD
git switch -c essai-ghu-0-2
printf 'un\nDEUX modifié\ntrois\ncinq\nsix\nsept ajouté\n' > essai-ghu.txt
git commit -am "Change pour l'essai ghu"; and git push -u origin essai-ghu-0-2
gh pr create --title "Essai ghu 0.2" --body "PR d'essai, à fermer après l'essai"
set -e GH_TOKEN
```

Noter le numéro de la PR dans la fiche : c'est la **PR d'essai**, `#N` ci-dessous. Elle a un fichier,
`essai-ghu.txt`, avec une ligne modifiée (`DEUX modifié`), une ligne retirée (`quatre`) et une ligne ajoutée
(`sept ajouté`). C'est votre propre PR : Approve et Request changes n'y sont pas offerts, c'est normal.

Lancer `ghu` contre le vrai GitHub (aucune variable du faux serveur) :

```fish
set -e GHU_API_URL GH_TOKEN GITHUB_TOKEN
set -gx VISUAL nano   # l'éditeur de l'étape 3
./ghu-0.2.0-x86_64-unknown-linux-gnu/ghu
```

## 1. Ouvrir le Diff et l'aide (PR d'essai #N)

1. `o`, taper `<vous>/<repo>`, `Enter` : la liste des PRs s'ouvre. `Enter` sur `#N` : le détail ; sa ligne
   d'actions dit `c Comment · d Diff · Verdicts are not offered on your own PR.`
2. `d` : le Diff de `essai-ghu.txt`. Attendu : la ligne `+DEUX modifié` en vert, `-quatre` en rouge, une rangée
   surlignée (le curseur) sur la première ligne du patch.
3. `j` / `k` et `PgDn` / `PgUp`. Attendu : le surlignage suit, ligne par ligne ; il s'arrête au début et à la
   fin du patch.
4. `?` puis `F1` (`F1` ferme l'aide ouverte par `?`). Attendu : la fenêtre « Keys » liste, entre autres, `c`
   `Comment this line` et `s` `Submit review`, lisibles sans texte coupé dans votre terminal.

## 2. Garder des Line comments (PR d'essai #N)

1. Curseur sur `+DEUX modifié`, `c`. Attendu : écran dont le titre finit par `Line comment ·
   essai-ghu.txt:2`, aide en bas `Ctrl-S keep · Ctrl-E editor · Esc cancel · F1 help`. Taper `Commentaire sur la
   ligne 2`, puis `Ctrl-S`.
   Attendu : retour au Diff, `Line comment saved, not published yet.`, une marque `■` à côté de la ligne et le
   texte sous la ligne, en jaune.
2. Même chose sur `-quatre` (ligne retirée) avec le texte `Pourquoi retirer quatre ?`. Attendu : le titre finit par
   `(removed line)`.
3. Aller sur la liste des fichiers : `■2` apparaît devant `essai-ghu.txt`. `Esc` : le détail dit
   `2 unpublished line comments`, en jaune.
4. Sur github.com, page de la PR, onglet « Files changed ». Attendu : **aucun** commentaire (rien n'est parti).
5. Rendu : les marques `■`, le jaune et le texte sous la ligne sont lisibles dans votre terminal (notez le
   terminal et son thème dans la fiche si un élément est invisible ou illisible).

## 3. Éditeur externe (PR d'essai #N)

1. `c` sur `sept ajouté`, `Ctrl-E`. Attendu : nano s'ouvre sur un fichier `ghu-….md`. Écrire `Écrit dans nano`,
   `Ctrl-O`, `Enter`, `Ctrl-X`. Attendu : retour dans `ghu`, texte `Écrit dans nano`, écran redessiné sans
   débris. `Ctrl-S`. Attendu : `■3` sur le fichier.
2. `ls /tmp/ghu-*.md` dans un autre terminal. Attendu : aucun fichier.

## 4. Publier la Review (PR d'essai #N)

1. `s`. Attendu : écran de saisie titré `… · Review: no verdict`. `Ctrl-S` sans texte : `A review without verdict
   needs a text.`
2. Taper `Revue d'essai`, `Ctrl-S`. Attendu : l'écran de confirmation montre le texte et les 3 Line comments avec
   leur fichier ; rien n'est parti (vérifier sur github.com si vous voulez : aucun commentaire).
3. `y`. Attendu : `Review published: 3 line comments.`, le détail est rechargé ; la conversation montre votre
   revue avec `· 3 line comments` ; plus de ligne `unpublished line comments`.
4. Sur github.com, onglet « Files changed » et « Conversation ». Attendu : **un seul** passage de revue, état
   « commented », avec 3 commentaires : sur `DEUX modifié` (côté droit, ligne 2), sur `quatre` (côté gauche, la
   ligne supprimée, pas sur une autre) et sur `sept ajouté` (côté droit, ligne 6). Chaque texte est exact et
   aucune revue « en attente » (Pending) n'est restée.
5. Retour au Diff (`d`). Attendu : une marque `•` à côté des 3 lignes, avec `@vous · <date>` et le texte sous la
   ligne. `c` sur la ligne 2, écrire `Un deuxième`, `Ctrl-S` : la ligne montre `•` et `■` ensemble, les deux
   textes sous la ligne, le publié d'abord.

## 5. Un vrai push et Outdated (PR d'essai #N)

Dans un autre terminal, depuis le dossier cloné à l'étape 0 (avec le deuxième commentaire de 4.5 encore gardé) :

```fish
set -x GH_TOKEN (gh auth token)
printf 'un\nDEUX modifié encore\ntrois\ncinq\nsix\nsept ajouté\n' > essai-ghu.txt
git commit -am "Deuxième change pour l'essai ghu"; and git push
set -e GH_TOKEN
```

1. Dans `ghu` (Diff), `r`. Attendu : le bandeau `The PR changed since you wrote 1 line comment…` ; le Line
   comment gardé est montré en lecture seule sous l'en-tête du fichier, avec `Written on <commit>, line 2:` ;
   `c` est refusé avec un message.
2. Les Line comments publiés : GitHub garde ceux dont la ligne n'a pas changé (lignes 6 et la supprimée) et marque
   Outdated celui de la ligne 2. Attendu dans `ghu` : une note `1 outdated line comment not shown.` sous
   l'en-tête du fichier, les deux autres `•` toujours à leur ligne. Comparer avec la page « Files changed » de
   GitHub et noter tout écart.
3. `Esc` (détail), `s`, taper `Revue sur l'ancien commit`, `Ctrl-S`, `y`. Attendu, au choix (noter lequel) :
   soit la publication réussit (le commentaire apparaît sur GitHub, sur l'ancien commit), soit un message commençant
   par `GitHub refused the review (422)` et le Line comment reste gardé. Dans les deux cas, rien n'est perdu ni
   publié deux fois.

## 6. Nettoyage

1. Dans `ghu`, `q` (si `Discard … ? y / n` apparaît, `y`). Relancer `ghu` : le repo ouvert avec `o` est épinglé
   (`[pinned]`) ; `u` dessus, puis `q`.
2. `ls /tmp/ghu-*.md`. Attendu : aucun fichier.
3. Fermer la PR et supprimer la branche : `gh pr close N --delete-branch` (avec `GH_TOKEN` comme plus haut).

## Limites connues (à ne pas noter comme défauts)

- `Ctrl-C` quitte tout de suite, sans demander, même avec des Line comments gardés.
- Rien n'est écrit sur le disque : quitter `ghu` (même après `y`) perd les Line comments gardés.
- Pas de plages de lignes, pas de réponse à un fil de discussion ; un Line comment porte sur une seule ligne.
- `s` demande un texte (GitHub refuse une revue sans verdict et sans texte).
- Une seule version de la PR à la fois : si la PR change, les Line comments gardés sont relus en lecture seule et
  « jeter » revient à la liste des PRs (`q` ou `Esc` depuis le détail, avec la question `Discard …`).
- Un Line comment gardé dont la ligne n'est plus dans le patch n'est pas dessiné, mais il reste compté (`■<n>`,
  détail) et part avec la Review.
- Le faux serveur des tests rend Outdated tout Line comment après un push ; le vrai GitHub garde ceux dont la
  ligne n'a pas changé (étape 5.2 : c'est le vrai GitHub qui fait foi).
