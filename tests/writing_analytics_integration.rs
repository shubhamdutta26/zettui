use chrono::NaiveDate;
use std::fs;
use zettui::{analytics::Goals, statistics::Store, writing_activity::Tracker};

const LEGACY: &str = r#"{"wordCount":{"2026-11-24":10,"2026-11-25":0},"charCount":{"2026-11-24":50,"2026-11-26":3},"pomodoros":{"2026-11-24":2}}"#;

fn day(n: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, n).unwrap()
}

#[test]
fn sequential_computers_continue_one_history_and_dashboard() {
    let temp = tempfile::tempdir().unwrap();
    let a = temp.path().join("a/stats.json");
    let b = temp.path().join("b/stats.json");
    fs::create_dir_all(a.parent().unwrap()).unwrap();
    fs::create_dir_all(b.parent().unwrap()).unwrap();
    fs::write(&a, LEGACY).unwrap();
    let goals = Goals {
        daily_words: 4,
        weekly_words: 20,
    };
    let mut first = Tracker::with_goals(Some(a.clone()), goals);
    assert_eq!(
        first.report(day(26)).unwrap().all_time.totals.words_added,
        10
    );
    first.record_edit(day(26), "", "hello world").unwrap();
    first.record_edit(day(26), "hello world", "hello").unwrap();
    let expected = first.report(day(26)).unwrap();
    first.flush().unwrap();
    drop(first);
    // Simulate committing/pulling the same file, rather than importing counters.
    fs::copy(&a, &b).unwrap();
    let mut second = Tracker::with_goals(Some(b.clone()), goals);
    assert_eq!(second.report(day(26)).unwrap(), expected);
    second.record_edit(day(26), "", "another word").unwrap();
    second.flush().unwrap();
    let expected = second.report(day(26)).unwrap();
    assert_eq!(expected.today.totals.words_added, 4);
    assert_eq!(expected.today.totals.words_deleted, 1);
    assert_eq!(expected.daily_goal.unwrap().percent(), 100);
    assert_eq!(expected.all_time.totals.words_added, 14);
    drop(second);
    fs::copy(&b, &a).unwrap();
    let first = Tracker::with_goals(Some(a.clone()), goals);
    assert_eq!(first.report(day(26)).unwrap(), expected);
    let totals = Store::new(a.clone()).daily_totals().unwrap();
    assert_eq!(totals[&day(25)].words_added, 0);
    let json: serde_json::Value = serde_json::from_slice(&fs::read(a).unwrap()).unwrap();
    assert_eq!(json["pomodoros"]["2026-11-24"], 2);
    assert_eq!(json["wordCount"]["2026-11-26"], 4);
    assert_eq!(json["wordsDeleted"]["2026-11-26"], 1);
    assert!(json.get("devices").is_none());
}
