//! Directory navigation and file previews.

use super::{App, Entry, display_component};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// Use exactly the same visibility and ordering rules in both panes.
fn directory_entries(directory: &Path, show_hidden_folders: bool) -> io::Result<Vec<Entry>> {
    let mut entries: Vec<Entry> = fs::read_dir(directory)?
        .filter_map(|item| {
            let item = item.ok()?;
            let kind = item.file_type().ok()?;
            if kind.is_symlink() || item.file_name() == ".git" {
                return None;
            }
            let name = item.file_name().to_string_lossy().into_owned();
            if kind.is_dir() && !show_hidden_folders && name.starts_with('.') {
                return None;
            }
            let path = item.path();
            let name = if kind.is_file() && crate::markdown::is_markdown(&path) {
                // Bound reads to the same size accepted by the editor.
                use std::io::Read;
                let mut text = String::new();
                if fs::File::open(&path)
                    .and_then(|file| file.take(256_000).read_to_string(&mut text))
                    .is_ok()
                {
                    crate::markdown::display_title(&path, &text)
                } else {
                    name
                }
            } else {
                name
            };
            Some(Entry {
                name,
                path,
                is_dir: kind.is_dir(),
            })
        })
        .collect();
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
            .then_with(|| a.name.cmp(&b.name))
    });
    Ok(entries)
}

fn directory_preview(entry: &Entry, show_hidden_folders: bool) -> String {
    use std::fmt::Write as _;

    let mut preview = format!("Directory: {}\n", display_component(&entry.name));
    // A folder may have been replaced since the browser was last refreshed.
    // Do not follow a replacement symlink out of the workspace.
    let children = fs::symlink_metadata(&entry.path).and_then(|info| {
        if !info.file_type().is_dir() {
            return Err(io::Error::other("Selected directory no longer exists"));
        }
        directory_entries(&entry.path, show_hidden_folders)
    });
    match children {
        Ok(children) => {
            let folders = children.iter().filter(|child| child.is_dir).count();
            let _ = writeln!(
                preview,
                "{} folder(s) · {} file(s)\n",
                folders,
                children.len() - folders
            );
            if children.is_empty() {
                preview.push_str("No visible entries.");
            } else {
                // Limit the preview string; entering the folder still lists all items.
                for child in children.iter().take(500) {
                    let name = display_component(&child.name);
                    if child.is_dir {
                        let _ = writeln!(preview, "▸ {name}/");
                    } else {
                        let _ = writeln!(preview, "  {name}");
                    }
                }
                if children.len() > 500 {
                    let _ = writeln!(preview, "… {} more entries", children.len() - 500);
                }
            }
        }
        Err(error) => {
            let _ = write!(preview, "\nCannot read directory: {error}");
        }
    }
    preview
}

impl App {
    /// Keep the browser outside hidden subtrees when their visibility is disabled.
    /// The workspace root itself is always browsable, even if its name starts with a dot.
    fn visible_browser_directory(&self) -> PathBuf {
        let Ok(relative) = self.current_dir.strip_prefix(&self.root) else {
            return self.root.clone();
        };
        let mut directory = self.root.clone();
        for component in relative.components() {
            let name = component.as_os_str();
            if name == ".git"
                || (!self.show_hidden_folders && name.to_string_lossy().starts_with('.'))
            {
                break;
            }
            directory.push(name);
        }
        directory
    }

    pub(super) fn toggle_hidden_folders(&mut self) {
        let previous = self.show_hidden_folders;
        self.show_hidden_folders = !previous;
        match self.refresh() {
            Ok(()) => {
                let state = if self.show_hidden_folders {
                    "shown"
                } else {
                    "hidden"
                };
                self.message = format!("Hidden folders {state}.");
                self.checkpoint_browser();
            }
            Err(error) => {
                self.show_hidden_folders = previous;
                self.message = format!("Cannot change hidden-folder visibility: {error}");
            }
        }
    }

    fn checkpoint_browser(&mut self) {
        if self.statistics.is_some()
            && !self.editor.any_dirty()
            && let Err(error) = self.persist_session()
        {
            self.message = format!("Session not saved: {error}");
        }
    }

    pub(super) fn refresh(&mut self) -> io::Result<()> {
        let previously_selected = self
            .entries
            .get(self.selected)
            .map(|entry| entry.path.clone());
        let previous_index = self.selected;
        let directory = self.visible_browser_directory();
        let changed_directory = directory != self.current_dir;
        let entries = directory_entries(&directory, self.show_hidden_folders)?;
        self.current_dir = directory;
        self.entries = entries;
        self.selected = previously_selected
            .and_then(|path| self.entries.iter().position(|item| item.path == path))
            .unwrap_or_else(|| {
                if changed_directory {
                    0
                } else {
                    previous_index.min(self.entries.len().saturating_sub(1))
                }
            });
        self.update_preview();
        Ok(())
    }

    pub(super) fn select_path(&mut self, path: &Path) {
        if let Some(index) = self.entries.iter().position(|item| item.path == path) {
            self.selected = index;
            self.update_preview();
        }
    }

    pub(super) fn update_preview(&mut self) {
        self.preview = match self.entries.get(self.selected) {
            None => "This directory is empty.".to_owned(),
            Some(entry) if entry.is_dir => directory_preview(entry, self.show_hidden_folders),
            Some(entry) => match fs::metadata(&entry.path) {
                Ok(info) if info.len() > 256_000 => {
                    "File too large to preview (256 KB limit).".to_owned()
                }
                Ok(_) => fs::read_to_string(&entry.path)
                    .unwrap_or_else(|e| format!("Cannot read UTF-8 text: {e}")),
                Err(e) => format!("Cannot inspect file: {e}"),
            },
        };
    }

    pub(super) fn move_down(&mut self) {
        if self.selected + 1 < self.entries.len() {
            self.selected += 1;
            self.update_preview();
        }
    }

    pub(super) fn move_up(&mut self) {
        if self.selected > 0 {
            self.selected -= 1;
            self.update_preview();
        }
    }

    pub(super) fn enter(&mut self) -> io::Result<()> {
        let Some(entry) = self.entries.get(self.selected) else {
            return Ok(());
        };
        let path = entry.path.clone();
        if entry.is_dir {
            let previous = std::mem::replace(&mut self.current_dir, path);
            if let Err(error) = self.refresh() {
                self.current_dir = previous;
                return Err(error);
            }
            self.checkpoint_browser();
        } else {
            match self.editor.open(&path) {
                Ok(changed) => {
                    if changed {
                        self.reset_buffer_context();
                    }
                    self.message = format!("Editor opened. {} open buffer(s).", self.editor.len());
                }
                Err(e) => self.message = format!("Cannot edit: {e}"),
            }
        }
        Ok(())
    }

    pub(super) fn go_back(&mut self) -> io::Result<()> {
        if self.current_dir != self.root
            && let Some(parent) = self.current_dir.parent()
        {
            let child = self.current_dir.clone();
            self.current_dir = parent.to_path_buf();
            if let Err(error) = self.refresh() {
                self.current_dir = child;
                return Err(error);
            }
            self.select_path(&child);
            self.checkpoint_browser();
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directory_labels_use_titles_but_keep_real_paths() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("20261130.md");
        fs::write(&path, "---\ntitle: Research notes\n---\n").unwrap();
        fs::write(dir.path().join("plain.md"), "# Plain").unwrap();
        let entries = directory_entries(dir.path(), false).unwrap();
        assert!(
            entries
                .iter()
                .any(|e| e.name == "Research notes" && e.path == path)
        );
        assert!(entries.iter().any(|e| e.name == "plain.md"));
    }
}
