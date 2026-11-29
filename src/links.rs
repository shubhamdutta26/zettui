//! Lesson 4: a read-only note link index and link resolver.
//!
//! We deliberately do not rewrite Zettlr YAML metadata, note IDs or existing
//! links. Ambiguous links are shown but never opened arbitrarily.

use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Component, Path, PathBuf},
};

const MAX_FILES: usize = 12_000;
const MAX_NOTE_BYTES: u64 = 256_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkItem {
    pub label: String,
    pub target: Option<PathBuf>,
    pub anchor: Option<String>,
}

/// A safe-to-insert link to an already existing text note.
/// `link` is the text between `[[` and `]]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteSuggestion {
    pub label: String,
    pub link: String,
}

/// A heading or explicitly named block at a zero-based source row.
#[derive(Debug, PartialEq, Eq)]
struct Anchor {
    name: String,
    label: String,
    row: usize,
}

fn anchors(text: &str) -> Vec<Anchor> {
    let mut result: Vec<_> = crate::heading_source::extract(text)
        .into_iter()
        .filter(|h| !h.title.is_empty() && !h.title.starts_with('^'))
        .map(|h| Anchor {
            name: h.title.to_owned(),
            label: format!("{} {}", "#".repeat(h.level), h.title),
            row: h.row,
        })
        .collect();
    crate::heading_source::visit_source_lines(text, |row, line| {
        // Explicit ASCII IDs at the end of a source line, not inline citations.
        let line = line.trim_end();
        if line.contains("<!--") {
            return;
        }
        let Some(id) = line
            .split_whitespace()
            .last()
            .and_then(|s| s.strip_prefix('^'))
        else {
            return;
        };
        if id.is_empty()
            || !id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return;
        }
        let name = format!("^{id}");
        let excerpt: String = line[..line.len() - name.len()]
            .trim()
            .chars()
            .take(80)
            .collect();
        result.push(Anchor {
            label: format!("{name} — {excerpt}"),
            name,
            row,
        });
    });
    result.sort_by_key(|anchor| anchor.row);
    result
}

/// Resolve an exact (case-insensitive) wiki heading or block ID. Duplicates
/// are errors rather than silently jumping to an arbitrary section.
pub fn anchor_row(text: &str, fragment: &str) -> Result<usize, String> {
    let fragment = fragment.trim();
    let folded = fragment.to_lowercase();
    let matches: Vec<_> = anchors(text)
        .into_iter()
        .filter(|anchor| anchor.name.to_lowercase() == folded)
        .collect();
    match matches.as_slice() {
        [anchor] => Ok(anchor.row),
        [] => Err(format!("Anchor not found: #{fragment}")),
        _ => Err(format!(
            "Ambiguous anchor: #{fragment}. Use a unique heading or block ID."
        )),
    }
}

/// Only offer uniquely addressable anchors; use explicit IDs for duplicate headings.
pub fn anchor_suggestions(text: &str, note: &str) -> Vec<NoteSuggestion> {
    let anchors = anchors(text);
    let mut counts = HashMap::new();
    for anchor in &anchors {
        *counts.entry(anchor.name.to_lowercase()).or_insert(0usize) += 1;
    }
    anchors
        .into_iter()
        .filter(|anchor| {
            counts[&anchor.name.to_lowercase()] == 1 && !anchor.name.contains(['|', '[', ']'])
        })
        .map(|anchor| NoteSuggestion {
            label: anchor.label,
            link: format!("{note}#{}", anchor.name),
        })
        .collect()
}

#[derive(Debug, Clone)]
struct Note {
    path: PathBuf,
    stem: String,
    title: Option<String>,
    id: Option<String>,
    tags: Vec<String>,
    // Path relative to the notes root (always with / separators).
    relative: String,
}

pub struct Index {
    root: PathBuf,
    notes: Vec<Note>,
    // ASCII-folded keys preserve the existing resolver's comparison rules.
    names: HashMap<String, Vec<usize>>,
    relative_paths: HashMap<String, Vec<usize>>,
    relative_stems: HashMap<String, Vec<usize>>,
    source_paths: HashSet<PathBuf>,
}

#[derive(Clone, Copy)]
enum LinkKind {
    Wiki,
    Markdown,
}

#[derive(Debug, PartialEq, Eq)]
enum Resolution {
    Found(PathBuf),
    Missing,
    Ambiguous,
}

#[derive(Debug)]
struct RawLink {
    text: String,
    kind: LinkKind,
}

// A manually implemented Debug keeps RawLink readable in tests and diagnostics.
impl std::fmt::Debug for LinkKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Wiki => f.write_str("Wiki"),
            Self::Markdown => f.write_str("Markdown"),
        }
    }
}

fn supported_file(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "md" | "markdown" | "txt" | "json" | "yaml" | "yml" | "toml"
            )
        })
}

fn source_file(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "md" | "markdown" | "txt"))
}

/// Read a simple one-line YAML scalar; no YAML reserialization is performed.
/// Complex YAML scalars are not supported until a later metadata lesson.
fn frontmatter_field(text: &str, field: &str) -> Option<String> {
    let mut lines = text.trim_start_matches('\u{feff}').lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    for line in lines {
        if line.trim() == "---" {
            break;
        }
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        if name.trim() != field {
            continue;
        }
        let value = value.trim();
        if value.is_empty() || value == "|" || value == ">" {
            return None;
        }
        return Some(value.trim_matches(|c| c == '\'' || c == '"').to_owned());
    }
    None
}

/// Walk a notes tree without following directory or file symlinks.
fn visit(root: &Path, dir: &Path, notes: &mut Vec<Note>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let ty = entry.file_type()?;
        if ty.is_symlink() {
            continue;
        }
        let path = entry.path();
        if ty.is_dir() {
            if entry.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            visit(root, &path, notes)?;
        } else if ty.is_file() && supported_file(&path) {
            if notes.len() >= MAX_FILES {
                return Err(io::Error::other(format!(
                    "Index limit ({MAX_FILES} text files) reached; narrow your notes root"
                )));
            }
            let stem = path
                .file_stem()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let relative = path
                .strip_prefix(root)
                .map_err(|_| io::Error::other("Note lies outside notes root"))?
                .to_string_lossy()
                .replace('\\', "/");
            let text = if entry.metadata()?.len() <= MAX_NOTE_BYTES && source_file(&path) {
                fs::read_to_string(&path).ok()
            } else {
                None
            };
            notes.push(Note {
                path,
                stem,
                relative,
                title: text.as_deref().and_then(|s| frontmatter_field(s, "title")),
                id: text.as_deref().and_then(|s| frontmatter_field(s, "id")),
                tags: text
                    .as_deref()
                    .map(crate::note_tags::frontmatter_tags)
                    .unwrap_or_default(),
            });
        }
    }
    Ok(())
}

/// Extract links outside fenced code blocks and front matter.
/// Supported syntax: [[Note]], [[Note|label]], [[Note#heading]], and
/// [label](relative/path.md). This is deliberately a small Markdown subset.
fn parse_links(text: &str) -> Vec<RawLink> {
    let mut found = Vec::new();
    let mut fence: Option<char> = None;
    let mut in_frontmatter = false;
    for (i, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if i == 0 && trimmed.trim_start_matches('\u{feff}') == "---" {
            in_frontmatter = true;
            continue;
        }
        if in_frontmatter {
            if trimmed == "---" {
                in_frontmatter = false;
            }
            continue;
        }
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            let marker = trimmed.chars().next().unwrap();
            match fence {
                None => fence = Some(marker),
                Some(old) if old == marker => fence = None,
                _ => {}
            }
            continue;
        }
        if fence.is_some() {
            continue;
        }
        let mut cursor = line;
        while let Some(start) = cursor.find("[[") {
            let after = &cursor[start + 2..];
            let Some(end) = after.find("]]") else {
                break;
            };
            let text = after[..end].split('|').next().unwrap_or("").trim();
            if !text.is_empty() {
                found.push(RawLink {
                    text: text.to_owned(),
                    kind: LinkKind::Wiki,
                });
            }
            cursor = &after[end + 2..];
        }
        // Tiny Markdown link parser: [label](path), excluding images ![...].
        let bytes = line.as_bytes();
        let mut pos = 0;
        while pos < bytes.len() {
            if bytes[pos] != b'[' || (pos > 0 && bytes[pos - 1] == b'!') {
                pos += 1;
                continue;
            }
            let Some(rest) = line.get(pos..) else {
                pos += 1;
                continue;
            };
            let Some(close) = rest.find("](") else {
                break;
            };
            if rest[..close].contains(']') {
                pos += 1;
                continue;
            }
            let value = &rest[close + 2..];
            let Some(end) = value.find(')') else {
                break;
            };
            if !value[..end].is_empty() {
                found.push(RawLink {
                    text: value[..end].to_owned(),
                    kind: LinkKind::Markdown,
                });
            }
            pos += close + 2 + end + 1;
        }
    }
    found
}

fn normalize_relative(path: &Path) -> Option<PathBuf> {
    let mut parts = Vec::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::Normal(value) => parts.push(value.to_os_string()),
            Component::ParentDir => {
                parts.pop()?;
            }
            _ => return None,
        }
    }
    let mut clean = PathBuf::new();
    for part in parts {
        clean.push(part);
    }
    Some(clean)
}

fn strip_fragment(link: &str) -> &str {
    link.split('#').next().unwrap_or("").trim()
}

impl Index {
    pub fn build(root: &Path) -> io::Result<Self> {
        let root = root.canonicalize()?;
        let mut notes = Vec::new();
        visit(&root, &root, &mut notes)?;
        notes.sort_by_key(|a| a.relative.to_lowercase());
        let mut names: HashMap<String, Vec<usize>> = HashMap::new();
        let mut relative_paths: HashMap<String, Vec<usize>> = HashMap::new();
        let mut relative_stems: HashMap<String, Vec<usize>> = HashMap::new();
        let mut source_paths = HashSet::new();
        for (i, note) in notes.iter().enumerate() {
            for name in [
                Some(note.stem.as_str()),
                note.title.as_deref(),
                note.id.as_deref(),
            ]
            .into_iter()
            .flatten()
            {
                let ids = names.entry(name.to_ascii_lowercase()).or_default();
                // A note matching by stem AND title is still one candidate.
                if ids.last() != Some(&i) {
                    ids.push(i);
                }
            }
            relative_paths
                .entry(note.relative.to_ascii_lowercase())
                .or_default()
                .push(i);
            relative_stems
                .entry(note.relative_without_ext().to_ascii_lowercase())
                .or_default()
                .push(i);
            if source_file(&note.path) {
                source_paths.insert(note.path.clone());
            }
        }
        Ok(Self {
            root,
            notes,
            names,
            relative_paths,
            relative_stems,
            source_paths,
        })
    }

    fn lookup<'a>(map: &'a HashMap<String, Vec<usize>>, key: &str) -> &'a [usize] {
        map.get(&key.to_ascii_lowercase())
            .map_or(&[], Vec::as_slice)
    }

    fn unique_ids(&self, ids: &[usize]) -> Resolution {
        match ids {
            [] => Resolution::Missing,
            [id] => Resolution::Found(self.notes[*id].path.clone()),
            _ => Resolution::Ambiguous,
        }
    }

    fn combined_ids(keys: &[(&HashMap<String, Vec<usize>>, &str)]) -> Vec<usize> {
        let mut ids: Vec<_> = keys
            .iter()
            .flat_map(|(map, key)| Self::lookup(map, key).iter().copied())
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    fn resolve(&self, source: &Path, link: &RawLink) -> Resolution {
        let raw = strip_fragment(&link.text);
        if raw.is_empty() {
            return if matches!(link.kind, LinkKind::Wiki)
                && link.text.starts_with('#')
                && self.source_paths.contains(source)
            {
                Resolution::Found(source.to_path_buf())
            } else {
                Resolution::Missing
            };
        }
        match link.kind {
            LinkKind::Wiki => self.resolve_wiki(source, raw),
            LinkKind::Markdown => self.resolve_markdown(source, raw),
        }
    }

    fn resolve_wiki(&self, source: &Path, raw: &str) -> Resolution {
        let raw = raw.trim();
        if raw.starts_with('/') || raw.contains('\\') {
            return Resolution::Missing;
        }
        let input = Path::new(raw);
        // No traversal in wiki links, even if it stays inside the root.
        if input
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Resolution::Missing;
        }
        let qualified = raw.contains('/');
        let local = source
            .parent()
            .unwrap_or(&self.root)
            .strip_prefix(&self.root)
            .unwrap_or(Path::new(""));
        let local = local.to_string_lossy().replace('\\', "/");
        let key = raw.trim_end_matches(".md");

        if qualified {
            let local_key = if local.is_empty() {
                key.to_owned()
            } else {
                format!("{local}/{key}")
            };
            let local_matches = Self::combined_ids(&[
                (&self.relative_paths, &format!("{local_key}.md")),
                (&self.relative_paths, &local_key),
                (&self.relative_paths, &format!("{local_key}.markdown")),
                (&self.relative_stems, &local_key),
            ]);
            if !local_matches.is_empty() {
                return self.unique_ids(&local_matches);
            }
            return self.unique_ids(&Self::combined_ids(&[
                (&self.relative_stems, key),
                (&self.relative_paths, raw),
            ]));
        }

        // Same-folder matches win; globally duplicated names are ambiguous.
        let matches = Self::lookup(&self.names, key);
        let nearby: Vec<_> = matches
            .iter()
            .copied()
            .filter(|&id| self.notes[id].path.parent() == source.parent())
            .collect();
        if !nearby.is_empty() {
            self.unique_ids(&nearby)
        } else {
            self.unique_ids(matches)
        }
    }

    fn resolve_markdown(&self, source: &Path, raw: &str) -> Resolution {
        // External URLs, absolute paths, email links, and same-page anchors are not local notes.
        let raw = raw.trim_matches(|c| c == '<' || c == '>');
        if raw.starts_with('/') || raw.contains("://") || raw.starts_with("mailto:") {
            return Resolution::Missing;
        }
        let root_relative = match source
            .parent()
            .unwrap_or(&self.root)
            .strip_prefix(&self.root)
        {
            Ok(p) => p.join(raw),
            Err(_) => return Resolution::Missing,
        };
        let Some(clean) = normalize_relative(&root_relative) else {
            return Resolution::Missing;
        };
        let relative = clean.to_string_lossy().replace('\\', "/");
        self.unique_ids(Self::lookup(&self.relative_paths, &relative))
    }

    /// Read a bounded, indexed note without following changed symlinks.
    pub fn anchor_text(&self, source: &Path) -> io::Result<String> {
        if !self.source_paths.contains(source) {
            return Ok(String::new());
        }
        let metadata = fs::symlink_metadata(source)?;
        if !metadata.is_file() || source.canonicalize()? != source {
            return Err(io::Error::other(
                "Indexed note is no longer a regular file at its saved path",
            ));
        }
        if metadata.len() > MAX_NOTE_BYTES {
            return Ok(String::new());
        }
        fs::read_to_string(source)
    }

    fn read_source(&self, source: &Path) -> io::Result<Vec<RawLink>> {
        Ok(parse_links(&self.anchor_text(source)?))
    }

    pub fn wiki_target(&self, source: &Path, link: &str) -> Option<PathBuf> {
        match self.resolve_wiki(source, link) {
            Resolution::Found(path) => Some(path),
            _ => None,
        }
    }

    /// Suggest notes for the wiki-link completion picker. Do not suggest a
    /// target unless the existing link resolver will resolve it uniquely.
    /// The result uses the short filename where safe, otherwise a folder path
    /// or a unique Zettelkasten ID. It never creates any files.
    pub fn suggestions(&self, source: &Path) -> Vec<NoteSuggestion> {
        let mut result = Vec::new();
        for note in &self.notes {
            if note.path == source {
                continue;
            }
            let mut candidates = vec![
                note.stem.clone(),
                note.relative_without_ext(),
                note.relative.clone(),
            ];
            if let Some(id) = &note.id {
                candidates.push(id.clone());
            }
            let link = candidates.into_iter().find(|candidate| {
                !candidate.is_empty()
                    && !candidate
                        .chars()
                        .any(|c| matches!(c, '|' | '[' | ']' | '#' | '\n' | '\r'))
                    && self.resolve_wiki(source, candidate) == Resolution::Found(note.path.clone())
            });
            if let Some(link) = link {
                let title = note.title.as_deref().unwrap_or(&note.stem);
                result.push(NoteSuggestion {
                    label: format!(
                        "{}  —  {}  [{}]",
                        title,
                        note.relative,
                        note.id.as_deref().unwrap_or("no id")
                    ),
                    link,
                });
            }
        }
        result
    }

    pub fn outgoing(&self, source: &Path) -> io::Result<Vec<LinkItem>> {
        Ok(self.outgoing_links(source, self.read_source(source)?))
    }

    pub fn outgoing_text(&self, source: &Path, text: &str) -> Vec<LinkItem> {
        self.outgoing_links(source, parse_links(text))
    }

    fn outgoing_links(&self, source: &Path, links: Vec<RawLink>) -> Vec<LinkItem> {
        let mut result = Vec::new();
        for link in links {
            let resolution = self.resolve(source, &link);
            let (target, suffix) = match resolution {
                Resolution::Found(path) => (Some(path), ""),
                Resolution::Missing => (None, "  [missing or external]"),
                Resolution::Ambiguous => (None, "  [ambiguous — use folder path or ID]"),
            };
            result.push(LinkItem {
                label: format!("{}{}", link.text, suffix),
                target,
                anchor: if matches!(link.kind, LinkKind::Wiki) {
                    link.text
                        .split_once('#')
                        .map(|(_, anchor)| anchor.trim().to_owned())
                } else {
                    None
                },
            });
        }
        result
    }

    /// Build a Markdown-only knowledge graph from the existing resolver.
    /// The graph reflects saved files, not unsaved editor buffers.
    pub fn graph(&self) -> io::Result<crate::graph::Graph> {
        use crate::graph::{Graph, Node};

        let mut nodes: Vec<_> = self
            .notes
            .iter()
            .filter(|note| {
                note.path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| {
                        ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown")
                    })
            })
            .map(|note| Node {
                path: note.path.clone(),
                title: note.title.clone().unwrap_or_else(|| note.stem.clone()),
                tags: note.tags.clone(),
            })
            .collect();
        // Explicit tie-breaker for case-colliding paths and filesystem walk order.
        nodes.sort_by(|a, b| a.path.cmp(&b.path));
        let ids: HashMap<_, _> = nodes
            .iter()
            .enumerate()
            .map(|(id, note)| (note.path.as_path(), id))
            .collect();
        let mut edges = Vec::new();
        for (source, note) in nodes.iter().enumerate() {
            for link in self.read_source(&note.path)? {
                if let Resolution::Found(path) = self.resolve(&note.path, &link)
                    && let Some(&target) = ids.get(path.as_path())
                {
                    edges.push((source, target));
                }
            }
        }
        Ok(Graph::new(nodes, edges))
    }

    pub fn backlinks(&self, target: &Path) -> io::Result<Vec<LinkItem>> {
        let mut result = Vec::new();
        for note in &self.notes {
            if note.path == target || !source_file(&note.path) {
                continue;
            }
            let mut count = 0;
            for link in self.read_source(&note.path)? {
                if self.resolve(&note.path, &link) == Resolution::Found(target.to_path_buf()) {
                    count += 1;
                }
            }
            if count != 0 {
                result.push(LinkItem {
                    label: format!(
                        "{}  ({count} link{})",
                        note.relative,
                        if count == 1 { "" } else { "s" }
                    ),
                    target: Some(note.path.clone()),
                    anchor: None,
                });
            }
        }
        Ok(result)
    }
}

impl Note {
    fn relative_without_ext(&self) -> String {
        Path::new(&self.relative)
            .with_extension("")
            .to_string_lossy()
            .replace('\\', "/")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("Antibody")).unwrap();
        fs::create_dir(dir.path().join("Readings")).unwrap();
        fs::write(dir.path().join("welcome.md"),
            "---\nid: 20261122\ntitle: Welcome Note\ntags: [rust]\n---\n\n# Welcome\n[[Antibody/VHH]]\n[[20260001|VHH via ID]]\n[Readings](Readings/paper.md)\n").unwrap();
        fs::write(
            dir.path().join("Antibody/VHH.md"),
            "---\nid: 20260001\ntitle: VHH Humanization\n---\n[[welcome]]\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("Readings/paper.md"),
            "See [[VHH Humanization]]",
        )
        .unwrap();
        dir
    }

    #[test]
    fn anchors_reuse_heading_parser_and_reject_duplicates() {
        let text = "---\ntitle: ^yaml\n---\n# Results ###\nData ^sample-1\n```md\n# Hidden\nFake ^hidden\n```\n## Same\n## same\n<!-- Fake ^comment\nHidden ^inside\n-->\n# C#\n";
        assert_eq!(anchor_row(text, "results"), Ok(3));
        assert_eq!(anchor_row(text, "^sample-1"), Ok(4));
        assert_eq!(anchor_row(text, "C#"), Ok(14));
        for missing in ["Hidden", "^hidden", "^yaml", "^comment", "^inside"] {
            assert!(anchor_row(text, missing).is_err());
        }
        assert!(anchor_row(text, "Same").unwrap_err().contains("Ambiguous"));
        assert!(anchor_row("A ^id\nB ^ID", "^id").is_err());
        let suggestions = anchor_suggestions(text, "Target");
        assert_eq!(
            suggestions
                .iter()
                .map(|item| item.link.as_str())
                .collect::<Vec<_>>(),
            ["Target#Results", "Target#^sample-1", "Target#C#"]
        );
    }

    #[test]
    fn plain_and_fragment_links_share_note_resolution_and_graph_edges() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Source.md");
        let target = dir.path().join("Target.md");
        fs::write(
            &source,
            "[[Target]] [[Target#Results|alias]] [[Target#^sample]] [[#Here]]\n# Here",
        )
        .unwrap();
        fs::write(&target, "# Results\nData ^sample").unwrap();
        let index = Index::build(dir.path()).unwrap();
        let links = index.outgoing(&source).unwrap();
        assert_eq!(links.len(), 4);
        assert_eq!(links[0].anchor, None);
        assert_eq!(links[1].anchor.as_deref(), Some("Results"));
        assert_eq!(links[2].anchor.as_deref(), Some("^sample"));
        assert_eq!(links[3].target.as_ref(), Some(&source));
        assert!(
            links[..3]
                .iter()
                .all(|link| link.target.as_ref() == Some(&target))
        );
        assert_eq!(
            index.backlinks(&target).unwrap()[0].label,
            "Source.md  (3 links)"
        );
        assert_eq!(index.graph().unwrap().edges().len(), 1);
    }

    #[test]
    fn parses_wiki_aliases_and_markdown_but_not_yaml_or_fences() {
        let text = "---\ntags: [[ShouldIgnore]]\n---\n[[A|label]] [[B#head]] [C](Readings/paper.md)\n```md\n[[Nope]]\n```\n";
        let found = parse_links(text);
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].text, "A");
        assert_eq!(found[1].text, "B#head");
        assert_eq!(found[2].text, "Readings/paper.md");
    }

    #[test]
    fn finds_outgoing_using_folder_paths_ids_and_markdown_links() {
        let dir = setup();
        let index = Index::build(dir.path()).unwrap();
        let outgoing = index.outgoing(&dir.path().join("welcome.md")).unwrap();
        assert_eq!(outgoing.len(), 3);
        assert_eq!(outgoing[0].target, Some(dir.path().join("Antibody/VHH.md")));
        assert_eq!(outgoing[1].target, Some(dir.path().join("Antibody/VHH.md")));
        assert_eq!(
            outgoing[2].target,
            Some(dir.path().join("Readings/paper.md"))
        );
    }

    #[test]
    fn detects_backlinks_without_changing_notes() {
        let dir = setup();
        let index = Index::build(dir.path()).unwrap();
        let links = index
            .backlinks(&dir.path().join("Antibody/VHH.md"))
            .unwrap();
        assert_eq!(links.len(), 2);
        assert!(
            links
                .iter()
                .any(|l| l.label.starts_with("welcome.md  (2 links)"))
        );
        assert!(
            links
                .iter()
                .any(|l| l.label.starts_with("Readings/paper.md"))
        );
    }

    #[test]
    fn duplicate_titles_are_ambiguous_not_guessed() {
        let dir = setup();
        fs::write(dir.path().join("Readings/VHH.md"), "# Other VHH\n").unwrap();
        let index = Index::build(dir.path()).unwrap();
        let raw = RawLink {
            text: "VHH".to_owned(),
            kind: LinkKind::Wiki,
        };
        assert_eq!(
            index.resolve(&dir.path().join("welcome.md"), &raw),
            Resolution::Ambiguous
        );
        assert_eq!(
            index.resolve(&dir.path().join("Antibody/VHH.md"), &raw),
            Resolution::Found(dir.path().join("Antibody/VHH.md"))
        );
    }

    #[test]
    fn indexed_resolver_deduplicates_aliases_and_preserves_path_precedence() {
        let dir = setup();
        let root = dir.path().canonicalize().unwrap();
        fs::write(
            root.join("Antibody/alias.markdown"),
            "---\ntitle: Alias\nid: ALIAS\n---\n",
        )
        .unwrap();
        let index = Index::build(&root).unwrap();
        let source = root.join("welcome.md");
        let expected = Resolution::Found(root.join("Antibody/alias.markdown"));
        assert_eq!(index.resolve_wiki(&source, "ALIAS"), expected);
        assert_eq!(index.resolve_wiki(&source, "antibody/alias"), expected);
        assert_eq!(
            index.resolve_markdown(&source, "ANTIBODY/ALIAS.MARKDOWN"),
            expected
        );
        fs::write(root.join("Antibody/alias.md"), "").unwrap();
        let index = Index::build(&root).unwrap();
        assert_eq!(
            index.resolve_wiki(&source, "antibody/alias"),
            Resolution::Ambiguous
        );
        assert_eq!(index.resolve_wiki(&source, "alias"), Resolution::Ambiguous);
    }

    #[test]
    fn path_traversal_and_symlinks_not_indexed() {
        let dir = setup();
        let index = Index::build(dir.path()).unwrap();
        let raw = RawLink {
            text: "../../etc/passwd".to_owned(),
            kind: LinkKind::Wiki,
        };
        assert_eq!(
            index.resolve(&dir.path().join("welcome.md"), &raw),
            Resolution::Missing
        );
        let raw = RawLink {
            text: "../../../etc/passwd".to_owned(),
            kind: LinkKind::Markdown,
        };
        assert_eq!(
            index.resolve(&dir.path().join("welcome.md"), &raw),
            Resolution::Missing
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            let outside = tempfile::tempdir().unwrap();
            fs::write(outside.path().join("outside.md"), "secret").unwrap();
            symlink(
                outside.path().join("outside.md"),
                dir.path().join("linked.md"),
            )
            .unwrap();
            assert!(
                Index::build(dir.path())
                    .unwrap()
                    .notes
                    .iter()
                    .all(|n| !n.relative.ends_with("linked.md"))
            );
        }
    }

    #[cfg(unix)]
    #[test]
    fn indexed_source_rejects_replacement_symlink() {
        let dir = setup();
        let root = dir.path().canonicalize().unwrap();
        let index = Index::build(&root).unwrap();
        let source = root.join("welcome.md");
        let outside = tempfile::tempdir().unwrap();
        let target = outside.path().join("external.md");
        fs::write(&target, "[[Antibody/VHH]]").unwrap();
        fs::remove_file(&source).unwrap();
        std::os::unix::fs::symlink(&target, &source).unwrap();
        assert!(index.outgoing(&source).is_err());
        assert!(index.graph().is_err());
    }

    #[test]
    fn completion_uses_short_name_when_unique_and_path_when_duplicated() {
        let dir = setup();
        let index = Index::build(dir.path()).unwrap();
        let items = index.suggestions(&dir.path().join("welcome.md"));
        let vhh = items
            .iter()
            .find(|item| item.label.contains("Antibody/VHH.md"))
            .unwrap();
        assert_eq!(vhh.link, "VHH");
        fs::write(dir.path().join("Readings/VHH.md"), "# Different VHH\n").unwrap();
        let index = Index::build(dir.path()).unwrap();
        let items = index.suggestions(&dir.path().join("welcome.md"));
        let first = items
            .iter()
            .find(|item| item.label.contains("Antibody/VHH.md"))
            .unwrap();
        let second = items
            .iter()
            .find(|item| item.label.contains("Readings/VHH.md"))
            .unwrap();
        assert_eq!(first.link, "Antibody/VHH");
        assert_eq!(second.link, "Readings/VHH");
        assert!(items.iter().all(|item| !item.label.contains("welcome.md")));
    }

    #[test]
    fn completion_finds_titles_and_ids_without_modifying_files() {
        let dir = setup();
        let path = dir.path().join("Antibody/VHH.md");
        let before = fs::read(&path).unwrap();
        let index = Index::build(dir.path()).unwrap();
        let suggestions = index.suggestions(&dir.path().join("welcome.md"));
        let item = suggestions
            .iter()
            .find(|item| item.label.contains("VHH Humanization"))
            .unwrap();
        assert!(item.label.contains("20260001"));
        assert_eq!(fs::read(&path).unwrap(), before);
    }

    #[test]
    fn leaves_original_bytes_unchanged() {
        let dir = setup();
        let path = dir.path().join("welcome.md");
        let before = fs::read(&path).unwrap();
        let index = Index::build(dir.path()).unwrap();
        index.outgoing(&path).unwrap();
        index.backlinks(&path).unwrap();
        assert_eq!(before, fs::read(&path).unwrap());
    }
}

#[cfg(test)]
mod graph_tests {
    use super::*;

    #[test]
    fn graph_reuses_resolver_and_ignores_non_note_targets() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("sub")).unwrap();
        fs::write(
            root.path().join("a.md"),
            "[[b]] [[20260001|alias]] [b](b.md) [[a]] [[missing]] [[dup]] [data](data.json)\n```md\n[[isolated]]\n```\n",
        )
        .unwrap();
        fs::write(
            root.path().join("b.md"),
            "---\nid: 20260001\ntitle: Bee\n---\n[[a]]\n",
        )
        .unwrap();
        fs::write(root.path().join("data.json"), "{}").unwrap();
        fs::write(root.path().join("isolated.md"), "").unwrap();
        fs::write(root.path().join("dup.md"), "").unwrap();
        fs::write(root.path().join("sub/dup.md"), "").unwrap();
        // Same-folder duplicate wins per existing resolver.
        let graph = Index::build(root.path()).unwrap().graph().unwrap();
        assert_eq!(graph.nodes().len(), 5);
        let a = graph
            .node_id(&root.path().join("a.md").canonicalize().unwrap())
            .unwrap();
        let b = graph
            .node_id(&root.path().join("b.md").canonicalize().unwrap())
            .unwrap();
        assert_eq!(graph.nodes()[b].title, "Bee");
        assert_eq!(graph.degree(a), 2);
        assert_eq!(graph.degree(b), 1);
        assert_eq!(graph.edges().len(), 2);
        assert_eq!(graph.isolate_count(), 2);
    }
}
