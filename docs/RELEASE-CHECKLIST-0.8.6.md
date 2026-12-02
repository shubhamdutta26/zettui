# Zettui v0.8.6 — Release checklist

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

- [ ] All gates pass and the version is `zettui 0.8.6`.
- [ ] Rust 1.88 minimum verified or explicitly recorded as unverified.
- [ ] CI and Linux package validation pass on the exact main commit.

## Interactive checks

- [ ] Complete the [daily notes validation checklist](DAILY-NOTES-VALIDATION.md).
- [ ] Confirm calendar and editor colors follow the active theme, including live system theme changes when supported by the environment.
- [ ] Confirm ordinary snippets, note creation, links, buffers and writing analytics continue to work.
- [ ] Run relevant [v0.8.5 regression checks](RELEASE-CHECKLIST-0.8.5.md); record any deferred environment-dependent manual checks, including COSMIC and physical multi-computer sync.

## Publishing

Commit, rebase onto main if needed, fast-forward merge and push. Confirm CI on that exact main commit before pushing annotated tag `v0.8.6`. Verify GitHub release archives, Debian/RPM packages, PKGBUILD and SHA256SUMS. Delete merged branches after validation.
