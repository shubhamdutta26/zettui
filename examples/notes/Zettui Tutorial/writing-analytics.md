# Writing Analytics: Quick Start

*For Zettui's graphical Writing Analytics dashboard (v0.8.4 and later). Native shared-directory synchronization requires a build containing the statistics-sync feature; older v0.8.4 binaries may not include it.*

Writing Analytics helps you track writing habits, review progress and set daily or weekly word goals. Statistics are collected automatically while you edit in Zettui and are shared across your workspaces on the same installation.

## 1. Installation

If building from a local Zettui source checkout, install the executable first:

```bash
cargo install --path . --locked --force
zettui --version
```

If `zettui` is not found, try `~/.cargo/bin/zettui --version` (the default Cargo install location). If that works, add `~/.cargo/bin` to your shell's PATH (`export PATH="$HOME/.cargo/bin:$PATH"` in `~/.bashrc` for Bash, or `fish_add_path ~/.cargo/bin` in Fish). From a source checkout, `cargo run --locked -- --stats-device-id` is also available without installing.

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

### How multi-device statistics work

Every installation has a unique, persistent device ID. The dashboard sums known writing activity across all devices and workspaces. For example, 1,000 words added on a desktop and 500 on a laptop produce 1,500 words added after synchronization. The same device/date history is merged using cumulative counters, not added repeatedly. Importing the same or an older snapshot does not double-count activity. Detectable conflicting counters are rejected.

Check the device identity on each computer:

```bash
zettui --stats-device-id
```

The IDs must differ. Keep each computer's live statistics file and lock local; never copy or Stow the live `statistics.json` between active installations. If IDs are already identical, stop and preserve both original files before attempting recovery.

### Enable native synchronization

Native synchronization is optional and disabled by default. Create a shared snapshot directory (or follow the Git and Stow setup below instead):

```bash
mkdir -p ~/.local/share/zettui-sync
```

Add or update the following in `~/.config/zettui/config.toml` (or `$XDG_CONFIG_HOME/zettui/config.toml`). Do not duplicate an existing TOML table.

```toml
[statistics.sync]
enabled = true
directory = "~/.local/share/zettui-sync"
import_on_startup = true
export_on_exit = true
```

The directory must exist and must not be the live state directory. It may be a symbolic link to a folder managed by GNU Stow. Each installation publishes a file named `<device-id>.json`, containing all device histories known to it.

| Operation | Behavior |
| --- | --- |
| Start Zettui | Import peer snapshots if `import_on_startup` is enabled. |
| Exit cleanly | Flush pending edits, merge peer snapshots and publish your snapshot if `export_on_exit` is enabled. |
| `zettui --stats-sync` | Merge and publish persisted statistics without opening the editor. |
| `:stats-sync` | Flush pending activity, merge and publish from inside Zettui. |
| `F8` → **Sync writing statistics** | Same operation as `:stats-sync`. |

Close Zettui before running the standalone CLI command to ensure pending edits are saved to statistics. Refresh an open graphical dashboard with `r` after synchronization. Zettui publishes only its own device-named snapshot and does not rewrite it if the history is unchanged. It never runs Git commands or transfers files over the network; Git, Syncthing or another external transport must transfer snapshots between computers.

### Set up GitHub and GNU Stow

Use a private dotfiles repository, since snapshots reveal writing dates and counts. This example assumes an existing, cloned Git repository at `~/dotfiles` with a configured remote and a clean working tree. Substitute your actual path if needed. Install Git and GNU Stow if missing (`sudo apt install git stow` on Ubuntu/Pop!_OS or `sudo pacman -S git stow` on Arch).

**Back up the existing local statistics on each computer first.** Close Zettui and, using Bash, run the following if the live statistics file exists:

```bash
state="${XDG_STATE_HOME:-$HOME/.local/state}/zettui"
cp -p "$state/statistics.json" "$HOME/zettui-statistics-backup-$(date +%Y%m%d-%H%M%S).json"
```

Keep backups outside the shared directory and repository. A new installation may not yet have a statistics file.

**First computer:**

```bash
cd ~/dotfiles
git status --short
git pull --ff-only
mkdir -p zettui-sync/.local/share/zettui-sync
touch zettui-sync/.local/share/zettui-sync/.gitkeep
stow -n -v -t "$HOME" zettui-sync
stow -v -t "$HOME" zettui-sync
```

If the target directory already exists, Stow may report a conflict. Inspect it and back up/move the existing directory out of the way if needed; never delete existing snapshots or use `--adopt` blindly. Verify that both paths resolve to the same directory:

```bash
realpath ~/.local/share/zettui-sync
realpath ~/dotfiles/zettui-sync/.local/share/zettui-sync
```

Enable the TOML settings above, then run:

```bash
zettui --check-config
zettui --stats-device-id
zettui --stats-sync
ls -la ~/.local/share/zettui-sync
```

The shared directory should contain a device-named JSON snapshot. Commit and publish it:

```bash
cd ~/dotfiles
git add zettui-sync/.local/share/zettui-sync
git diff --cached --stat
git commit -m "Initialize Zettui writing statistics sync"
git push
```

**Second computer (and any additional computers):** Install a Zettui build with native sync, clone your private dotfiles repository if it is not already present, and then run:

```bash
cd ~/dotfiles
git pull --ff-only
stow -n -v -t "$HOME" zettui-sync
stow -v -t "$HOME" zettui-sync
```

Enable the same TOML settings. With Zettui closed, check that this device ID differs from the first computer's, then synchronize and publish:

```bash
zettui --stats-device-id
zettui --stats-sync
cd ~/dotfiles
git add zettui-sync/.local/share/zettui-sync
git commit -m "Sync Zettui writing statistics"
git push
```

Return to the first computer, pull and run `zettui --stats-sync` while Zettui is closed. Open the dashboard on both computers and verify that the totals agree after both have imported the latest snapshots. No changes to the local device identities should occur.

### Everyday Git workflow

Before opening Zettui, pull the latest snapshots from your dotfiles repository:

```bash
cd ~/dotfiles
git pull --ff-only
```

Zettui imports them on startup when enabled. After writing, exit Zettui normally to publish the updated snapshot, then:

```bash
cd ~/dotfiles
git add zettui-sync/.local/share/zettui-sync
git diff --cached --stat
git commit -m "Sync Zettui writing statistics"
git push
```

If there is nothing to commit, skip the commit. Avoid staging or committing unrelated dotfiles changes unintentionally. If a push is rejected because another computer pushed first, pull/rebase your committed changes, resolve any unrelated Git conflicts, run `zettui --stats-sync` again, commit any updated snapshot and retry the push. Never force-push or manually merge conflicting counters. With separate device IDs and one writer per snapshot file, ordinary statistics updates from different devices should not conflict.

### Set up Syncthing (automatic file transfer)

Syncthing is an alternative to GitHub and GNU Stow. It transfers snapshot files automatically between trusted devices. Zettui still handles merging, duplicate prevention and local device identities. No Git repository, Stow package or external synchronization script is required.

**1. Install and start Syncthing on both computers.**

Ubuntu / Pop!_OS / Debian:

```bash
sudo apt install syncthing
```

Arch Linux / Omarchy:

```bash
sudo pacman -S syncthing
```

On Linux systems with the packaged systemd user service, enable it at login:

```bash
systemctl --user enable --now syncthing.service
systemctl --user status syncthing.service
```

If the service is unavailable, follow the [Syncthing autostart guide](https://docs.syncthing.net/users/autostart) for your installation. Open the local web interface at <http://localhost:8384> on each computer.

**2. Connect the computers.**

In the Syncthing web interface, use **Actions → Show ID** to find each computer's Syncthing device ID. Use **Add Remote Device** on both computers to register the other computer's ID and save the settings. Wait until the devices are connected. Syncthing device IDs are separate from Zettui's own device IDs.

**3. Create and share the snapshot folder.**

Close Zettui and back up the live statistics on each computer as described in the Git and Stow setup above. Create a dedicated snapshot directory on both computers:

```bash
mkdir -p ~/.local/share/zettui-sync
```

If switching from Git and Stow, use a separate ordinary directory for Syncthing instead of the existing Stowed link, and update the Zettui configuration accordingly. Avoid running both transports on the same directory.

On the first computer, select **Add Folder** in Syncthing and configure:

| Setting | Value |
| --- | --- |
| Folder Label | Zettui Statistics |
| Folder ID | `zettui-stats` |
| Folder Path | `~/.local/share/zettui-sync` (or the chosen absolute path) |
| Folder Type | Send & Receive |
| Watch for Changes | Enabled |

In the **Sharing** tab, select the second computer and save. Accept the shared-folder invitation on the second computer, using the same folder ID and the chosen local snapshot path. Ensure both folders use Send & Receive. The local paths do not have to be identical if each Zettui installation points to its corresponding folder.

**4. Enable native synchronization on both computers.**

Add or update the following in `~/.config/zettui/config.toml` (or the equivalent XDG configuration path):

```toml
[statistics.sync]
enabled = true
directory = "~/.local/share/zettui-sync"
import_on_startup = true
export_on_exit = true
```

Use a Zettui build that includes native synchronization. With Zettui closed, run on each computer:

```bash
zettui --check-config
zettui --stats-device-id
zettui --stats-sync
```

Check that the two Zettui device IDs differ. After both devices have published their snapshots, allow Syncthing to transfer the files and report that the shared folder is up to date. Check that both device-named JSON files exist locally:

```bash
ls -lh ~/.local/share/zettui-sync/*.json
```

Run `zettui --stats-sync` again on both computers, then open Writing Analytics (`F10`). Once both have imported the latest writing history, their totals should agree. Repeat with additional computers as needed.

**5. Everyday workflow.**

Leave Syncthing running. Open Zettui to import available snapshots, write notes, then exit normally to publish your updated snapshot. Syncthing transfers the files when peers are reachable. If a snapshot arrives while Zettui is open, use `:stats-sync` (or the F8 command palette) to merge it and publish the current history. Refresh an open dashboard with `r`.

Syncthing transfers files, not live dashboard state. Offline writing continues locally, but combined totals may temporarily differ until the devices exchange files and Zettui imports them. Enable Syncthing's optional file versioning if desired, and retain independent backups.

**Important:** Never share the live `statistics.json` or the entire Zettui state directory. Each device must write only its own snapshot. If Syncthing creates a `sync-conflict` copy, preserve it and the original files, pause synchronization and investigate before attempting recovery. The native directory scan only imports correctly named device snapshots; conflict copies are not automatically merged.

See the official [Syncthing getting started guide](https://docs.syncthing.net/intro/getting-started) for additional device and folder setup instructions.

### Choose a synchronization method

| Feature | GitHub + Stow | Syncthing |
| --- | --- | --- |
| Snapshot transfer | Manual Git pull/push | Automatic while peers are reachable |
| Zettui import and export | Automatic when enabled | Automatic when enabled |
| Duplicate-safe statistics merge | Yes | Yes |
| Version history | Git commits | Optional file versioning |
| Central hosting service required | GitHub (in this example) | No |
| Offline writing | Yes | Yes |
| Transfer after reconnecting | Manual Git operations | Automatic when Syncthing can connect |
| External script required | No | No |

Choose GitHub and Stow if you already manage dotfiles through Git and prefer explicit version history. Choose Syncthing for automatic file transfer without Git commands. Both methods use the same Zettui synchronization engine; neither requires changes to Zettui's source code.

### Troubleshooting

- **Unknown `--stats-sync` command:** install a build that includes the native synchronization feature. The version string alone may not distinguish it from an older v0.8.4 build.
- **Directory does not exist:** create the configured directory or restore the Stow link. Run `zettui --check-config` to check configuration.
- **Totals are stale:** pull the remote snapshots (Git) or check that Syncthing has finished transferring them, close the editor and run `zettui --stats-sync`, then reopen the dashboard or refresh with `r`.
- **Invalid snapshot or conflicting counters:** preserve local backups and the shared files; inspect the reported error rather than deleting history. Device-named symlinks, malformed snapshots and ID/filename mismatches are rejected.
- **Same device ID on two computers:** stop syncing and back up both live files. Do not overwrite either history to try to fix the identity collision.

The original implementation includes integration tests using isolated state directories; physical multi-computer testing, including Syncthing transfer, has not been verified here. Test on two devices and keep backups before relying on synchronization for important writing history.

## 8. Manual transfer and Zettlr migration

Native sync is not required for manual snapshot exchange. Close Zettui and export a snapshot on one computer to a new filename (existing files are not overwritten):

```bash
zettui --stats-export writing-stats.json
```

Copy the file to the receiving computer, close Zettui there and import it:

```bash
zettui --stats-import writing-stats.json
```

Importing the same snapshot again does not double-count the same source's activity. Keep independent live statistics files on each computer rather than synchronizing the live file directly. Export and import in the opposite direction to share the receiving computer's history as well.

To import existing Zettlr statistics, use a stable source name (for example, `desktop`):

```bash
zettui --stats-import-zettlr "$HOME/.config/Zettlr/stats.json" desktop
```

Reuse the same source name for the same independent history. Do not import combined Zettlr history alongside its original component files.

## Privacy and storage

Statistics are stored locally in `~/.local/state/zettui/statistics.json` (or `$XDG_STATE_HOME/zettui/statistics.json`). No note contents or paths are stored in the statistics file, and the dashboard requires no network connection. Shared snapshots contain writing dates, counts and pseudonymous device IDs; use a private repository and never share the live state directory.

**Try it:** Write a short note, open Writing Analytics, check today's totals, switch to Month and Year, and set a daily goal to begin tracking your progress.
