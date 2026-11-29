# Zettui v0.8.4 — Release checklist

Run on the exact candidate; unchecked items are not claims of success.

## Automated gates

```bash
cargo fmt --all
cargo fmt --all -- --check
cargo check --locked
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
python3 -B scripts/test-graph-cache.py
python3 -B scripts/test-analytics-web.py
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items --locked
cargo build --release --locked
./target/release/zettui --version
./target/release/zettui --check-config
git diff --check
```

The analytics browser test needs Python Playwright and Chromium (system Chromium or the Playwright-managed browser). See [Development](DEVELOPMENT.md). It is not a native GTK test.

- [ ] All gates pass; the version is `zettui 0.8.4`.
- [ ] Verify the declared Rust 1.88 minimum against the lockfile, or record it as unverified.
- [ ] No legacy terminal analytics dashboard files or references under `src/`.
- [ ] CI and static Linux packaging pass on the exact main commit.

## Interactive checks

- [ ] F10, `:analytics`, `:stats` and F8 open the graphical dashboard; Overview, Month and Year, refresh, themes, goals, all daily counters and keyboard navigation work. Verify pending edits, empty/corrupt statistics, close/reopen, missing runtime and graph coexistence.
- [ ] Mouse cursor placement works in Normal/Insert mode with wrapped text, Unicode, scrolling and resized panes.
- [ ] All bracket/quote pairs, closer skipping, empty-pair Backspace, undo and `[[` completion work. Directory previews obey visibility and sorting without stealing focus.
- [ ] Plain, cross-note heading, same-note heading, block ID and alias links work; outgoing links, backlinks, Ctrl+T, unsaved buffers, ambiguous/missing targets and graph edges behave correctly. See [Note linking](NOTE-LINKING.md).
- [ ] Repeat relevant [graph](RELEASE-CHECKLIST-0.8.3.md), [editor/export](RELEASE-CHECKLIST-0.8.2.md) and [statistics transfer](RELEASE-CHECKLIST-0.7.14.md) regressions. Record physical multi-computer, COSMIC and other environment-dependent tests not performed.

## Publishing

Commit, rebase onto main, fast-forward merge and push. Wait for CI on the exact main commit before tagging `v0.8.4`. Push the annotated tag to trigger Linux Release, then verify the published archives, `.deb`, `.rpm`, PKGBUILD and SHA256SUMS. Delete merged branches after verification.
