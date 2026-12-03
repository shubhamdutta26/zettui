//! Optional end-to-end handoff using real Git repositories and GNU Stow.
use chrono::NaiveDate;
use std::{fs, path::Path, process::Command};
use zettui::writing_activity::Tracker;

const FILE: &str = "zettui-stats/.local/share/zettui/stats.json";
const LIVE: &str = ".local/share/zettui/stats.json";

fn run(dir: &Path, program: &str, args: &[&str]) {
    let output = Command::new(program)
        .current_dir(dir)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .args(args)
        .output()
        .unwrap_or_else(|error| panic!("Cannot run {program}: {error}"));
    assert!(
        output.status.success(),
        "{program} {args:?}: {}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

fn link(repo: &Path, home: &Path) {
    run(
        repo,
        "stow",
        &[
            "--no-folding",
            "--ignore=stats\\.json\\.lock",
            "-t",
            home.to_str().unwrap(),
            "zettui-stats",
        ],
    );
    verify_link(repo, home);
}

fn verify_link(repo: &Path, home: &Path) {
    let live = home.join(LIVE);
    assert!(
        fs::symlink_metadata(&live)
            .unwrap()
            .file_type()
            .is_symlink()
    );
    assert_eq!(
        fs::canonicalize(live).unwrap(),
        fs::canonicalize(repo.join(FILE)).unwrap()
    );
}

fn publish(repo: &Path) {
    run(repo, "git", &["add", "--", FILE]);
    run(repo, "git", &["commit", "-m", "Update statistics"]);
    run(repo, "git", &["push", "origin", "main"]);
}

#[test]
#[ignore = "requires git and GNU Stow; run explicitly or in CI"]
fn sequential_git_stow_handoff() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let remote = root.join("remote.git");
    let home_a = root.join("home-a");
    let home_b = root.join("home-b");
    let a = home_a.join("dotfiles");
    let b = home_b.join("dotfiles");
    fs::create_dir_all(&home_a).unwrap();
    fs::create_dir_all(&home_b).unwrap();
    run(
        root,
        "git",
        &["init", "--bare", "--initial-branch=main", "remote.git"],
    );
    for repo in [&a, &b] {
        run(
            root,
            "git",
            &["clone", remote.to_str().unwrap(), repo.to_str().unwrap()],
        );
        run(repo, "git", &["config", "user.name", "Zettui test"]);
        run(
            repo,
            "git",
            &["config", "user.email", "test@example.invalid"],
        );
    }
    fs::create_dir_all(a.join(FILE).parent().unwrap()).unwrap();
    fs::write(
        a.join(FILE),
        r#"{"wordCount":{},"charCount":{},"pomodoros":{}}"#,
    )
    .unwrap();
    fs::write(a.join(".gitignore"), format!("{FILE}.lock\n")).unwrap();
    run(&a, "git", &["add", ".gitignore", FILE]);
    run(&a, "git", &["commit", "-m", "Seed statistics"]);
    run(&a, "git", &["push", "-u", "origin", "main"]);
    link(&a, &home_a);
    let date = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap();
    let mut first = Tracker::new(Some(home_a.join(LIVE)));
    first.record_edit(date, "", "one two three").unwrap();
    first.flush().unwrap();
    drop(first);
    verify_link(&a, &home_a);
    publish(&a);

    run(&b, "git", &["pull", "--ff-only", "origin", "main"]);
    link(&b, &home_b);
    let mut second = Tracker::new(Some(home_b.join(LIVE)));
    assert_eq!(second.report(date).unwrap().today.totals.words_added, 3);
    second.record_edit(date, "", "four five").unwrap();
    second.record_edit(date, "four five", "four").unwrap();
    second.flush().unwrap();
    let expected = second.report(date).unwrap();
    drop(second);
    verify_link(&b, &home_b);
    publish(&b);

    run(&a, "git", &["pull", "--ff-only", "origin", "main"]);
    verify_link(&a, &home_a);
    let mut first = Tracker::new(Some(home_a.join(LIVE)));
    assert_eq!(first.report(date).unwrap(), expected);
    assert_eq!(expected.today.totals.words_added, 5);
    assert_eq!(expected.today.totals.words_deleted, 1);
    let before = fs::read(a.join(FILE)).unwrap();
    first.flush().unwrap();
    assert_eq!(fs::read(a.join(FILE)).unwrap(), before);
    for repo in [&a, &b] {
        run(repo, "git", &["diff", "--exit-code", "HEAD"]);
        run(repo, "git", &["check-ignore", &format!("{FILE}.lock")]);
    }
}
