//! Keyboard-driven monthly picker for daily Markdown notes.

use super::App;
use crate::daily_notes::{self, Settings};
use chrono::{Datelike, Days, Local, Months, NaiveDate};
use crossterm::event::{KeyCode, KeyEvent};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DayStatus {
    Missing,
    Exists,
    Unavailable,
}

pub(super) struct DailyCalendar {
    pub(super) selected: NaiveDate,
    statuses: [DayStatus; 31],
}

fn supported(date: NaiveDate) -> bool {
    (0..=9999).contains(&date.year())
}

impl DailyCalendar {
    fn new(selected: NaiveDate, root: &Path, settings: &Settings) -> Self {
        let mut calendar = Self {
            selected,
            statuses: [DayStatus::Missing; 31],
        };
        calendar.refresh(root, settings);
        calendar
    }

    fn first_day(&self) -> NaiveDate {
        self.selected
            .with_day(1)
            .expect("first day of a valid month")
    }

    pub(super) fn cell_date(&self, index: u32) -> Option<NaiveDate> {
        let first = self.first_day();
        let offset = first.weekday().num_days_from_monday();
        let day = index.checked_sub(offset)? + 1;
        first.with_day(day)
    }

    pub(super) fn status(&self, date: NaiveDate) -> DayStatus {
        debug_assert_eq!(
            (date.year(), date.month()),
            (self.selected.year(), self.selected.month())
        );
        self.statuses[(date.day() - 1) as usize]
    }

    fn refresh(&mut self, root: &Path, settings: &Settings) {
        let first = self.first_day();
        for (index, status) in self.statuses.iter_mut().enumerate() {
            *status = match first.with_day(index as u32 + 1) {
                Some(date) => match daily_notes::note_exists(root, settings, date) {
                    Ok(true) => DayStatus::Exists,
                    Ok(false) => DayStatus::Missing,
                    Err(_) => DayStatus::Unavailable,
                },
                None => DayStatus::Missing,
            };
        }
    }

    fn select(&mut self, date: Option<NaiveDate>, root: &Path, settings: &Settings) {
        let Some(date) = date.filter(|date| supported(*date)) else {
            return;
        };
        let previous = self.selected;
        self.selected = date;
        if (previous.year(), previous.month()) != (date.year(), date.month()) {
            self.refresh(root, settings);
        }
    }
}

impl App {
    pub(super) fn open_daily_calendar(&mut self) {
        if self.has_active_popup() {
            return;
        }
        if let Err(error) = self.daily_notes.validate() {
            self.message = format!("Daily calendar: {error}");
            return;
        }
        let selected = self
            .editor
            .as_ref()
            .and_then(|note| {
                daily_notes::date_for_path(&self.root, &self.daily_notes, &note.path).ok()
            })
            .filter(|date| supported(*date))
            .unwrap_or_else(|| Local::now().date_naive());
        self.writing.leader = false;
        self.buffer_prefix = None;
        self.daily_calendar = Some(DailyCalendar::new(selected, &self.root, &self.daily_notes));
    }

    pub(super) fn handle_daily_calendar_key(&mut self, key: KeyEvent) {
        let Some(mut calendar) = self.daily_calendar.take() else {
            return;
        };
        if !key.modifiers.is_empty() {
            self.daily_calendar = Some(calendar);
            return;
        }
        let selected = calendar.selected;
        let next = match key.code {
            KeyCode::Esc | KeyCode::Char('q') => return,
            KeyCode::Enter => {
                self.open_daily_note(&selected.format("%Y-%m-%d").to_string());
                return;
            }
            KeyCode::Left | KeyCode::Char('h') => selected.pred_opt(),
            KeyCode::Right | KeyCode::Char('l') => selected.succ_opt(),
            KeyCode::Up | KeyCode::Char('k') => selected.checked_sub_days(Days::new(7)),
            KeyCode::Down | KeyCode::Char('j') => selected.checked_add_days(Days::new(7)),
            KeyCode::PageUp | KeyCode::Char('[') => selected.checked_sub_months(Months::new(1)),
            KeyCode::PageDown | KeyCode::Char(']') => selected.checked_add_months(Months::new(1)),
            KeyCode::Char('t') => Some(Local::now().date_naive()),
            KeyCode::Char('r') => {
                calendar.refresh(&self.root, &self.daily_notes);
                None
            }
            _ => None,
        };
        calendar.select(next, &self.root, &self.daily_notes);
        self.daily_calendar = Some(calendar);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    #[test]
    fn monday_first_layout_handles_leap_days_and_six_week_months() {
        let root = tempfile::tempdir().unwrap();
        let settings = Settings::default();
        let mut cal = DailyCalendar::new(date(2024, 2, 29), root.path(), &settings);
        assert_eq!(cal.cell_date(2), None);
        assert_eq!(cal.cell_date(3), Some(date(2024, 2, 1)));
        assert_eq!(cal.cell_date(31), Some(date(2024, 2, 29)));
        assert_eq!(cal.cell_date(32), None);
        cal.select(Some(date(2026, 8, 1)), root.path(), &settings);
        assert_eq!(cal.cell_date(5), Some(date(2026, 8, 1)));
        assert_eq!(cal.cell_date(35), Some(date(2026, 8, 31)));
        assert_eq!(cal.cell_date(36), None);
    }

    #[test]
    fn symlinked_folders_are_marked_unavailable() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("Daily")).unwrap();
        let cal = DailyCalendar::new(date(2026, 12, 1), root.path(), &Settings::default());
        assert_eq!(cal.status(cal.selected), DayStatus::Unavailable);
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    }

    #[test]
    fn markers_follow_custom_paths_without_creating_files() {
        let root = tempfile::tempdir().unwrap();
        let settings = Settings {
            directory: "Journal".into(),
            folder_format: "%Y".into(),
            filename_format: "%m-%d".into(),
            ..Settings::default()
        };
        let mut cal = DailyCalendar::new(date(2026, 12, 1), root.path(), &settings);
        assert_eq!(cal.status(cal.selected), DayStatus::Missing);
        assert!(!root.path().join("Journal").exists());
        fs::create_dir_all(root.path().join("Journal/2026")).unwrap();
        fs::write(root.path().join("Journal/2026/12-01.md"), "existing").unwrap();
        fs::create_dir(root.path().join("Journal/2026/12-02.md")).unwrap();
        cal.refresh(root.path(), &settings);
        assert_eq!(cal.status(cal.selected), DayStatus::Exists);
        assert_eq!(cal.status(date(2026, 12, 2)), DayStatus::Unavailable);
        cal.select(Some(date(2027, 1, 1)), root.path(), &settings);
        assert_eq!(cal.status(cal.selected), DayStatus::Missing);
        assert!(!root.path().join("Journal/2027").exists());
    }
}
