# Knowledge Graph: Setup and Tutorial

*Available in Zettui v0.8.3 and later.*

The knowledge graph is an interactive visual map of your Markdown workspace. It helps us explore relationships between notes, discover clusters of related ideas, identify unconnected notes and navigate directly to a note in Zettui.

The graph opens in a separate desktop window while the terminal editor remains available. It works entirely locally and does not require a browser, web server, account or internet connection.

## Installation and setup

The knowledge graph is an optional feature on Linux. Normal terminal-based editing does not require the graphical dependencies.

### Ubuntu and Pop!_OS

```bash
sudo apt install python3-gi gir1.2-gtk-3.0 gir1.2-webkit2-4.1
```

### Arch Linux and Omarchy

```bash
sudo pacman -S python python-gobject gtk3 webkit2gtk-4.1
```

Zettui uses system Python, GTK 3 and WebKitGTK 4.1 to display the graph. No `pip` installation or Python virtual environment is necessary.

### Verify the installation

Check your Zettui version:

```bash
zettui --version
```

You should have version `0.8.3` or newer. If you are running from a source checkout, use `cargo run --locked -- --version` instead.

To verify that the graphical dependencies are available, run:

```bash
/usr/bin/python3 - <<'PY'
import gi
gi.require_version("Gdk", "3.0")
gi.require_version("Gtk", "3.0")
gi.require_version("WebKit2", "4.1")
from gi.repository import Gdk, Gtk, WebKit2
print("Knowledge graph dependencies available.")
PY
```

This checks the required Python bindings; opening the graph also requires a graphical desktop session.

No additional Zettui configuration is required.

## Open your first graph

Launch Zettui with your notes directory:

```bash
zettui "$HOME/Documents/Notes"
```

Replace the example path with your own workspace. If you already configured a workspace, you can launch Zettui without specifying a directory.

For a source checkout, run from the repository root:

```bash
cargo run --locked -- "$HOME/Documents/Notes"
```

Open any note, press `Esc` to enter Normal mode, type the following command and press Enter:

```vim
:graph
```

Alternatively, press `F8` from the file browser or Normal-mode editor, search for **Knowledge graph**, and press Enter.

A separate window titled opens. The nodes arrange themselves using a force-directed layout. When motion is enabled, the Elastic entrance animation expands the graph, briefly overshoots and settles into place.

Press `Esc` in the graph window or use the window's close control to return to your editor. Only one graph window can be open per Zettui session.

## Quick reference

| Task | Command or control |
| --- | --- |
| Open global graph | `:graph` or F8 → Knowledge graph |
| Open local graph | `:graph local` or F8 → Local knowledge graph |
| Save current note | `:w` |
| Save all notes | `:wa` |
| Recenter local graph | Select node → Recenter here |
| Return to global graph | Global |
| Change hop distance | 1–5 hops dropdown |
| Reset filters | Clear filters |
| Center search result | Find a note… → Enter |
| Open selected note | Open note |
| Replay Elastic animation | Replay layout |
| Disable transitions | Uncheck Motion |
| Close graph | Esc |

## Understand nodes and connections

| Term | Meaning |
| --- | --- |
| Node | A saved `.md` or `.markdown` note in the workspace. |
| Edge | A resolved internal link connecting two notes. |
| Degree | The number of distinct neighboring notes connected to a node. |
| Component | A group of notes connected directly or indirectly through links. |
| Isolate | A note that has no resolved connections to other Markdown notes. |
| Hop | One step along a connection between notes. |

Node titles come from the saved YAML `title` field, when available, or the filename without its extension. Repeated links and reciprocal links appear as a single connection. Self-links are ignored.

The graph treats connections as undirected: both incoming links (backlinks) and outgoing links contribute to a note's neighborhood. An edge does not indicate which note originally contains the link. Visual proximity is determined by the layout, not by semantic similarity or shared tags.

## Navigate and explore

| Control | Action |
| --- | --- |
| Hover over a node | Highlight its neighbors and show its title and connection count. |
| Click a node | Select it and show its title, relative path, degree and tags. |
| Drag a node | Reposition it in the current view. |
| Drag the background | Pan around the graph. |
| Mouse wheel or `+` / `−` buttons | Zoom in or out. |
| **Fit** | Fit the visible graph to the window. |
| **Labels** | Toggle node labels (limited to 400 visible notes). |
| **Isolates** | Show or hide disconnected notes. |
| **Find a note…** | Highlight matching note titles or paths; press Enter to select and center the first visible match. |
| **Open note** | Close the graph and open the selected note in Zettui. |
| `Esc` | Close the graph window without quitting Zettui. |

For large workspaces, start with labels off, use search to locate a note and turn labels on after narrowing your view.

Opening a note from the graph preserves existing unsaved editor buffers. If a note has been moved or deleted since the graph opened, reopen the graph before selecting it again.

## Explore a local graph

The global graph shows the whole workspace. A local graph focuses on the neighborhood of a particular note.

Open a saved Markdown note and enter:

```vim
:graph local
```

You can also select a saved Markdown note in the file browser, press `F8` and choose **Local knowledge graph**.

The default local depth is **2 hops**. Suppose your notes are connected like this:

```text
Note-1 ─ Note-2 ─ Note-3 ─ Note-4
```

Starting from `Note-1`

| Depth | Notes included |
| --- | --- |
| 1 hop | Note-1, Note-2 |
| 2 hops | Note-1, Note-2, Note-3 |
| 3 hops | Note-1, Note-2, Note-3, Note-4 |

Use the depth dropdown to select between one and five hops. Both incoming and outgoing connections are followed.

You can switch scope without closing the graph:

1. In the global graph, click a node and select **Local view**.
2. In a local graph, select another node and click **Recenter here** to explore its neighborhood.
3. Click **Global** to return to the entire workspace.

Changing scope clears search and filters while retaining the underlying layout positions.

## 7. Filter the graph

### By folder

Use **All folders** to select a directory. Selecting a folder includes its subfolders. Choose **Root only** to show notes directly inside the workspace root.

## Animation, layout and themes

The default entrance effect is **Elastic**. Nodes expand, overshoot slightly and settle into their final positions over approximately 1.25 seconds.

| Control or behavior | Description |
| --- | --- |
| **Motion** | Enable or disable animated transitions. Initially respects your system's reduced-motion preference. |
| **Replay layout** | Explicitly enable motion and replay the Elastic animation. |
| Zoom, search and Fit | Ease smoothly toward their targets when Motion is enabled. |
| Filtering | Uses fade transitions when Motion is enabled. |
| Dragging | Follows the pointer directly. |

The graph stops continuously rendering once layout and transitions finish. You do not need to keep the physics simulation running while reading notes.

The graph inherits Zettui's theme when opened. To change the theme, close the graph, cycle themes using `Ctrl+G` in Zettui, and reopen the graph. You may also launch Zettui with a specific theme:

```bash
zettui "$HOME/Documents/Notes" --theme everforest
```

## Layout caching and performance

Zettui stores the most recently computed graph layout at:

```text
~/.cache/zettui/graph-layout.json
```

If `XDG_CACHE_HOME` is set and nonempty, the file is stored under `$XDG_CACHE_HOME/zettui/` instead. It contains layout coordinates and a topology fingerprint, not raw note paths, titles or note text.

A matching cache avoids repeating the force-directed layout calculation. A changed topology, missing or invalid cache causes a fresh layout. Note indexing still takes place on every opening. Dragging nodes is temporary and does not save a custom permanent layout.

To reset the optional cache, close the graph and run:

```bash
rm -f "${XDG_CACHE_HOME:-$HOME/.cache}/zettui/graph-layout.json"
```

This removes only the layout cache, not your notes or configuration.

For very large workspaces, allow additional startup time, narrow the workspace if necessary and use local views and filters to reduce visual clutter. Zettui simplifies rendering above 1,200 visible notes and limits the link index to 12,000 supported text files (not just Markdown). Notes above 256,000 bytes may appear as nodes but their contents are not parsed for links or tags.

## Troubleshooting

| Problem | Solution |
| --- | --- |
| `:graph` does not open | Check Zettui's version, system Python GI bindings, GTK 3, WebKitGTK 4.1 and the graphical desktop session. |
| `:graph local` does not open | Open or select a saved Markdown note first. |
| A second graph will not open | Close the existing graph window. Only one is allowed per session. |
| Notes or links are missing | Save changes and reopen. Check file extensions, ambiguous links, file-size limits and ignored symlinks or hidden directories. |
| Tags are missing | Use saved YAML frontmatter tags, not inline body hashtags. |
| The graph is empty after filtering | Click Clear filters, or return to Global. Check whether your workspace contains saved Markdown notes. |
| Animation is not visible | Click Replay layout; this enables Motion and repeats the entrance. |
| The graph opens slowly | Let the first layout settle, then reopen to benefit from the cache. Consider a smaller workspace if indexing remains slow. |
| The layout looks crowded | Use Fit, zoom, local mode, folder or tag filters, and hide isolates or labels. |
| Window appears tiled or too small | Use your compositor's floating-window and resize controls. The requested initial size is 900 × 900 logical pixels. |
| Graph uses the previous theme | Close and reopen after changing the theme in Zettui. |

## Quick reference

| Task | Command or control |
| --- | --- |
| Open global graph | `:graph` or F8 → Knowledge graph |
| Open local graph | `:graph local` or F8 → Local knowledge graph |
| Save current note | `:w` |
| Save all notes | `:wa` |
| Recenter local graph | Select node → Recenter here |
| Return to global graph | Global |
| Change hop distance | 1–5 hops dropdown |
| Reset filters | Clear filters |
| Center search result | Find a note… → Enter |
| Open selected note | Open note |
| Replay Elastic animation | Replay layout |
| Disable transitions | Uncheck Motion |
| Close graph | Esc |

The knowledge graph is most useful when your notes contain meaningful links. Create connections as you write, use tags to organize broad categories, and explore local neighborhoods when developing a new idea or revisiting a research topic.
