//! Read-only GTK/WebKit companion for writing analytics.
use super::{App, graph_view::hex};
use chrono::{Local, NaiveDate};
use serde_json::{Value, json};
use std::{
    io::{self, Write},
    sync::mpsc::{Receiver, TryRecvError},
};
use zettui::analytics::{GoalProgress, PeriodSummary};

const PAGE: &str = include_str!("../graph/web/analytics.html");

pub(super) struct Window {
    events: Receiver<String>,
    input: Box<dyn Write>,
    date: NaiveDate,
    theme: Value,
}

fn palette(app: &App) -> Value {
    let t = app.theme;
    json!({
        "name": t.name,
        "bg": hex(t.background, "#202428"),
        "panel": hex(t.surface, "#2c343a"),
        "text": hex(t.foreground, "#e0e5e8"),
        "muted": hex(t.muted, "#a9b2ba"),
        "border": hex(t.border, "#45515a"),
        "accent": hex(t.accent, "#83bcb6"),
        "warning": hex(t.warning, "#dba97b"),
    })
}

fn period(p: PeriodSummary) -> Value {
    json!({"start": p.start.to_string(), "end": p.end.to_string(),
        "totals": p.totals, "days": p.writing_days, "average": p.average_words()})
}

fn goal(g: Option<GoalProgress>) -> Value {
    g.map_or(Value::Null, |g| {
        json!({"written": g.written, "target": g.target,
        "remaining": g.remaining(), "percent": g.percent()})
    })
}

// The tracker normalizes stats.json maps to Activity; the browser payload
// remains independent of the disk format and includes unflushed edits.
fn snapshot(app: &App, date: NaiveDate) -> Value {
    let mut data = json!({"today": date.to_string(), "theme": palette(app)});
    let Some(tracker) = &app.statistics else {
        data["error"] = json!("Writing statistics are not initialized.");
        return data;
    };
    data["warning"] = json!(tracker.warning());
    match tracker.snapshot(date) {
        Ok((daily, report)) => {
            data["daily"] = json!(
                daily
                    .into_iter()
                    .filter(|(day, _)| *day <= date)
                    .map(|(day, activity)| (day.to_string(), activity))
                    .collect::<std::collections::BTreeMap<_, _>>()
            );
            data["periods"] = json!([
                period(report.today),
                period(report.week),
                period(report.month),
                period(report.year),
                period(report.all_time)
            ]);
            data["streaks"] =
                json!({"current": report.streaks.current, "longest": report.streaks.longest});
            data["goals"] = json!([goal(report.daily_goal), goal(report.weekly_goal)]);
        }
        Err(error) => data["error"] = json!(error.to_string()),
    }
    data
}

fn page(data: &Value) -> String {
    let escaped = data
        .to_string()
        .replace('&', "\\u0026")
        .replace('<', "\\u003c")
        .replace('>', "\\u003e");
    PAGE.replacen("__ZETTUI_ANALYTICS_JSON__", &escaped, 1)
}

impl App {
    pub(super) fn open_analytics(&mut self) {
        if self.has_active_popup() || self.note_search.input.is_some() {
            return;
        }
        self.poll_analytics();
        if self.analytics_window.is_some() {
            self.message = "Writing analytics is already open.".into();
            return;
        }
        let date = Local::now().date_naive();
        let theme = palette(self);
        match launch(&page(&snapshot(self, date)), date, theme) {
            Ok(window) => {
                self.analytics_window = Some(window);
                self.message = "Writing analytics opened in a separate window.".into();
            }
            Err(error) => self.message = format!("Cannot open writing analytics: {error}"),
        }
    }

    pub(super) fn poll_analytics(&mut self) {
        let Some(mut window) = self.analytics_window.take() else {
            return;
        };
        let date = Local::now().date_naive();
        let mut refresh = date != window.date;
        loop {
            match window.events.try_recv() {
                Ok(event) if event == "REFRESH" => refresh = true,
                Ok(event) if event == "THEME" => self.cycle_theme(),
                Ok(_) => {}
                Err(TryRecvError::Disconnected) => return,
                Err(TryRecvError::Empty) => break,
            }
        }
        let theme = palette(self);
        let update = if refresh {
            Some(snapshot(self, date))
        } else if window.theme != theme {
            Some(json!({"theme": theme}))
        } else {
            None
        };
        if let Some(data) = update
            && (writeln!(window.input, "{data}").and_then(|()| window.input.flush())).is_err()
        {
            return;
        }
        window.date = date;
        window.theme = theme;
        self.analytics_window = Some(window);
    }
}

#[cfg(not(test))]
fn launch(html: &str, date: NaiveDate, theme: Value) -> io::Result<Window> {
    use std::{
        io::{BufRead, BufReader},
        process::{Command, Stdio},
        sync::mpsc,
    };
    let mut child = Command::new("/usr/bin/python3")
        .args([
            "-I",
            "-c",
            include_str!("../graph/web/window.py"),
            "analytics",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let result = (|| {
        let mut input = child
            .stdin
            .take()
            .ok_or_else(|| io::Error::other("Missing launcher input"))?;
        writeln!(input, "{}", json!(html))?;
        input.flush()?;
        let mut output = BufReader::new(
            child
                .stdout
                .take()
                .ok_or_else(|| io::Error::other("Missing launcher output"))?,
        );
        let mut response = String::new();
        output.read_line(&mut response)?;
        if response.trim() != "READY" {
            return Err(io::Error::other(if response.trim().is_empty() {
                "Check Python GI, GTK/WebKit installation and desktop session".to_owned()
            } else {
                response.trim().to_owned()
            }));
        }
        Ok((input, output))
    })();
    let (input, mut output) = match result {
        Ok(handles) => handles,
        Err(error) => {
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
    };
    let (sender, events) = mpsc::channel();
    let _ = std::thread::spawn(move || {
        let mut line = String::new();
        while output.read_line(&mut line).is_ok_and(|n| n > 0) {
            let event = line.trim();
            if matches!(event, "REFRESH" | "THEME") && sender.send(event.to_owned()).is_err() {
                break;
            }
            line.clear();
        }
        let _ = child.wait();
    });
    Ok(Window {
        events,
        input: Box::new(input),
        date,
        theme,
    })
}

#[cfg(test)]
fn launch(_html: &str, date: NaiveDate, theme: Value) -> io::Result<Window> {
    let (_sender, events) = std::sync::mpsc::channel();
    Ok(Window {
        events,
        input: Box::new(io::sink()),
        date,
        theme,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Appearance, AutoThemes, ColorOverrides, ThemeChoice};

    #[test]
    fn snapshot_includes_pending_activity_and_excludes_future_dates() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(
            dir.path().to_path_buf(),
            None,
            ThemeChoice::Dark,
            ColorOverrides::default(),
            Appearance::Dark,
            AutoThemes::default(),
        )
        .unwrap();
        let state = dir.path().join("stats.json");
        let mut tracker = zettui::writing_activity::Tracker::new(Some(state.clone()));
        let day = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        tracker.record_edit(day, "", "hello world").unwrap();
        tracker
            .record_edit(day.succ_opt().unwrap(), "", "future")
            .unwrap();
        app.statistics = Some(tracker);
        let data = snapshot(&app, day);
        assert_eq!(data["periods"][0]["totals"]["words_added"], 2);
        assert_eq!(data["daily"]["2026-11-29"]["words_added"], 2);
        assert!(data["daily"].get("2026-11-30").is_none());
        assert!(!state.exists());
        std::fs::write(state, "invalid").unwrap();
        assert!(snapshot(&app, day)["error"].is_string());
    }

    #[test]
    fn dashboard_reads_zettlr_maps_and_persisted_deletions() {
        let dir = tempfile::tempdir().unwrap();
        let mut app = App::new(
            dir.path().to_path_buf(),
            None,
            ThemeChoice::Dark,
            ColorOverrides::default(),
            Appearance::Dark,
            AutoThemes::default(),
        )
        .unwrap();
        let path = dir.path().join("stats.json");
        std::fs::write(
            &path,
            r#"{"wordCount":{"2026-11-29":12},"charCount":{"2026-11-29":60},"pomodoros":{}}"#,
        )
        .unwrap();
        let day = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let mut tracker = zettui::writing_activity::Tracker::new(Some(path.clone()));
        tracker.record_edit(day, "hello world", "hello").unwrap();
        tracker.flush().unwrap();
        app.statistics = Some(zettui::writing_activity::Tracker::new(Some(path)));
        let data = snapshot(&app, day);
        assert_eq!(data["periods"][0]["totals"]["words_added"], 12);
        assert_eq!(data["daily"]["2026-11-29"]["words_deleted"], 1);
        assert_eq!(data["daily"]["2026-11-29"]["characters_deleted"], 6);
        assert_eq!(data["streaks"]["current"], 1);
    }

    #[test]
    fn payload_is_script_safe() {
        let html = page(&json!({"error": "</script><script>&"}));
        assert!(html.contains(r"\u003c/script\u003e\u003cscript\u003e\u0026"));
        assert!(!html.contains("__ZETTUI_ANALYTICS_JSON__"));
    }
}
