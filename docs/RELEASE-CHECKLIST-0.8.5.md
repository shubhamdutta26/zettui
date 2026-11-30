# Zettui v0.8.5 — Release checklist

Run on the exact release candidate. Unchecked items are not claims of success.

## Automated gates

```bash
cargo fmt --all -- --check &&
cargo check --locked &&
cargo test --locked &&
cargo clippy --all-targets --locked -- -D warnings &&
python3 -B scripts/test-graph-cache.py &&
python3 -B scripts/test-analytics-web.py &&
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items --locked &&
cargo build --release --locked &&
./target/release/zettui --version &&
./target/release/zettui --check-config &&
git diff --check
```

The analytics browser test requires Playwright and Chromium; see [Development](DEVELOPMENT.md).

- [ ] All automated gates pass and the version is `zettui 0.8.5`.
- [ ] Rust 1.88 minimum verified or explicitly recorded as unverified.
- [ ] CI and Linux package validation pass on the exact main commit.

## Interactive checks

- [ ] Conceal matched inline delimiters on inactive lines without adding spaces; reveal them on the active line in Normal and Insert modes and during Visual selection. Verify literal whitespace, unmatched delimiters, inline code and fenced code.
- [ ] Move the cursor by keyboard and mouse across concealed text, wrapped lines, Unicode and scrolled panes; check search highlights, resizing and undo. Save/reopen and confirm source remains unchanged by rendering.
- [ ] YAML titles appear in browser labels, previews and tabs; absent/invalid titles fall back to filenames. Test duplicate titles and actual-path operations (links, rename, move and open).
- [ ] With sessions enabled, restore the last directory across clean exit/startup; test separate workspaces, deleted directories and disabled restoration.
- [ ] With shared statistics sync enabled, test startup import, manual sync and clean-exit publication using isolated states; test duplicate imports, unavailable directories and unchanged snapshots. Keep live state files separate. Verify two physical computers if available; otherwise record as deferred.
- [ ] Run relevant regressions from [v0.8.4](RELEASE-CHECKLIST-0.8.4.md), including graphical analytics, graph, anchors and editor behavior. Record COSMIC and other environment-dependent checks not performed.

## Publishing

Commit, rebase onto main, fast-forward merge and push. Confirm CI on that exact main commit before pushing annotated tag `v0.8.5`. Verify GitHub release archives, Debian/RPM packages, PKGBUILD and SHA256SUMS. Delete merged branches after validation.
