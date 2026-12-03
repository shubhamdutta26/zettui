# Writing analytics and single-file synchronization

Zettui records editing activity across all workspaces in one JSON file. Open the graphical dashboard with `F10`, `:analytics`, `:stats`, or the F8 command palette. The GTK/WebKit companion runtime is shared with the knowledge graph; recording does not require the graphical runtime.

## Storage and format

Run `zettui --stats-path` to print the live file path without creating anything or loading configuration. The default is `~/.local/share/zettui/stats.json`; an absolute `$XDG_DATA_HOME` overrides `~/.local/share`. Sessions still use XDG state.

A new file is created on the first recorded edit. Its base format matches Zettlr's daily maps:

```json
{
  "wordCount": {"2026-11-24": 100},
  "charCount": {"2026-11-24": 560},
  "pomodoros": {},
  "wordsDeleted": {"2026-11-24": 5},
  "charactersDeleted": {"2026-11-24": 23}
}
```

The last two maps are optional Zettui extensions to retain deletion analytics. Dates are local calendar dates in ISO format. The word/character maps track gross additions, not net document length. Pomodoro entries from a copied Zettlr file are preserved; Zettui does not track Pomodoro sessions. The extended format has not been tested for round-trip compatibility with Zettlr itself. Do not point both applications at the same live file.

The tracker accumulates edit deltas, flushes approximately every two seconds and on graceful exit, and includes pending edits in the dashboard. A separate advisory lock serializes writes by local Zettui processes. A synced temporary file is atomically renamed over the resolved destination, preserving file or directory symlinks. A corrupt file or dangling file symlink is an error, not a reason to silently reset history. If the warning persists, keep Zettui open while repairing the destination so pending edits can be retried.

## Dashboard and goals

- Overview (`1`): today/week/month/year/all-time totals, daily averages, current and longest writing streaks, seven-day activity and writing goals.
- Month (`2`): calendar and selected-day details. Year (`3`): yearly contribution heatmap.
- `Tab` / `Shift+Tab` cycle views; `h`/`l` and `j`/`k` navigate; `[`/`]` change period; `t` returns to today; `r` refreshes; `Ctrl+G` cycles themes; `Esc` closes the window.

```toml
[writing_goals]
daily_words = 500
weekly_words = 2500
```

Zero disables a goal. Weekly periods start Monday. A day with word or character additions counts toward a streak; deletion-only days do not. Averages include elapsed days with no activity. Undo/redo and accepted pasted or inserted text count as edits; navigation and saving alone do not. The dashboard uses the same normalized `Activity` model for persisted and pending counts, so charts, goals and totals use consistent data.

## Upgrade from device snapshots

Close Zettui. Remove the entire obsolete `[statistics.sync]` section from `config.toml`, if present, including its keys. The older `--stats-export`, `--stats-import`, `--stats-import-zettlr`, `--stats-device-id`, `--stats-sync` and `:stats-sync` commands are removed. Disable any old sync scripts or timers. Old `~/.local/state/zettui/statistics.json` and snapshot directories are not read, converted, deleted or overwritten. Keep them as backups if needed. The new file starts empty unless you explicitly seed it with compatible history. No changes to note files or sessions are necessary.

## Synchronize using Git and GNU Stow

This workflow assumes one active computer at a time, with all editors closed before transferring the file. Zettui does not run Git automatically. Do not overwrite unsynchronized edits or force-push a conflicting history.

### First computer (default XDG data location)

If a new live `stats.json` already exists, move it into the package instead of creating an empty file; do not overwrite a populated file. With Zettui closed and a fresh destination:

```bash
cd ~/dotfiles
mkdir -p zettui-stats/.local/share/zettui ~/.local/share/zettui
stats=zettui-stats/.local/share/zettui/stats.json
# Only seed an empty file if neither location has history yet.
if [ ! -e "$stats" ] && [ ! -L "$stats" ]; then
    if [ -f "$HOME/.local/share/zettui/stats.json" ] && [ ! -L "$HOME/.local/share/zettui/stats.json" ]; then
        mv "$HOME/.local/share/zettui/stats.json" "$stats"
    elif [ ! -e "$HOME/.local/share/zettui/stats.json" ] && [ ! -L "$HOME/.local/share/zettui/stats.json" ]; then
        printf '%s\n' '{"wordCount":{},"charCount":{},"pomodoros":{}}' > "$stats"
    fi
fi
stow --no-folding --ignore='stats\.json\.lock' -t "$HOME" zettui-stats
readlink -f "$HOME/.local/share/zettui/stats.json"
git add -- "$stats"
git commit -m "Track Zettui writing statistics"
git push
```

If both locations already contain different files, back up both and resolve which is authoritative before Stow; never use `--adopt` to overwrite history. If using a custom `XDG_DATA_HOME`, adjust the package/link target to match `zettui --stats-path`.

Ignore the runtime lock in the dotfiles repository (add this line once to its root `.gitignore` and commit it):

```gitignore
zettui-stats/.local/share/zettui/stats.json.lock
```

Do not delete the lock while Zettui is running; it is local runtime metadata, not a second statistics file. Do not commit it. The `--ignore` option also prevents Stow from linking the lock as a separate file.

### Other computers

Close Zettui and ensure there is no conflicting live statistics file before running:

```bash
cd ~/dotfiles
git pull --ff-only
mkdir -p ~/.local/share/zettui
stow --no-folding --ignore='stats\.json\.lock' -t "$HOME" zettui-stats
```

Check the resolved path and open Zettui. F10 should show the pulled history.

### Daily workflow

Before writing on a computer, close any other instance on any other computer and run `git pull --ff-only` in dotfiles. After writing, quit Zettui normally, then:

```bash
cd ~/dotfiles
git add -- zettui-stats/.local/share/zettui/stats.json
git commit -m "Update writing statistics"
git push
```

Skip commit if there are no changes. Pull on the next computer before opening Zettui. If Git rejects the push or a pull would overwrite local changes, stop and preserve both histories. The new format does not merge independently edited histories; this is an intentional tradeoff for simplicity. Use a private repository if activity dates/counts are private.

## Syncthing or manual transfer

Synchronize the single JSON file (not its lock or temporary files), or copy it to the other computer's `zettui --stats-path` location while both editors are closed. Wait for transfer to finish before opening the next editor. Keep conflict copies and backups if simultaneous edits accidentally occur. Neither Git nor Syncthing performs a semantic merge of writing history.

## Start with existing Zettlr history (optional)

With both applications closed, copy Zettlr's `stats.json` to a new Zettui destination, or seed the Stow package with that copy before linking. Do not overwrite a populated Zettui file unless you intend to replace its history. No import command or source label is needed. Zettui reads the date maps directly; missing deletion counts are zero. Zettlr's counting semantics may differ from Zettui's gross edit counters.

## Validation

```bash
cargo fmt --all
cargo test --locked
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked --test statistics_git_stow -- --ignored
python3 -B scripts/test-analytics-web.py
```

Tests cover direct Zettlr-style reads, date-map accumulation, preserved Pomodoro entries, pending and persisted dashboard totals, malformed data and overflow protection, local concurrent writes, relative file and directory symlinks and a sequential two-computer file-copy simulation. The optional Git/Stow test also exercises real Stow links and Git pushes/pulls through a temporary local bare repository. For physical validation, write a known number of words on A, close/push, pull on B, compare F10, write again on B, close/push, pull on A and compare the combined count. Confirm the Stow symlink remains a symlink after writing.
