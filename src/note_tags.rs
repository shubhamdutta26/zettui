//! Shared lightweight frontmatter tag parser for vault search and knowledge graphs.

/// Supports Zettlr/Obsidian's common frontmatter forms:
///
/// ```yaml
/// tags: [antibody, "vhh engineering"]
/// ```
///
/// ```yaml
/// tags:
///   - antibody
///   - vhh
/// ```
///
/// ```yaml
/// tags: antibody
/// ```
///
/// This is intentionally a small parser, not a complete YAML implementation.
pub fn frontmatter_tags(text: &str) -> Vec<String> {
    let mut lines = text.lines();
    if lines.next().map(str::trim) != Some("---") {
        return Vec::new();
    }
    let mut tags = Vec::new();
    let mut inside_list = false;
    for line in lines.take(512) {
        let stripped = line.trim();
        if stripped == "---" || stripped == "..." {
            break;
        }
        if let Some(rest) = stripped.strip_prefix("tags:") {
            inside_list = rest.trim().is_empty();
            if !inside_list {
                let raw = rest.trim();
                if let Some(inner) = raw.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
                    tags.extend(inner.split(',').filter_map(clean_tag));
                } else if let Some(tag) = clean_tag(raw) {
                    tags.push(tag);
                }
            }
            continue;
        }
        if inside_list {
            if let Some(tag) = stripped.strip_prefix("- ").and_then(clean_tag) {
                tags.push(tag);
            } else if !stripped.is_empty() && !stripped.starts_with('#') {
                // Another YAML field starts: do not consume unrelated items.
                inside_list = false;
            }
        }
    }
    tags
}

fn clean_tag(raw: &str) -> Option<String> {
    let tag = raw
        .trim()
        .trim_matches(|c| c == '\'' || c == '"')
        .trim_start_matches('#')
        .trim();
    (!tag.is_empty()).then(|| tag.to_owned())
}
