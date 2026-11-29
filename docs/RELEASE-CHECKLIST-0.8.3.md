# Zettui v0.8.3 — Release checklist

Run on the exact release candidate. Unchecked items are not claims of success.

## Automated gates

```bash
cargo fmt --all
cargo fmt --all -- --check
cargo check --locked
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
python3 -B scripts/test-graph-cache.py
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --document-private-items --locked
cargo build --release --locked
./target/release/zettui --version
./target/release/zettui --check-config
git diff --check
```

- [ ] All commands pass; the binary reports `zettui 0.8.3`.
- [ ] CI passes on the exact main commit, including static Linux packaging and checksum checks.
- [ ] Verify the declared Rust 1.88 minimum against the lockfile or record it as unverified.

## Graph regression checks

Use a disposable Markdown vault containing linked notes, ambiguous names, isolated notes, folders and YAML tags.

- [ ] `:graph` / F8 opens a separate window; `:graph local` / F8 centers the open or selected Markdown note. Missing runtime and non-graphical sessions produce an error without stopping the editor.
- [ ] Empty vault, isolated center, multiple components, duplicate links, case-colliding names, Unicode, and titles containing HTML markup behave correctly.
- [ ] Local depth 1–5, folder and root-only filters, tag and untagged filters, isolates and component filters combine correctly. Search, recenter, Global and Clear filters work.
- [ ] Light/dark themes, resize, zoom, pan, labels, hover, node drag, Fit and Escape work in actual GTK/WebKit, including a tiling Wayland compositor.
- [ ] Elastic plays on fresh and cached opening with Motion on. Replay enables Motion, overshoots and restores exact coordinates. Motion off, system reduced motion, and interrupting replay with zoom, filter or dragging behave correctly. Layout stops rendering when idle.
- [ ] Open note returns to the original editor and preserves unsaved buffers; selection waits for modal input to finish. Missing/replaced targets are rejected. Repeated open/close and simultaneous requests do not create duplicate windows in the same session.
- [ ] Cache hit, topology change, corrupt or unwritable cache, and a synthetic large vault behave correctly. Measure actual indexing, first-open, and cached-open times separately if publishing performance figures.
- [ ] Re-run earlier editor, navigation, export and statistics checks (see [v0.8.2](RELEASE-CHECKLIST-0.8.2.md) and [v0.8.1](RELEASE-CHECKLIST-0.8.1.md)). Record untested COSMIC, physical multi-computer, export engines, or other environment-specific checks explicitly.

## Publishing

Review the diff for private data and generated files. Commit, rebase onto main,
merge and push. Verify CI on the exact release commit before tagging `v0.8.3`.
Push the annotated tag, then verify the Linux Release workflow, published assets
and checksums. Delete merged feature branches only after verification. See
[Releasing](RELEASING.md).
