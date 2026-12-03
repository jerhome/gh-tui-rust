# Guide d'essai réel — ghu 0.2 (commentaires sur une ligne)

Essai par l'utilisateur sur Linux/WSL, contre le vrai GitHub, sur un dépôt d'essai à lui et une PR d'essai. Il ne
couvre que ce que les tests automatiques ne voient pas : ce que GitHub accepte et affiche, le rendu dans un vrai
terminal, l'éditeur. Les autres cas (refus sur PR fermée, confirmation de sortie, erreurs 422 et 500, Approve avec
des Line comments, bornes du curseur…) sont vérifiés contre le faux serveur par les tests.

Règles :

- **Cet essai publie sur le vrai GitHub**, seulement sur le dépôt d'essai ci-dessous, jamais sur celui d'un autre.
- Une étape KO est notée dans la fiche (message exact, capture si possible) ; on ne la corrige pas pendant l'essai.
- Un « Line comment » est un commentaire sur une ligne du diff. Il est « gardé » (marque `■`) tant qu'il n'est pas
  publié, « publié » (marque `•`) ensuite.
- Le « patch » est le texte du diff d'un fichier : les lignes `+` ajoutées, `-` retirées et celles qui entourent.
- « Outdated » (périmé) : GitHub marque ainsi un commentaire dont la ligne a changé depuis.
- Les messages cités apparaissent en **pied de page** (dernière ligne de l'écran), sauf mention contraire.
- La liste des fichiers est la colonne de gauche du Diff, toujours visible.

## 0. Préparation

À remplir dans la fiche : lien de l'exécution GitHub Actions, commit, SHA-256 de `ghu` (Linux). Télécharger
l'archive et `SHA256SUMS` dans un dossier vide, puis (remplacer le numéro de version par le vrai) :

```fish
sha256sum --ignore-missing --check SHA256SUMS   # la ligne de l'archive doit dire : OK
tar -xzf ghu-<version>-x86_64-unknown-linux-gnu.tar.gz
sha256sum ghu-<version>-x86_64-unknown-linux-gnu/ghu   # à reporter dans la fiche
```

**Compte GitHub.** L'essai publie avec votre compte personnel, or le compte actif de `gh` peut être un autre.
Fixer le jeton pour toute la session, puis contrôler :

```fish
set -gx GH_TOKEN (gh auth token -u <votre-compte-perso>)
gh api user -q .login
```

Le login affiché doit être exactement votre compte personnel. **Sinon, s'arrêter** : ne rien publier et le noter
dans la fiche.

**PR d'essai.** Dépôt à vous, de préférence jetable (`<repo>` est son nom) :

```fish
cd (mktemp -d)
gh repo clone <votre-compte-perso>/<repo>; and cd <repo>
printf 'un\ndeux\ntrois\nquatre\ncinq\nsix\n' > essai-ghu.txt
git add essai-ghu.txt; and git commit -m "Base de l'essai ghu"; and git push origin HEAD
git switch -c essai-ghu-0-2
printf 'un\nDEUX modifié\ntrois\ncinq\nsix\nsept ajouté\n' > essai-ghu.txt
git commit -am "Change pour l'essai ghu"; and git push -u origin essai-ghu-0-2
gh pr create --title "Essai ghu 0.2" --body "PR d'essai, à fermer après l'essai"
```

Noter dans la fiche le numéro de la PR : c'est la **PR d'essai**, `#N` ci-dessous. Son fichier `essai-ghu.txt`
a une ligne modifiée (`DEUX modifié`), une ligne retirée (`quatre`) et une ligne ajoutée (`sept ajouté`). C'est
votre propre PR : Approve et Request changes n'y sont pas offerts, c'est normal.

Lancer `ghu` contre le vrai GitHub (le jeton est celui fixé plus haut) :

```fish
set -e GHU_API_URL GITHUB_TOKEN
set -gx VISUAL nano   # l'éditeur de l'étape 5
./ghu-<version>-x86_64-unknown-linux-gnu/ghu
```

Puis `o`, `<votre-compte-perso>/<repo>`, `Enter`, `Enter` sur `#N`.

## Vérifications (PR d'essai #N)

1. **Diff.** `d`. Attendu, dans votre terminal : `+DEUX modifié` en vert, `-quatre` en rouge, une rangée
   surlignée (le curseur) ; `j` / `k` la déplacent ligne par ligne.
2. **Aide.** `?`. Attendu : la fenêtre « Keys » montre `c` `Comment this line` et `s` `Submit review`,
   rien de coupé. `?` la ferme.
3. **Deux commentaires gardés.** Curseur sur `+DEUX modifié`, `c`, taper `Commentaire sur la ligne 2`,
   `Ctrl-S`. Attendu : retour au Diff et `Line comment saved, not published yet.` Puis sur `-quatre` : `c`,
   `Pourquoi retirer quatre ?`, `Ctrl-S` (le titre de l'écran de saisie finit par `(removed line)`).
4. **Rendu.** Attendu : une marque `■` à côté des deux lignes, le texte en jaune sous chacune, `■2` devant
   `essai-ghu.txt` dans la liste des fichiers. Noter dans la fiche votre terminal et son thème, surtout si une
   marque ou le jaune est invisible ou illisible.
5. **Éditeur.** Curseur sur `+sept ajouté`, `c`, `Ctrl-E`. Attendu : nano s'ouvre sur un fichier `ghu-….md`.
   Écrire `Écrit dans nano`, `Ctrl-O`, `Enter`, `Ctrl-X`. Attendu : retour dans `ghu`, texte `Écrit dans
   nano`, écran redessiné sans débris. `Ctrl-S` : `■3` sur le fichier.
6. **Publier.** `s`, taper `Revue d'essai`, `Ctrl-S`, vérifier ce que la confirmation montre, `y`.
   Attendu : `Review published: 3 line comments.`, le détail est rechargé.
7. **Sur github.com** (PR d'essai, « Conversation » et « Files changed »). Attendu : **une seule** revue (état
   « commented ») avec 3 commentaires, chacun à la bonne ligne et du bon côté : `DEUX modifié` et `sept ajouté`
   à droite, `quatre` (la ligne supprimée) à gauche ; aucune revue en attente (Pending).
8. **Retour au Diff** (`d`). Attendu : une marque `•` et `@<vous> · <date>` avec le texte sous les 3 lignes.
   Puis `c` sur la ligne `DEUX modifié`, `Un deuxième`, `Ctrl-S` : la ligne montre `•` et `■`.
9. **Un vrai push.** Dans un autre terminal, dans le dossier cloné :

   ```fish
   printf 'un\nDEUX modifié encore\ntrois\ncinq\nsix\nsept ajouté\n' > essai-ghu.txt
   git commit -am "Deuxième change pour l'essai ghu"; and git push
   ```

   Dans `ghu` (Diff), `r`. Attendu : le bandeau `The PR changed since you wrote 1 line comment…` ; le commentaire
   gardé relu, en lecture seule, sous l'en-tête du fichier (`Written on <commit>, line …:`). Comparer avec la
   page « Files changed » : `ghu` doit montrer la même chose que GitHub pour les commentaires Outdated (une note
   `<k> outdated line comments not shown.` sous l'en-tête du fichier, et les `•` des autres). Noter tout écart.
10. **Publier sur l'ancien commit.** `Esc` (détail), `s`, `Revue sur l'ancien commit`, `Ctrl-S`, `y`.
    Attendu : la publication réussit (`Review published: 1 line comment.`) ; sur GitHub, le commentaire peut être
    marqué Outdated. Un message `GitHub refused the review (422)` est un **KO** : le noter avec son texte exact.

## Nettoyage

1. `q` dans `ghu` (si `Discard … ? y / n` apparaît, `y`).
2. Fermer la PR et supprimer la branche : `gh pr close N --delete-branch`. Puis `set -e GH_TOKEN VISUAL`.
3. `ls /tmp/ghu-*.md`. Attendu : aucun fichier.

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
  ligne n'a pas changé (étape 9 : c'est le vrai GitHub qui fait foi).
