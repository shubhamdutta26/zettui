use chrono::NaiveDate;
use std::{fs, path::Path, process::Command};
use zettui::statistics::{Activity, MergeSummary, Store};
use zettui::writing_activity::Tracker;

fn day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 29).unwrap()
}

fn activity(words_added: u64) -> Activity {
    Activity {
        words_added,
        ..Activity::default()
    }
}

fn store(root: &Path, name: &str) -> Store {
    Store::new(root.join(name).join("statistics.json"))
}

#[test]
fn shared_directory_converges_and_repeated_sync_does_not_rewrite() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let shared = root.join("shared");
    fs::create_dir(&shared).unwrap();
    let a = store(root, "a");
    let b = store(root, "b");
    let c = store(root, "c");
    let id_a = a
        .record(day(), activity(10))
        .unwrap()
        .local_device_id()
        .to_owned();
    let id_b = b
        .record(day(), activity(4))
        .unwrap()
        .local_device_id()
        .to_owned();
    let id_c = c
        .record(day(), activity(2))
        .unwrap()
        .local_device_id()
        .to_owned();
    assert_ne!(id_a, id_b);
    assert_ne!(id_a, id_c);
    assert_ne!(id_b, id_c);
    assert!(a.sync_directory(&shared, true).unwrap().published);
    let a_path = shared.join(format!("{id_a}.json"));
    let before = fs::read(&a_path).unwrap();
    assert!(b.sync_directory(&shared, true).unwrap().published);
    assert_eq!(fs::read(&a_path).unwrap(), before);
    assert!(c.sync_directory(&shared, true).unwrap().published);
    // Startup imports only; it must not rewrite A's published snapshot.
    assert!(!a.sync_directory(&shared, false).unwrap().published);
    assert_eq!(fs::read(&a_path).unwrap(), before);
    assert!(a.sync_directory(&shared, true).unwrap().published);
    assert_eq!(
        a.sync_directory(&shared, true).unwrap().merged,
        MergeSummary::default()
    );
    assert!(!a.sync_directory(&shared, true).unwrap().published);
    b.sync_directory(&shared, true).unwrap();
    c.sync_directory(&shared, true).unwrap();
    for (s, id) in [(&a, &id_a), (&b, &id_b), (&c, &id_c)] {
        assert_eq!(s.load().unwrap().local_device_id(), id.as_str());
        assert_eq!(s.daily_totals().unwrap()[&day()], activity(16));
    }
    a.record(day(), activity(3)).unwrap();
    a.sync_directory(&shared, true).unwrap();
    b.sync_directory(&shared, true).unwrap();
    assert_eq!(b.daily_totals().unwrap()[&day()], activity(19));
}

#[test]
fn invalid_peer_aborts_entire_merge_and_leaves_live_and_published_files_intact() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let shared = root.join("shared");
    fs::create_dir(&shared).unwrap();
    let a = store(root, "a");
    let b = store(root, "b");
    let id = a
        .record(day(), activity(3))
        .unwrap()
        .local_device_id()
        .to_owned();
    a.sync_directory(&shared, true).unwrap();
    b.record(day(), activity(7)).unwrap();
    b.sync_directory(&shared, true).unwrap();
    let live = root.join("a/statistics.json");
    let published = shared.join(format!("{id}.json"));
    let live_before = fs::read(&live).unwrap();
    let published_before = fs::read(&published).unwrap();
    let bad = shared.join("ffffffffffffffffffffffffffffffff.json");
    fs::write(&bad, b"invalid").unwrap();
    assert!(a.sync_directory(&shared, true).is_err());
    assert_eq!(fs::read(&live).unwrap(), live_before);
    assert_eq!(fs::read(&published).unwrap(), published_before);
    assert_eq!(fs::read(&bad).unwrap(), b"invalid");
    fs::remove_file(&bad).unwrap();
    a.sync_directory(&shared, true).unwrap();
    assert_eq!(a.daily_totals().unwrap()[&day()], activity(10));
}

#[test]
fn missing_directory_and_live_directory_are_rejected_and_unrelated_files_ignored() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let a = store(root, "a");
    a.record(day(), activity(2)).unwrap();
    assert!(a.sync_directory(&root.join("absent"), true).is_err());
    assert!(!root.join("absent").exists());
    assert!(a.sync_directory(&root.join("a"), true).is_err());
    let shared = root.join("shared");
    fs::create_dir(&shared).unwrap();
    fs::write(shared.join("unrelated.json"), b"not a snapshot").unwrap();
    a.sync_directory(&shared, true).unwrap();
    assert_eq!(a.daily_totals().unwrap()[&day()], activity(2));
    // A Stow-style directory symlink is supported, but snapshot symlinks are not.
    #[cfg(unix)]
    {
        let link = root.join("link");
        std::os::unix::fs::symlink(&shared, &link).unwrap();
        assert!(!a.sync_directory(&link, true).unwrap().published);
        std::os::unix::fs::symlink(
            root.join("a/statistics.json"),
            shared.join("00000000000000000000000000000000.json"),
        )
        .unwrap();
        assert!(a.sync_directory(&link, true).is_err());
    }
}

#[test]
fn tracker_flushes_pending_edits_before_publication() {
    let temp = tempfile::tempdir().unwrap();
    let shared = temp.path().join("shared");
    fs::create_dir(&shared).unwrap();
    let mut tracker = Tracker::new(Some(temp.path().join("a/statistics.json")));
    tracker.record_edit(day(), "", "one two").unwrap();
    tracker.sync_directory(&shared, true).unwrap();
    let b = store(temp.path(), "b");
    b.sync_directory(&shared, false).unwrap();
    assert_eq!(b.daily_totals().unwrap()[&day()].words_added, 2);
    assert_eq!(tracker.daily_totals().unwrap()[&day()].words_added, 2);
}

#[test]
fn cli_uses_configured_directory_and_is_disabled_by_default() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let config = root.join("config/zettui");
    let shared = config.join("snapshots");
    fs::create_dir_all(&shared).unwrap();
    let run = |state: &str, args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_zettui"))
            .env("HOME", root)
            .env("XDG_CONFIG_HOME", root.join("config"))
            .env("XDG_STATE_HOME", root.join(state))
            .args(args)
            .output()
            .unwrap()
    };
    assert!(!run("a", &["--stats-sync"]).status.success());
    assert!(!root.join("a").exists());
    fs::write(
        config.join("config.toml"),
        "[statistics.sync]\nenabled = true\n",
    )
    .unwrap();
    assert!(!run("a", &["--check-config"]).status.success());
    fs::write(
        config.join("config.toml"),
        "[statistics.sync]\nenabled = true\ndirectory = 'snapshots'\n",
    )
    .unwrap();
    assert!(run("a", &["--check-config"]).status.success());
    assert!(!root.join("a").exists());
    assert!(!run("a", &["--stats-sync", "extra"]).status.success());
    assert!(!root.join("a").exists());
    let a = Store::new(root.join("a/zettui/statistics.json"));
    a.record(day(), activity(5)).unwrap();
    let output = run("a", &["--stats-sync"]);
    assert!(output.status.success(), "{:?}", output);
    assert!(run("b", &["--stats-sync"]).status.success());
    let b = Store::new(root.join("b/zettui/statistics.json"));
    assert_eq!(b.daily_totals().unwrap()[&day()], activity(5));
    assert_ne!(
        a.load().unwrap().local_device_id(),
        b.load().unwrap().local_device_id()
    );
}
