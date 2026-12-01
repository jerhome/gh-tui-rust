# Questions ouvertes

Seul endroit des questions à l'utilisateur. Chaque question : contexte, recommandation, défaut appliqué en attendant.
Une question répondue est déplacée en bas avec sa réponse et sa date.

## En attente

- Q2 (ADR 0003, § 5, 2026-11-27) — Éditeur par défaut sous Windows : si l'essai réel confirme que le Notepad à onglets
  de Windows 11 rend la main tout de suite, faut-il le retirer (et exiger `VISUAL` ou `EDITOR`) ?
  Recommandation et défaut appliqué : garder notepad avec la notice `ReturnedAtOnce`, trancher après l'essai réel.
  2026-11-30 : pas d'essai Windows pour la 0.1 (décision de l'utilisateur) → Q2 reste ouverte, le défaut est livré.

- Q3 (ADR 0003, § 10, 2026-11-30) — Aide pendant une saisie (texte d'un Comment ou d'une Review, filtre `/`,
  invite `o`) : elle montre aussi la table globale, qui annonce `q Quit` (sans effet quand un texte est en cours)
  et `? / F1` (alors que `?` y est un caractère) ; le pied de page dit `? help · q quit` pendant la frappe.
  Recommandation : pendant une saisie, n'y montrer que `F1`, `Esc` et `Ctrl-C` (pied de page `F1 help`).
  Défaut appliqué : inchangé en rc.2.

## Répondues

- 2026-12-01 — Q4 (ADR 0004, fait 2) : texte d'une Review sans Verdict (`s`). La doc de GitHub dit `body`
  « **Required** » pour `COMMENT`, même avec des Line comments ; la spec #14 (stories 30-31) le voulait facultatif.
  Réponse : texte obligatoire (défaut confirmé) ; `s` refuse un texte blanc avec `A review without verdict needs a
  text.` Écart avec la spec tracé ici.
- 2026-12-01 — Line comments écrits sur des commits différents (ADR 0004 § 5). La spec #14 recommandait de refuser
  la publication en disant lesquels réécrire ou supprimer (option B). Réponse : option A, avec relecture. Tous les
  Unpublished line comments d'une PR sont sur un seul commit. Une fois la PR changée, `c` est refusé tant qu'ils ne
  sont pas publiés (avec leur commit) ou jetés (jeter = revenir à la liste des PRs, avec confirmation). Le Diff les
  montre en lecture seule sous l'en-tête de leur fichier (`Written on <short>, line <n>:`). Le guide d'essai et le
  message 422 disent comment les jeter. Écart avec la spec tracé ici.
- 2026-11-26 — Nom : `gh-tui-rust` ; exécutable court (`gtr` ou autre). Repo public. Jeton de `gh`.
  Agents : ceux d'agents-home seulement.
- 2026-11-26 — Exécutable `ghu`. Repos : les tiens + collaborateur + organisations + saisie libre `owner/repo`.
  Commentaire général d'abord, commentaires de ligne à la version suivante. Diff dans la TUI. Linux/WSL + Windows.
  Plus tard : écran « mes PRs », échelle, fils de discussion.
- 2026-11-26 16:59 — Q1 : interface en anglais (défaut confirmé). Choix de l'ADR 0002 confirmés : filtre ouvert par `/` ;
  `o` + `owner/name` épingle toujours le repo ; dates des PRs en AAAA-MM-JJ UTC.
