# Development

Use a feature branch and commit focused changes. Run from the repository root:

```bash
cargo fmt --all
cargo fmt --all -- --check
cargo check --locked
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
cargo build --release --locked
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items --locked
git diff --check
```

`Cargo.lock` is committed; `target/` and `dist/` are generated and ignored. `cargo clean` removes build artifacts, not source. Test interactive changes in a disposable vault, including unsaved changes, search, Unicode, themes and terminal resizing. Rust 1.88 is declared in the manifest; the current CI uses stable Rust and the exact minimum remains to be verified against the lockfile. CI also tests static Linux packages and their CLI on pull requests, main and manual runs; see the [release checklist](RELEASE-CHECKLIST-0.7.15.md).

For documentation changes, compare CLI flags against `src/cli.rs`, Ex commands and key scopes against `src/commands.rs`,
modal behavior against `src/app/`, and configuration against `src/config.rs`
and the settings types. Update the example configuration and relevant guides
when behavior changes. Record actual test results separately from planned checks.

Keep comments focused on invariants, edge cases and design decisions. Historical lessons are retained as historical records, not current setup instructions.

For the Intelligent Navigation integration and terminal smoke tests, see [Navigation regression checklist](NAVIGATION-TESTS.md). Use it for navigation regressions in subsequent releases as well. See also the [v0.7.13](RELEASE-CHECKLIST-0.7.13.md) and [v0.7.14](RELEASE-CHECKLIST-0.7.14.md) checklists for historical and reusable test procedures. Sequential single-file transfer still needs validation on separate physical computers.

For daily-note changes, also run the [daily notes validation checklist](DAILY-NOTES-VALIDATION.md).

For the current release, run the [v0.8.7 release checklist](RELEASE-CHECKLIST-0.8.7.md), including graph-cache and graphical analytics browser tests and manual GTK/WebKit checks. The [v0.8.3](RELEASE-CHECKLIST-0.8.3.md) checklist remains a graph regression reference. The [v0.8.2](RELEASE-CHECKLIST-0.8.2.md) checklist remains a regression reference. The [v0.8.1](RELEASE-CHECKLIST-0.8.1.md) and [v0.8.0](RELEASE-CHECKLIST-0.8.0.md) checklists remain historical references.

The isolated Git/Stow integration test requires Git and GNU Stow: `cargo test --locked --test statistics_git_stow -- --ignored`. It uses only temporary directories.

For the headless analytics browser test, install test-only dependencies in a virtual environment:

```bash
python3 -m venv /tmp/zettui-test-venv
/tmp/zettui-test-venv/bin/python -m pip install playwright==1.57.0
/tmp/zettui-test-venv/bin/python -m playwright install chromium
/tmp/zettui-test-venv/bin/python -B scripts/test-analytics-web.py
```

Set `CHROMIUM_PATH` if using a system browser at a nonstandard path. These dependencies are not needed to run Zettui.
