//! Standalone HTML graph companion and one-shot note selection.

use super::App;
use crate::{links::Index, theme::Theme};
use ratatui::style::Color;
use serde_json::json;
use std::{
    io,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, TryRecvError},
};
use zettui::graph::Graph;

const PAGE: &str = include_str!("../graph/web/graph.html");

impl App {
    pub(super) fn open_graph(&mut self, local: bool) {
        if self.has_active_popup() {
            return;
        }
        self.poll_graph_selection();
        if self.graph_selection.is_some() {
            self.message = "Knowledge graph is already open.".into();
            return;
        }
        let center = if local {
            let candidate = self
                .editor
                .as_ref()
                .map(|note| note.path.clone())
                .or_else(|| {
                    self.entries
                        .get(self.selected)
                        .filter(|entry| !entry.is_dir)
                        .map(|entry| entry.path.clone())
                });
            let Some(path) = candidate.filter(|path| is_graph_note(path)) else {
                self.message = "Select or open a Markdown note for :graph local.".into();
                return;
            };
            Some(path)
        } else {
            None
        };
        let result = Index::build(&self.root)
            .and_then(|index| index.graph())
            .and_then(|graph| {
                let paths = graph.nodes().iter().map(|node| node.path.clone()).collect();
                let center_id = center
                    .as_ref()
                    .map(|path| {
                        graph.node_id(path).ok_or_else(|| {
                            io::Error::other(
                                "Local note is not in the saved graph; save it and try again",
                            )
                        })
                    })
                    .transpose()?;
                launch(&html(&graph, &self.root, self.theme, center_id), paths)
            });
        match result {
            Ok(selection) => {
                self.graph_selection = Some(selection);
                self.message = "Knowledge graph opened in a separate window (saved notes)".into();
            }
            Err(error) => self.message = format!("Cannot open knowledge graph: {error}"),
        }
    }

    /// The GUI may send a selection while a modal has focus; leave it queued
    /// until it is safe to switch buffers. All editor changes happen here.
    pub(super) fn poll_graph_selection(&mut self) {
        if self.has_active_popup() || self.note_search.input.is_some() {
            return;
        }
        let Some(selection) = self.graph_selection.as_ref() else {
            return;
        };
        match selection.try_recv() {
            Ok(path) => {
                self.graph_selection = None;
                if valid_graph_target(&self.root, &path) {
                    self.open_link_target(path, true);
                } else {
                    self.message =
                        "Graph note no longer exists at its indexed path; reopen :graph.".into();
                }
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => self.graph_selection = None,
        }
    }
}

pub(super) fn is_graph_note(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown"))
}

pub(super) fn hex(color: Color, fallback: &str) -> String {
    match color {
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        _ => fallback.to_owned(),
    }
}

fn html(graph: &Graph, root: &Path, theme: Theme, center: Option<usize>) -> String {
    let mut groups = vec![None; graph.nodes().len()];
    let mut count = 0;
    for component in graph.components().iter().filter(|c| c.len() > 1) {
        for &id in component {
            groups[id] = Some(count);
        }
        count += 1;
    }
    let nodes: Vec<_> = graph
        .nodes()
        .iter()
        .enumerate()
        .map(|(id, note)| {
            json!({
            "title": note.title,
            "path": note.path.strip_prefix(root).unwrap_or(&note.path).to_string_lossy(),
            "degree": graph.degree(id),
            "tags": note.tags,
            "group": groups[id],
            })
        })
        .collect();
    let data = json!({
        "nodes": nodes,
        "edges": graph.edges(),
        "groups": count,
        "center": center,
        "theme": {
            "bg": hex(theme.background, "#202428"),
            "panel": hex(theme.surface, "#2c343a"),
            "text": hex(theme.foreground, "#e0e5e8"),
            "muted": hex(theme.muted, "#a9b2ba"),
            "border": hex(theme.border, "#45515a"),
            "accent": hex(theme.accent, "#83bcb6"),
        }
    });
    // JSON inside a script data element must not be able to terminate that
    // element. No note content is interpreted as markup or executable code.
    let escaped = data
        .to_string()
        .replace('&', "\\u0026")
        .replace('<', "\\u003c")
        .replace('>', "\\u003e");
    PAGE.replacen("__ZETTUI_GRAPH_JSON__", &escaped, 1)
}

// A snapshot path must still be a regular file at the same canonical location.
// Never follow a replacement symlink out of the workspace.
fn valid_graph_target(root: &Path, path: &Path) -> bool {
    path.starts_with(root)
        && std::fs::symlink_metadata(path).is_ok_and(|meta| meta.is_file())
        && path.canonicalize().is_ok_and(|canonical| canonical == path)
}

fn selected_path(line: &str, paths: &[PathBuf]) -> Option<PathBuf> {
    let id = line.strip_suffix('\n')?.strip_prefix("OPEN ")?;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    paths.get(id.parse::<usize>().ok()?).cloned()
}

#[cfg(not(test))]
fn launch(page: &str, paths: Vec<PathBuf>) -> io::Result<Receiver<PathBuf>> {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        process::{Command, Stdio},
    };

    let mut child = Command::new("/usr/bin/python3")
        .args(["-I", "-c", include_str!("../graph/web/window.py")])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| io::Error::other(format!("Python 3 launcher unavailable: {error}")))?;
    let result = (|| {
        child
            .stdin
            .take()
            .ok_or_else(|| io::Error::other("Missing launcher input"))?
            .write_all(page.as_bytes())?;
        let mut reader = BufReader::new(
            child
                .stdout
                .take()
                .ok_or_else(|| io::Error::other("Missing launcher output"))?,
        );
        let mut response = String::new();
        reader.read_line(&mut response)?;
        if response.trim() != "READY" {
            return Err(io::Error::other(if response.trim().is_empty() {
                "WebKit window failed to start; check GTK/WebKit installation and desktop session"
                    .to_owned()
            } else {
                response.trim().to_owned()
            }));
        }
        Ok(reader)
    })();
    let reader = match result {
        Ok(reader) => reader,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
    };
    let (sender, receiver) = mpsc::channel();
    // Keep the original buffered reader alive after READY. The child emits at
    // most one selection, then closes. No shell or arbitrary path is accepted.
    let _ = std::thread::spawn(move || {
        let mut line = String::new();
        let mut reader = reader.take(64);
        if reader.read_line(&mut line).is_ok()
            && let Some(path) = selected_path(&line, &paths)
        {
            let _ = sender.send(path);
        }
        drop(reader);
        let _ = child.wait();
    });
    Ok(receiver)
}

#[cfg(test)]
fn launch(_page: &str, _paths: Vec<PathBuf>) -> io::Result<Receiver<PathBuf>> {
    // Command-routing tests must never start a desktop process.
    let (_sender, receiver) = mpsc::channel();
    Ok(receiver)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_accepts_only_snapshot_ids() {
        let paths = vec![PathBuf::from("a.md"), PathBuf::from("b.md")];
        assert_eq!(selected_path("OPEN 1\n", &paths), Some(paths[1].clone()));
        for invalid in [
            "OPEN 2\n",
            "OPEN ../a.md\n",
            "OPEN +1\n",
            "OPEN 1",
            "READY\n",
            "OPEN 1 2\n",
        ] {
            assert!(selected_path(invalid, &paths).is_none(), "{invalid:?}");
        }
    }

    #[test]
    fn graph_target_rejects_missing_and_outside_paths() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let path = root.join("a.md");
        std::fs::write(&path, "# A").unwrap();
        assert!(valid_graph_target(&root, &path));
        assert!(!valid_graph_target(&root, &root.join("missing.md")));
        assert!(!valid_graph_target(&root, &root));
        let outside = tempfile::tempdir().unwrap();
        let external = outside.path().join("external.md");
        std::fs::write(&external, "# External").unwrap();
        assert!(!valid_graph_target(&root, &external));
        #[cfg(unix)]
        {
            let link = root.join("link.md");
            std::os::unix::fs::symlink(&external, &link).unwrap();
            assert!(!valid_graph_target(&root, &link));
        }
    }

    #[test]
    fn local_graph_payload_preserves_snapshot_ids_and_tags() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("a.md"),
            "---\ntags: [Protein, vhh]\n---\n[[b]]",
        )
        .unwrap();
        std::fs::write(dir.path().join("b.md"), "# B").unwrap();
        let graph = Index::build(dir.path()).unwrap().graph().unwrap();
        let page = html(&graph, dir.path(), Theme::named("dark").unwrap(), Some(1));
        assert!(page.contains("\"center\":1"));
        assert!(page.contains("\"tags\":[\"Protein\",\"vhh\"]"));
        assert!(page.contains("\"edges\":[[0,1]]"));
    }

    #[test]
    fn graph_html_contains_saved_links_and_escapes_note_markup() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("a.md"),
            "---\ntitle: '</script><script>alert(1)</script>'\n---\n[[b]]\n",
        )
        .unwrap();
        std::fs::write(dir.path().join("b.md"), "# B\n").unwrap();
        let graph = Index::build(dir.path()).unwrap().graph().unwrap();
        let page = html(&graph, dir.path(), Theme::named("dark").unwrap(), None);
        assert_eq!(graph.edges().len(), 1);
        assert!(!page.contains("__ZETTUI_GRAPH_JSON__"));
        assert!(!page.contains("</script><script>alert(1)</script>"));
        assert!(page.contains("\\u003c/script\\u003e"));
        assert!(page.contains("\"edges\":[[0,1]]"));
    }
}
