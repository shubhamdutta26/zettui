# Zettui v0.8.7 — Release checklist

Run on the exact release candidate. Unchecked items are not claims of success.

## Automated gates

```bash
cargo fmt --all -- --check &&
cargo check --locked &&
cargo test --locked &&
cargo clippy --all-targets --locked -- -D warnings &&
cargo test --locked --test statistics_git_stow -- --ignored &&
python3 -B scripts/test-graph-cache.py &&
python3 -B scripts/test-analytics-web.py &&
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items --locked &&
cargo build --release --locked &&
./target/release/zettui --version &&
./target/release/zettui --check-config &&
git diff --check
```

The handoff test uses Git and GNU Stow in temporary directories with a local bare remote; it does not touch personal dotfiles. The browser test needs Playwright and Chromium; see [Development](DEVELOPMENT.md). Run both explicitly before release; CI also runs them.

- [ ] All gates pass; version is `zettui 0.8.7`.
- [ ] Rust 1.88 minimum verified or explicitly recorded as unverified.
- [ ] CI and Linux package validation pass on the exact main commit.

## Interactive validation

- [ ] In a disposable vault, write words, delete some and check F10 Overview, Month and Year, goals and deletion counts; refresh and switch themes.
- [ ] Quit/reopen and verify the same totals. Confirm no change on a quit with no edits.
- [ ] Confirm `--stats-path` points to the expected file and legacy sync commands are rejected.
- [ ] With Zettui closed, Stow the JSON using the [writing analytics guide](WRITING-ANALYTICS.md). Write again, exit, verify the link remains a symlink and the dotfiles JSON is updated. Ensure the lock file is ignored.
- [ ] On two physical PCs, close/push on A, pull/open on B, verify history, write and return to A; totals increase once and symlinks remain intact. Record if deferred.
- [ ] If using the separate manual Zettlr synchronization script, close both apps before syncing. Verify one handoff in each direction and a repeated no-op sync. Do not point both apps to one live file.
- [ ] Recheck daily notes, ordinary editing, graph and theme changes; record environment-dependent checks not run.

## Publishing

Commit, fast-forward merge to main (rebase first if needed) and push. Confirm CI on that exact main commit before pushing annotated tag `v0.8.7`. Verify GitHub release archives, Debian/RPM packages, PKGBUILD and SHA256SUMS. Delete merged feature branches after validation.
