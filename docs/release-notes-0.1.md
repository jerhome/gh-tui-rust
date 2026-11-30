# ghu 0.1

First release of `ghu`, a terminal client for GitHub: browse your repositories and their pull requests, read
diffs and conversations, and review (comment, approve, request changes).

Authentication uses the token of [gh](https://cli.github.com/) (`GH_TOKEN`, `GITHUB_TOKEN` or `gh auth token`).
Nothing is stored by the application. Every action that publishes on GitHub (comment, review) asks for a
confirmation first.

## Assets

- `ghu-0.1.0-x86_64-unknown-linux-gnu.tar.gz`
- `ghu-0.1.0-x86_64-pc-windows-msvc.zip`
- `ghu-0.1.0-aarch64-apple-darwin.tar.gz`
- `SHA256SUMS`: check with `sha256sum --check SHA256SUMS`.

The final release publishes the very same archives as the release candidate that was tried by hand: nothing is
rebuilt between the two.

## Tested platforms

- Linux (WSL): full manual trial on the release-candidate assets before the final release. The Linux binary is
  built on Ubuntu 22.04 (glibc 2.35 or newer needed).
- Windows (x86_64) and macOS (Apple Silicon): **built by CI but never tried by hand.** Tests run in CI on both;
  expect rough edges.

## Known limits of 0.1

None is blocking.

- Text width uses heuristic grapheme clusters (ZWJ, zero width), not full Unicode segmentation: the cursor may be
  off with wide characters.
- The message of a 401 error does not start with "Cannot ..." like the other errors.
- While typing a text, the help (`F1`) also lists the global keys, among them `q Quit`, which does nothing there.
- `ghu` removes its temporary file `ghu-*.md` after the external editor; on one trial two such files were left in
  the temporary directory (cause not found). They hold the text that was edited.
- With an editor that does not wait (VS Code without `--wait`), the notice "The editor returned at once" may not
  show; use `code --wait`.
