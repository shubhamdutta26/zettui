# Writing Analytics: Quick Start

*For Zettui's graphical Writing Analytics dashboard (v0.8.4 and later). Single-file synchronization requires the new single-file storage build.*

Writing Analytics helps you track writing habits, review progress and set daily or weekly word goals. Statistics are collected automatically while you edit in Zettui and are shared across your workspaces on the same installation.

## 1. Installation

If building from a local Zettui source checkout, install the executable first:

```bash
cargo install --path . --locked --force
zettui --version
```

If `zettui` is not found, try `~/.cargo/bin/zettui --version` (the default Cargo install location). If that works, add `~/.cargo/bin` to your shell's PATH (`export PATH="$HOME/.cargo/bin:$PATH"` in `~/.bashrc` for Bash, or `fish_add_path ~/.cargo/bin` in Fish). From a source checkout, `cargo run --locked -- --stats-path` is also available without installing.

The graphical dashboard uses the same Python, GTK 3 and WebKitGTK runtime as the knowledge graph. If the knowledge graph already works, no additional installation is needed.

**Ubuntu / Pop!_OS**

```bash
sudo apt install python3-gi gir1.2-gtk-3.0 gir1.2-webkit2-4.1
```

**Arch Linux / Omarchy**

```bash
sudo pacman -S python python-gobject gtk3 webkit2gtk-4.1
```

A graphical desktop session is required to open the dashboard. Writing statistics continue to be recorded even without these graphical dependencies.

## 2. Open the dashboard

Launch Zettui, open a note and start writing. Press `Esc` to return to Normal mode, then press `F10` or enter either command:

```vim
:analytics
:stats
```

Alternatively, press `F8` and search for **Writing Analytics**. The dashboard opens in a separate window, leaving your editor usable.

## 3. Explore the three views

| View | Key | What you can see |
| --- | --- | --- |
| Overview | `1` | Today's and weekly word counts, lifetime totals, streaks, goal progress and a seven-day bar chart. |
| Month | `2` | Monthly calendar with activity shading and detailed daily statistics. |
| Year | `3` | Annual contribution heatmap showing writing consistency throughout the year. |

Click a date in the calendar or heatmap to inspect words and characters added or deleted. Darker or stronger accent shading represents greater word additions: 1–249, 250–499, 500–999 and 1,000+ words. A `+` indicates character-only additions without word additions, while `−` indicates deletion-only activity.

## 4. Keyboard shortcuts

These shortcuts apply when the dashboard window has focus.

| Shortcut | Action |
| --- | --- |
| `1` / `2` / `3` | Open Overview / Month / Year |
| `Tab` / `Shift+Tab` | Cycle through views |
| `h` / `l` or Left / Right | Move one day in Month or Year |
| `k` / `j` or Up / Down | Move one week in Month or Year; scroll in Overview |
| `[` / `]` or `PageUp` / `PageDown` | Previous / next month or year (scroll with PageUp / PageDown in Overview) |
| `t` / `Home` | Return to today |
| `r` | Refresh statistics |
| `Ctrl+G` | Cycle Zettui themes for the current session |
| `Esc` / `q` / `F10` | Close the dashboard |

You can also navigate using the mouse and the on-screen controls.

## 5. Set writing goals

Edit `~/.config/zettui/config.toml` (or your configuration under `$XDG_CONFIG_HOME/zettui/`) and add or update:

```toml
[writing_goals]
daily_words = 500
weekly_words = 2500
```

Restart Zettui and open the Overview. Progress bars show words added, target and remaining words. Set either target to `0` to disable that goal. The weekly goal starts on Monday.

## 6. Understand your statistics

- **Words added/deleted:** changes in whitespace-delimited word counts.
- **Characters added/deleted:** changes in text, including spaces and line breaks.
- **Writing streak:** consecutive days with word or character additions.
- **Average per day:** includes elapsed days with no writing.

Word additions are gross additions, not net changes after deletions. Undo/redo, accepted snippets and pasted text can count toward activity. Unsaved edits also count; opening or saving a note alone does not. Refresh the dashboard after further writing to see updated totals.

## 7. Synchronize writing statistics between computers

Zettui stores all writing activity in a single Zettlr-style JSON file. Run `zettui --stats-path` to locate it (normally `~/.local/share/zettui/stats.json`). The file uses `wordCount`, `charCount`, `pomodoros` and optional deletion maps. Zettui follows Stow symlinks without replacing them.

Close Zettui before moving or transferring statistics. On the first computer, place the JSON file in `~/dotfiles/zettui-stats/.local/share/zettui/stats.json`, then use `stow --no-folding --ignore='stats\.json\.lock' -t "$HOME" zettui-stats` from `~/dotfiles`. If there is no history yet, seed the file with `{"wordCount":{},"charCount":{},"pomodoros":{}}`. Do not overwrite a populated file; move or back it up first. Ignore `zettui-stats/.local/share/zettui/stats.json.lock` in the dotfiles repository. Commit/push the JSON file, not the lock. On other computers, pull and Stow the package before opening Zettui.

Before writing, pull the latest dotfiles. After writing, quit Zettui, stage the JSON file, commit and push. Open the next computer only after it has pulled that commit. Syncthing or ordinary file copying can also transfer the file while both editors are closed. There is no snapshot merge: use one computer at a time and preserve conflicting versions rather than overwriting unsynchronized history.

## 8. Start with existing Zettlr statistics

You may copy a Zettlr `stats.json` into a fresh Zettui destination. Its word and character counts are read directly; deletion counters default to zero, and Pomodoro entries are preserved but not tracked. Zettui does not guarantee reverse compatibility of the extended format. Do not use one live file in both applications. Old Zettui device-based history is left untouched; remove the old `[statistics.sync]` section and stop old synchronization scripts. No import command is necessary.

See the repository's `docs/WRITING-ANALYTICS.md` for full setup, upgrade and validation steps.
