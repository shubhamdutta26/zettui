//! Editor commands, saving and keyboard interception.

use super::App;
use crate::commands::{Command, KeyScope};
use crate::editor_search::Direction;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use edtui::{EditorEventHandler, EditorMode};
use ratatui::style::Style;

impl App {
    pub(super) fn save_editor(&mut self) -> bool {
        let Some(note) = self.editor.as_mut() else {
            return false;
        };
        match note.save() {
            Ok(true) => {
                let _ = self.refresh();
                self.message = "Saved successfully.".to_owned();
                true
            }
            Ok(false) => {
                self.message = "No changes to save.".to_owned();
                true
            }
            Err(e) => {
                self.message = format!("SAVE FAILED: {e}");
                false
            }
        }
    }

    /// Reset transient input and view state, but never recreate an open note.
    pub(super) fn reset_buffer_context(&mut self) {
        self.editor_keys = EditorEventHandler::default();
        self.buffer_prefix = None;
        self.note_search.reset_matches();
        self.outline_view.reset();
        self.metadata = None;
        self.heading_search = None;
        self.writing.leader = false;
        self.wiki_completion = None;
        self.pending_open_bracket = false;
        self.command = None;
        self.markdown_insert = None;
        self.highlight_cache = crate::markdown::HighlightCache::default();
    }

    pub(super) fn hide_editor(&mut self) {
        self.editor.hide();
        self.reset_buffer_context();
        self.update_preview();
        self.message = format!(
            "Returned to file browser. {} open buffer(s).",
            self.editor.len()
        );
    }

    pub(super) fn close_editor(&mut self, discard_changes: bool) {
        if !self.editor.close(discard_changes) {
            self.message = "Unsaved changes! Use :w to save or :q! to discard.".to_owned();
            return;
        }
        self.reset_buffer_context();
        self.update_preview();
        self.message = format!(
            "Returned to file browser. {} open buffer(s).",
            self.editor.len()
        );
    }

    /// Minimal Vim-style application commands (separate from edtui's text motions).
    fn run_command(&mut self, command: String) {
        // Alt+C can open Ex input from Insert mode, but it must not turn
        // into an arbitrary save, quit or other command from that mode.
        if self
            .editor
            .as_ref()
            .is_some_and(|note| note.state.mode == EditorMode::Insert)
            && command.split_whitespace().next() != Some("code")
        {
            self.message = "Only :code is available from Insert mode.".into();
            return;
        }
        let trimmed = command.trim();
        let (name, argument) = trimmed
            .split_once(char::is_whitespace)
            .unwrap_or((trimmed, ""));
        if name == "daily" {
            if argument.trim() == "calendar" {
                self.execute_editor_command(Command::DailyCalendar);
            } else if argument.trim().is_empty() {
                self.execute_editor_command(Command::DailyNote);
            } else {
                self.open_daily_note(argument);
            }
            return;
        }
        if self.editor.is_none() {
            self.message = "From the browser use :daily; other actions are available in F8.".into();
            return;
        }
        if self.run_insertion_command(&command) {
            return;
        }
        if let Some(action) = Command::from_ex(&command) {
            self.execute_editor_command(action);
        } else if self.writing.command(command.trim()) {
            self.message.clear();
        } else {
            self.message = format!("Unknown command :{}", command.trim());
        }
    }

    pub(super) fn handle_note_search_key(&mut self, key: KeyEvent) {
        let Some(note) = self.editor.as_mut() else {
            self.note_search.input = None;
            return;
        };
        let style = Style::default()
            .fg(self.theme.selected_fg)
            .bg(self.theme.selected_bg);
        let current = Style::default()
            .fg(self.theme.background)
            .bg(self.theme.accent);
        match key.code {
            KeyCode::Esc => {
                self.note_search.cancel(&mut note.state);
                self.message = "Search canceled.".into();
                return;
            }
            KeyCode::Enter => {
                if let Some(input) = self.note_search.input.take() {
                    let query = if input.query.is_empty() {
                        self.note_search
                            .last
                            .as_ref()
                            .map(|(q, _)| q.clone())
                            .unwrap_or_default()
                    } else {
                        input.query
                    };
                    if !query.is_empty() {
                        self.note_search.jump(
                            &mut note.state,
                            &query,
                            input.origin,
                            input.direction,
                            style,
                            current,
                        );
                        self.note_search.last = Some((query, input.direction));
                    }
                }
                self.message = if self.note_search.count == 0 {
                    "No match.".into()
                } else {
                    format!(
                        "Match {}/{} | n next | N previous",
                        self.note_search.active, self.note_search.count
                    )
                };
                return;
            }
            KeyCode::Backspace => {
                if let Some(input) = &mut self.note_search.input {
                    input.query.pop();
                }
            }
            KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                if let Some(input) = &mut self.note_search.input {
                    input.query.clear();
                }
            }
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
            {
                if let Some(input) = &mut self.note_search.input {
                    input.query.push(c);
                }
            }
            _ => return,
        }
        self.note_search.preview(&mut note.state, style, current);
    }

    fn intercept_note_search(&mut self, key: KeyEvent) -> bool {
        if self.note_search.input.is_some() {
            self.handle_note_search_key(key);
            return true;
        }
        let Some(note) = self.editor.as_mut() else {
            return false;
        };
        if note.state.mode != EditorMode::Normal
            || key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            return false;
        }
        match key.code {
            KeyCode::Char('/') | KeyCode::Char('?') => {
                let direction = if key.code == KeyCode::Char('/') {
                    Direction::Forward
                } else {
                    Direction::Backward
                };
                note.state.clear_highlights();
                self.note_search.begin(&note.state, direction);
                self.message.clear();
                true
            }
            KeyCode::Char('n') | KeyCode::Char('N') => {
                if let Some((query, direction)) = self.note_search.last.clone() {
                    let direction = if key.code == KeyCode::Char('N') {
                        direction.reverse()
                    } else {
                        direction
                    };
                    let origin = note.state.cursor;
                    self.note_search.jump(
                        &mut note.state,
                        &query,
                        origin,
                        direction,
                        Style::default()
                            .fg(self.theme.selected_fg)
                            .bg(self.theme.selected_bg),
                        Style::default()
                            .fg(self.theme.background)
                            .bg(self.theme.accent),
                    );
                    self.message = if self.note_search.count == 0 {
                        "No match.".into()
                    } else {
                        format!(
                            "Match {}/{} | n next | N previous",
                            self.note_search.active, self.note_search.count
                        )
                    };
                } else {
                    self.message = "No previous search. Press / or ?.".into();
                }
                true
            }
            _ => false,
        }
    }

    pub(super) fn handle_editor_key(&mut self, key: KeyEvent) {
        // Only two consecutive `[` keystrokes in Insert mode trigger a picker.
        // A navigation key, modifier shortcut or editor command resets it.
        if key.code != KeyCode::Char('[')
            || key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            self.pending_open_bracket = false;
        }
        // Once a colon command is started, the floating input owns all keys.
        if let Some(command) = &mut self.command {
            match key.code {
                KeyCode::Esc => {
                    self.command = None;
                }
                KeyCode::Enter => {
                    let cmd = self.command.take().unwrap_or_default();
                    if !cmd.trim().is_empty() {
                        self.run_command(cmd);
                    }
                }
                KeyCode::Backspace => {
                    command.pop();
                }
                KeyCode::Char('u') if key.modifiers == KeyModifiers::CONTROL => {
                    command.clear();
                }
                KeyCode::Char(c)
                    if !c.is_control()
                        && !key
                            .modifiers
                            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT) =>
                {
                    command.push(c)
                }
                _ => {}
            }
            return;
        }

        if self.handle_buffer_prefix(key) {
            return;
        }
        if self.writing.leader {
            self.writing.leader = false;
            if let Some(command) = Command::from_key(KeyScope::Leader, key) {
                self.execute_editor_command(command);
                return;
            }
            if key.code == KeyCode::Esc {
                return;
            }
        } else if key.code == KeyCode::Char(' ')
            && key.modifiers.is_empty()
            && self
                .editor
                .as_ref()
                .is_some_and(|n| n.state.mode == EditorMode::Normal)
        {
            self.writing.leader = true;
            return;
        }
        if self.intercept_note_search(key) {
            return;
        }
        // Ordinary editing can invalidate the previous match coordinates.
        self.note_search.painted.clear();
        if let Some(note) = self.editor.as_mut() {
            note.state.clear_highlights();
        }

        if let Some(command) = Command::from_key(KeyScope::Editor, key) {
            self.execute_editor_command(command);
            return;
        }

        // Only intercept ':' in Normal mode; it is literal text in Insert mode.
        if self
            .editor
            .as_ref()
            .is_some_and(|note| note.state.mode == EditorMode::Normal)
            && key.code == KeyCode::Char(':')
            && !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            self.command = Some(String::new());
            self.editor_keys = EditorEventHandler::default();
            return;
        }

        if self.handle_auto_pair(key) {
            return;
        }
        self.pending_open_bracket = false;
        if let Some(note) = self.editor.as_mut() {
            self.editor_keys.on_key_event(key, &mut note.state);
        }
    }

    /// Pair only directly typed Insert-mode characters. Programmatic Markdown,
    /// snippet and citation insertion still goes straight through EdTUI.
    fn handle_auto_pair(&mut self, key: KeyEvent) -> bool {
        if key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SUPER)
            || !matches!(
                key.code,
                KeyCode::Char('(' | ')' | '[' | ']' | '{' | '}' | '\'' | '"') | KeyCode::Backspace
            )
        {
            return false;
        }
        let Some(note) = self.editor.as_mut() else {
            return false;
        };
        if note.state.mode != EditorMode::Insert {
            return false;
        }
        let source = note.state.lines.to_string();
        let line = source.split('\n').nth(note.state.cursor.row).unwrap_or("");
        let col = note.state.cursor.col;
        let mut chars = line.chars();
        let mut previous = None;
        let mut backslashes = 0;
        for ch in chars.by_ref().take(col) {
            previous = Some(ch);
            backslashes = if ch == '\\' { backslashes + 1 } else { 0 };
        }
        let next = chars.next();
        let escaped = backslashes & 1 != 0;
        if key.code == KeyCode::Backspace {
            if previous
                .and_then(pair_closer)
                .is_some_and(|close| Some(close) == next)
            {
                // Remove both empty delimiters through the editor's undo machinery.
                note.state.cursor.col += 1;
                for _ in 0..2 {
                    self.editor_keys.on_key_event(key, &mut note.state);
                }
                return true;
            }
            return false;
        }
        let KeyCode::Char(ch) = key.code else {
            return false;
        };
        if escaped {
            return false;
        }
        if matches!(ch, ')' | ']' | '}' | '\'' | '"') && next == Some(ch) {
            note.state.cursor.col += 1;
            return true;
        }
        let Some(close) = pair_closer(ch) else {
            return false;
        };
        // Do not turn apostrophes in prose, or quotes inside a word, into pairs.
        if matches!(ch, '\'' | '"')
            && (previous.is_some_and(|c| c.is_alphanumeric() || c == '_')
                || next.is_some_and(|c| c.is_alphanumeric() || c == '_'))
        {
            return false;
        }
        let wiki = ch == '[' && crate::markdown::is_markdown(&note.path);
        let open_picker = wiki && self.pending_open_bracket;
        self.editor_keys.on_key_event(key, &mut note.state);
        self.editor_keys.on_key_event(
            KeyEvent::new(KeyCode::Char(close), KeyModifiers::NONE),
            &mut note.state,
        );
        note.state.cursor.col = note.state.cursor.col.saturating_sub(1);
        self.pending_open_bracket = wiki && !open_picker;
        if open_picker {
            self.open_wiki_completion();
        }
        true
    }
}

fn pair_closer(ch: char) -> Option<char> {
    match ch {
        '(' => Some(')'),
        '[' => Some(']'),
        '{' => Some('}'),
        '\'' | '"' => Some(ch),
        _ => None,
    }
}
