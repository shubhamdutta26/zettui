//! Date-based Markdown notes rooted in the active workspace.

use chrono::{Days, Local, NaiveDate};
use serde::Deserialize;
use std::{
    fs,
    io::{self, Write},
    path::{Component, Path, PathBuf},
};

#[derive(Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Settings {
    pub directory: PathBuf,
    pub filename_format: String,
    pub folder_format: String,
    pub template: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            directory: PathBuf::from("Daily"),
            filename_format: "%Y-%m-%d".into(),
            folder_format: "%Y/%m".into(),
            template: "daily-note.md".into(),
        }
    }
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn valid_component(value: &str) -> bool {
    !value.is_empty()
        && value != "."
        && value != ".."
        && value != ".git"
        && !value.contains(['/', '\\'])
        && !value.chars().any(char::is_control)
}

fn validate_relative(path: &Path) -> io::Result<()> {
    for component in path.components() {
        match component {
            Component::Normal(name) if name.to_str().is_some_and(valid_component) => {}
            Component::CurDir => {}
            _ => return Err(invalid("Daily note folders must stay inside the workspace")),
        }
    }
    Ok(())
}

// Keep the supported format deliberately date-only. Require all three date
// components across the path so two days cannot resolve to the same note.
fn format_parts(pattern: &str) -> io::Result<u8> {
    let mut parts = 0;
    let mut chars = pattern.chars();
    while let Some(ch) = chars.next() {
        if ch == '%' {
            parts |= match chars.next() {
                Some('Y') => 1,
                Some('m') => 2,
                Some('d') => 4,
                Some('F') => 7,
                Some('%' | 'a' | 'A' | 'b' | 'B') => 0,
                _ => {
                    return Err(invalid(
                        "Unsupported daily note date format; use %Y, %m, %d, %F, %a, %A, %b, %B or %%",
                    ));
                }
            };
        }
    }
    Ok(parts)
}

impl Settings {
    pub(crate) fn validate(&self) -> io::Result<()> {
        if self.directory.as_os_str().is_empty() {
            return Err(invalid(
                "[daily_notes] directory must not be empty; use . for the workspace root",
            ));
        }
        validate_relative(&self.directory)?;
        if !self.template.is_empty() && !valid_component(&self.template) {
            return Err(invalid(
                "Daily note template must be a filename in the snippets directory",
            ));
        }
        if (format_parts(&self.filename_format)? | format_parts(&self.folder_format)?) != 7 {
            return Err(invalid(
                "Daily note path must include %Y, %m and %d (or %F)",
            ));
        }
        // All supported directives expand to safe, nonempty date text.
        let sample = NaiveDate::from_ymd_opt(2000, 12, 31).expect("valid sample date");
        self.relative_path(sample)?;
        Ok(())
    }

    fn relative_path(&self, date: NaiveDate) -> io::Result<PathBuf> {
        let folder = date.format(&self.folder_format).to_string();
        validate_relative(Path::new(&folder))?;
        let stem = date.format(&self.filename_format).to_string();
        if !valid_component(&stem) {
            return Err(invalid(
                "Daily note filename must be a single nonempty name",
            ));
        }
        let filename = if stem.ends_with(".md") {
            stem
        } else {
            format!("{stem}.md")
        };
        let relative = self.directory.join(folder).join(filename);
        // These delimiters have meaning in wiki links and cannot be escaped
        // by the current resolver. Validate the generated path, not templates.
        if relative.components().any(|component| {
            if let Component::Normal(name) = component {
                name.to_str()
                    .is_some_and(|name| name.contains(['#', '|', '[', ']']) || name.trim() != name)
            } else {
                false
            }
        }) {
            return Err(invalid(
                "Daily note paths cannot contain wiki-link delimiters or surrounding whitespace",
            ));
        }
        Ok(relative)
    }
}

/// Identify an open daily note by its configured path, even without YAML metadata.
pub(crate) fn date_for_path(
    root: &Path,
    settings: &Settings,
    path: &Path,
) -> io::Result<NaiveDate> {
    settings.validate()?;
    let not_daily = || invalid("Open a daily note before using :daily prev or :daily next");
    let relative = path
        .strip_prefix(root.join(&settings.directory))
        .map_err(|_| not_daily())?;
    let filename = if settings.filename_format.ends_with(".md") {
        settings.filename_format.clone()
    } else {
        format!("{}.md", settings.filename_format)
    };
    let pattern: PathBuf = Path::new(&settings.folder_format)
        .join(filename)
        .components()
        .filter(|part| !matches!(part, Component::CurDir))
        .map(|part| part.as_os_str().to_os_string())
        .collect();
    let date = NaiveDate::parse_from_str(
        relative.to_str().ok_or_else(not_daily)?,
        pattern.to_str().ok_or_else(not_daily)?,
    )
    .map_err(|_| not_daily())?;
    if root.join(settings.relative_path(date)?) != path {
        return Err(not_daily());
    }
    Ok(date)
}

pub(crate) fn adjacent_date(date: NaiveDate, next: bool) -> io::Result<NaiveDate> {
    (if next {
        date.succ_opt()
    } else {
        date.pred_opt()
    })
    .ok_or_else(|| invalid("Daily note date is out of range"))
}

/// Interpret relative commands against the local calendar, not a 24-hour UTC offset.
pub(crate) fn resolve_date(argument: &str) -> io::Result<NaiveDate> {
    parse_date(argument, Local::now().date_naive())
}

fn parse_date(argument: &str, today: NaiveDate) -> io::Result<NaiveDate> {
    let usage = || invalid("Use :daily [today|yesterday|tomorrow|prev|next|calendar|YYYY-MM-DD]");
    match argument.trim() {
        "" | "today" => Ok(today),
        "yesterday" => today.checked_sub_days(Days::new(1)).ok_or_else(usage),
        "tomorrow" => today.checked_add_days(Days::new(1)).ok_or_else(usage),
        value => {
            let date = NaiveDate::parse_from_str(value, "%Y-%m-%d").map_err(|_| usage())?;
            if value.len() != 10 || date.format("%Y-%m-%d").to_string() != value {
                return Err(usage());
            }
            Ok(date)
        }
    }
}

/// Create missing directories one at a time; reject symlinks and non-directories.
fn ensure_folder(root: &Path, relative: &Path) -> io::Result<PathBuf> {
    validate_relative(relative)?;
    let mut folder = root.to_path_buf();
    for component in relative.components() {
        if let Component::Normal(name) = component {
            folder.push(name);
            match fs::create_dir(&folder) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
            if !fs::symlink_metadata(&folder)?.is_dir() {
                return Err(invalid(
                    "Daily note folder must be a real directory, not a symlink",
                ));
            }
        }
    }
    Ok(folder)
}

fn existing_note(path: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(true),
        Ok(_) => Err(invalid(
            "Daily note must be a regular file, not a directory or symlink",
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

/// Read-only probe for the calendar; do not create directories or follow symlinks.
pub(crate) fn note_exists(root: &Path, settings: &Settings, date: NaiveDate) -> io::Result<bool> {
    // The calendar validates its settings once before probing its visible month.
    let relative = settings.relative_path(date)?;
    let mut folder = root.to_path_buf();
    for component in relative
        .parent()
        .ok_or_else(|| invalid("Missing daily note folder"))?
        .components()
    {
        match component {
            Component::CurDir => {}
            Component::Normal(name) => {
                folder.push(name);
                match fs::symlink_metadata(&folder) {
                    Ok(metadata) if metadata.is_dir() => {}
                    Ok(_) => {
                        return Err(invalid(
                            "Daily note folder must be a real directory, not a symlink",
                        ));
                    }
                    Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
                    Err(error) => return Err(error),
                }
            }
            _ => return Err(invalid("Daily note folders must stay inside the workspace")),
        }
    }
    existing_note(&root.join(relative))
}

/// Return the existing note or publish a new Markdown file without overwriting.
pub(crate) fn open_or_create(
    root: &Path,
    settings: &Settings,
    date: NaiveDate,
    snippets_dir: &Path,
) -> io::Result<PathBuf> {
    settings.validate()?;
    let relative = settings.relative_path(date)?;
    // Reopening an existing note must not depend on a readable template.
    if note_exists(root, settings, date)? {
        return Ok(root.join(&relative));
    }
    // Reject broken templates before making any new directories.
    let contents = render_template(settings, date, snippets_dir)?;
    let folder = ensure_folder(
        root,
        relative
            .parent()
            .ok_or_else(|| invalid("Missing daily note folder"))?,
    )?;
    let target = folder.join(
        relative
            .file_name()
            .ok_or_else(|| invalid("Missing daily note filename"))?,
    );
    if existing_note(&target)? {
        return Ok(target);
    }
    // Build the complete initial note in the destination directory before
    // publishing it. persist_noclobber protects another writer's new note.
    let mut temp = tempfile::NamedTempFile::new_in(&folder)?;
    temp.write_all(contents.as_bytes())?;
    match temp.persist_noclobber(&target) {
        Ok(_) => Ok(target),
        Err(error) if error.error.kind() == io::ErrorKind::AlreadyExists => {
            if existing_note(&target)? {
                Ok(target)
            } else {
                Err(error.error)
            }
        }
        Err(error) => Err(error.error),
    }
}

const DEFAULT_TEMPLATE: &str = "---\ntitle: \"{{date}}\"\ndate: {{date}}\nid: {{id}}\ntags: [daily]\n---\n\n# {{date}} — {{weekday}}\n\n## Tasks\n\n- [ ] \n\n## Notes\n\n## Reflections\n\n---\n\n[[{{previous_path}}|Yesterday]] | [[{{next_path}}|Tomorrow]]\n";
const MAX_TEMPLATE_BYTES: u64 = 32 * 1024;

fn daily_id(date: NaiveDate) -> String {
    date.format("%Y%m%d000000").to_string()
}

fn read_template(settings: &Settings, snippets_dir: &Path) -> io::Result<String> {
    if settings.template.is_empty() {
        return Ok(DEFAULT_TEMPLATE.into());
    }
    let path = snippets_dir.join(&settings.template);
    let meta = match fs::symlink_metadata(&path) {
        Ok(meta) => meta,
        Err(error)
            if error.kind() == io::ErrorKind::NotFound && settings.template == "daily-note.md" =>
        {
            return Ok(DEFAULT_TEMPLATE.into());
        }
        Err(error) => return Err(error),
    };
    if !meta.is_file() || meta.len() > MAX_TEMPLATE_BYTES {
        return Err(invalid(
            "Daily note template must be a regular file of at most 32 KiB",
        ));
    }
    Ok(fs::read_to_string(path)?.replace("\r\n", "\n"))
}

fn wiki_path(settings: &Settings, date: NaiveDate) -> io::Result<String> {
    let path: PathBuf = settings
        .relative_path(date)?
        .components()
        .filter(|part| !matches!(part, Component::CurDir))
        .map(|part| part.as_os_str().to_os_string())
        .collect();
    Ok(path.to_string_lossy().into_owned())
}

fn render_template(
    settings: &Settings,
    date: NaiveDate,
    snippets_dir: &Path,
) -> io::Result<String> {
    let source = read_template(settings, snippets_dir)?;
    let id = daily_id(date);
    let fields = crate::snippets::fields(&source)?;
    let expanded = crate::snippets::expand_for_date(&source, &fields, date, &id)?.text;
    let previous = adjacent_date(date, false)?;
    let next = adjacent_date(date, true)?;
    let tokens = [
        ("{{date}}", date.to_string()),
        ("{{weekday}}", date.format("%A").to_string()),
        ("{{id}}", id.clone()),
        ("{{yesterday}}", previous.to_string()),
        ("{{tomorrow}}", next.to_string()),
        ("{{previous_path}}", wiki_path(settings, previous)?),
        ("{{next_path}}", wiki_path(settings, next)?),
    ];
    let mut text = String::new();
    let mut rest = expanded.as_str();
    while !rest.is_empty() {
        if let Some((token, value)) = tokens.iter().find(|(token, _)| rest.starts_with(*token)) {
            text.push_str(value);
            rest = &rest[token.len()..];
        } else {
            let ch = rest.chars().next().expect("nonempty template");
            text.push(ch);
            rest = &rest[ch.len_utf8()..];
        }
    }
    ensure_id(text, &id)
}

/// Keep a template's other metadata intact. Every newly created daily note gets
/// its canonical ID; reject conflicting IDs rather than silently duplicating them.
fn ensure_id(mut text: String, id: &str) -> io::Result<String> {
    if text.starts_with('\u{feff}') {
        text.remove(0);
    }
    if let Some(body) = text.strip_prefix("---\n") {
        let mut found = false;
        let mut closed = false;
        for line in body.lines() {
            if line.trim() == "---" {
                closed = true;
                break;
            }
            if let Some((key, value)) = line.split_once(':')
                && !key.starts_with(char::is_whitespace)
                && key.trim_end() == "id"
            {
                if found || value.trim().trim_matches(['\'', '"']) != id {
                    return Err(invalid("Daily note template ID must be {{id}} or $ZKN_ID"));
                }
                found = true;
            }
        }
        if !closed {
            return Err(invalid("Unclosed daily note YAML front matter"));
        }
        if !found {
            text.insert_str(4, &format!("id: {id}\n"));
        }
    } else {
        text = format!("---\nid: {id}\n---\n\n{text}");
    }
    if !text.ends_with('\n') {
        text.push('\n');
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open_or_create(root: &Path, settings: &Settings, date: NaiveDate) -> io::Result<PathBuf> {
        super::open_or_create(root, settings, date, &root.join("unused-snippets"))
    }

    fn day(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).unwrap()
    }

    #[test]
    fn daily_templates_use_selected_date_and_stable_id() {
        let root = tempfile::tempdir().unwrap();
        let snippets = tempfile::tempdir().unwrap();
        let settings = Settings::default();
        let date = day(2026, 12, 1);
        let path = super::open_or_create(root.path(), &settings, date, snippets.path()).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("id: 20261201000000\n"));
        assert!(text.contains("# 2026-12-01 — Tuesday"));
        assert!(text.contains("[[Daily/2026/11/2026-11-30.md|Yesterday]]"));
        let previous = super::open_or_create(
            root.path(),
            &settings,
            date.pred_opt().unwrap(),
            snippets.path(),
        )
        .unwrap();
        let index = crate::links::Index::build(root.path()).unwrap();
        assert_eq!(
            index.wiki_target(&path, "Daily/2026/11/2026-11-30.md"),
            Some(previous)
        );
        assert_eq!(
            index.wiki_target(&path, "20261201000000"),
            Some(path.clone())
        );
        fs::write(snippets.path().join("daily-note.md"), "---\ntitle: \"{{date}}\"\n---\n# ${1:Journal} $CURRENT_YEAR-$CURRENT_MONTH-$CURRENT_DATE\n$0").unwrap();
        let next = super::open_or_create(
            root.path(),
            &settings,
            date.succ_opt().unwrap(),
            snippets.path(),
        )
        .unwrap();
        let custom = fs::read_to_string(next).unwrap();
        assert!(custom.contains("id: 20261202000000"));
        assert!(custom.contains("# Journal 2026-12-02\n"));
        assert!(!custom.contains("$0"));
        assert_eq!(fs::read_to_string(path).unwrap(), text);
    }

    #[test]
    fn custom_template_validation_and_existing_note_protection() {
        let root = tempfile::tempdir().unwrap();
        let snippets = tempfile::tempdir().unwrap();
        let settings = Settings {
            template: "journal.md".into(),
            ..Settings::default()
        };
        let date = day(2026, 12, 1);
        assert!(super::open_or_create(root.path(), &settings, date, snippets.path()).is_err());
        let template = snippets.path().join("journal.md");
        fs::write(&template, "---\nid: fixed\n---\n").unwrap();
        assert!(super::open_or_create(root.path(), &settings, date, snippets.path()).is_err());
        assert!(
            !root
                .path()
                .join(settings.relative_path(date).unwrap())
                .exists()
        );
        fs::write(&template, "---\nid: $ZKN_ID\n---\n# {{weekday}}\n").unwrap();
        let path = super::open_or_create(root.path(), &settings, date, snippets.path()).unwrap();
        let original = fs::read_to_string(&path).unwrap();
        fs::remove_file(template).unwrap();
        assert_eq!(
            super::open_or_create(root.path(), &settings, date, snippets.path()).unwrap(),
            path
        );
        assert_eq!(fs::read_to_string(path).unwrap(), original);
        assert!(
            Settings {
                template: "../outside.md".into(),
                ..Settings::default()
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn invalid_template_does_not_create_folders_and_existing_note_can_reopen() {
        let root = tempfile::tempdir().unwrap();
        let snippets = tempfile::tempdir().unwrap();
        let settings = Settings {
            template: "journal.md".into(),
            ..Settings::default()
        };
        let date = day(2026, 12, 1);
        let template = snippets.path().join("journal.md");
        fs::write(&template, "---\nid: invalid\n---\n").unwrap();
        assert!(super::open_or_create(root.path(), &settings, date, snippets.path()).is_err());
        assert!(!root.path().join("Daily").exists());
        fs::write(&template, "# {{date}}\n").unwrap();
        let path = super::open_or_create(root.path(), &settings, date, snippets.path()).unwrap();
        fs::remove_file(template).unwrap();
        assert_eq!(
            super::open_or_create(root.path(), &settings, date, snippets.path()).unwrap(),
            path
        );
    }

    #[test]
    fn daily_paths_are_compatible_with_wiki_link_syntax() {
        for directory in [
            "Journal#archive",
            "Journal|notes",
            "Journal/[daily]",
            "Journal ",
        ] {
            let settings = Settings {
                directory: directory.into(),
                ..Settings::default()
            };
            assert!(settings.validate().is_err(), "{directory}");
        }
        let settings = Settings {
            filename_format: "%F#journal".into(),
            ..Settings::default()
        };
        assert!(settings.validate().is_err());
        let settings = Settings {
            folder_format: "%Y/[%m]".into(),
            ..Settings::default()
        };
        assert!(settings.validate().is_err());
        let settings = Settings {
            directory: "Daily Journal".into(),
            ..Settings::default()
        };
        assert!(settings.validate().is_ok());
    }

    #[test]
    fn daily_notes_integrate_with_backlinks_and_saved_graph() {
        let root = tempfile::tempdir().unwrap();
        let settings = Settings {
            directory: "Daily Journal".into(),
            ..Settings::default()
        };
        let first = open_or_create(root.path(), &settings, day(2024, 2, 29)).unwrap();
        let second_path = root.path().join("Daily Journal/2024/03/2024-03-01.md");
        let index = crate::links::Index::build(root.path()).unwrap();
        assert!(
            index
                .outgoing(&first)
                .unwrap()
                .iter()
                .all(|item| item.target.is_none())
        );
        assert!(!second_path.exists());
        let second = open_or_create(root.path(), &settings, day(2024, 3, 1)).unwrap();
        assert_eq!(second, second_path);
        let regular = root.path().join("Research.md");
        fs::write(&regular, "[[20240229000000]]\n").unwrap();
        let index = crate::links::Index::build(root.path()).unwrap();
        assert_eq!(
            index.wiki_target(&regular, "20240229000000"),
            Some(first.clone())
        );
        assert!(
            index
                .outgoing(&first)
                .unwrap()
                .iter()
                .any(|item| item.target.as_ref() == Some(&second))
        );
        let backlinks = index.backlinks(&first).unwrap();
        assert!(
            backlinks
                .iter()
                .any(|item| item.target.as_ref() == Some(&second))
        );
        assert!(
            backlinks
                .iter()
                .any(|item| item.target.as_ref() == Some(&regular))
        );
        let graph = index.graph().unwrap();
        let first_id = graph.node_id(&first).unwrap();
        let second_id = graph.node_id(&second).unwrap();
        let regular_id = graph.node_id(&regular).unwrap();
        assert!(graph.neighbors(first_id).contains(&second_id));
        assert!(graph.neighbors(first_id).contains(&regular_id));
        assert!(
            graph.nodes()[first_id]
                .tags
                .iter()
                .any(|tag| tag == "daily")
        );
    }

    #[test]
    fn navigation_recovers_dates_from_default_and_custom_paths() {
        let root = tempfile::tempdir().unwrap();
        let date = day(2024, 2, 29);
        for settings in [
            Settings::default(),
            Settings {
                directory: ".".into(),
                folder_format: String::new(),
                filename_format: "%F".into(),
                ..Settings::default()
            },
            Settings {
                directory: "Journal".into(),
                folder_format: "%Y/%m".into(),
                filename_format: "%d".into(),
                ..Settings::default()
            },
        ] {
            let path = root.path().join(settings.relative_path(date).unwrap());
            assert_eq!(date_for_path(root.path(), &settings, &path).unwrap(), date);
            assert_eq!(adjacent_date(date, true).unwrap(), day(2024, 3, 1));
            assert!(
                date_for_path(root.path(), &settings, &root.path().join("unrelated.md")).is_err()
            );
        }
    }

    #[test]
    fn relative_dates_cross_month_year_and_leap_day() {
        assert_eq!(parse_date("", day(2026, 1, 1)).unwrap(), day(2026, 1, 1));
        assert_eq!(
            parse_date("yesterday", day(2026, 1, 1)).unwrap(),
            day(2025, 12, 31)
        );
        assert_eq!(
            parse_date("tomorrow", day(2024, 2, 28)).unwrap(),
            day(2024, 2, 29)
        );
        assert_eq!(
            parse_date("2024-02-29", day(2026, 1, 1)).unwrap(),
            day(2024, 2, 29)
        );
        for bad in [
            "2026-02-29",
            "2026-2-01",
            "2026-13-01",
            "next week",
            "calendar",
            "today extra",
        ] {
            assert!(parse_date(bad, day(2026, 1, 1)).is_err(), "{bad}");
        }
    }

    #[test]
    fn creates_nested_note_and_reopens_without_overwriting() {
        let root = tempfile::tempdir().unwrap();
        let settings = Settings::default();
        let date = day(2026, 12, 1);
        let path = open_or_create(root.path(), &settings, date).unwrap();
        assert_eq!(path, root.path().join("Daily/2026/12/2026-12-01.md"));
        assert!(fs::read_to_string(&path).unwrap().contains("# 2026-12-01"));
        fs::write(&path, "my writing").unwrap();
        assert_eq!(open_or_create(root.path(), &settings, date).unwrap(), path);
        assert_eq!(fs::read_to_string(&path).unwrap(), "my writing");
    }

    #[test]
    fn supports_flat_and_custom_paths() {
        let root = tempfile::tempdir().unwrap();
        let settings = Settings {
            directory: "Journal/Notes".into(),
            folder_format: String::new(),
            filename_format: "%F.md".into(),
            ..Settings::default()
        };
        assert_eq!(
            open_or_create(root.path(), &settings, day(2026, 12, 1)).unwrap(),
            root.path().join("Journal/Notes/2026-12-01.md")
        );
        let settings = Settings {
            directory: ".".into(),
            folder_format: "%Y/%m".into(),
            filename_format: "%d".into(),
            ..Settings::default()
        };
        assert_eq!(
            open_or_create(root.path(), &settings, day(2026, 12, 1)).unwrap(),
            root.path().join("2026/12/01.md")
        );
    }

    #[test]
    fn rejects_unsafe_or_nonunique_configurations() {
        for directory in ["", "../outside", "/tmp/outside", "Daily/../outside", ".git"] {
            assert!(
                Settings {
                    directory: directory.into(),
                    ..Settings::default()
                }
                .validate()
                .is_err(),
                "{directory}"
            );
        }
        for filename_format in ["", "%Q", "%Y", "../%F", "%F/note", "%F\\note"] {
            assert!(
                Settings {
                    filename_format: filename_format.into(),
                    ..Settings::default()
                }
                .validate()
                .is_err(),
                "{filename_format}"
            );
        }
        assert!(
            Settings {
                folder_format: "../%Y".into(),
                ..Settings::default()
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn refuses_symlinks_and_nonregular_targets() {
        use std::os::unix::fs::symlink;
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let settings = Settings::default();
        let date = day(2026, 12, 1);
        let daily = root.path().join("Daily");
        symlink(outside.path(), &daily).unwrap();
        assert!(open_or_create(root.path(), &settings, date).is_err());
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
        fs::remove_file(&daily).unwrap();
        let path = open_or_create(root.path(), &settings, date).unwrap();
        fs::remove_file(&path).unwrap();
        let other = outside.path().join("other.md");
        fs::write(&other, "protected").unwrap();
        symlink(&other, &path).unwrap();
        assert!(open_or_create(root.path(), &settings, date).is_err());
        assert_eq!(fs::read_to_string(other).unwrap(), "protected");
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert!(open_or_create(root.path(), &settings, date).is_err());
    }
}
