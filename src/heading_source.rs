//! Source-line navigation for top-level Markdown ATX headings.
//! Independent of rendering, syntax colors and editor state.

/// A heading in source order. Rows and parent indices are zero-based.
#[derive(Debug, PartialEq, Eq)]
pub struct Heading<'a> {
    pub level: usize,
    pub row: usize,
    pub title: &'a str,
    /// Nearest preceding heading with a smaller level (if any).
    pub parent: Option<usize>,
    /// Exclusive end of this section, including all its subsections.
    pub end_row: usize,
}

/// Markdown block markers can be indented by up to three spaces.
fn block_content(line: &str) -> Option<&str> {
    let content = line.trim_start_matches(' ');
    (line.len() - content.len() <= 3 && !content.starts_with('\t')).then_some(content)
}

fn fence_marker(content: &str) -> Option<(u8, usize)> {
    let marker = *content.as_bytes().first()?;
    if !matches!(marker, b'`' | b'~') {
        return None;
    }
    let count = content.bytes().take_while(|&b| b == marker).count();
    (count >= 3).then_some((marker, count))
}

fn atx_heading(content: &str) -> Option<(usize, &str)> {
    let level = content.bytes().take_while(|&b| b == b'#').count();
    if !(1..=6).contains(&level) {
        return None;
    }
    let rest = &content[level..];
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
        return None;
    }
    let rest = rest.trim_end_matches([' ', '\t']);
    // A closing hash run is optional, and must be separated by whitespace.
    let before_hashes = rest.trim_end_matches('#');
    let title = if before_hashes.len() < rest.len() && before_hashes.ends_with([' ', '\t']) {
        before_hashes
    } else {
        rest
    };
    Some((level, title.trim_matches([' ', '\t'])))
}

/// Track multiline HTML comments; same-line inline code and escapes are opaque.
/// This deliberately does not attempt to parse every HTML or inline Markdown rule.
fn update_comment(line: &str, comment: &mut bool) {
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if *comment {
            let Some(end) = bytes[i..].windows(3).position(|w| w == b"-->") else {
                return;
            };
            i += end + 3;
            *comment = false;
        } else if bytes[i..].starts_with(b"<!--") {
            *comment = true;
            i += 4;
        } else if bytes[i] == b'\\' {
            i += 2;
        } else if bytes[i] == b'`' {
            let run = bytes[i..].iter().take_while(|&&b| b == b'`').count();
            i += run;
            // Only skip a code span when a closing run of exactly the same
            // length exists on this line. An unmatched opener is literal text.
            let mut j = i;
            while j < bytes.len() {
                if bytes[j] == b'`' {
                    let end = bytes[j..].iter().take_while(|&&b| b == b'`').count();
                    j += end;
                    if end == run {
                        i = j;
                        break;
                    }
                } else {
                    j += 1;
                }
            }
        } else {
            i += 1;
        }
    }
}

/// Visit top-level Markdown source lines outside opaque blocks. Shared by
/// heading and explicit block-ID navigation.
pub(crate) fn visit_source_lines<'a>(text: &'a str, mut visit: impl FnMut(usize, &'a str)) {
    let mut yaml = false;
    let mut fence: Option<(u8, usize)> = None;
    let mut comment = false;
    let mut math = false;
    // Unlike str::lines(), split retains the editor's final empty logical row.
    for (row, raw) in text.split('\n').enumerate() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        let line = if row == 0 {
            line.strip_prefix('\u{feff}').unwrap_or(line)
        } else {
            line
        };
        if row == 0 && line.trim_end() == "---" {
            yaml = true;
            continue;
        }
        if yaml {
            if matches!(line.trim_end(), "---" | "...") {
                yaml = false;
            }
            continue;
        }
        let content = block_content(line);
        if let Some((marker, len)) = fence {
            if let Some(content) = content
                && let Some((closing, count)) = fence_marker(content)
                && marker == closing
                && count >= len
                && content[count..].trim().is_empty()
            {
                fence = None;
            }
            continue;
        }
        if comment {
            update_comment(line, &mut comment);
            continue;
        }
        if math {
            if content.is_some_and(|s| s.trim_end() == "$$") {
                math = false;
            }
            continue;
        }
        let Some(content) = content else {
            continue;
        };
        if let Some((marker, len)) = fence_marker(content)
            && (marker != b'`' || !content[len..].contains('`'))
        {
            fence = Some((marker, len));
            continue;
        }
        if content.trim_end() == "$$" {
            math = true;
            continue;
        }
        visit(row, content);
        update_comment(content, &mut comment);
    }
}

/// Extract ATX H1–H6 headings from a source snapshot (including unsaved text).
/// Frontmatter, fenced/indented code, multiline comments and $$ blocks are opaque.
/// Setext headings and headings nested in lists/quotes are not parsed.
/// Titles borrow the source and retain inline Markdown; no text is rewritten.
pub fn extract(text: &str) -> Vec<Heading<'_>> {
    let mut headings: Vec<Heading<'_>> = Vec::new();
    let mut parent: Option<usize> = None;
    let line_count = text.split('\n').count();
    visit_source_lines(text, |row, content| {
        if let Some((level, title)) = atx_heading(content) {
            // Close completed siblings/ancestors; skipped heading levels do not
            // create synthetic parents. Each heading is closed exactly once.
            while let Some(index) = parent {
                if headings[index].level < level {
                    break;
                }
                headings[index].end_row = row;
                parent = headings[index].parent;
            }
            headings.push(Heading {
                level,
                row,
                title,
                parent,
                end_row: 0,
            });
            parent = Some(headings.len() - 1);
        }
    });
    while let Some(index) = parent {
        headings[index].end_row = line_count;
        parent = headings[index].parent;
    }
    headings
}

/// Index of the last heading at or before the logical cursor row, if any.
pub fn active_heading(headings: &[Heading<'_>], row: usize) -> Option<usize> {
    headings.partition_point(|h| h.row <= row).checked_sub(1)
}
