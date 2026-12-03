# Daily notes

*Available in Zettui v0.8.6 and later.*

Daily notes are ordinary Markdown files organized by date. They work with existing note buffers, wiki links, backlinks, tag search, the saved knowledge graph and writing analytics.

## Quick start

Open Zettui in your notes workspace. From the file browser or Normal-mode editor, enter any of these Ex commands:

| Command | Action |
| --- | --- |
| `:daily` | Open or create today's note |
| `:daily yesterday` | Open or create yesterday's note |
| `:daily tomorrow` | Open or create tomorrow's note |
| `:daily 2026-12-01` | Open or create a specific date |
| `:daily prev` | Previous day relative to the open daily note |
| `:daily next` | Next day relative to the open daily note |
| `:daily calendar` | Open the monthly calendar |

F8 also offers **Open today's daily note** and **Daily notes calendar**. Existing notes are never overwritten, and reopening an existing buffer preserves unsaved edits. Dates use the local calendar.

## Configuration

Add or edit the following section in your `config.toml` (these are the defaults):

```toml
[daily_notes]
directory = "Daily"
filename_format = "%Y-%m-%d"
folder_format = "%Y/%m"
template = "daily-note.md"
```

For December 1, 2026, the default location is `Daily/2026/12/2026-12-01.md` inside your workspace. Set `folder_format = ""` to keep all daily notes in one folder. The paths must distinguish each date and be workspace-relative. Changing settings does not migrate existing notes. See the [configuration guide](https://github.com/shubhamdutta26/zettui/blob/v0.8.6/docs/CONFIGURATION.md#daily-notes) for supported formats and path restrictions.

## Custom template

Save a file named `daily-note.md` in your configured snippets directory (normally `~/.config/zettui/snippets/`). For example:

```markdown
---
title: "{{date}}"
date: {{date}}
id: {{id}}
tags: [daily]
---

# {{date}} — {{weekday}}

## Tasks

- [ ]

## Notes

## Reflections

---

[[{{previous_path}}|Yesterday]] | [[{{next_path}}|Tomorrow]]
```

The built-in template is similar. It is used if the default template file is absent or `template = ""`. Changes apply only to newly created notes. A missing explicitly named nondefault template or invalid template reports an error without creating the note.

| Variable | Meaning |
| --- | --- |
| `{{date}}` | Selected date, ISO format |
| `{{weekday}}` | Day of week |
| `{{id}}` | Stable 14-digit daily ID |
| `{{yesterday}}`, `{{tomorrow}}` | Dates adjacent to the selected date |
| `{{previous_path}}`, `{{next_path}}` | Workspace-relative wiki-link targets |

Existing snippet macros `$CURRENT_YEAR`, `$CURRENT_MONTH`, `$CURRENT_DATE`, and `$ZKN_ID` refer to the selected date. Missing IDs are inserted automatically. Daily IDs use `YYYYMMDD000000` (for example `20261201000000`), independent of when the note was created. Reserve these midnight IDs for daily notes; ordinary notes use their normal timestamp convention. Existing notes without IDs are not retroactively modified.

## Calendar controls

Open `:daily calendar`. The selected date starts at the active daily note, or today otherwise. The calendar highlights the selection, underlines today, and displays `•` for existing notes and `!` for unavailable paths.

| Key | Action |
| --- | --- |
| `h` / `l`, Left / Right | Move one day |
| `k` / `j`, Up / Down | Move one week |
| `[` / `]`, Page Up / Page Down | Change month |
| `t` | Jump to today |
| `r` | Refresh markers |
| Enter | Open or create selected note |
| Esc / `q` | Close calendar |

Browsing dates does not create files. The calendar checks the visible month using your configured paths.

## Links and analytics

Adjacent-day links resolve when the corresponding notes exist. Use `Ctrl+O` for outgoing links and `Ctrl+B` for backlinks. Use `:daily next` or `:daily prev` to create a missing adjacent note. Save notes before expecting them to appear in the knowledge graph. Keep daily-note folders visible to the existing link index.

Template creation and calendar navigation do not count as writing activity. Actual edits count on the day of writing rather than on the date of the daily note. Use F10 to inspect writing statistics.
