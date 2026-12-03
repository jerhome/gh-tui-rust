# ghu 0.2

Line comments: comment one line of a pull request's diff, keep several comments unpublished while you read, then
publish them all in a single review.

Authentication is unchanged: the token of [gh](https://cli.github.com/) (`GH_TOKEN`, `GITHUB_TOKEN` or
`gh auth token`). Nothing is stored by the application. Every action that publishes on GitHub asks for a
confirmation first.

## What is new

- In the Diff, a line cursor (`Up/k`, `Down/j`, `PgUp`, `PgDn`) and `c` to write a Line comment on the
  line under it (added, removed or context line). `Ctrl-S` keeps it, unpublished: nothing is sent.
- Unpublished line comments are marked `■` in the margin, their text is shown under the line, and their number
  appears in the file list (`■<n>`) and on the detail. `c` on a commented line edits it; an empty text removes it.
- `s` (detail and Diff) publishes them in one review without verdict, after a confirmation that counts them.
  Approve and Request changes take them along too.
- Published Line comments are shown under their line (`•`), and reviews made of Line comments appear in the
  conversation with their count.
- Leaving with unpublished Line comments (`q`, or back to the pull request list) asks first:
  `Discard <n> unpublished line comments? y / n`.
- If the pull request changes while you write, a banner says so; the unpublished Line comments are shown read-only
  and published on the commit they were written on.

## Assets

- `ghu-0.2.0-x86_64-unknown-linux-gnu.tar.gz`
- `ghu-0.2.0-x86_64-pc-windows-msvc.zip`
- `ghu-0.2.0-aarch64-apple-darwin.tar.gz`
- `SHA256SUMS`: check with `sha256sum --check SHA256SUMS`.

The final release publishes the very same archives as the release candidate that was tried by hand: nothing is
rebuilt between the two.

## Tested platforms

- Linux (WSL): manual trial on the release-candidate assets, against the real GitHub, before the final release.
  The Linux binary is built on Ubuntu 22.04.
- Windows (x86_64) and macOS (Apple Silicon): **built by CI but never tried by hand.** Tests run in CI on both.

## Known limits of 0.2

- `Ctrl-C` quits at once, without asking, even with unpublished Line comments.
- Nothing is written to disk: quitting `ghu` loses the unpublished Line comments.
- No line ranges, no replies to a discussion thread; a Line comment is on one line.
- `s` needs a text (GitHub refuses a review without verdict and without text).
- One version of the pull request at a time: if it changes, the unpublished Line comments are read-only until they
  are published or discarded.
- An unpublished Line comment whose line is no longer in the patch is not drawn, but it is still counted and
  published.
- The limits of 0.1 still hold (text width heuristics, 401 message, `q Quit` in the help while typing, editor
  without `--wait`).
