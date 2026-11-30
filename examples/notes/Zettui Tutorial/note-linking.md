# Note linking in Zettui

*Zettui v0.8.4 and later.* Wiki links connect notes, headings and specific source lines without changing the plain Markdown storage format.

## 1. Link an entire note

Open a Markdown note, press `i` for Insert mode, and type `[[`. Search for the destination note, select it with the arrow keys, and press Enter. This inserts an ordinary link, for example `[[Antibody Development]]`.

## 2. Link a heading

Create and save a note named `Antibody Development.md` with this content:

```markdown
# Antibody Development

## Methods

Antibodies were expressed in HEK293 cells.

## Results

The antibody showed high binding affinity. ^binding-result
```

From another note, type `[[`, search for **Antibody Development**, and highlight it. Press `#` or `Tab` instead of Enter. Choose **Results** and press Enter:

```markdown
[[Antibody Development#Results]]
```

To link within the current note, type `[[#`, choose a heading and press Enter:

```markdown
[[#Results]]
```

The picker uses top-level Markdown ATX headings (`#` to `######`). Press Backspace with an empty anchor query to return to note selection.

## 3. Link a specific block

Add a unique ID to the end of a source line, separated by a space (as in the example above). IDs use letters A–Z/a–z, digits, hyphens and underscores. Then select that block from the same anchor picker, or type the link manually:

```markdown
[[Antibody Development#^binding-result]]
[[#^binding-result]]
```

The second form works inside the destination note itself. For an alias, press Esc to dismiss the picker and type the target and alias inside the paired brackets:

```markdown
[[Antibody Development#Results|See the results]]
```

## 4. Follow and explore links

| Shortcut | Action |
| --- | --- |
| `Ctrl+O` | List outgoing links; select one and press Enter to open or jump to its anchor |
| `Ctrl+B` | List notes linking to the current note |
| `Ctrl+T` | Return to the previous note/cursor position |
| `:graph` | Show saved note relationships in the knowledge graph |

Press Esc to return to Normal mode before using navigation shortcuts, and `:w` to save. Outgoing links and anchor jumps use open buffer contents when available. Backlinks and the graph use saved files and represent relationships between notes, not individual headings.

**Tips:** ordinary `[[Note]]` links still work. Heading and block IDs match case-insensitively; duplicate anchors are ambiguous. Use unique block IDs for repeated headings. Folder-qualified note names resolve ambiguous filenames. If a heading is renamed or removed, update links manually.
