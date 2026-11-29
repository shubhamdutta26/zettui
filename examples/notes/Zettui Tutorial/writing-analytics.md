# Writing Analytics: Quick Start

*For Zettui's graphical Writing Analytics dashboard (v0.8.4).*

Writing Analytics helps you track writing habits, review progress and set daily or weekly word goals. Statistics are collected automatically while you edit in Zettui and are shared across your workspaces on the same installation.

## 1. Installation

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

## 7. Transfer statistics between computers

Export a snapshot on one computer and copy it to the other:

```bash
zettui --stats-export writing-stats.json
```

On the receiving computer:

```bash
zettui --stats-import writing-stats.json
```

Importing the same snapshot again does not double-count the same source's activity. Keep independent live statistics files on each computer rather than synchronizing the live file directly.

To import existing Zettlr statistics, use a stable source name (for example, `desktop`):

```bash
zettui --stats-import-zettlr "$HOME/.config/Zettlr/stats.json" desktop
```

## Privacy and storage

Statistics are stored locally in `~/.local/state/zettui/statistics.json` (or `$XDG_STATE_HOME/zettui/statistics.json`). No note contents or paths are stored in the statistics file, and the dashboard requires no network connection.

**Try it:** Write a short note, open Writing Analytics, check today's totals, switch to Month and Year, and set a daily goal to begin tracking your progress.
