//! Terminal lifecycle, cursor shape and input event routing.

use super::App;
use crate::commands::{Command, KeyScope};
use crossterm::cursor::SetCursorStyle;
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind,
    KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use edtui::{EditorEventHandler, EditorMode};
use ratatui::{DefaultTerminal, layout::Position};
use std::{io, time::Duration};

// Restore native terminal mouse selection on exit, including unwinding.
struct MouseCapture;

impl Drop for MouseCapture {
    fn drop(&mut self) {
        let _ = crossterm::execute!(io::stdout(), DisableMouseCapture);
    }
}

impl App {
    pub(super) fn run(&mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        let _mouse_capture = MouseCapture;
        crossterm::execute!(io::stdout(), EnableMouseCapture)?;
        let result = self.run_loop(terminal);
        // Restore the cursor configured by the user in Foot/other terminals.
        let reset = crossterm::execute!(io::stdout(), SetCursorStyle::DefaultUserShape);
        match result {
            Err(error) => Err(error),
            Ok(()) => reset,
        }
    }

    fn run_loop(&mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        let mut previous_insert_mode = None;
        loop {
            if let Some(tracker) = &mut self.statistics {
                tracker.flush_if_due();
            }
            self.poll_graph_selection();
            self.poll_analytics();
            let in_insert = self.metadata.as_ref().map_or_else(
                || {
                    self.editor
                        .as_ref()
                        .is_some_and(|note| note.state.mode == EditorMode::Insert)
                },
                |metadata| metadata.state.mode == EditorMode::Insert,
            );
            if previous_insert_mode != Some(in_insert) {
                let shape = if in_insert {
                    SetCursorStyle::BlinkingBar
                } else {
                    SetCursorStyle::BlinkingBlock
                };
                crossterm::execute!(io::stdout(), shape)?;
                previous_insert_mode = Some(in_insert);
            }
            self.poll_research_attachments();
            self.poll_export();
            self.sync_system_theme();
            terminal.draw(|frame| self.draw(frame))?;
            // Poll instead of waiting forever: The desktop may change its theme
            // while the user isn't pressing any keys.
            if !event::poll(Duration::from_millis(400))? {
                continue;
            }
            match event::read()? {
                Event::Key(key) => {
                    if self.route_key(key)? {
                        return Ok(());
                    }
                }
                Event::Mouse(mouse) => self.route_mouse(mouse),
                _ => {}
            }
        }
    }

    /// Use EdTUI's own rendered-coordinate mapping rather than guessing from
    /// line numbers, scroll offsets, wrapping, or Unicode character widths.
    fn route_mouse(&mut self, mouse: MouseEvent) {
        if mouse.kind != MouseEventKind::Down(MouseButton::Left)
            || !mouse.modifiers.is_empty()
            || self.has_active_popup()
            || self.note_search.input.is_some()
            || !self
                .editor_mouse_area
                .contains(Position::new(mouse.column, mouse.row))
        {
            return;
        }
        let Some(note) = self.editor.as_mut() else {
            return;
        };
        let insert = note.state.mode == EditorMode::Insert;
        if !matches!(
            note.state.mode,
            EditorMode::Normal | EditorMode::Insert | EditorMode::Visual
        ) {
            return;
        }
        self.editor_keys = EditorEventHandler::default();
        if let Some(projected) = &mut self.concealed_editor {
            // EdTUI resolves wrapping, scroll and Unicode in display coordinates.
            std::mem::swap(&mut note.state.lines, &mut projected.lines);
            self.editor_keys.on_mouse_event(mouse, &mut note.state);
            std::mem::swap(&mut note.state.lines, &mut projected.lines);
            note.state.cursor = projected.source_position(note.state.cursor);
        } else {
            self.editor_keys.on_mouse_event(mouse, &mut note.state);
        }
        // A plain click moves the caret, rather than starting a selection.
        note.state.mode = if insert {
            EditorMode::Insert
        } else {
            EditorMode::Normal
        };
        note.state.selection = None;
        self.outline_view.focused = false;
        self.writing.leader = false;
        self.buffer_prefix = None;
        self.pending_open_bracket = false;
        self.note_search.painted.clear();
        note.state.clear_highlights();
    }

    /// Observe the result of a routed key, including modal insertions and Vim
    /// commands. Never compare the contents of two different buffers.
    fn route_key(&mut self, key: KeyEvent) -> io::Result<bool> {
        let before = if key.kind == KeyEventKind::Press && self.statistics.is_some() {
            self.editor
                .as_ref()
                .map(|note| (note.path.clone(), note.state.lines.to_string()))
        } else {
            None
        };
        let result = self.dispatch_key(key);
        if let Some((path, before)) = before
            && let Some(note) = self.editor.as_ref().filter(|note| note.path == path)
            && let Some(tracker) = &mut self.statistics
            && let Err(error) = tracker.record_edit(
                chrono::Local::now().date_naive(),
                &before,
                &note.state.lines.to_string(),
            )
        {
            self.message = format!("Writing statistics edit not counted: {error}");
        }
        result
    }

    /// Route one terminal key; true requests application exit.
    fn dispatch_key(&mut self, key: KeyEvent) -> io::Result<bool> {
        if key.kind != KeyEventKind::Press {
            return Ok(false);
        }
        if self.daily_calendar.is_some() {
            self.handle_daily_calendar_key(key);
            return Ok(false);
        }
        if self.markdown_insert.is_some() {
            self.handle_markdown_insert_key(key);
            return Ok(false);
        }
        if self.export_dialog.is_some() {
            self.handle_export_key(key);
            return Ok(false);
        }
        if self.metadata.is_some() {
            self.handle_metadata_key(key);
            return Ok(false);
        }
        if self.snippet_form.is_some() {
            self.handle_snippet_form_key(key);
            return Ok(false);
        }
        if self.snippet_picker.is_some() {
            self.handle_snippet_picker_key(key);
            return Ok(false);
        }
        if self.links.is_some() {
            self.handle_link_key(key);
            return Ok(false);
        }
        if self.research_dialog.is_some() {
            self.handle_research_key(key);
            return Ok(false);
        }
        if self.citation_picker.is_some() {
            self.handle_citation_key(key);
            return Ok(false);
        }
        if self.wiki_completion.is_some() {
            self.handle_wiki_completion_key(key);
            return Ok(false);
        }
        if self.prompt.is_some() {
            self.handle_prompt_key(key);
            return Ok(false);
        }
        if self.find_dialog.is_some() {
            self.handle_find_key(key);
            return Ok(false);
        }
        if self.vault_search.is_some() {
            self.handle_vault_search_key(key);
            return Ok(false);
        }
        if self.heading_search.is_some() {
            self.handle_heading_search_key(key);
            return Ok(false);
        }
        if self.buffer_picker.is_some() {
            self.handle_buffer_picker_key(key);
            return Ok(false);
        }
        if self.command_palette.is_some() {
            return self.handle_command_palette_key(key);
        }
        if self.note_search.input.is_some() {
            self.handle_note_search_key(key);
            return Ok(false);
        }
        // Ex input owns its keys just like the other modal inputs.
        if self.command.is_some() {
            self.handle_editor_key(key);
            return Ok(std::mem::take(&mut self.quit_requested));
        }
        if let Some(command) = Command::from_key(KeyScope::Global, key) {
            self.writing.leader = false;
            self.buffer_prefix = None;
            self.pending_open_bracket = false;
            return self.execute_command(command);
        }
        if self.outline_view.focused {
            self.handle_outline_key(key);
            return Ok(false);
        }
        if self.editor.is_some() {
            self.handle_editor_key(key);
            return Ok(std::mem::take(&mut self.quit_requested));
        }
        if key.code == KeyCode::Char(':')
            && !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            self.command = Some(String::new());
            return Ok(false);
        }
        if let Some(command) = Command::from_key(KeyScope::Browser, key) {
            return self.execute_command(command);
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Appearance, AutoThemes, ColorOverrides, ThemeChoice};
    use crossterm::event::{KeyCode, KeyModifiers};
    use std::fs;

    fn fixture() -> (tempfile::TempDir, App) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("Navigation.md");
        fs::write(&path, "# First\nbody\n## Second\n").unwrap();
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
        (dir, app)
    }

    fn press(app: &mut App, code: KeyCode) {
        assert!(
            !app.route_key(KeyEvent::new(code, KeyModifiers::NONE))
                .unwrap()
        );
    }

    fn type_text(app: &mut App, text: &str) {
        for ch in text.chars() {
            press(app, KeyCode::Char(ch));
        }
    }

    #[test]
    fn daily_commands_open_from_browser_and_keep_unsaved_buffers() {
        let (_dir, mut app) = fixture();
        app.snippets_dir = app.root.join("unused-snippets");
        type_text(&mut app, ":daily 2026-12-01");
        press(&mut app, KeyCode::Enter);
        let first = app.root.join("Daily/2026/12/2026-12-01.md");
        assert_eq!(app.editor.as_ref().unwrap().path, first);
        assert_eq!(app.current_dir, first.parent().unwrap());
        let original = fs::read_to_string(&first).unwrap();
        press(&mut app, KeyCode::Char('i'));
        type_text(&mut app, "unsaved");
        press(&mut app, KeyCode::Esc);
        let edited = app.editor.as_ref().unwrap().state.lines.to_string();
        type_text(&mut app, ":daily 2026-12-02");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.editor.len(), 2);
        type_text(&mut app, ":daily 2026-12-01");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.editor.len(), 2);
        let note = app.editor.as_ref().unwrap();
        assert_eq!(note.path, first);
        assert_eq!(note.state.lines.to_string(), edited);
        assert!(note.is_dirty());
        assert_eq!(fs::read_to_string(&first).unwrap(), original);
        type_text(&mut app, ":daily 2026-02-29");
        press(&mut app, KeyCode::Enter);
        assert!(app.message.contains("Use :daily"));
        assert_eq!(app.editor.as_ref().unwrap().path, first);
        assert_eq!(app.editor.len(), 2);
    }

    #[test]
    fn daily_calendar_is_modal_and_browsing_does_not_create_notes() {
        let (_dir, mut app) = fixture();
        app.snippets_dir = app.root.join("unused-snippets");
        type_text(&mut app, ":daily calendar");
        press(&mut app, KeyCode::Enter);
        assert!(app.has_active_popup());
        let today = chrono::Local::now().date_naive();
        assert_eq!(app.daily_calendar.as_ref().unwrap().selected, today);
        let panels = app.panels;
        press(&mut app, KeyCode::F(4));
        press(&mut app, KeyCode::F(8));
        assert_eq!(app.panels, panels);
        assert!(app.command_palette.is_none());
        press(&mut app, KeyCode::Char('l'));
        assert_eq!(
            app.daily_calendar.as_ref().unwrap().selected,
            today.succ_opt().unwrap()
        );
        assert!(!app.root.join("Daily").exists());
        press(&mut app, KeyCode::Char('t'));
        press(&mut app, KeyCode::Esc);
        assert!(!app.has_active_popup());
        assert!(app.editor.is_none());
        assert!(!app.root.join("Daily").exists());
        press(&mut app, KeyCode::F(8));
        type_text(&mut app, "daily notes calendar");
        press(&mut app, KeyCode::Enter);
        assert!(app.daily_calendar.is_some());
        press(&mut app, KeyCode::Enter);
        assert!(!app.has_active_popup());
        assert_eq!(
            app.editor.as_ref().unwrap().path,
            app.root.join(today.format("Daily/%Y/%m/%F.md").to_string())
        );
    }

    #[test]
    fn daily_calendar_navigates_months_and_preserves_dirty_buffers() {
        use crate::app::daily_calendar::DayStatus;
        use chrono::NaiveDate;
        let (_dir, mut app) = fixture();
        app.snippets_dir = app.root.join("unused-snippets");
        type_text(&mut app, ":daily 2024-01-31");
        press(&mut app, KeyCode::Enter);
        let original = app.editor.as_ref().unwrap().path.clone();
        press(&mut app, KeyCode::Char('i'));
        type_text(&mut app, "unsaved");
        press(&mut app, KeyCode::Esc);
        let edited = app.editor.as_ref().unwrap().state.lines.to_string();
        type_text(&mut app, ":daily calendar");
        press(&mut app, KeyCode::Enter);
        let jan = NaiveDate::from_ymd_opt(2024, 1, 31).unwrap();
        let feb = NaiveDate::from_ymd_opt(2024, 2, 29).unwrap();
        let calendar = app.daily_calendar.as_ref().unwrap();
        assert_eq!(calendar.selected, jan);
        assert_eq!(calendar.status(jan), DayStatus::Exists);
        press(&mut app, KeyCode::PageDown);
        assert_eq!(app.daily_calendar.as_ref().unwrap().selected, feb);
        assert_eq!(
            app.daily_calendar.as_ref().unwrap().status(feb),
            DayStatus::Missing
        );
        assert!(!app.root.join("Daily/2024/02").exists());
        // Render the normal grid and compact fallback without changing buffers.
        for (width, height) in [(80, 24), (30, 8)] {
            let mut terminal =
                ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
            terminal.draw(|frame| app.draw(frame)).unwrap();
            if width == 80 {
                let buffer = terminal.backend().buffer();
                assert!((0..height).any(|y| {
                    let row: String = (0..width).map(|x| buffer[(x, y)].symbol()).collect();
                    row.contains("February 2024")
                }));
            }
        }
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            app.editor.as_ref().unwrap().path,
            app.root.join("Daily/2024/02/2024-02-29.md")
        );
        assert_eq!(app.editor.len(), 2);
        type_text(&mut app, ":daily calendar");
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('['));
        press(&mut app, KeyCode::Right);
        press(&mut app, KeyCode::Right);
        assert_eq!(app.daily_calendar.as_ref().unwrap().selected, jan);
        press(&mut app, KeyCode::Enter);
        let note = app.editor.as_ref().unwrap();
        assert_eq!(note.path, original);
        assert!(note.is_dirty());
        assert_eq!(note.state.lines.to_string(), edited);
        assert_eq!(app.editor.len(), 2);
    }

    #[test]
    fn daily_navigation_is_relative_to_open_note() {
        let (_dir, mut app) = fixture();
        app.snippets_dir = app.root.join("unused-snippets");
        type_text(&mut app, ":daily prev");
        press(&mut app, KeyCode::Enter);
        assert!(app.editor.is_none());
        type_text(&mut app, ":daily 2024-03-01");
        press(&mut app, KeyCode::Enter);
        type_text(&mut app, ":daily prev");
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            app.editor.as_ref().unwrap().path,
            app.root.join("Daily/2024/02/2024-02-29.md")
        );
        type_text(&mut app, ":daily next");
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            app.editor.as_ref().unwrap().path,
            app.root.join("Daily/2024/03/2024-03-01.md")
        );
        assert_eq!(app.editor.len(), 2);
    }

    #[test]
    fn daily_from_palette_and_relative_commands() {
        let (_dir, mut app) = fixture();
        app.snippets_dir = app.root.join("unused-snippets");
        press(&mut app, KeyCode::F(8));
        type_text(&mut app, "daily");
        press(&mut app, KeyCode::Enter);
        let today = chrono::Local::now().date_naive();
        assert_eq!(
            app.editor.as_ref().unwrap().path,
            app.root.join(today.format("Daily/%Y/%m/%F.md").to_string())
        );
        for (argument, date) in [
            ("yesterday", today.pred_opt().unwrap()),
            ("tomorrow", today.succ_opt().unwrap()),
        ] {
            type_text(&mut app, &format!(":daily {argument}"));
            press(&mut app, KeyCode::Enter);
            assert_eq!(
                app.editor.as_ref().unwrap().path,
                app.root.join(date.format("Daily/%Y/%m/%F.md").to_string())
            );
        }
        type_text(&mut app, ":daily");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.editor.len(), 3);
    }

    #[test]
    fn mouse_click_on_compacted_text_maps_back_to_source_column() {
        let (_dir, mut app) = fixture();
        press(&mut app, KeyCode::Enter);
        app.writing.editor.line_numbers = false;
        app.writing.editor.word_wrap = false;
        let source = "First\nA **bold** tail";
        let note = app.editor.as_mut().unwrap();
        note.state.lines = edtui::Lines::new(
            source
                .split('\n')
                .map(|line| line.chars().collect::<Vec<char>>())
                .collect::<Vec<Vec<char>>>(),
        );
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 25)).unwrap();
        for mode in [EditorMode::Normal, EditorMode::Insert] {
            let note = app.editor.as_mut().unwrap();
            note.state.mode = mode;
            note.state.cursor = edtui::Index2::new(0, 0);
            terminal.draw(|frame| app.draw(frame)).unwrap();
            assert!(app.concealed_editor.is_some());
            let area = app.editor_mouse_area;
            // The displayed 'o' is at column 3, but at source column 5.
            app.route_mouse(MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: area.x + 3,
                row: area.y + 1,
                modifiers: KeyModifiers::NONE,
            });
            let note = app.editor.as_ref().unwrap();
            assert_eq!(note.state.cursor, edtui::Index2::new(1, 5));
            assert_eq!(note.state.mode, mode);
            assert_eq!(note.state.lines.to_string(), source);
        }
    }

    #[test]
    fn mouse_click_moves_cursor_without_editing_or_crossing_modal_boundaries() {
        let (_dir, mut app) = fixture();
        press(&mut app, KeyCode::Enter);
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(100, 25)).unwrap();
        for insert in [false, true] {
            if insert {
                press(&mut app, KeyCode::Char('i'));
            }
            app.editor.as_mut().unwrap().state.cursor = edtui::Index2::new(1, 2);
            terminal.draw(|frame| app.draw(frame)).unwrap();
            let target = app
                .editor
                .as_ref()
                .unwrap()
                .state
                .cursor_screen_position()
                .unwrap();
            app.editor.as_mut().unwrap().state.cursor = edtui::Index2::new(0, 0);
            terminal.draw(|frame| app.draw(frame)).unwrap();
            let click = MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: target.x,
                row: target.y,
                modifiers: KeyModifiers::NONE,
            };
            app.route_mouse(click);
            let note = app.editor.as_ref().unwrap();
            assert_eq!(note.state.cursor, edtui::Index2::new(1, 2));
            assert_eq!(note.state.mode == EditorMode::Insert, insert);
            assert!(!note.is_dirty());
            app.route_mouse(MouseEvent {
                column: 0,
                row: 0,
                ..click
            });
            assert_eq!(
                app.editor.as_ref().unwrap().state.cursor,
                edtui::Index2::new(1, 2)
            );
            app.command = Some(String::new());
            app.editor.as_mut().unwrap().state.cursor = edtui::Index2::new(0, 0);
            app.route_mouse(click);
            assert_eq!(
                app.editor.as_ref().unwrap().state.cursor,
                edtui::Index2::new(0, 0)
            );
            app.command = None;
        }
    }

    #[test]
    fn insert_mode_pairs_skips_and_removes_delimiters() {
        let (dir, mut app) = fixture();
        let path = dir.path().join("Empty.md");
        fs::write(&path, "").unwrap();
        app.editor.open(&path).unwrap();
        press(&mut app, KeyCode::Char('i'));
        for (open, close) in [('(', ')'), ('[', ']'), ('{', '}'), ('"', '"'), ('\'', '\'')] {
            press(&mut app, KeyCode::Char(open));
            let note = app.editor.as_ref().unwrap();
            assert_eq!(note.state.lines.to_string(), format!("{open}{close}"));
            assert_eq!(note.state.cursor, edtui::Index2::new(0, 1));
            press(&mut app, KeyCode::Backspace);
            assert_eq!(app.editor.as_ref().unwrap().state.lines.to_string(), "");
        }
        let text = "{[x(y)]} \"hello\" 'world' don't";
        type_text(&mut app, text);
        assert_eq!(app.editor.as_ref().unwrap().state.lines.to_string(), text);
        type_text(&mut app, r" \(");
        assert_eq!(
            app.editor.as_ref().unwrap().state.lines.to_string(),
            format!(r"{text} \(")
        );
    }

    #[test]
    fn directory_preview_lists_children_without_entering_directory() {
        let (dir, mut app) = fixture();
        let folder = dir.path().join("Projects");
        fs::create_dir_all(folder.join("Subfolder")).unwrap();
        fs::create_dir(folder.join(".archive")).unwrap();
        fs::create_dir(folder.join(".git")).unwrap();
        fs::write(folder.join("Note.md"), "not previewed recursively").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(folder.join("Subfolder"), folder.join("shortcut")).unwrap();
        app.refresh().unwrap();
        app.select_path(&folder);
        assert!(app.preview.contains("▸ Subfolder/"));
        assert!(app.preview.contains("Note.md"));
        assert!(!app.preview.contains(".archive"));
        assert!(!app.preview.contains(".git"));
        assert!(!app.preview.contains("shortcut"));
        assert!(!app.preview.contains("not previewed recursively"));
        assert_eq!(app.current_dir, app.root);
        assert!(app.editor.is_none());
        app.toggle_hidden_folders();
        assert!(app.preview.contains(".archive/"));
        assert!(!app.preview.contains(".git"));
    }

    #[test]
    fn citation_preview_preserves_picker_and_audit_jumps_without_editing() {
        use crate::app::research::ResearchDialog;
        let (dir, mut app) = fixture();
        let path = dir.path().join("Citations.md");
        let original = "α [@Known; @Missing]";
        fs::write(&path, original).unwrap();
        let bibliography = dir.path().join("references.json");
        fs::write(
            &bibliography,
            r#"[{"id":"Known","abstract":"Research summary"}]"#,
        )
        .unwrap();
        app.bibliography_path = Some(bibliography);
        app.editor.open(&path).unwrap();
        app.open_citation_picker();
        app.route_key(KeyEvent::new(KeyCode::Char('t'), KeyModifiers::CONTROL))
            .unwrap();
        app.route_key(KeyEvent::new(KeyCode::Char('v'), KeyModifiers::CONTROL))
            .unwrap();
        assert!(matches!(
            app.research_dialog,
            Some(ResearchDialog::Preview { .. })
        ));
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(45, 15)).unwrap();
        terminal.draw(|frame| app.draw(frame)).unwrap();
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.citation_picker.as_ref().unwrap().marked, vec!["Known"]);
        press(&mut app, KeyCode::Esc);
        app.editor.as_mut().unwrap().state.cursor = edtui::Index2::new(0, 3);
        app.preview_citation_at_cursor();
        assert!(matches!(
            app.research_dialog,
            Some(ResearchDialog::Preview { .. })
        ));
        press(&mut app, KeyCode::Esc);
        app.check_citations();
        assert!(
            matches!(&app.research_dialog, Some(ResearchDialog::Audit { hits, total: 2, .. }) if hits.len() == 1)
        );
        press(&mut app, KeyCode::Enter);
        let note = app.editor.as_ref().unwrap();
        assert_eq!(note.state.cursor, edtui::Index2::new(0, 11));
        assert_eq!(note.state.lines.to_string(), original);
        assert!(!note.is_dirty());
    }

    #[test]
    fn citation_pdf_lookup_result_supports_navigation() {
        use crate::app::research::ResearchDialog;
        let (_dir, mut app) = fixture();
        let (tx, rx) = std::sync::mpsc::channel();
        tx.send(Ok(vec![
            std::path::PathBuf::from("/tmp/one.pdf"),
            std::path::PathBuf::from("/tmp/two.pdf"),
        ]))
        .unwrap();
        app.research_dialog = Some(ResearchDialog::Preview {
            text: "Citation".into(),
            key: "Example".into(),
            pdfs: Vec::new(),
            selected: 0,
            scroll: 0,
            status: String::new(),
            lookup_status: String::new(),
            lookup: Some(rx),
        });
        app.poll_research_attachments();
        assert!(
            matches!(&app.research_dialog, Some(ResearchDialog::Preview { pdfs, lookup: None, .. }) if pdfs.len() == 2)
        );
        press(&mut app, KeyCode::Char('l'));
        assert!(matches!(
            &app.research_dialog,
            Some(ResearchDialog::Preview { selected: 1, .. })
        ));
        press(&mut app, KeyCode::Char('l'));
        assert!(matches!(
            &app.research_dialog,
            Some(ResearchDialog::Preview { selected: 1, .. })
        ));
        press(&mut app, KeyCode::Char('h'));
        assert!(matches!(
            &app.research_dialog,
            Some(ResearchDialog::Preview { selected: 0, .. })
        ));
        press(&mut app, KeyCode::Esc);
        assert!(app.research_dialog.is_none());
    }

    #[test]
    fn modified_browser_keys_do_not_open_prompts_or_quit() {
        let (dir, mut app) = fixture();
        for (code, modifiers) in [
            ('d', KeyModifiers::CONTROL),
            ('m', KeyModifiers::ALT),
            ('r', KeyModifiers::CONTROL),
            ('n', KeyModifiers::CONTROL),
            ('q', KeyModifiers::ALT),
        ] {
            assert!(
                !app.route_key(KeyEvent::new(KeyCode::Char(code), modifiers))
                    .unwrap()
            );
            assert!(!app.has_active_popup());
        }
        assert!(app.editor.is_none());
        assert!(dir.path().join("Navigation.md").exists());
        press(&mut app, KeyCode::Char('d'));
        assert!(app.prompt.is_some());
        press(&mut app, KeyCode::Esc);
        assert!(!app.has_active_popup());
        assert!(dir.path().join("Navigation.md").exists());
    }

    #[test]
    fn metadata_popup_isolated_apply_and_discard() {
        let (dir, mut app) = fixture();
        let path = dir.path().join("Metadata.md");
        let original = "---\ntitle: Test\n---\nBody\n";
        fs::write(&path, original).unwrap();
        app.editor.open(&path).unwrap();
        press(&mut app, KeyCode::Char(' '));
        press(&mut app, KeyCode::Char('m'));
        assert!(app.metadata.is_some());
        press(&mut app, KeyCode::Char('j'));
        assert!(
            !app.route_key(KeyEvent::new(KeyCode::Char('A'), KeyModifiers::SHIFT))
                .unwrap()
        );
        assert_eq!(
            app.metadata.as_ref().unwrap().state.mode,
            EditorMode::Insert
        );
        type_text(&mut app, " changed");
        press(&mut app, KeyCode::Esc);
        assert_eq!(
            app.editor.as_ref().unwrap().state.lines.to_string(),
            original
        );
        type_text(&mut app, ":q");
        press(&mut app, KeyCode::Enter);
        assert!(app.metadata.is_some());
        type_text(&mut app, ":wq");
        press(&mut app, KeyCode::Enter);
        assert!(app.metadata.is_none());
        let edited = "---\ntitle: Test changed\n---\nBody\n";
        assert_eq!(app.editor.as_ref().unwrap().state.lines.to_string(), edited);
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        press(&mut app, KeyCode::F(11));
        press(&mut app, KeyCode::Char('j'));
        assert!(
            !app.route_key(KeyEvent::new(KeyCode::Char('A'), KeyModifiers::SHIFT))
                .unwrap()
        );
        assert_eq!(
            app.metadata.as_ref().unwrap().state.mode,
            EditorMode::Insert
        );
        type_text(&mut app, " discard");
        press(&mut app, KeyCode::Esc);
        type_text(&mut app, ":q!");
        press(&mut app, KeyCode::Enter);
        assert!(app.metadata.is_none());
        assert_eq!(app.editor.as_ref().unwrap().state.lines.to_string(), edited);
    }

    #[test]
    fn insert_text_does_not_trigger_normal_mode_commands() {
        let (dir, mut app) = fixture();
        let path = dir.path().join("Empty.md");
        fs::write(&path, "").unwrap();
        app.editor.open(&path).unwrap();
        press(&mut app, KeyCode::Char('i'));
        let literal = ":w /?nN ]b [b bc]";
        type_text(&mut app, literal);
        for code in [KeyCode::F(5), KeyCode::F(6), KeyCode::F(7), KeyCode::F(8)] {
            press(&mut app, code);
        }
        assert!(!app.has_active_popup());
        assert!(app.command.is_none());
        assert!(app.note_search.input.is_none());
        assert!(!app.outline_view.focused);
        let note = app.editor.as_ref().unwrap();
        assert_eq!(note.state.mode, EditorMode::Insert);
        assert_eq!(note.state.lines.to_string(), literal);
        assert!(note.is_dirty());
        press(&mut app, KeyCode::Esc);
        type_text(&mut app, ":w");
        press(&mut app, KeyCode::Enter);
        assert_eq!(fs::read_to_string(path).unwrap(), literal);
    }

    #[test]
    fn note_search_owns_keys_until_cancelled() {
        let (_dir, mut app) = fixture();
        press(&mut app, KeyCode::Enter);
        let panels = app.panels;
        let original = app.editor.as_ref().unwrap().state.lines.to_string();
        type_text(&mut app, "/Second");
        assert!(app.note_search.input.is_some());
        for code in [KeyCode::F(2), KeyCode::F(5), KeyCode::F(8), KeyCode::F(10)] {
            press(&mut app, code);
        }
        assert_eq!(app.panels, panels);
        assert!(!app.has_active_popup());
        assert!(app.note_search.input.is_some());
        press(&mut app, KeyCode::Esc);
        assert!(app.note_search.input.is_none());
        assert_eq!(
            app.editor.as_ref().unwrap().state.lines.to_string(),
            original
        );
        press(&mut app, KeyCode::F(8));
        assert!(app.command_palette.is_some());
    }

    #[test]
    fn daily_note_creation_and_navigation_do_not_inflate_writing_statistics() {
        let (dir, mut app) = fixture();
        let state = dir.path().join("statistics.json");
        app.snippets_dir = app.root.join("unused-snippets");
        app.statistics = Some(zettui::writing_activity::Tracker::new(Some(state.clone())));
        for command in [
            ":daily 2024-02-29",
            ":daily next",
            ":daily prev",
            ":daily calendar",
        ] {
            type_text(&mut app, command);
            press(&mut app, KeyCode::Enter);
        }
        press(&mut app, KeyCode::Right);
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            app.editor.as_ref().unwrap().path,
            app.root.join("Daily/2024/03/2024-03-01.md")
        );
        app.statistics.as_mut().unwrap().flush().unwrap();
        assert!(!state.exists());
        assert!(
            app.statistics
                .as_ref()
                .unwrap()
                .daily_totals()
                .unwrap()
                .is_empty()
        );

        // Write two words on an empty line of a historical daily note.
        let note = app.editor.as_mut().unwrap();
        note.state.cursor = edtui::Index2::new(6, 0);
        press(&mut app, KeyCode::Char('i'));
        type_text(&mut app, "hello world");
        press(&mut app, KeyCode::Esc);
        type_text(&mut app, ":w");
        press(&mut app, KeyCode::Enter);
        type_text(&mut app, ":daily prev");
        press(&mut app, KeyCode::Enter);
        app.statistics.as_mut().unwrap().flush().unwrap();
        let totals = zettui::statistics::Store::new(state)
            .load()
            .unwrap()
            .daily_totals()
            .unwrap();
        assert_eq!(totals.values().map(|a| a.words_added).sum::<u64>(), 2);
        assert_eq!(totals.values().map(|a| a.characters_added).sum::<u64>(), 11);
        assert!(!totals.contains_key(&chrono::NaiveDate::from_ymd_opt(2024, 3, 1).unwrap()));
    }

    #[test]
    fn statistics_track_edits_not_navigation_search_or_save() {
        let (dir, mut app) = fixture();
        let state = dir.path().join("statistics.json");
        let note = dir.path().join("Empty.md");
        fs::write(&note, "").unwrap();
        app.statistics = Some(zettui::writing_activity::Tracker::new(Some(state.clone())));
        press(&mut app, KeyCode::Enter);
        app.editor.open(&note).unwrap();
        press(&mut app, KeyCode::Char('i'));
        type_text(&mut app, "hello world");
        press(&mut app, KeyCode::Backspace);
        press(&mut app, KeyCode::Esc);
        type_text(&mut app, ":w");
        press(&mut app, KeyCode::Enter);
        type_text(&mut app, "/hello");
        press(&mut app, KeyCode::Esc);
        type_text(&mut app, "[b");
        type_text(&mut app, "]b");
        assert_eq!(app.editor.as_ref().unwrap().path, note);
        assert_eq!(
            app.editor.as_ref().unwrap().state.lines.to_string(),
            "hello worl"
        );
        app.statistics.as_mut().unwrap().flush().unwrap();
        let totals = zettui::statistics::Store::new(state)
            .load()
            .unwrap()
            .daily_totals()
            .unwrap();
        // Sum dates in case the test happens to cross local midnight.
        assert_eq!(totals.values().map(|a| a.words_added).sum::<u64>(), 2);
        assert_eq!(totals.values().map(|a| a.characters_added).sum::<u64>(), 11);
        assert_eq!(
            totals.values().map(|a| a.characters_deleted).sum::<u64>(),
            1
        );
        assert_eq!(totals.values().map(|a| a.words_deleted).sum::<u64>(), 0);
    }

    #[test]
    fn graph_command_preserves_unsaved_buffers_and_is_not_modal() {
        let (_dir, mut app) = fixture();
        press(&mut app, KeyCode::F(8));
        type_text(&mut app, "knowledge graph");
        press(&mut app, KeyCode::Enter);
        assert!(!app.has_active_popup());
        assert!(app.message.contains("Knowledge graph"));

        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('i'));
        type_text(&mut app, "X");
        press(&mut app, KeyCode::Esc);
        let note = app.editor.as_ref().unwrap();
        let before = note.state.lines.to_string();
        let cursor = note.state.cursor;
        let original = fs::read_to_string(&note.path).unwrap();
        assert!(note.is_dirty());
        type_text(&mut app, ":graph");
        press(&mut app, KeyCode::Enter);
        assert!(!app.has_active_popup());
        let note = app.editor.as_ref().unwrap();
        assert_eq!(note.state.lines.to_string(), before);
        assert_eq!(note.state.cursor, cursor);
        assert_eq!(fs::read_to_string(&note.path).unwrap(), original);
        assert!(note.is_dirty());
    }

    #[test]
    fn graph_selection_waits_for_modal_and_preserves_dirty_note() {
        let (dir, mut app) = fixture();
        let target = dir.path().join("Target.md");
        fs::write(&target, "# Target\n").unwrap();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('i'));
        type_text(&mut app, "unsaved");
        press(&mut app, KeyCode::Esc);
        let old = app.editor.as_ref().unwrap().path.clone();
        assert!(app.editor.as_ref().unwrap().is_dirty());
        let (sender, receiver) = std::sync::mpsc::channel();
        app.graph_selection = Some(receiver);
        press(&mut app, KeyCode::F(8));
        sender.send(target.clone()).unwrap();
        app.poll_graph_selection();
        assert_eq!(app.editor.as_ref().unwrap().path, old);
        press(&mut app, KeyCode::Esc);
        app.poll_graph_selection();
        assert_eq!(
            app.editor.as_ref().unwrap().path,
            target.canonicalize().unwrap()
        );
        assert!(
            app.editor
                .notes()
                .iter()
                .any(|note| note.path == old && note.is_dirty())
        );
        assert!(app.graph_selection.is_none());
        assert_eq!(app.history.last().map(|(path, _)| path), Some(&old));
    }

    #[test]
    fn analytics_commands_preserve_buffer_and_do_not_count_as_edits() {
        let (dir, mut app) = fixture();
        let state = dir.path().join("statistics.json");
        app.statistics = Some(zettui::writing_activity::Tracker::new(Some(state.clone())));
        press(&mut app, KeyCode::F(10));
        assert!(app.analytics_window.is_some());
        app.poll_analytics();
        press(&mut app, KeyCode::Enter);
        let before = app.editor.as_ref().unwrap().state.lines.to_string();
        for command in [":analytics", ":stats"] {
            type_text(&mut app, command);
            press(&mut app, KeyCode::Enter);
            assert!(app.analytics_window.is_some());
            app.poll_analytics();
        }
        assert_eq!(app.editor.as_ref().unwrap().state.lines.to_string(), before);
        app.statistics.as_mut().unwrap().flush().unwrap();
        assert!(!state.exists());
    }

    #[test]
    fn hidden_folder_toggle_preserves_selection_and_dirty_buffers() {
        let (dir, mut app) = fixture();
        let root = dir.path().canonicalize().unwrap();
        let visible = root.join("Navigation.md");
        let folder = root.join(".archive");
        let nested = folder.join("nested");
        let hidden_note = nested.join("Note.md");
        fs::create_dir_all(&nested).unwrap();
        fs::write(&hidden_note, "unique secret phrase").unwrap();
        fs::create_dir(root.join(".git")).unwrap();
        fs::write(root.join(".settings"), "hidden file").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&folder, root.join("shortcut")).unwrap();
        app.refresh().unwrap();
        app.select_path(&visible);
        assert!(!app.show_hidden_folders);
        assert!(!app.entries.iter().any(|entry| entry.path == folder));
        assert!(app.entries.iter().any(|entry| entry.name == ".settings"));
        press(&mut app, KeyCode::F(9));
        assert!(app.show_hidden_folders);
        assert!(app.entries.iter().any(|entry| entry.path == folder));
        assert!(
            !app.entries
                .iter()
                .any(|entry| entry.name == ".git" || entry.name == "shortcut")
        );
        assert_eq!(app.entries[app.selected].path, visible);
        let index = crate::search::VaultIndex::load(&root).unwrap();
        assert!(
            index
                .search(crate::search::SearchMode::Text, "unique secret phrase", 10)
                .is_empty()
        );
        app.select_path(&folder);
        press(&mut app, KeyCode::Enter);
        app.select_path(&nested);
        press(&mut app, KeyCode::Enter);
        app.select_path(&hidden_note);
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char('i'));
        type_text(&mut app, "X");
        press(&mut app, KeyCode::Esc);
        press(&mut app, KeyCode::F(9));
        assert!(!app.show_hidden_folders);
        assert_eq!(app.current_dir, root);
        assert!(!app.entries.iter().any(|entry| entry.path == folder));
        assert_eq!(app.editor.as_ref().unwrap().path, hidden_note);
        assert!(app.editor.as_ref().unwrap().is_dirty());
        assert_eq!(app.editor.len(), 1);
    }

    #[test]
    fn quit_all_refuses_dirty_inactive_buffers_and_save_quit_preserves_open_set() {
        let (dir, mut app) = fixture();
        let a = dir.path().join("Alpha.md");
        let b = dir.path().join("Beta.md");
        fs::write(&a, "Alpha").unwrap();
        fs::write(&b, "Beta").unwrap();
        app.editor.open(&a).unwrap();
        press(&mut app, KeyCode::Char('i'));
        type_text(&mut app, "X");
        press(&mut app, KeyCode::Esc);
        app.editor.open(&b).unwrap();
        type_text(&mut app, ":qa");
        press(&mut app, KeyCode::Enter);
        assert!(app.editor.any_dirty());
        assert_eq!(app.editor.len(), 2);
        // A conflicting external edit must block save-and-quit as well.
        fs::write(&a, "External").unwrap();
        type_text(&mut app, ":wqa");
        press(&mut app, KeyCode::Enter);
        assert_eq!(fs::read_to_string(&a).unwrap(), "External");
        assert!(app.editor.any_dirty());
        // Once the conflict is resolved, the same command may exit safely.
        fs::write(&a, "Alpha").unwrap();
        type_text(&mut app, ":wqa");
        assert!(
            app.route_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE))
                .unwrap()
        );
        assert!(!app.editor.any_dirty());
        assert_eq!(app.editor.len(), 2);
        assert_eq!(app.editor.as_ref().unwrap().path, b);
        assert!(fs::read_to_string(&a).unwrap().contains('X'));
    }

    #[test]
    fn buffer_shortcuts_and_picker_preserve_dirty_notes() {
        let (dir, mut app) = fixture();
        let a = dir.path().join("Alpha.md");
        let b = dir.path().join("Beta.md");
        fs::write(&a, "Alpha").unwrap();
        fs::write(&b, "Beta").unwrap();
        app.editor.open(&a).unwrap();
        app.editor.open(&b).unwrap();
        press(&mut app, KeyCode::Char('i'));
        type_text(&mut app, "]b");
        press(&mut app, KeyCode::Esc);
        assert!(app.editor.as_ref().unwrap().is_dirty());
        assert_eq!(app.editor.as_ref().unwrap().path, b);
        type_text(&mut app, "[b");
        assert_eq!(app.editor.as_ref().unwrap().path, a);
        type_text(&mut app, " bo");
        assert_eq!(app.editor.len(), 2);
        press(&mut app, KeyCode::F(5));
        type_text(&mut app, "beta");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.editor.as_ref().unwrap().path, b);
        assert!(app.editor.as_ref().unwrap().is_dirty());
        type_text(&mut app, " bp");
        assert_eq!(app.editor.as_ref().unwrap().path, a);
        type_text(&mut app, " bs");
        assert!(!app.editor.any_dirty());
        type_text(&mut app, " bd");
        assert_eq!(app.editor.len(), 1);
        assert_eq!(app.editor.as_ref().unwrap().path, b);
    }

    #[test]
    fn hidden_dirty_buffers_block_quit_and_file_operations() {
        let (dir, mut app) = fixture();
        let first = dir.path().join("Navigation.md");
        let second = dir.path().join("Second.md");
        fs::write(&second, "Second note").unwrap();
        app.refresh().unwrap();
        app.select_path(&first);
        press(&mut app, KeyCode::Enter);
        type_text(&mut app, "iX");
        press(&mut app, KeyCode::Esc);
        let before = app.editor.as_ref().unwrap().state.lines.to_string();
        let cursor = app.editor.as_ref().unwrap().state.cursor;
        type_text(&mut app, ":hide");
        press(&mut app, KeyCode::Enter);
        assert!(app.editor.is_none());
        assert_eq!(app.editor.len(), 1);
        press(&mut app, KeyCode::Char('q'));
        assert!(app.message.contains("Unsaved buffers"));
        for code in ['r', 'm', 'd'] {
            press(&mut app, KeyCode::Char(code));
            assert!(app.prompt.is_none());
            assert!(first.exists());
        }
        app.select_path(&second);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.editor.len(), 2);
        type_text(&mut app, ":q");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.editor.len(), 1);
        app.select_path(&first);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.editor.as_ref().unwrap().state.lines.to_string(), before);
        assert_eq!(app.editor.as_ref().unwrap().state.cursor, cursor);
        assert!(app.editor.as_ref().unwrap().is_dirty());
        type_text(&mut app, ":wq");
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.editor.len(), 0);
        assert_eq!(fs::read_to_string(&first).unwrap(), before);
        assert!(
            app.route_key(KeyEvent::new(KeyCode::Char('q'), KeyModifiers::NONE))
                .unwrap()
        );
    }

    #[test]
    fn code_block_command_and_hotkey_place_cursor_inside_live_note() {
        let (dir, mut app) = fixture();
        let path = dir.path().join("Code.md");
        fs::write(&path, "First\nNext").unwrap();
        app.editor.open(&path).unwrap();
        type_text(&mut app, ":code r python");
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            app.editor.as_ref().unwrap().state.lines.to_string(),
            "First\nNext"
        );
        type_text(&mut app, ":code r");
        press(&mut app, KeyCode::Enter);
        let note = app.editor.as_ref().unwrap();
        assert_eq!(note.state.lines.to_string(), "First\n\n```r\n\n```\n\nNext");
        assert_eq!(note.state.mode, EditorMode::Insert);
        assert_eq!(note.state.cursor, edtui::Index2::new(3, 0));
        assert!(note.is_dirty());
        type_text(&mut app, "plot(x)");
        assert!(
            app.editor
                .as_ref()
                .unwrap()
                .state
                .lines
                .to_string()
                .contains("```r\nplot(x)\n```")
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "First\nNext");
        let before = app.editor.as_ref().unwrap().state.lines.to_string();
        app.route_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::ALT))
            .unwrap();
        assert_eq!(app.command.as_deref(), Some("code "));
        type_text(&mut app, "python");
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.editor.as_ref().unwrap().state.lines.to_string(), before);
        assert_eq!(app.editor.as_ref().unwrap().state.mode, EditorMode::Insert);
        // Clearing the prefilled input cannot execute unrelated Ex commands in Insert mode.
        app.route_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::ALT))
            .unwrap();
        app.route_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL))
            .unwrap();
        type_text(&mut app, "w");
        press(&mut app, KeyCode::Enter);
        assert_eq!(fs::read_to_string(&path).unwrap(), "First\nNext");
        assert_eq!(app.editor.as_ref().unwrap().state.mode, EditorMode::Insert);
        // Hotkey works in Insert mode, too, without requiring a colon first.
        let empty = dir.path().join("EmptyCode.md");
        fs::write(&empty, "").unwrap();
        app.editor.open(&empty).unwrap();
        press(&mut app, KeyCode::Char('i'));
        app.route_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::ALT))
            .unwrap();
        type_text(&mut app, "python");
        press(&mut app, KeyCode::Enter);
        let note = app.editor.as_ref().unwrap();
        assert_eq!(note.state.lines.to_string(), "```python\n\n```");
        assert_eq!(note.state.mode, EditorMode::Insert);
        assert_eq!(note.state.cursor, edtui::Index2::new(1, 0));
    }

    #[test]
    fn parameterized_insert_commands_edit_live_buffer_without_saving() {
        let (dir, mut app) = fixture();
        let path = dir.path().join("Chemistry.md");
        fs::write(&path, "").unwrap();
        app.editor.open(&path).unwrap();
        type_text(&mut app, ":chem CO2 + C -> 2 CO");
        press(&mut app, KeyCode::Enter);
        let note = app.editor.as_ref().unwrap();
        assert_eq!(note.state.lines.to_string(), r"$\ce{CO2 + C -> 2 CO}$");
        assert_eq!(note.state.mode, EditorMode::Normal);
        assert!(note.is_dirty());
        assert_eq!(fs::read_to_string(&path).unwrap(), "");
        type_text(&mut app, ":lorem 0");
        press(&mut app, KeyCode::Enter);
        assert_eq!(
            app.editor.as_ref().unwrap().state.lines.to_string(),
            r"$\ce{CO2 + C -> 2 CO}$"
        );
        type_text(&mut app, ":lorem 3");
        press(&mut app, KeyCode::Enter);
        assert!(
            app.editor
                .as_ref()
                .unwrap()
                .state
                .lines
                .to_string()
                .contains("Lorem ipsum dolor.")
        );
    }

    #[test]
    fn markdown_reference_dialogs_insert_cancel_and_preserve_modes() {
        let (dir, mut app) = fixture();
        let path = dir.path().join("Empty.md");
        fs::write(&path, "").unwrap();
        app.editor.open(&path).unwrap();
        type_text(&mut app, ":link");
        press(&mut app, KeyCode::Enter);
        assert!(app.markdown_insert.is_some());
        type_text(&mut app, "Paper");
        press(&mut app, KeyCode::Tab);
        press(&mut app, KeyCode::Enter);
        assert!(app.markdown_insert.is_some());
        assert!(!app.editor.as_ref().unwrap().is_dirty());
        type_text(&mut app, "https://example.org/paper");
        press(&mut app, KeyCode::F(8));
        assert!(app.command_palette.is_none());
        press(&mut app, KeyCode::Enter);
        let note = app.editor.as_ref().unwrap();
        assert_eq!(
            note.state.lines.to_string(),
            "[Paper](https://example.org/paper)"
        );
        assert_eq!(note.state.mode, EditorMode::Normal);
        assert!(note.is_dirty());
        assert_eq!(fs::read_to_string(&path).unwrap(), "");
        assert!(
            !app.route_key(KeyEvent::new(KeyCode::Char('A'), KeyModifiers::SHIFT))
                .unwrap()
        );

        assert_eq!(app.editor.as_ref().unwrap().state.mode, EditorMode::Insert);
        let before = app.editor.as_ref().unwrap().state.lines.to_string();
        app.route_key(KeyEvent::new(KeyCode::Char('k'), KeyModifiers::CONTROL))
            .unwrap();
        assert!(app.markdown_insert.is_some());
        type_text(&mut app, "Canceled");
        press(&mut app, KeyCode::Esc);
        assert_eq!(app.editor.as_ref().unwrap().state.lines.to_string(), before);
        assert_eq!(app.editor.as_ref().unwrap().state.mode, EditorMode::Insert);
        app.route_key(KeyEvent::new(KeyCode::Char('i'), KeyModifiers::ALT))
            .unwrap();
        assert!(app.markdown_insert.as_ref().unwrap().image);
        type_text(&mut app, "Figure");
        press(&mut app, KeyCode::Enter);
        type_text(&mut app, "assets/figure 1.png");
        press(&mut app, KeyCode::Enter);
        let note = app.editor.as_ref().unwrap();
        assert_eq!(
            note.state.lines.to_string(),
            format!("{before}![Figure](assets/figure%201.png)")
        );
        assert_eq!(note.state.mode, EditorMode::Insert);
        assert!(!app.has_active_popup());
    }

    #[test]
    fn floating_ex_input_can_be_canceled_cleared_and_drawn() {
        let (_dir, mut app) = fixture();
        press(&mut app, KeyCode::Enter);
        let original = app.editor.as_ref().unwrap().state.lines.to_string();
        type_text(&mut app, ":q!");
        app.route_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL))
            .unwrap();
        assert_eq!(app.command.as_deref(), Some(""));
        type_text(&mut app, "w");
        for (width, height) in [(30, 8), (80, 24)] {
            let mut terminal =
                ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
            terminal.draw(|frame| app.draw(frame)).unwrap();
            let buffer = terminal.backend().buffer();
            assert!((0..height).any(|y| (0..width - 1).any(|x| {
                buffer[(x, y)].symbol() == ":" && buffer[(x + 1, y)].symbol() == "w"
            })));
        }
        press(&mut app, KeyCode::Esc);
        assert!(!app.has_active_popup());
        assert_eq!(
            app.editor.as_ref().unwrap().state.lines.to_string(),
            original
        );
        type_text(&mut app, ":image");
        press(&mut app, KeyCode::Enter);
        for (width, height) in [(30, 8), (80, 24)] {
            let mut terminal =
                ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
            terminal.draw(|frame| app.draw(frame)).unwrap();
        }
        press(&mut app, KeyCode::Esc);
        assert!(!app.has_active_popup());
    }

    #[test]
    fn ex_popup_owns_global_shortcuts_until_confirmed() {
        let (_dir, mut app) = fixture();
        press(&mut app, KeyCode::Enter);
        type_text(&mut app, ":headings");
        let panels = app.panels;
        for key in [KeyCode::F(2), KeyCode::F(4), KeyCode::F(8)] {
            press(&mut app, key);
        }
        assert!(
            !app.route_key(KeyEvent::new(KeyCode::Char('f'), KeyModifiers::CONTROL))
                .unwrap()
        );
        assert_eq!(app.command.as_deref(), Some("headings"));
        assert_eq!(app.panels, panels);
        assert!(app.has_active_popup());
        press(&mut app, KeyCode::Enter);
        assert!(app.heading_search.is_some());
        assert!(app.command.is_none());
        press(&mut app, KeyCode::Esc);
        type_text(&mut app, ":commands");
        press(&mut app, KeyCode::Enter);
        assert!(app.command_palette.is_some());
    }

    #[test]
    fn export_leader_opens_dialog_without_editing() {
        let (_dir, mut app) = fixture();
        press(&mut app, KeyCode::Enter);
        let before = app.editor.as_ref().unwrap().state.lines.to_string();
        press(&mut app, KeyCode::Char(' '));
        press(&mut app, KeyCode::Char('x'));
        assert!(app.export_dialog.is_some());
        assert!(!app.writing.leader);
        press(&mut app, KeyCode::Esc);
        assert!(app.export_dialog.is_none());
        assert_eq!(app.editor.as_ref().unwrap().state.lines.to_string(), before);
        press(&mut app, KeyCode::Char('i'));
        press(&mut app, KeyCode::Char(' '));
        press(&mut app, KeyCode::Char('x'));
        assert!(app.export_dialog.is_none());
        assert_eq!(app.editor.as_ref().unwrap().state.mode, EditorMode::Insert);
        assert_ne!(app.editor.as_ref().unwrap().state.lines.to_string(), before);
    }

    #[test]
    fn global_shortcuts_cancel_pending_leader() {
        let (_dir, mut app) = fixture();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::Char(' '));
        assert!(app.writing.leader);
        assert!(
            !app.route_key(KeyEvent::new(KeyCode::Right, KeyModifiers::ALT))
                .unwrap()
        );
        assert!(!app.writing.leader);
        press(&mut app, KeyCode::Char('i'));
        assert_eq!(app.editor.as_ref().unwrap().state.mode, EditorMode::Insert);
    }

    #[test]
    fn palette_routes_to_heading_picker_without_leaking_keys() {
        let (_dir, mut app) = fixture();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::F(8));
        type_text(&mut app, "search document headings");
        press(&mut app, KeyCode::Enter);
        assert!(app.command_palette.is_none());
        assert!(app.heading_search.is_some());
        let panels = app.panels;
        press(&mut app, KeyCode::F(4));
        press(&mut app, KeyCode::F(8));
        assert_eq!(app.panels, panels);
        assert!(app.command_palette.is_none());
        type_text(&mut app, "scnd");
        press(&mut app, KeyCode::Enter);
        let note = app.editor.as_ref().unwrap();
        assert_eq!(note.state.cursor.row, 2);
        assert!(!note.is_dirty());
        assert!(!app.has_active_popup());
    }

    #[test]
    fn palette_save_and_close_preserves_external_changes_and_dirty_buffer() {
        let (dir, mut app) = fixture();
        press(&mut app, KeyCode::Enter);
        type_text(&mut app, "iX");
        press(&mut app, KeyCode::Esc);
        let before = app.editor.as_ref().unwrap().state.lines.to_string();
        let path = dir.path().join("Navigation.md");
        fs::write(&path, "# External change\n").unwrap();
        press(&mut app, KeyCode::F(8));
        type_text(&mut app, "save and close note");
        press(&mut app, KeyCode::Enter);
        let note = app.editor.as_ref().unwrap();
        assert!(note.is_dirty());
        assert_eq!(note.state.lines.to_string(), before);
        assert_eq!(fs::read_to_string(path).unwrap(), "# External change\n");
        assert!(app.message.contains("SAVE FAILED"));
    }

    #[test]
    fn browser_palette_quit_signal_reaches_event_loop() {
        let (_dir, mut app) = fixture();
        press(&mut app, KeyCode::F(8));
        type_text(&mut app, "quit zettui");
        assert!(
            app.route_key(KeyEvent::new(KeyCode::Enter, KeyModifiers::NONE))
                .unwrap()
        );
        assert!(!app.has_active_popup());
    }
}
