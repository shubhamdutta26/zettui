//! Application state and coordination. Child modules share private state through App.

mod analytics_view;
mod appearance;
mod browser;
mod buffer_navigation;
mod commands;
mod daily_calendar;
mod dialogs;
mod editing;
mod events;
mod export;
mod graph_view;
mod markdown_insert;
mod metadata;
mod navigation;
mod palette;
mod research;
mod session;
mod ui;

use std::{
    io,
    path::{Path, PathBuf},
};

use edtui::EditorEventHandler;
use ratatui::text::Span;

use crate::bibliography::Bibliography;
use crate::buffers::Buffers;
use crate::cli::{StartupOptions, arguments};
use crate::editor_search::NoteSearch;
use crate::layout::DEFAULT_BROWSER_PERCENT;
use crate::links::{LinkItem, NoteSuggestion};
use crate::search::{SearchHit, SearchMode, VaultIndex};
use crate::snippets::{Field, Snippet};
use crate::theme::{
    Appearance, AutoThemes, ColorOverrides, Theme, ThemeChoice, omarchy_appearance,
};
use crate::{focus, markdown, snippets, system_theme};

#[cfg(test)]
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
#[cfg(test)]
use std::fs;

/// Temporary, single-line prompt shown over the file browser.
#[derive(Clone)]
enum PromptKind {
    NewNote,
    NewFolder,
    Rename { source: PathBuf },
    Move { source: PathBuf },
    Trash { source: PathBuf },
}

struct Prompt {
    kind: PromptKind,
    input: String,
}

/// A modal showing outgoing links or backlinks. Esc closes without changing notes.
struct LinkDialog {
    title: String,
    items: Vec<LinkItem>,
    selected: usize,
}

/// A searchable, read-only view of the JSON export loaded when the picker opens.
struct CitationDialog {
    bibliography: Bibliography,
    marked: Vec<String>,
    query: String,
    matches: Vec<usize>,
    selected: usize,
}

/// Insert-mode wiki-link completion, opened immediately after typing `[[`.
/// Search text belongs to this dialog; the editor contains paired `[[]]`.
struct WikiCompletionDialog {
    anchor_note: Option<String>,
    suggestions: Vec<NoteSuggestion>,
    query: String,
    matches: Vec<usize>,
    selected: usize,
}

impl WikiCompletionDialog {
    fn new(suggestions: Vec<NoteSuggestion>) -> Self {
        let mut dialog = Self {
            anchor_note: None,
            suggestions,
            query: String::new(),
            matches: Vec::new(),
            selected: 0,
        };
        dialog.filter();
        dialog
    }

    fn filter(&mut self) {
        let query = self.query.to_lowercase();
        self.matches = self
            .suggestions
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                item.label.to_lowercase().contains(&query)
                    || item.link.to_lowercase().contains(&query)
            })
            .take(200)
            .map(|(index, _)| index)
            .collect();
        self.selected = 0;
    }
}

struct SnippetPicker {
    items: Vec<Snippet>,
    query: String,
    matches: Vec<usize>,
    selected: usize,
}

impl SnippetPicker {
    fn new(items: Vec<Snippet>) -> Self {
        let mut picker = Self {
            items,
            query: String::new(),
            matches: Vec::new(),
            selected: 0,
        };
        picker.filter();
        picker
    }

    fn filter(&mut self) {
        let query = self.query.to_lowercase();
        self.matches = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| item.name.to_lowercase().contains(&query))
            .map(|(i, _)| i)
            .collect();
        self.selected = 0;
    }
}

/// Each numbered snippet field is edited here before inserting the template.
/// This keeps existing note contents safe and avoids partially expanded YAML.
struct SnippetForm {
    snippet: Snippet,
    fields: Vec<Field>,
    active: usize,
    replace_on_type: bool,
}

impl CitationDialog {
    fn new(bibliography: Bibliography) -> Self {
        let mut picker = Self {
            bibliography,
            marked: Vec::new(),
            query: String::new(),
            matches: Vec::new(),
            selected: 0,
        };
        picker.filter();
        picker
    }

    fn filter(&mut self) {
        self.matches = self.bibliography.search(&self.query, 200);
        self.selected = 0;
    }

    fn toggle_mark(&mut self) {
        if let Some(&index) = self.matches.get(self.selected) {
            let key = &self.bibliography.references[index].key;
            if let Some(position) = self.marked.iter().position(|marked| marked == key) {
                self.marked.remove(position);
            } else {
                self.marked.push(key.clone());
            }
        }
    }

    fn citation_keys(&self) -> Vec<String> {
        if self.marked.is_empty() {
            self.matches
                .get(self.selected)
                .map(|&index| vec![self.bibliography.references[index].key.clone()])
                .unwrap_or_default()
        } else {
            self.marked.clone()
        }
    }

    fn reload(&mut self, bibliography: Bibliography) -> usize {
        let before = self.marked.len();
        self.marked.retain(|key| {
            bibliography
                .references
                .iter()
                .any(|reference| &reference.key == key)
        });
        self.bibliography = bibliography;
        self.filter();
        before - self.marked.len()
    }
}

#[cfg(test)]
mod citation_dialog_tests {
    use super::*;

    fn picker() -> CitationDialog {
        CitationDialog::new(Bibliography::parse(r#"[{"id":"Alpha"},{"id":"Beta"}]"#).unwrap())
    }

    #[test]
    fn marks_survive_filtering_and_keep_selection_order() {
        let mut dialog = picker();
        dialog.selected = 1;
        dialog.toggle_mark();
        dialog.query = "Alpha".to_owned();
        dialog.filter();
        dialog.toggle_mark();
        assert_eq!(dialog.citation_keys(), vec!["Beta", "Alpha"]);
        dialog.toggle_mark();
        assert_eq!(dialog.citation_keys(), vec!["Beta"]);
    }

    #[test]
    fn reload_retains_existing_marks_and_reports_removed_keys() {
        let mut dialog = picker();
        dialog.toggle_mark();
        dialog.selected = 1;
        dialog.toggle_mark();
        dialog.query = "Beta".to_owned();
        let refreshed = Bibliography::parse(r#"[{"id":"Beta"},{"id":"Gamma"}]"#).unwrap();
        assert_eq!(dialog.reload(refreshed), 1);
        assert_eq!(dialog.query, "Beta");
        assert_eq!(dialog.citation_keys(), vec!["Beta"]);
    }
}

struct Entry {
    name: String,
    path: PathBuf,
    is_dir: bool,
}

/// A non-destructive filename finder limited to the current directory.
/// It never touches file contents and only changes the browser selection.
struct FindDialog {
    query: String,
    matches: Vec<usize>,
    selected: usize,
}

impl FindDialog {
    fn new(entries: &[Entry]) -> Self {
        let mut dialog = Self {
            query: String::new(),
            matches: Vec::new(),
            selected: 0,
        };
        dialog.filter(entries);
        dialog
    }

    fn filter(&mut self, entries: &[Entry]) {
        let query = self.query.to_lowercase();
        self.matches = entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| {
                entry.name.to_lowercase().contains(&query)
                    || entry
                        .path
                        .file_name()
                        .is_some_and(|name| name.to_string_lossy().to_lowercase().contains(&query))
            })
            .map(|(index, _)| index)
            .collect();
        self.selected = 0;
    }
}

/// Interactive picker for searching text lines or YAML frontmatter tags.
/// The index is loaded from disk when the picker opens; typing only filters RAM.
struct VaultSearchDialog {
    index: VaultIndex,
    mode: SearchMode,
    query: String,
    matches: Vec<SearchHit>,
    selected: usize,
}

impl VaultSearchDialog {
    fn new(index: VaultIndex, mode: SearchMode) -> Self {
        Self {
            index,
            mode,
            query: String::new(),
            matches: Vec::new(),
            selected: 0,
        }
    }

    fn filter(&mut self) {
        self.matches = self.index.search(self.mode, &self.query, 200);
        self.selected = 0;
    }
}

/// Keep filenames on one terminal row, including names with control characters.
fn display_component(value: &str) -> String {
    value
        .chars()
        .map(|c| if c.is_control() { '�' } else { c })
        .collect()
}

/// The workspace name followed by directory components relative to the notes root.
fn breadcrumb_parts(root: &Path, directory: &Path) -> Vec<String> {
    let label = |path: &Path| display_component(&path.to_string_lossy());
    match directory.strip_prefix(root) {
        Ok(relative) => {
            let mut parts = vec![
                root.file_name()
                    .map(|name| display_component(&name.to_string_lossy()))
                    .unwrap_or_else(|| label(root)),
            ];
            parts.extend(
                relative
                    .components()
                    .map(|part| display_component(&part.as_os_str().to_string_lossy())),
            );
            parts
        }
        // Do not misrepresent a directory outside the workspace as root-relative.
        Err(_) => directory
            .components()
            .map(|part| display_component(&part.as_os_str().to_string_lossy()))
            .collect(),
    }
}

/// Shorten a single label from the left, measuring terminal cells rather than bytes.
fn tail_label(label: &str, width: usize) -> String {
    if Span::raw(label).width() <= width {
        return label.to_owned();
    }
    if width == 0 {
        return String::new();
    }
    let mut start = label.len();
    for (index, _) in label.char_indices().rev() {
        if Span::raw(&label[index..]).width() + 1 > width {
            break;
        }
        start = index;
    }
    format!("…{}", &label[start..])
}

/// Hide whole ancestors first; always retain as much of the current folder as fits.
fn fit_breadcrumb(parts: &[String], width: usize) -> Vec<String> {
    const SEPARATOR: &str = " › ";
    if width == 0 || parts.is_empty() {
        return Vec::new();
    }
    let separator_width = Span::raw(SEPARATOR).width();
    let full_width = parts
        .iter()
        .map(|p| Span::raw(p.as_str()).width())
        .sum::<usize>()
        + separator_width * parts.len().saturating_sub(1);
    if full_width <= width {
        return parts.to_vec();
    }
    let last = parts.last().expect("nonempty breadcrumb");
    let last_width = Span::raw(last.as_str()).width();
    let omitted_width = 1 + separator_width;
    if last_width + omitted_width > width {
        return vec![tail_label(last, width)];
    }
    let mut first = parts.len() - 1;
    let mut used = last_width + omitted_width;
    while first > 0 {
        let extra = Span::raw(parts[first - 1].as_str()).width() + separator_width;
        if used + extra > width {
            break;
        }
        used += extra;
        first -= 1;
    }
    let mut result = vec!["…".to_owned()];
    result.extend_from_slice(&parts[first..]);
    result
}

/// The file browser and editor share one application state.
struct App {
    root: PathBuf,
    current_dir: PathBuf,
    entries: Vec<Entry>,
    selected: usize,
    preview: String,
    editor: Buffers,
    statistics: Option<zettui::writing_activity::Tracker>,
    statistics_sync: crate::config::StatisticsSyncSettings,
    daily_notes: crate::daily_notes::Settings,
    daily_calendar: Option<daily_calendar::DailyCalendar>,
    analytics_window: Option<analytics_view::Window>,
    graph_selection: Option<std::sync::mpsc::Receiver<PathBuf>>,
    buffer_picker: Option<crate::buffer_switcher::BufferSwitcher>,
    buffer_prefix: Option<char>,
    show_tab_bar: bool,
    show_hidden_folders: bool,
    session_settings: crate::session::Settings,
    quit_requested: bool,
    editor_keys: EditorEventHandler,
    editor_mouse_area: ratatui::layout::Rect,
    concealed_editor: Option<markdown::ConcealedEditor>,
    command: Option<String>,
    markdown_insert: Option<markdown_insert::InsertDialog>,
    note_search: NoteSearch,
    prompt: Option<Prompt>,
    links: Option<LinkDialog>,
    citation_picker: Option<CitationDialog>,
    research_dialog: Option<research::ResearchDialog>,
    snippet_picker: Option<SnippetPicker>,
    snippet_form: Option<SnippetForm>,
    snippets_dir: PathBuf,
    wiki_completion: Option<WikiCompletionDialog>,
    pending_open_bracket: bool,
    find_dialog: Option<FindDialog>,
    vault_search: Option<VaultSearchDialog>,
    heading_search: Option<crate::heading_search::HeadingSearch>,
    command_palette: Option<crate::command_palette::CommandPalette>,
    bibliography_path: Option<PathBuf>,
    theme: Theme,
    theme_choice: ThemeChoice,
    system_theme: system_theme::Settings,
    terminal_palette: Option<system_theme::TerminalPalette>,
    last_theme_check: std::time::Instant,
    theme_snapshot: Option<system_theme::ThemeSnapshot>,
    fallback_appearance: Appearance,
    auto_themes: AutoThemes,
    theme_overrides: ColorOverrides,
    browser_width_percent: u16,
    panels: crate::layout::Panels,
    outline_view: crate::outline::OutlineView,
    metadata: Option<metadata::MetadataEditor>,
    export_dialog: Option<export::ExportDialog>,
    export_settings: crate::document_export::Settings,
    writing: focus::Writing,
    markdown_settings: markdown::MarkdownSettings,
    highlight_cache: markdown::HighlightCache,
    history: Vec<(PathBuf, edtui::Index2)>,
    message: String,
}

impl App {
    fn new(
        root: PathBuf,
        bibliography_path: Option<PathBuf>,
        theme_choice: ThemeChoice,
        theme_overrides: ColorOverrides,
        fallback_appearance: Appearance,
        auto_themes: AutoThemes,
    ) -> io::Result<Self> {
        let appearance = auto_themes.resolve(
            theme_choice,
            omarchy_appearance().unwrap_or(fallback_appearance),
        );
        let theme = Theme::named(appearance.as_str())
            .and_then(|theme| theme.with_overrides(&theme_overrides))
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e.to_string()))?;
        let root = root.canonicalize()?;
        if !root.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Notes path must be a directory",
            ));
        }
        let mut app = Self {
            root: root.clone(),
            current_dir: root,
            entries: Vec::new(),
            selected: 0,
            preview: String::new(),
            editor: Buffers::default(),
            statistics: None,
            statistics_sync: crate::config::StatisticsSyncSettings::default(),
            daily_notes: crate::daily_notes::Settings::default(),
            daily_calendar: None,
            analytics_window: None,
            graph_selection: None,
            buffer_picker: None,
            buffer_prefix: None,
            show_tab_bar: true,
            show_hidden_folders: false,
            session_settings: crate::session::Settings::default(),
            quit_requested: false,
            editor_keys: EditorEventHandler::default(),
            editor_mouse_area: ratatui::layout::Rect::default(),
            concealed_editor: None,
            command: None,
            markdown_insert: None,
            note_search: NoteSearch::default(),
            prompt: None,
            links: None,
            citation_picker: None,
            research_dialog: None,
            snippet_picker: None,
            snippet_form: None,
            snippets_dir: snippets::default_snippets_dir(),
            wiki_completion: None,
            pending_open_bracket: false,
            find_dialog: None,
            vault_search: None,
            heading_search: None,
            command_palette: None,
            bibliography_path,
            theme,
            theme_choice,
            system_theme: system_theme::Settings::default(),
            terminal_palette: None,
            last_theme_check: std::time::Instant::now(),
            theme_snapshot: None,
            fallback_appearance,
            auto_themes,
            theme_overrides,
            browser_width_percent: DEFAULT_BROWSER_PERCENT,
            panels: crate::layout::Panels::default(),
            outline_view: crate::outline::OutlineView::default(),
            metadata: None,
            export_dialog: None,
            export_settings: crate::document_export::Settings::default(),
            writing: focus::Writing::default(),
            markdown_settings: markdown::MarkdownSettings::default(),
            highlight_cache: markdown::HighlightCache::default(),
            history: Vec::new(),
            message: String::new(),
        };
        app.refresh()?;
        Ok(app)
    }

    /// Check whether a modal window currently has input focus.
    fn has_active_popup(&self) -> bool {
        self.command.is_some()
            || self.markdown_insert.is_some()
            || self.metadata.is_some()
            || self.export_dialog.is_some()
            || self.prompt.is_some()
            || self.links.is_some()
            || self.citation_picker.is_some()
            || self.research_dialog.is_some()
            || self.snippet_picker.is_some()
            || self.snippet_form.is_some()
            || self.wiki_completion.is_some()
            || self.find_dialog.is_some()
            || self.vault_search.is_some()
            || self.daily_calendar.is_some()
            || self.heading_search.is_some()
            || self.command_palette.is_some()
            || self.buffer_picker.is_some()
    }
}

pub(crate) fn start() -> io::Result<()> {
    let StartupOptions {
        root,
        bibliography,
        choice,
        system_theme,
        terminal_palette,
        overrides,
        fallback,
        auto_themes,
        browser_width,
        panels,
        snippets_dir,
        writing,
        writing_goals,
        statistics_sync,
        daily_notes,
        markdown_settings,
        export_settings,
        session_settings,
        show_tab_bar,
        show_hidden_folders,
    } = arguments()?;
    let mut app = App::new(root, bibliography, choice, overrides, fallback, auto_themes)?;
    app.system_theme = system_theme;
    app.terminal_palette = terminal_palette;
    app.theme = app
        .resolve_theme(choice)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e.to_string()))?;
    app.browser_width_percent = browser_width;
    app.panels = panels;
    app.snippets_dir = snippets_dir;
    app.daily_notes = daily_notes;
    app.writing = writing;
    app.markdown_settings = markdown_settings;
    app.export_settings = export_settings;
    app.session_settings = session_settings;
    app.show_tab_bar = show_tab_bar;
    app.show_hidden_folders = show_hidden_folders;
    app.refresh()?;
    app.restore_session();
    // Enable recording only for the real application, after session restoration.
    // Test fixtures remain isolated from the user's installation-wide state.
    app.statistics = Some(zettui::writing_activity::Tracker::with_goals(
        zettui::statistics::state_path(),
        writing_goals,
    ));
    app.statistics_sync = statistics_sync;
    if app.statistics_sync.enabled
        && app.statistics_sync.import_on_startup
        && let Err(error) = app.sync_statistics(false)
    {
        app.message = format!("Statistics startup sync failed: {error}");
    }
    let result = ratatui::run(|terminal| app.run(terminal));
    // Persist before optional statistics work, even if terminal cleanup failed.
    if !app.editor.any_dirty()
        && let Err(error) = app.persist_session()
    {
        eprintln!("Session not saved: {error}");
    }
    // Attempt a final flush even if the terminal loop returned an I/O error.
    let flush_result = app
        .statistics
        .as_mut()
        .map_or(Ok(()), |tracker| tracker.flush());
    if let Err(error) = flush_result {
        eprintln!("Writing statistics not saved (pending activity lost on exit): {error}");
    } else if result.is_ok()
        && app.statistics_sync.enabled
        && app.statistics_sync.export_on_exit
        && let Err(error) = app.sync_statistics(true)
    {
        eprintln!("Statistics exit sync failed (local statistics retained): {error}");
    }
    result?;
    Ok(())
}

#[cfg(test)]
mod lesson6_tests {
    use super::*;

    #[test]
    fn wiki_completion_filters_by_path_title_and_id() {
        let mut dialog = WikiCompletionDialog::new(vec![
            NoteSuggestion {
                label: "Humanization — Antibody/VHH.md [123]".into(),
                link: "Antibody/VHH".into(),
            },
            NoteSuggestion {
                label: "SEC — Analytics/SEC.md [456]".into(),
                link: "Analytics/SEC".into(),
            },
        ]);
        assert_eq!(dialog.matches.len(), 2);
        dialog.query = "human".into();
        dialog.filter();
        assert_eq!(dialog.matches, vec![0]);
        dialog.query = "analytics".into();
        dialog.filter();
        assert_eq!(dialog.matches, vec![1]);
    }

    #[test]
    fn double_bracket_in_insert_mode_inserts_selected_existing_note() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Current.md");
        fs::write(&source, "# Current\n").unwrap();
        fs::write(dir.path().join("Target.md"), "# Target\n").unwrap();
        let mut app = App::new(
            dir.path().to_path_buf(),
            None,
            ThemeChoice::Dark,
            ColorOverrides::default(),
            Appearance::Dark,
            AutoThemes::default(),
        )
        .unwrap();
        app.select_path(&source);
        app.enter().unwrap();
        app.handle_editor_key(KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE));
        for _ in 0..2 {
            app.handle_editor_key(KeyEvent::new(KeyCode::Char('['), KeyModifiers::NONE));
        }
        assert!(app.wiki_completion.is_some());
        app.handle_wiki_completion_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.wiki_completion.is_none());
        assert!(
            app.editor
                .as_ref()
                .unwrap()
                .state
                .lines
                .to_string()
                .contains("[[Target]]")
        );
        assert!(app.editor.as_ref().unwrap().is_dirty());
    }

    #[test]
    fn wiki_anchor_completion_and_navigation_preserve_dirty_buffers() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Current.md");
        let target = dir.path().join("Target.md");
        fs::write(&source, "\n# Current\n").unwrap();
        fs::write(&target, "# Intro\n\n## Results\nData ^sample\n").unwrap();
        let mut app = App::new(
            dir.path().to_path_buf(),
            None,
            ThemeChoice::Dark,
            ColorOverrides::default(),
            Appearance::Dark,
            AutoThemes::default(),
        )
        .unwrap();
        app.select_path(&source);
        app.enter().unwrap();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.handle_editor_key(key(KeyCode::Char('i')));
        for _ in 0..2 {
            app.handle_editor_key(key(KeyCode::Char('[')));
        }
        app.handle_wiki_completion_key(key(KeyCode::Tab));
        assert_eq!(
            app.wiki_completion.as_ref().unwrap().anchor_note.as_deref(),
            Some("Target")
        );
        for ch in "Results".chars() {
            app.handle_wiki_completion_key(key(KeyCode::Char(ch)));
        }
        app.handle_wiki_completion_key(key(KeyCode::Enter));
        app.handle_editor_key(key(KeyCode::Esc));
        assert!(
            app.editor
                .as_ref()
                .unwrap()
                .state
                .lines
                .to_string()
                .contains("[[Target#Results]]")
        );
        let old_cursor = app.editor.as_ref().unwrap().state.cursor;
        app.show_links(false);
        app.handle_link_key(key(KeyCode::Enter));
        assert_eq!(app.editor.as_ref().unwrap().path, target);
        assert_eq!(app.editor.as_ref().unwrap().state.cursor.row, 2);
        app.previous_note();
        assert_eq!(app.editor.as_ref().unwrap().path, source);
        assert_eq!(app.editor.as_ref().unwrap().state.cursor, old_cursor);
        assert!(app.editor.as_ref().unwrap().is_dirty());
    }

    #[test]
    fn same_note_anchor_picker_works_without_other_notes() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Only.md");
        fs::write(&source, "\n# Here\nBlock ^sample\n").unwrap();
        let mut app = App::new(
            dir.path().to_path_buf(),
            None,
            ThemeChoice::Dark,
            ColorOverrides::default(),
            Appearance::Dark,
            AutoThemes::default(),
        )
        .unwrap();
        app.select_path(&source);
        app.enter().unwrap();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.handle_editor_key(key(KeyCode::Char('i')));
        for _ in 0..2 {
            app.handle_editor_key(key(KeyCode::Char('[')));
        }
        app.handle_wiki_completion_key(key(KeyCode::Char('#')));
        for ch in "^sample".chars() {
            app.handle_wiki_completion_key(key(KeyCode::Char(ch)));
        }
        app.handle_wiki_completion_key(key(KeyCode::Enter));
        app.handle_editor_key(key(KeyCode::Esc));
        assert!(
            app.editor
                .as_ref()
                .unwrap()
                .state
                .lines
                .to_string()
                .contains("[[#^sample]]")
        );
        let old_cursor = app.editor.as_ref().unwrap().state.cursor;
        app.show_links(false);
        app.handle_link_key(key(KeyCode::Enter));
        assert_eq!(app.editor.as_ref().unwrap().state.cursor.row, 2);
        app.previous_note();
        assert_eq!(app.editor.as_ref().unwrap().state.cursor, old_cursor);
    }

    #[test]
    fn canceling_wiki_completion_leaves_literal_brackets() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Current.md");
        fs::write(&source, "# Current\n").unwrap();
        fs::write(dir.path().join("Target.md"), "# Target\n").unwrap();
        let mut app = App::new(
            dir.path().to_path_buf(),
            None,
            ThemeChoice::Dark,
            ColorOverrides::default(),
            Appearance::Dark,
            AutoThemes::default(),
        )
        .unwrap();
        app.select_path(&source);
        app.enter().unwrap();
        app.handle_editor_key(KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE));
        for _ in 0..2 {
            app.handle_editor_key(KeyEvent::new(KeyCode::Char('['), KeyModifiers::NONE));
        }
        app.handle_wiki_completion_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(app.wiki_completion.is_none());
        let text = app.editor.as_ref().unwrap().state.lines.to_string();
        assert!(text.contains("[[]]"));
        assert!(!text.contains("[[Target]]"));
        for ch in "Manual]]".chars() {
            app.handle_editor_key(KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE));
        }
        assert!(
            app.editor
                .as_ref()
                .unwrap()
                .state
                .lines
                .to_string()
                .contains("[[Manual]]")
        );
    }

    #[test]
    fn filename_search_is_case_insensitive_and_non_destructive() {
        let entries = vec![
            Entry {
                name: "CD4-SEC.md".into(),
                path: "CD4-SEC.md".into(),
                is_dir: false,
            },
            Entry {
                name: "VHH.json".into(),
                path: "VHH.json".into(),
                is_dir: false,
            },
            Entry {
                name: "Antibody".into(),
                path: "Antibody".into(),
                is_dir: true,
            },
        ];
        let mut dialog = FindDialog::new(&entries);
        dialog.query = "cd4".into();
        dialog.filter(&entries);
        assert_eq!(dialog.matches, vec![0]);
        dialog.query = "ANTIBODY".into();
        dialog.filter(&entries);
        assert_eq!(dialog.matches, vec![2]);
        assert_eq!(entries[0].name, "CD4-SEC.md");
    }
}

#[cfg(test)]
mod lesson73_app_tests {
    use super::*;
    #[test]
    fn hotkeys_resize_in_both_directions_without_editing_notes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Note.md");
        fs::write(&path, "# Original\n").unwrap();
        let mut app = App::new(
            dir.path().to_path_buf(),
            None,
            ThemeChoice::Dark,
            ColorOverrides::default(),
            Appearance::Dark,
            AutoThemes::default(),
        )
        .unwrap();
        let dispatch = |app: &mut App, key| {
            let Some(command) =
                crate::commands::Command::from_key(crate::commands::KeyScope::Global, key)
            else {
                return false;
            };
            assert!(!app.execute_command(command).unwrap());
            true
        };
        assert!(dispatch(
            &mut app,
            KeyEvent::new(KeyCode::Char('l'), KeyModifiers::ALT)
        ));
        assert_eq!(app.browser_width_percent, 40);
        assert!(dispatch(
            &mut app,
            KeyEvent::new(KeyCode::Left, KeyModifiers::ALT)
        ));
        assert_eq!(app.browser_width_percent, 35);
        assert!(!dispatch(
            &mut app,
            KeyEvent::new(KeyCode::Char('l'), KeyModifiers::NONE)
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), "# Original\n");
    }
}

#[cfg(test)]
mod lesson74_snippet_app_tests {
    use super::*;

    #[test]
    fn applies_template_to_empty_note_without_automatic_save() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Empty.md");
        fs::write(&path, "").unwrap();
        let mut app = App::new(
            dir.path().to_path_buf(),
            None,
            ThemeChoice::Dark,
            ColorOverrides::default(),
            Appearance::Dark,
            AutoThemes::default(),
        )
        .unwrap();
        app.select_path(&path);
        app.enter().unwrap();
        let snippet = Snippet {
            name: "test".into(),
            source: "---
title: ${1:Untitled}
id: $ZKN_ID
---

$0"
            .into(),
        };
        let mut fields = snippets::fields(&snippet.source).unwrap();
        fields[0].value = "New Note".into();
        app.apply_snippet(&snippet, &fields);
        let note = app.editor.as_ref().unwrap();
        assert!(note.is_dirty());
        assert!(note.state.lines.to_string().contains("title: New Note"));
        assert_eq!(fs::read_to_string(path).unwrap(), "");
    }

    #[test]
    fn refuses_template_on_existing_note() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Existing.md");
        fs::write(
            &path,
            "# Preserve me
",
        )
        .unwrap();
        let mut app = App::new(
            dir.path().to_path_buf(),
            None,
            ThemeChoice::Dark,
            ColorOverrides::default(),
            Appearance::Dark,
            AutoThemes::default(),
        )
        .unwrap();
        app.select_path(&path);
        app.enter().unwrap();
        app.apply_snippet(
            &Snippet {
                name: "test".into(),
                source: "Changed".into(),
            },
            &[],
        );
        assert_eq!(
            app.editor.as_ref().unwrap().state.lines.to_string(),
            "# Preserve me
"
        );
        assert!(!app.editor.as_ref().unwrap().is_dirty());
    }
}

#[cfg(test)]
mod lesson75_search_app_tests {
    use super::*;

    #[test]
    fn text_search_opens_note_and_closes_dialog() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("Target.md");
        fs::write(
            &target,
            "---\ntags: [vhh]\n---\n# Title\nFramework details\n",
        )
        .unwrap();
        let mut app = App::new(
            dir.path().to_path_buf(),
            None,
            ThemeChoice::Dark,
            ColorOverrides::default(),
            Appearance::Dark,
            AutoThemes::default(),
        )
        .unwrap();
        app.open_vault_search(SearchMode::Text);
        let dialog = app.vault_search.as_mut().unwrap();
        dialog.query = "framework".into();
        dialog.filter();
        assert_eq!(dialog.matches.len(), 1);
        app.handle_vault_search_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.vault_search.is_none());
        assert_eq!(app.editor.as_ref().unwrap().path, target);
    }

    #[test]
    fn search_switches_notes_without_discarding_unsaved_changes() {
        let dir = tempfile::tempdir().unwrap();
        let first = dir.path().join("First.md");
        let second = dir.path().join("Second.md");
        fs::write(&first, "# First\n").unwrap();
        fs::write(&second, "# Second\nFind a unique antibody\n").unwrap();
        let mut app = App::new(
            dir.path().to_path_buf(),
            None,
            ThemeChoice::Dark,
            ColorOverrides::default(),
            Appearance::Dark,
            AutoThemes::default(),
        )
        .unwrap();
        app.select_path(&first);
        app.enter().unwrap();
        app.handle_editor_key(KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE));
        app.handle_editor_key(KeyEvent::new(KeyCode::Char('X'), KeyModifiers::NONE));
        assert!(app.editor.as_ref().unwrap().is_dirty());
        app.open_vault_search(SearchMode::Text);
        let dialog = app.vault_search.as_mut().unwrap();
        dialog.query = "unique antibody".into();
        dialog.filter();
        assert_eq!(dialog.matches.len(), 1);
        app.handle_vault_search_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE));
        assert!(app.vault_search.is_none());
        assert_eq!(app.editor.as_ref().unwrap().path, second);
        assert_eq!(app.editor.len(), 2);
        app.previous_note();
        let note = app.editor.as_ref().unwrap();
        assert_eq!(note.path, first);
        assert!(note.is_dirty());
        assert!(note.state.lines.to_string().contains('X'));
        assert_eq!(fs::read_to_string(&first).unwrap(), "# First\n");
    }
}

#[cfg(test)]
mod breadcrumb_tests {
    use super::*;

    #[test]
    fn workspace_and_nested_directory() {
        let root = Path::new("/home/sam/Notes");
        assert_eq!(breadcrumb_parts(root, root), vec!["Notes"]);
        assert_eq!(
            breadcrumb_parts(root, &root.join("Antibody/VHH")),
            vec!["Notes", "Antibody", "VHH"]
        );
        assert_eq!(
            breadcrumb_parts(root, Path::new("/tmp/Other")),
            vec!["/", "tmp", "Other"]
        );
    }

    #[test]
    fn long_paths_keep_current_folder() {
        let parts = ["Notes", "Antibody", "VHH"].map(str::to_owned);
        assert_eq!(fit_breadcrumb(&parts, 80), parts.to_vec());
        assert_eq!(fit_breadcrumb(&parts, 7), vec!["…", "VHH"]);
        assert_eq!(fit_breadcrumb(&parts, 2), vec!["…H"]);
        assert!(fit_breadcrumb(&parts, 0).is_empty());
    }

    #[test]
    fn unicode_and_control_characters_are_safe() {
        let parts = ["Notes", "抗体研究"].map(str::to_owned);
        for width in 0..25 {
            let fitted = fit_breadcrumb(&parts, width).join(" › ");
            assert!(Span::raw(fitted).width() <= width);
        }
        assert_eq!(display_component("a\nb"), "a�b");
    }
}

#[cfg(test)]
mod command_dispatch_tests {
    use super::*;
    use crate::commands::Command;

    #[test]
    fn folder_navigation_does_not_open_files_and_dirty_notes_stay_open() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Note.md");
        fs::write(&path, "# Original\n").unwrap();
        let mut app = App::new(
            dir.path().to_path_buf(),
            None,
            ThemeChoice::Dark,
            ColorOverrides::default(),
            Appearance::Dark,
            AutoThemes::default(),
        )
        .unwrap();
        app.select_path(&path);
        assert!(!app.execute_command(Command::EnterFolder).unwrap());
        assert!(app.editor.is_none());
        assert!(!app.execute_command(Command::OpenSelection).unwrap());
        assert!(app.editor.is_some());
        app.handle_editor_key(KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE));
        app.handle_editor_key(KeyEvent::new(KeyCode::Char('X'), KeyModifiers::NONE));
        app.handle_editor_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(app.editor.as_ref().unwrap().is_dirty());
        assert!(!app.execute_command(Command::Close).unwrap());
        assert!(app.editor.as_ref().unwrap().is_dirty());
        assert!(!app.execute_command(Command::Quit).unwrap());
        assert!(app.editor.is_some());
        assert_eq!(fs::read_to_string(&path).unwrap(), "# Original\n");
        app.handle_editor_key(KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL));
        assert!(!app.editor.as_ref().unwrap().is_dirty());
        assert!(fs::read_to_string(&path).unwrap().contains('X'));
        assert!(!app.execute_command(Command::Close).unwrap());
        assert!(app.editor.is_none());
        assert!(app.execute_command(Command::Quit).unwrap());
    }

    #[test]
    fn trash_dispatch_opens_confirmation_without_removing_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Note.md");
        fs::write(&path, "# Keep me\n").unwrap();
        let mut app = App::new(
            dir.path().to_path_buf(),
            None,
            ThemeChoice::Dark,
            ColorOverrides::default(),
            Appearance::Dark,
            AutoThemes::default(),
        )
        .unwrap();
        app.select_path(&path);
        assert!(!app.execute_command(Command::Trash).unwrap());
        assert!(matches!(
            app.prompt.as_ref().map(|prompt| &prompt.kind),
            Some(PromptKind::Trash { .. })
        ));
        app.handle_prompt_key(KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(app.prompt.is_none());
        assert!(path.exists());
    }
}

#[cfg(test)]
mod panel_management_tests {
    use super::*;
    use crate::commands::{Command, KeyScope};
    use ratatui::layout::Rect;

    #[test]
    fn panel_commands_keep_dirty_buffer_and_restore_browser() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Note.md");
        fs::write(&path, "# Original\n").unwrap();
        let mut app = App::new(
            dir.path().to_path_buf(),
            None,
            ThemeChoice::Dark,
            ColorOverrides::default(),
            Appearance::Dark,
            AutoThemes::default(),
        )
        .unwrap();
        app.select_path(&path);
        app.enter().unwrap();
        app.handle_editor_key(KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE));
        app.handle_editor_key(KeyEvent::new(KeyCode::Char('X'), KeyModifiers::NONE));
        let note = app.editor.as_ref().unwrap();
        assert!(note.is_dirty());
        let text = note.state.lines.to_string();
        let cursor = note.state.cursor;
        let mode = note.state.mode.name().to_owned();
        for key in [KeyCode::F(2), KeyCode::F(3), KeyCode::F(4)] {
            let command =
                Command::from_key(KeyScope::Global, KeyEvent::new(key, KeyModifiers::NONE))
                    .unwrap();
            assert!(!app.execute_command(command).unwrap());
        }
        assert!(!app.panels.show_files);
        assert!(!app.panels.show_preview);
        assert!(app.panels.show_outline);
        let note = app.editor.as_ref().unwrap();
        assert_eq!(note.state.lines.to_string(), text);
        assert_eq!(note.state.cursor, cursor);
        assert_eq!(note.state.mode.name(), mode.as_str());
        assert_eq!(fs::read_to_string(&path).unwrap(), "# Original\n");
        app.close_editor(false);
        assert!(app.editor.is_some());
        app.close_editor(true);
        assert!(app.editor.is_none());
        assert_eq!(
            app.panels
                .areas(
                    Rect::new(0, 0, 100, 20),
                    app.browser_width_percent,
                    false,
                    false
                )
                .map(|r| r.width),
            [100, 0, 0]
        );
        app.enter().unwrap();
        assert_eq!(
            app.panels
                .areas(
                    Rect::new(0, 0, 100, 20),
                    app.browser_width_percent,
                    true,
                    false
                )
                .map(|r| r.width),
            [0, 75, 25]
        );
    }
}
