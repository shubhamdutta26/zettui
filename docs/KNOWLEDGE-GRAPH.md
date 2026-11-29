# Knowledge graph (v0.8.3)

Open `:graph` or select Knowledge graph in F8. The command indexes saved Markdown notes using Zettui's existing link resolver, then opens a separate GTK/WebKit window. The terminal remains usable. Only one graph window per Zettui session is allowed. Unsaved edits are not included; close and reopen the window for a fresh snapshot. No browser tabs, server, CDN, or internet connection are required. Graph titles, workspace-relative paths and edges are passed via standard input, not written to a temporary HTML file. The WebKit context is ephemeral. The window requests a 900 × 900 logical-pixel size; the desktop compositor may tile or resize it. Use the compositor's floating-window controls if needed.

## Local graph and filters

Use `:graph local` (or **Local knowledge graph** in F8) with a saved Markdown note open or selected in the file browser. The window starts at that note, with two connection hops. Select one to five hops to explore incoming and outgoing links. In the global view, select a node and click **Local view**; in the local view, select another node and click **Recenter here**. **Global** returns to the whole workspace. Changing scope clears filters and search but preserves graph positions and original note IDs.

Folder filtering includes subfolders, except **Root only**, which shows files directly in the workspace root. Tag filtering matches saved YAML `tags` case-insensitively, using the same lightweight parser as tag search (inline lists, block lists and single tags; inline body hashtags are not indexed). **Untagged** shows notes without parsed tags. Filters combine with the existing component and isolate controls, after local traversal; they may hide the center or intermediate notes without changing hop distances. **Clear filters** restores the current scope. An isolated local center remains visible when isolates are disabled unless another filter excludes it. The graph supports `.md` and `.markdown` files. Display titles use the saved one-line YAML `title` field or the filename stem.

## Motion and large workspaces

The initial force layout runs in short, cooperative batches instead of blocking the first render. Larger graphs use sampled repulsion, cached component counts and local neighborhoods, batched/cropped edge rendering, and simplified node markers above 1,200 visible notes. The shared link resolver uses lookup tables for note names, titles, IDs and relative paths; ambiguity and same-folder precedence remain unchanged. Files are still indexed afresh on each open, synchronously before the window starts (the existing 12,000-text-file and 256,000-byte per-note limits remain). Oversized notes can appear as nodes but their contents are not parsed for links or tags. A source read error, including a file disappearing or being replaced, can require reopening the graph.

Zoom, Fit and search centering ease to their targets; filters fade in, and the graph settles progressively on a cache miss. **Elastic** is the single layout entrance style: nodes expand, slightly overshoot and settle over 1.25 seconds. It plays after a fresh layout or cached opening if Motion is enabled and the user has not interrupted the introduction. **Replay layout** explicitly enables Motion and repeats the effect without changing cached coordinates. Dragging tracks the pointer directly; zoom, filtering and pointer interaction interrupt replay safely. **Motion** initially follows the system reduced-motion preference; turning it off disables the animated transitions. Rendering is event-driven after layout and camera movement finish; there is no continuously running physics simulation. Manual dragging changes the current view only. The graph uses the theme at opening; reopen it to apply a changed theme.

The optional layout cache stores the most recently computed graph's coordinates and a SHA-256 fingerprint of the ordered relative paths, edges and layout version at `$XDG_CACHE_HOME/zettui/graph-layout.json` (default `~/.cache/zettui/graph-layout.json`). It contains no raw note paths, titles or text. A changed topology, a corrupt cache, or a missing/unwritable cache triggers a fresh layout. It can be deleted safely. The cache does not skip indexing saved notes or persist manual node dragging after the layout settles.

## Optional Linux runtime

Ubuntu/Pop!_OS: `sudo apt install python3-gi gir1.2-gtk-3.0 gir1.2-webkit2-4.1`

Arch/Omarchy: `sudo pacman -S python python-gobject gtk3 webkit2gtk-4.1`

The graph uses `/usr/bin/python3` and system GI bindings; no Python packages from pip are required. Regular Zettui usage and its Rust build do not require the graphical runtime. If it is missing, `:graph` displays an error. A graphical session is required.

## Controls

- Scroll or use +/− for zoom; drag the background to pan; drag nodes to rearrange.
- Click a node to see its title, relative path and degree. Hover highlights neighbors. Select **Open note** to close the graph and activate the selected note in the original Zettui session. Existing unsaved buffers are retained; selections wait until an active modal closes. If a note has moved or been removed, reopen the graph. Window focus is controlled by the desktop compositor.
- Search highlights matching titles and paths; Enter centers the first visible match. Toggle isolates and labels, or filter by component. Labels for all nodes are limited to 400 visible nodes to avoid visual overload.
- Fit resets the viewport with smooth easing when Motion is enabled. Escape closes the window; it does not close Zettui.

## Validation

Run the normal Rust test, clippy and format gates. On a graphical Linux session, check the optional dependencies, both light and dark themes, local scope at depths 1–5, folder/tag combinations, original node selection after filtering, zoom, pan, dragging, search, empty vault, filters, repeated open/close, opening a node, and preservation of unsaved buffers. Verify startup with missing runtime dependencies and under a tiling Wayland compositor. The command-routing unit tests stub out the GUI launcher; they do not validate WebKit itself.

Check a synthetic large vault, first-open and cached-open behavior, motion off, repeated zoom and filter changes, and a topology change that invalidates the layout cache. The layout cache can be tested without GTK using `python3 -B scripts/test-graph-cache.py`. See the [release checklist](RELEASE-CHECKLIST-0.8.3.md).
