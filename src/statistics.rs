//! Single-file daily writing statistics, compatible with Zettlr's daily maps.
//! No device identifiers, note content or paths are stored.

use chrono::NaiveDate;
use rustix::fs::{FlockOperation, flock};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    env, fs,
    fs::{File, OpenOptions},
    io,
    io::{Read, Write},
    path::{Path, PathBuf},
};

const MAX_BYTES: u64 = 32 * 1024 * 1024;

/// Nonnegative edit counters, not the current length of a document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Activity {
    pub words_added: u64,
    pub words_deleted: u64,
    pub characters_added: u64,
    pub characters_deleted: u64,
}

impl Activity {
    /// Measure one visible edit. Words follow the editor's whitespace-token
    /// count; characters are Unicode scalar values, not UTF-8 bytes.
    pub fn between(before: &str, after: &str) -> Self {
        if before == after {
            return Self::default();
        }
        let old_words = before.split_whitespace().count() as u64;
        let new_words = after.split_whitespace().count() as u64;
        // Remove the shared prefix and suffix without splitting Unicode.
        // One event may replace a span rather than merely change its length.
        let prefix: usize = before
            .chars()
            .zip(after.chars())
            .take_while(|(a, b)| a == b)
            .map(|(ch, _)| ch.len_utf8())
            .sum();
        let old = &before[prefix..];
        let new = &after[prefix..];
        let suffix = old
            .chars()
            .rev()
            .zip(new.chars().rev())
            .take_while(|(a, b)| a == b)
            .count();
        Self {
            words_added: new_words.saturating_sub(old_words),
            words_deleted: old_words.saturating_sub(new_words),
            characters_added: (new.chars().count() - suffix) as u64,
            characters_deleted: (old.chars().count() - suffix) as u64,
        }
    }

    pub(crate) fn checked_add(self, other: Self) -> io::Result<Self> {
        let add = |a: u64, b: u64| {
            a.checked_add(b)
                .ok_or_else(|| invalid("Writing statistics counter overflow"))
        };
        Ok(Self {
            words_added: add(self.words_added, other.words_added)?,
            words_deleted: add(self.words_deleted, other.words_deleted)?,
            characters_added: add(self.characters_added, other.characters_added)?,
            characters_deleted: add(self.characters_deleted, other.characters_deleted)?,
        })
    }
}

/// Zettlr's three maps plus optional Zettui deletion counters. Pomodoro values
/// are preserved without interpretation; Zettui does not record pomodoros.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Statistics {
    word_count: BTreeMap<String, u64>,
    char_count: BTreeMap<String, u64>,
    #[serde(default)]
    pomodoros: BTreeMap<String, serde_json::Value>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    words_deleted: BTreeMap<String, u64>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    characters_deleted: BTreeMap<String, u64>,
}

impl Statistics {
    /// Adapt the on-disk maps to the existing analytics activity model.
    pub fn daily_totals(&self) -> io::Result<BTreeMap<NaiveDate, Activity>> {
        let mut totals = BTreeMap::<NaiveDate, Activity>::new();
        for (date, &count) in &self.word_count {
            totals.entry(parse_date(date)?).or_default().words_added = count;
        }
        for (date, &count) in &self.char_count {
            totals
                .entry(parse_date(date)?)
                .or_default()
                .characters_added = count;
        }
        for (date, &count) in &self.words_deleted {
            totals.entry(parse_date(date)?).or_default().words_deleted = count;
        }
        for (date, &count) in &self.characters_deleted {
            totals
                .entry(parse_date(date)?)
                .or_default()
                .characters_deleted = count;
        }
        Ok(totals)
    }

    fn validate(&self) -> io::Result<()> {
        self.daily_totals()?;
        Ok(())
    }

    fn record(&mut self, date: NaiveDate, activity: Activity) -> io::Result<()> {
        if activity == Activity::default() {
            return Ok(());
        }
        let key = date.format("%Y-%m-%d").to_string();
        parse_date(&key)?;
        let add = |map: &mut BTreeMap<String, u64>, count: u64| -> io::Result<()> {
            let total = map.entry(key.clone()).or_default();
            *total = total
                .checked_add(count)
                .ok_or_else(|| invalid("Writing statistics counter overflow"))?;
            Ok(())
        };
        add(&mut self.word_count, activity.words_added)?;
        add(&mut self.char_count, activity.characters_added)?;
        if activity.words_deleted > 0 {
            add(&mut self.words_deleted, activity.words_deleted)?;
        }
        if activity.characters_deleted > 0 {
            add(&mut self.characters_deleted, activity.characters_deleted)?;
        }
        Ok(())
    }
}

/// Shared, installation-wide data; workspace sessions remain in XDG state.
pub fn data_path() -> Option<PathBuf> {
    data_path_from(env::var_os("XDG_DATA_HOME"), env::var_os("HOME"))
}

fn data_path_from(
    xdg: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    let base = xdg
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            home.map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".local/share"))
        })?;
    Some(base.join("zettui/stats.json"))
}

/// Read-modify-write transactions with a separate advisory lock. Resolve Stow
/// symlinks before locking and atomically replacing the target, never the link.
#[derive(Debug)]
pub struct Store {
    path: PathBuf,
}

impl Store {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Read without creating a file or lock. Missing history is empty.
    pub fn daily_totals(&self) -> io::Result<BTreeMap<NaiveDate, Activity>> {
        match self.read()? {
            Some(stats) => stats.daily_totals(),
            None => Ok(BTreeMap::new()),
        }
    }

    pub fn record(&self, date: NaiveDate, activity: Activity) -> io::Result<Statistics> {
        self.record_batch(&BTreeMap::from([(date, activity)]))
    }

    /// All pending dates commit together, or none do. Invalid files and broken
    /// symlinks are errors, never silently replaced by empty history.
    pub fn record_batch(&self, pending: &BTreeMap<NaiveDate, Activity>) -> io::Result<Statistics> {
        let target = Self::new(self.write_target()?);
        let _lock = target.lock()?;
        let mut stats = target.read()?.unwrap_or_default();
        for (&date, &activity) in pending {
            stats.record(date, activity)?;
        }
        target.save(&stats)?;
        Ok(stats)
    }

    fn parent(&self) -> &Path {
        self.path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
    }

    fn write_target(&self) -> io::Result<PathBuf> {
        match fs::symlink_metadata(&self.path) {
            Ok(_) => fs::canonicalize(&self.path),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                fs::create_dir_all(self.parent())?;
                let name = self
                    .path
                    .file_name()
                    .ok_or_else(|| invalid("Missing statistics filename"))?;
                Ok(fs::canonicalize(self.parent())?.join(name))
            }
            Err(error) => Err(error),
        }
    }

    fn lock(&self) -> io::Result<File> {
        let mut lock_path = self.path.as_os_str().to_os_string();
        lock_path.push(".lock");
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(PathBuf::from(lock_path))?;
        flock(&file, FlockOperation::LockExclusive).map_err(io::Error::from)?;
        Ok(file)
    }

    fn read(&self) -> io::Result<Option<Statistics>> {
        let file = match File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                // A dangling link is not a fresh installation.
                match fs::symlink_metadata(&self.path) {
                    Ok(_) => return Err(error),
                    Err(metadata_error) if metadata_error.kind() == io::ErrorKind::NotFound => {
                        return Ok(None);
                    }
                    Err(metadata_error) => return Err(metadata_error),
                }
            }
            Err(error) => return Err(error),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(invalid("Writing statistics file too large"));
        }
        let stats: Statistics = serde_json::from_slice(&bytes).map_err(io::Error::from)?;
        stats.validate()?;
        Ok(Some(stats))
    }

    fn save(&self, stats: &Statistics) -> io::Result<()> {
        stats.validate()?;
        let mut temp = tempfile::NamedTempFile::new_in(self.parent())?;
        serde_json::to_writer_pretty(&mut temp, stats)?;
        temp.write_all(b"\n")?;
        if temp.as_file().metadata()?.len() > MAX_BYTES {
            return Err(invalid("Writing statistics file too large"));
        }
        temp.as_file().sync_all()?;
        temp.persist(&self.path).map_err(|error| error.error)?;
        Ok(())
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn parse_date(value: &str) -> io::Result<NaiveDate> {
    let date = NaiveDate::parse_from_str(value, "%Y-%m-%d")
        .map_err(|_| invalid("Invalid writing statistics date"))?;
    if value.len() != 10 || date.format("%Y-%m-%d").to_string() != value {
        return Err(invalid("Noncanonical writing statistics date"));
    }
    Ok(date)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(n: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, n).unwrap()
    }

    fn activity(n: u64) -> Activity {
        Activity {
            words_added: n,
            characters_added: n * 5,
            ..Activity::default()
        }
    }

    #[test]
    fn edit_deltas_count_words_and_unicode_characters() {
        assert_eq!(Activity::between("same", "same"), Activity::default());
        assert_eq!(
            Activity::between("hello", "hello 世界"),
            Activity {
                words_added: 1,
                characters_added: 3,
                ..Activity::default()
            }
        );
        assert_eq!(
            Activity::between("hello 世界", "hello"),
            Activity {
                words_deleted: 1,
                characters_deleted: 3,
                ..Activity::default()
            }
        );
        assert_eq!(
            Activity::between("aéz", "a界z"),
            Activity {
                characters_added: 1,
                characters_deleted: 1,
                ..Activity::default()
            }
        );
        assert_eq!(Activity::between("a", "ab").words_added, 0);
        assert_eq!(Activity::between("ab", "a b").words_added, 1);
        assert_eq!(Activity::between("a b", "ab").words_deleted, 1);
    }

    #[test]
    fn batch_failure_does_not_commit_any_date() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stats.json");
        let store = Store::new(path.clone());
        store
            .record(
                day(26),
                Activity {
                    words_added: u64::MAX,
                    ..Activity::default()
                },
            )
            .unwrap();
        let before = fs::read(&path).unwrap();
        let pending = BTreeMap::from([(day(25), activity(2)), (day(26), activity(1))]);
        assert!(store.record_batch(&pending).is_err());
        assert_eq!(fs::read(&path).unwrap(), before);
    }

    #[test]
    fn data_location_uses_absolute_xdg_data_or_home() {
        assert_eq!(
            data_path_from(Some("/data".into()), Some("/home/user".into())),
            Some(PathBuf::from("/data/zettui/stats.json"))
        );
        assert_eq!(
            data_path_from(Some("relative".into()), Some("/home/user".into())),
            Some(PathBuf::from("/home/user/.local/share/zettui/stats.json"))
        );
        assert_eq!(data_path_from(None, None), None);
    }

    #[test]
    fn malformed_and_legacy_device_files_are_not_overwritten() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stats.json");
        let store = Store::new(path.clone());
        for input in [
            "invalid JSON",
            r#"{"version":1,"devices":{}}"#,
            r#"{"wordCount":{"2026-02-30":1},"charCount":{},"pomodoros":{}}"#,
            r#"{"wordCount":{"2026-11-25":-1},"charCount":{},"pomodoros":{}}"#,
        ] {
            fs::write(&path, input).unwrap();
            assert!(store.daily_totals().is_err());
            assert!(store.record(day(25), activity(1)).is_err());
            assert_eq!(fs::read_to_string(&path).unwrap(), input);
        }
    }

    #[test]
    fn concurrent_local_transactions_accumulate() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/stats.json");
        std::thread::scope(|scope| {
            for _ in 0..4 {
                let path = path.clone();
                scope.spawn(move || {
                    let store = Store::new(path);
                    for _ in 0..10 {
                        store.record(day(25), activity(1)).unwrap();
                    }
                });
            }
        });
        assert_eq!(
            Store::new(path).daily_totals().unwrap()[&day(25)],
            activity(40)
        );
    }

    #[cfg(unix)]
    #[test]
    fn atomic_writes_follow_relative_file_and_directory_symlinks() {
        use std::os::unix::fs::symlink;
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("dotfiles");
        fs::create_dir(&real).unwrap();
        let target = real.join("stats.json");
        fs::write(&target, r#"{"wordCount":{},"charCount":{},"pomodoros":{}}"#).unwrap();
        let link = dir.path().join("stats.json");
        symlink("dotfiles/stats.json", &link).unwrap();
        let folded = dir.path().join("folded");
        symlink("dotfiles", &folded).unwrap();
        Store::new(link.clone())
            .record(day(25), activity(2))
            .unwrap();
        Store::new(folded.join("stats.json"))
            .record(day(25), activity(3))
            .unwrap();
        assert!(
            fs::symlink_metadata(&link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert!(
            fs::symlink_metadata(&folded)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert_eq!(
            Store::new(target.clone()).daily_totals().unwrap()[&day(25)],
            activity(5)
        );
        assert!(real.join("stats.json.lock").exists());
        assert!(!dir.path().join("stats.json.lock").exists());
        fs::remove_file(target).unwrap();
        assert!(
            Store::new(link.clone())
                .record(day(25), activity(1))
                .is_err()
        );
        assert!(Store::new(link.clone()).daily_totals().is_err());
        assert!(fs::symlink_metadata(link).unwrap().file_type().is_symlink());
    }
}
