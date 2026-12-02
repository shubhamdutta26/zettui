# Daily notes validation (v0.8.6 development)

Run the automated checks before merging the daily-notes feature:

```bash
cargo fmt --all
cargo fmt --all -- --check
cargo check --locked
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
cargo run --locked -- --check-config
```

For manual testing, use a disposable vault instead of personal notes:

```bash
demo=$(mktemp -d)
XDG_CONFIG_HOME="$demo/config" XDG_STATE_HOME="$demo/state" cargo run --locked -- "$demo"
```

- [ ] Create today's note from the browser and editor; verify title, date, tag and stable ID.
- [ ] Use `:daily 2024-02-29`, `:daily next` and `:daily prev`; verify the leap-day transition.
- [ ] Reopen a dirty daily-note buffer and verify unsaved edits remain intact.
- [ ] Use `:daily calendar`, browse months, refresh markers and cancel without creating files.
- [ ] Open a date in the calendar and verify the correct buffer and browser path.
- [ ] Use F8 and search `daily` and `daily calendar`; verify the intended commands rank first.
- [ ] Follow an existing adjacent-day link with Ctrl+O; use Ctrl+B to verify backlinks.
- [ ] Verify missing adjacent links do not create notes; use `:daily next` to create one.
- [ ] Check that saved daily notes appear in the knowledge graph when its optional runtime is available.
- [ ] Verify no writing activity from creating or navigating daily notes. Write and save text; verify it counts on the actual day of editing.
- [ ] Test custom directory, filename and template settings; malformed templates must not create notes or date directories.
- [ ] Verify Phase 1 notes without IDs remain untouched.
- [ ] Check light and dark themes, and narrow-terminal calendar layout.

The automated tests cover core integration without requiring GTK/WebKit.
Do not mark manual checks as passed until exercised on a real system.
