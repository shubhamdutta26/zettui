# User guide

## Appearance

The interface uses a compact workspace header, accent-colored active panel borders, muted inactive borders, a vertical file selection marker, compact directory markers, padded panels and a lighter status area. The browser remains a current-directory list; Enter opens a folder and h returns to its parent.

Set `theme = "midnight"` under `[appearance]` for the Noodle-inspired dark palette, or cycle themes with `Ctrl+G`. Existing palettes and custom color overrides are retained. Available themes: `system`, `terminal`, `auto`, `dark`, `light`, `nord`, `dracula`, `everforest`, `rose-pine`, `kanagawa`, `solarized-dark`, `catppuccin-latte`, `rose-pine-dawn`, `gruvbox`, `tokyo-night`, `midnight`.

In Auto mode, optional `light_theme` and `dark_theme` select fixed palettes for the corresponding system appearance. Omitting them preserves the original defaults.

## Interface refinement

The status bar shows the current mode, saved or modified state, contextual shortcuts, live word count and one-based cursor line and column. Word count uses whitespace-separated tokens in the entire live buffer, including Markdown and YAML. On narrow terminals, cursor statistics may be hidden to preserve the main status.

The header shows the notes workspace and current directory as a breadcrumb (for example, `Notes › Antibody › VHH`). Opening a note through a link or search uses the note's actual parent directory. The filename appears in the editor panel title when buffer tabs are not shown. On narrow terminals, older ancestors are omitted and the current folder is prioritized. The browser status bar uses a root-relative path (`.` at the workspace root). Breadcrumbs are display-only; existing navigation keys are unchanged.

Search, tag, filename, citation, wiki-link and snippet pickers share a theme-aware popup layout with a query field, result counts, highlighted selection and contextual help. Vault results show note excerpts and root-relative locations; citation results show citation keys. The snippet picker shows a read-only template preview on wide terminals, and the snippet form keeps the active field visible. Smaller terminals use a compact layout. Search behavior, insertion semantics and keyboard shortcuts are unchanged.

## Markdown highlighting

Markdown notes use theme-aware source highlighting in the browser preview and editor. Headings, emphasis, inline code, fenced code, YAML frontmatter, links, wiki links, tags, Pandoc citations, math, task markers, blockquotes and comments have distinct styles. Heading levels H1–H6 use six distinct colors (including the heading markers), with separate light and dark palettes. Matched emphasis, strikethrough, highlight and inline code markers are omitted in preview and removed from inactive editor lines without leaving blank cells. The current line and Visual mode show source. Other delimiters remain visible but muted. Markdown files with a simple YAML title use it as the browser and tab label; actual filenames remain unchanged. Fenced code uses lightweight language-aware lexical coloring for common languages; unknown languages remain plain. This is source highlighting, not a complete Markdown renderer or language parser. Existing themes and `[colors]` overrides supply the palette; `[markdown]` and `[markdown.heading_colors]` offer optional customization.

Selecting a folder in the browser shows its immediate contents in Preview, with folders first, followed by files. It respects hidden-folder visibility and excludes symlinks and `.git`. Preview stays read-only; press Enter to open the folder.

In an open note, left-click the text to move the cursor without changing Normal or Insert mode. Modal dialogs retain input focus. Use the terminal’s mouse-capture override (often Shift+drag) for native text selection.

In Insert mode, parentheses, square and curly brackets, and single and double quotes automatically close. Typing the matching closing character skips it; Backspace between an empty pair removes both. Escaped delimiters and apostrophes inside words remain literal. Typing `[[` still opens the Markdown wiki-link picker; cancel it to enter a target manually inside `[[]]`.

The active Files panel or opened-note editor uses heavy Unicode border characters; the read-only Preview remains inactive. Enter still opens notes, and `l` still only enters directories. Search matches are overlaid on syntax highlighting. No changes to the stored Markdown are made by highlighting.

## Panel layout

Use F2 to hide/show Files while editing, F3 to hide/show Preview in browser mode, and F4 to show/hide the Outline of the open note. The outline shows current unsaved Markdown headings and follows the cursor. Heading colors match the editor when syntax highlighting is enabled, including custom H1–H6 overrides; the selected entry retains its selection style. Press F6 in Normal mode to focus it, use j/k to select headings, h/l to collapse or expand branches (or move to parent/child), and Enter to jump to the heading. Esc or F6 returns without moving the cursor. Alt+Up/Down adjusts its preferred width. The editor stays visible; closing a note restores Files so browsing remains possible. Zen and narrow terminals temporarily hide sidebars without forgetting their preferences. See [keyboard shortcuts](KEYBINDINGS.md) for Normal-mode alternatives.

Press F7 (or `Space h` / `:headings` in Normal mode) to fuzzy-search headings in the current note, even with the Outline hidden or in Zen. Type a partial title or abbreviation, select a result with arrows, and press Enter to jump. Search uses the live unsaved buffer, includes collapsed branches and distinguishes repeated titles by line number. Esc cancels without moving the cursor.

## Global command palette

Press F8 from the browser, Normal-mode editor or focused Outline. `Space c` and `:commands` also work in the Normal-mode editor. Search by title, shortcut or alias (for example `delete`, `zotero`, `resize`, or `srchhdngs`). Use arrows or Ctrl+N/Ctrl+P to select, Enter to execute and Esc to cancel. Ctrl+P still opens Zotero outside the navigation pickers; Ctrl+Shift+P is not a separate palette shortcut.

Only context-appropriate commands are offered. Trash still requires confirmation, closing a modified note still requires saving or explicit discard, and a file changed externally is not overwritten. The palette cannot run shell commands or bypass an active dialog, Insert mode or Visual mode.

Heading navigation recognizes top-level ATX headings (`#` through `######`), not Setext or list/blockquote headings. It ignores YAML frontmatter, fenced and indented code, multiline HTML comments and standalone display math. See [keyboard shortcuts](KEYBINDINGS.md) for all navigation bindings.

## Daily notes

From the file browser or a note in Normal mode, press `:` and enter `daily`,
`daily yesterday`, `daily tomorrow`, or `daily 2026-12-01`. F8 → **Open today's
daily note** is an alternative for today. Dates use the local calendar.
Missing notes and directories are created automatically. Reopening a date
activates its existing buffer, preserving unsaved edits. Other buffers stay
open. By default, the note for December 1, 2026 is
`Daily/2026/12/2026-12-01.md` under the workspace. New files contain a date
heading, YAML title, date, ID and daily tag, plus Tasks, Notes and Reflections.
Use `:daily prev` and `:daily next` from an open daily note to move one day
relative to that note (creating it if missing). `yesterday` and `tomorrow`
remain relative to today. The default template also includes adjacent-day wiki
links; these open existing notes (Ctrl+O to show outgoing links, Ctrl+B for
backlinks), while the Ex commands can create missing ones. Daily notes also
appear in the saved knowledge graph and YAML tag search. Creating notes from
templates, browsing the calendar and switching dates do not count as writing
activity; edits count on the actual day of writing, not the note's date.
Existing files (including Phase 1 notes without IDs) are never replaced or
modified. To customize new daily notes, place `daily-note.md` in your configured
snippets directory. See [daily notes settings](CONFIGURATION.md#daily-notes)
for template variables. See the [daily notes tutorial](DAILY-NOTES.md) for a complete setup example.

Open `:daily calendar` or F8 → **Daily notes calendar**. It starts on the
active daily note's date, or today if no daily note is active. The Monday-first
calendar highlights the selected date, underlines today, and marks existing
notes with `•` (unavailable paths with `!`). Use `h`/`l` or Left/Right to move
one day; `k`/`j` or Up/Down to move one week; `[`/`]` or Page Up/Page Down to
change months (the day is clamped to the last day of shorter months). Press `t`
for today, `r` to refresh markers, Enter to open/create the selected date, or
Esc to close without changing notes. Browsing does not create files. Only the
visible month is checked; the calendar follows your configured daily paths.

From the browser,
only `:daily` commands are available in the Ex window; use F8 for other actions.

## Knowledge graph

Use `:graph` in Normal mode, or F8 → **Knowledge graph**, to explore saved
Markdown links in a separate window. For the selected or open Markdown note,
use `:graph local` or F8 → **Local knowledge graph**. Adjust hop depth, filter
by folder or YAML tag, search or drag nodes, and choose **Open note** to return
to the selected buffer. **Replay layout** plays the Elastic entrance; turn off
Motion to disable transitions. See [Knowledge graph](KNOWLEDGE-GRAPH.md) for
optional GTK/WebKit dependencies, the cache and limits.

## Floating commands and Markdown insertion

In a note, press `:` in Normal mode to open the centered Ex command window.
Type a command (for example `w`, `q`, `qa`) and press Enter. Esc cancels,
Backspace edits, and Ctrl+U clears the command. Existing save and quit safety
checks remain in force. The F8 fuzzy palette is separate. In Insert mode `:`
is ordinary text. Small terminals use a compact input row instead.

Use `Ctrl+K` for a link or `Alt+I` for an image in a Markdown note, in Normal
or Insert mode. `:link`, `:image` and F8 also open the forms in Normal mode.
Enter the display/alt text, then Tab or Enter to move to the URL or path;
Enter in the second field inserts, Esc cancels without editing. The label can
be empty; the destination is required. Paths are relative to the note unless
absolute, and spaces/parentheses are percent-encoded. The reference is inserted
at the cursor using the editor's undo history and is not saved automatically.
The original editor mode is retained. Image files are not copied, downloaded or
rendered by the insertion form; wiki-link completion is separate.

## Notes and snippets

See the [note linking tutorial](NOTE-LINKING.md) for a quick hands-on example.

- `[[Note Name]]` links, outgoing links, and backlinks work across your notes; duplicate filenames may require folder-qualified links.
- To link a section, type `[[`, search for a note, then press `#` or `Tab` to choose one of its headings or block IDs. Press Enter to insert the selected target. Enter in the first picker still inserts a plain note link. Type `#` immediately after opening the picker for headings and blocks in the current note. Backspace on an empty anchor search returns to note selection.
- Examples: `[[Note#Results]]`, `[[#Results]]`, `[[Note#Results|Read more]]`, `[[Note#^experiment-1]]`. To define a block, append a unique ID such as `^experiment-1` to the end of its source line, separated by whitespace. IDs use ASCII letters, digits, hyphens and underscores. Anchor matching is case-insensitive; duplicate headings or IDs are ambiguous. The heading parser supports top-level ATX H1–H6, not Setext headings. An explicit block ID is useful when headings repeat.
- In Normal mode, use `Ctrl+O` and Enter on a link to jump to its destination. `Ctrl+T` returns to the previous cursor position, including within the same note. Outgoing links and destination anchors use open buffers when available, including unsaved edits. Backlinks and the knowledge graph still reflect saved files and connect notes rather than individual anchors. Missing anchors report an error after opening the destination note.
- Place `.md`, `.txt`, `.snippet` or extensionless snippets (up to 32 KiB each) in `~/.config/zettui/snippets/` (or `snippets_dir`); only the top level is scanned. In an empty note, press `Ctrl+E`, pick a snippet, and fill its numbered fields. Date variables and `$ZKN_ID` expand automatically.
- `Ctrl+P` searches your Zotero bibliography and inserts Pandoc-style citations such as `[@Jain2017]`.
- `Ctrl+F` searches saved text in nested folders; `Alt+T` searches YAML frontmatter `tags:`. Search does not include unsaved edits or inline `#hashtags`. Files larger than 1 MiB are skipped; indexing is capped at 20,000 files and 128 MiB of file contents. Hidden entries and symlinks are skipped. The editor separately limits opening files to 256,000 bytes (256 KB). See [Troubleshooting](TROUBLESHOOTING.md) for other limits.

See [writing modes and shortcuts](KEYBINDINGS.md), [Vim-style commands](VIM-COMMANDS.md) and [CLI reference](CLI.md).


## Buffers and sessions

Use `:hide` to return to Files without closing the current note, then open another
with Enter. Switch with F5, `]b` or `[b`; save all with `:wa` and save all and
quit with `:wqa`. A clean quit restores saved notes and metadata on the next
launch when session restoration is enabled, not unsaved note contents. See
[Buffers and Sessions](BUFFERS-AND-SESSIONS.md) for safety rules and configuration.

## Writing analytics

Press F10 outside modal input (`:analytics`, `:stats` or
F8 command palette also work). The dashboard opens separately using the
[knowledge graph runtime](KNOWLEDGE-GRAPH.md); the editor remains usable.
With the dashboard focused, select `1` Overview, `2` Month or `3` Year;
Tab cycles the views. Use `h`/`l` by day, `j`/`k` by week, `[`/`]` by period,
`t` for today, `r` to refresh, `Ctrl+G` to cycle themes and Esc to close. Month
and Year activity shading follows the current theme accent. Overview scrolls with `j`/`k`
or PageUp/PageDown. Closing the dashboard preserves the current note and edits.

To enable word goals, add to your Zettui configuration and restart:

```toml
[writing_goals]
daily_words = 1000
weekly_words = 5000
```

Zero disables a goal. Counters track gross edit activity, including accepted
insertions and undo/redo, rather than the saved length of your notes. Statistics
are installation-wide; the dashboard includes pending activity and the editor
flushes periodically and on graceful exit.

Import historical Zettlr data (use a stable source label per independent history):

```sh
zettui --stats-import-zettlr "$HOME/.config/Zettlr/stats.json" desktop
```

For source builds use `cargo run --locked --` instead of `zettui`. Export/import
snapshots to exchange history; never share the live state file. Real multi-computer
exchange has not yet been tested by the maintainer. See [writing analytics](WRITING-ANALYTICS.md)
for counting rules, storage, source labels, backups, transfer instructions and limitations.

## Research toolkit

Use `Ctrl+P` for Zotero citations, `Ctrl+V` in the picker for reference previews, `Space m` for the metadata editor, and `Space x` or `:export` in Normal mode for document export. The F8 palette also supports export from the file browser. See [Research Toolkit](RESEARCH-TOOLKIT.md) and [Document export](DOCUMENT-EXPORT.md).


## Chemical equations and placeholder text (v0.8.2)

In Normal mode, type `:chem H2O` or `:chem CO2 + C -> 2 CO` to insert
inline mhchem notation (`$\ce{...}$`). Use `:chemblock N2 + 3 H2 <=> 2 NH3`
for a displayed equation. You can also type the same notation directly. The
editor stores source Markdown, not a rendered chemistry preview; the commands
check braces but do not validate chemical syntax or balance reactions.

Pandoc export loads LaTeX's `mhchem` package for LaTeX output and TeX-based PDF
engines, and converts standalone chemical math to Typst's Whalogen 0.3.0
package for Typst PDF output. Typst may need internet access to obtain the
package on first use; TeX-based PDF engines need `mhchem` installed. Whalogen
is mhchem-inspired, not a complete compatibility implementation. In Typst,
keep each `\ce{...}` in its own math expression. Chemistry math in other
export formats reports an explicit unsupported-format error. Ordinary math and
code examples are unchanged.

Use `:lorem` for 30 words, `:lorem 100` for exactly 100 words, or `:lorem 3p`
for three repeated placeholder paragraphs. The commands insert editable text at
the cursor without saving automatically. Word counts are limited to 1000 and
paragraph counts to 20. No generator dependencies or configuration are needed.
