//! Backend-agnostic calendar planner model used by the native and Mock examples.
#![allow(dead_code)]

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

pub const SCHEMA_VERSION: u32 = 2;
pub const APP_DIR: &str = "native-gui/calendar-planner";
pub const FILE_NAME: &str = "appointments.tsv";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Appointment {
    pub id: u64,
    pub date: String,
    pub time: String,
    pub title: String,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlannerError {
    InvalidDate,
    InvalidTime,
    InvalidIcs,
    EmptyTitle,
    UnknownAppointment(u64),
}

impl std::fmt::Display for PlannerError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidTime => write!(output, "time must be HH:MM or empty (all day)"),
            Self::InvalidIcs => write!(
                output,
                "unsupported or invalid ICS (local times only; no recurrence)"
            ),
            Self::InvalidDate => write!(output, "date must use YYYY-MM-DD"),
            Self::EmptyTitle => write!(output, "appointment title is required"),
            Self::UnknownAppointment(id) => write!(output, "appointment {id} no longer exists"),
        }
    }
}

#[derive(Debug, Clone)]
pub struct CalendarPlanner {
    appointments: Vec<Appointment>,
    selected_date: String,
    selected_id: Option<u64>,
    next_id: u64,
    saved: Vec<Appointment>,
    pub message: String,
}

impl Default for CalendarPlanner {
    fn default() -> Self {
        Self::new("2026-09-15").expect("default date is valid")
    }
}

impl CalendarPlanner {
    pub fn new(selected_date: &str) -> Result<Self, PlannerError> {
        validate_date(selected_date)?;
        Ok(Self {
            appointments: Vec::new(),
            selected_date: selected_date.to_owned(),
            selected_id: None,
            next_id: 1,
            saved: Vec::new(),
            message: "No appointments today".to_owned(),
        })
    }

    pub fn default_path(data_dir: &Path) -> PathBuf {
        data_dir.join(APP_DIR).join(FILE_NAME)
    }

    pub fn selected_date(&self) -> &str {
        &self.selected_date
    }
    pub fn selected_id(&self) -> Option<u64> {
        self.selected_id
    }
    pub fn appointments(&self) -> &[Appointment] {
        &self.appointments
    }
    pub fn is_dirty(&self) -> bool {
        self.appointments != self.saved
    }

    pub fn set_selected_date(&mut self, date: &str) -> Result<(), PlannerError> {
        validate_date(date)?;
        self.selected_date = date.to_owned();
        self.selected_id = None;
        self.message = format!("{} appointment(s) on {date}", self.visible().len());
        Ok(())
    }

    pub fn visible(&self) -> Vec<&Appointment> {
        self.appointments
            .iter()
            .filter(|item| item.date == self.selected_date)
            .collect()
    }

    pub fn visible_rows(&self) -> Vec<String> {
        self.visible()
            .into_iter()
            .map(|item| {
                if item.time.is_empty() {
                    item.title.clone()
                } else {
                    format!("{} {}", item.time, item.title)
                }
            })
            .collect()
    }

    pub fn select_visible(&mut self, index: usize) -> Result<u64, PlannerError> {
        let id = self
            .visible()
            .get(index)
            .ok_or(PlannerError::UnknownAppointment(0))?
            .id;
        self.selected_id = Some(id);
        self.message = format!("Selected appointment #{id}");
        Ok(id)
    }

    pub fn add(&mut self, title: &str, notes: &str) -> Result<u64, PlannerError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(PlannerError::EmptyTitle);
        }
        let id = self.next_id;
        self.next_id += 1;
        self.appointments.push(Appointment {
            id,
            date: self.selected_date.clone(),
            time: String::new(),
            title: title.to_owned(),
            notes: notes.trim().to_owned(),
        });
        self.selected_id = Some(id);
        self.message = format!("Added appointment #{id}");
        Ok(id)
    }

    pub fn edit(&mut self, id: u64, title: &str, notes: &str) -> Result<(), PlannerError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(PlannerError::EmptyTitle);
        }
        let appointment = self
            .appointments
            .iter_mut()
            .find(|item| item.id == id)
            .ok_or(PlannerError::UnknownAppointment(id))?;
        appointment.title = title.to_owned();
        appointment.notes = notes.trim().to_owned();
        self.message = format!("Updated appointment #{id}");
        Ok(())
    }

    pub fn remove_selected(&mut self) -> Result<(), PlannerError> {
        let id = self
            .selected_id
            .ok_or(PlannerError::UnknownAppointment(0))?;
        let position = self
            .appointments
            .iter()
            .position(|item| item.id == id)
            .ok_or(PlannerError::UnknownAppointment(id))?;
        self.appointments.remove(position);
        self.selected_id = None;
        self.message = format!("Deleted appointment #{id}");
        Ok(())
    }

    pub fn upsert_timed(
        &mut self,
        title: &str,
        notes: &str,
        time: &str,
    ) -> Result<(), PlannerError> {
        validate_time(time)?;
        let id = if let Some(id) = self.selected_id {
            self.edit(id, title, notes)?;
            id
        } else {
            self.add(title, notes)?
        };
        self.set_time(id, time)
    }

    /// Empty time is an all-day appointment, including migrated v1 rows.
    pub fn set_time(&mut self, id: u64, time: &str) -> Result<(), PlannerError> {
        validate_time(time)?;
        self.appointments
            .iter_mut()
            .find(|a| a.id == id)
            .ok_or(PlannerError::UnknownAppointment(id))?
            .time = time.to_owned();
        Ok(())
    }

    /// Small floating-local-time ICS subset; recurrence and timezone conversion are not supported.
    pub fn export_ics(&self) -> String {
        let mut lines = vec![
            "BEGIN:VCALENDAR".to_owned(),
            "VERSION:2.0".into(),
            "PRODID:-//NativeGui//Planner//EN".into(),
        ];
        for a in &self.appointments {
            lines.push("BEGIN:VEVENT".into());
            lines.push(format!("UID:{}@native-gui-planner", a.id));
            lines.push("DTSTAMP:20260101T000000Z".into());
            lines.push(if a.time.is_empty() {
                format!("DTSTART;VALUE=DATE:{}", a.date.replace('-', ""))
            } else {
                format!(
                    "DTSTART:{}T{}00",
                    a.date.replace('-', ""),
                    a.time.replace(':', "")
                )
            });
            lines.push(format!("SUMMARY:{}", ics_escape(&a.title)));
            lines.push(format!("DESCRIPTION:{}", ics_escape(&a.notes)));
            lines.push("END:VEVENT".into());
        }
        lines.push("END:VCALENDAR".into());
        let mut output = String::new();
        for line in lines {
            let mut count = 0;
            for ch in line.chars() {
                if count + ch.len_utf8() > 75 {
                    output.push_str("\r\n ");
                    count = 1;
                }
                output.push(ch);
                count += ch.len_utf8();
            }
            output.push_str("\r\n");
        }
        output
    }

    /// Parse completely before appending; malformed imports never partially mutate the planner.
    pub fn import_ics(&mut self, input: &str) -> Result<usize, PlannerError> {
        let input = input.replace("\r\n ", "").replace("\r\n\t", "");
        let mut pending = Vec::new();
        let mut current: Option<Appointment> = None;
        let lines: Vec<_> = input.lines().collect();
        if lines.first() != Some(&"BEGIN:VCALENDAR")
            || lines.last() != Some(&"END:VCALENDAR")
            || lines.iter().filter(|l| **l == "BEGIN:VCALENDAR").count() != 1
            || lines.iter().filter(|l| **l == "END:VCALENDAR").count() != 1
        {
            return Err(PlannerError::InvalidIcs);
        }
        for line in input.lines() {
            if line == "BEGIN:VEVENT" {
                if current.is_some() {
                    return Err(PlannerError::InvalidIcs);
                }
                current = Some(Appointment {
                    id: 0,
                    date: String::new(),
                    time: String::new(),
                    title: String::new(),
                    notes: String::new(),
                });
            } else if line == "END:VEVENT" {
                let a = current.take().ok_or(PlannerError::InvalidIcs)?;
                validate_date(&a.date)?;
                validate_time(&a.time)?;
                if a.title.trim().is_empty() {
                    return Err(PlannerError::EmptyTitle);
                }
                pending.push(a);
            } else if let Some(a) = current.as_mut() {
                let (key, value) = line.split_once(':').ok_or(PlannerError::InvalidIcs)?;
                match key {
                    "DTSTART;VALUE=DATE" | "DTSTART" => {
                        let bytes = value.as_bytes();
                        if !a.date.is_empty() {
                            return Err(PlannerError::InvalidIcs);
                        }
                        if !bytes
                            .iter()
                            .enumerate()
                            .all(|(i, b)| b.is_ascii_digit() || (i == 8 && *b == b'T'))
                            || !matches!(bytes.len(), 8 | 15)
                            || (bytes.len() == 15 && bytes[8] != b'T')
                        {
                            return Err(PlannerError::InvalidIcs);
                        }
                        a.date = format!("{}-{}-{}", &value[..4], &value[4..6], &value[6..8]);
                        if bytes.len() == 15
                            && (&value[13..] != "00" || key == "DTSTART;VALUE=DATE")
                        {
                            return Err(PlannerError::InvalidIcs);
                        }
                        if bytes.len() == 15 {
                            a.time = format!("{}:{}", &value[9..11], &value[11..13]);
                        }
                    }
                    "SUMMARY" => a.title = ics_unescape(value),
                    "DESCRIPTION" => a.notes = ics_unescape(value),
                    key if matches!(
                        key.split(';').next(),
                        Some("RRULE" | "RDATE" | "EXDATE" | "EXRULE" | "RECURRENCE-ID")
                    ) =>
                    {
                        return Err(PlannerError::InvalidIcs)
                    }
                    "BEGIN" | "END" => return Err(PlannerError::InvalidIcs),
                    key if key.starts_with("DTSTART") => return Err(PlannerError::InvalidIcs),
                    _ => {}
                }
            }
        }
        if current.is_some() {
            return Err(PlannerError::InvalidIcs);
        }
        let count = pending.len();
        for mut a in pending {
            a.id = self.next_id;
            self.next_id += 1;
            self.appointments.push(a);
        }
        self.message = format!("Imported {count} appointment(s)");
        Ok(count)
    }

    pub fn save_to(&mut self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut body = format!("version\t{SCHEMA_VERSION}\n");
        for item in &self.appointments {
            body.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\n",
                item.id,
                item.date,
                escape(&item.title),
                escape(&item.notes),
                item.time
            ));
        }
        let temporary = path.with_extension("tsv.tmp");
        fs::write(&temporary, body)?;
        fs::rename(&temporary, path)?;
        self.saved = self.appointments.clone();
        self.message = format!("Saved {} appointment(s)", self.appointments.len());
        Ok(())
    }

    pub fn load_from(&mut self, path: &Path) -> io::Result<bool> {
        let body = match fs::read_to_string(path) {
            Ok(body) => body,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(error),
        };
        let mut lines = body.lines();
        let version = lines.next();
        if !matches!(version, Some("version\t1" | "version\t2")) {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "unsupported planner version",
            ));
        }
        let mut appointments = Vec::new();
        for line in lines {
            let fields: Vec<_> = line.split('\t').collect();
            if fields.len() != if version == Some("version\t1") { 4 } else { 5 } {
                return Err(io::Error::new(
                    ErrorKind::InvalidData,
                    "invalid appointment row",
                ));
            }
            let id = fields[0]
                .parse()
                .map_err(|_| io::Error::new(ErrorKind::InvalidData, "invalid appointment id"))?;
            validate_date(fields[1])
                .map_err(|_| io::Error::new(ErrorKind::InvalidData, "invalid appointment date"))?;
            appointments.push(Appointment {
                id,
                date: fields[1].to_owned(),
                title: unescape(fields[2]),
                notes: unescape(fields[3]),
                time: fields.get(4).unwrap_or(&"").to_string(),
            });
        }
        for a in &appointments {
            validate_time(&a.time)
                .map_err(|e| io::Error::new(ErrorKind::InvalidData, e.to_string()))?;
        }
        self.next_id = appointments.iter().map(|item| item.id).max().unwrap_or(0) + 1;
        self.saved = appointments.clone();
        self.appointments = appointments;
        self.selected_id = None;
        self.message = format!("Loaded {} appointment(s)", self.appointments.len());
        Ok(true)
    }
}

fn validate_time(value: &str) -> Result<(), PlannerError> {
    if value.is_empty() {
        return Ok(());
    }
    let b = value.as_bytes();
    if b.len() == 5
        && b[2] == b':'
        && [0, 1, 3, 4].iter().all(|i| b[*i].is_ascii_digit())
        && value[..2].parse::<u8>().unwrap() < 24
        && value[3..].parse::<u8>().unwrap() < 60
    {
        Ok(())
    } else {
        Err(PlannerError::InvalidTime)
    }
}
fn ics_escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\r', "")
        .replace('\n', "\\n")
        .replace(',', "\\,")
        .replace(';', "\\;")
}
fn ics_unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(c) = chars.next() {
                out.push(if c == 'n' || c == 'N' { '\n' } else { c });
            }
        } else {
            out.push(c);
        }
    }
    out
}
fn validate_date(value: &str) -> Result<(), PlannerError> {
    let bytes = value.as_bytes();
    if bytes.len() == 10
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && bytes
            .iter()
            .enumerate()
            .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit())
    {
        let year = value[..4].parse::<u32>().unwrap();
        let month = value[5..7].parse::<usize>().unwrap();
        let day = value[8..].parse::<u32>().unwrap();
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let days = [
            0,
            31,
            if leap { 29 } else { 28 },
            31,
            30,
            31,
            30,
            31,
            31,
            30,
            31,
            30,
            31,
        ];
        if year > 0 && (1..=12).contains(&month) && day > 0 && day <= days[month] {
            Ok(())
        } else {
            Err(PlannerError::InvalidDate)
        }
    } else {
        Err(PlannerError::InvalidDate)
    }
}
fn escape(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\t', "\\t")
        .replace('\n', "\\n")
}
fn unescape(value: &str) -> String {
    let mut chars = value.chars();
    let mut output = String::new();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => output.push('\n'),
                Some('t') => output.push('\t'),
                Some('\\') => output.push('\\'),
                Some(c) => {
                    output.push('\\');
                    output.push(c);
                }
                None => output.push('\\'),
            }
        } else {
            output.push(c);
        }
    }
    output
}

#[cfg(test)]
mod test_temp {
    use std::fs;
    use std::io::ErrorKind;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

    pub(super) fn sanitize_module(module: &str) -> String {
        module
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect()
    }

    pub(super) struct IsolatedTempDir(PathBuf);

    impl IsolatedTempDir {
        pub(super) fn new(tag: &str, module: &str) -> Self {
            let sanitized_module = sanitize_module(module);
            let base = std::env::temp_dir();
            let _ = fs::create_dir_all(&base);
            let pid = std::process::id();
            loop {
                let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
                let nanos = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos())
                    .unwrap_or(0);
                let path = base.join(format!(
                    "native_gui_planner_{tag}_{sanitized_module}_{pid}_{seq}_{nanos}"
                ));
                match fs::create_dir(&path) {
                    Ok(()) => return Self(path),
                    Err(err) if err.kind() == ErrorKind::AlreadyExists => continue,
                    Err(err) => panic!("create isolated temp dir {}: {err}", path.display()),
                }
            }
        }

        pub(super) fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for IsolatedTempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;
    #[test]
    fn date_filter_and_duplicate_titles_keep_distinct_ids() {
        let mut planner = CalendarPlanner::default();
        let first = planner.add("Standup", "team").unwrap();
        let second = planner.add("Standup", "customer").unwrap();
        assert_ne!(first, second);
        assert_eq!(planner.select_visible(1), Ok(second));
        planner.remove_selected().unwrap();
        assert_eq!(planner.visible().len(), 1);
        planner.set_selected_date("2026-09-16").unwrap();
        assert!(planner.visible().is_empty());
    }
    #[test]
    fn invalid_edits_do_not_create_or_replace_appointments() {
        let mut planner = CalendarPlanner::default();
        let id = planner.add("Review", "notes").unwrap();
        assert_eq!(planner.add(" ", "").unwrap_err(), PlannerError::EmptyTitle);
        assert_eq!(
            planner.edit(id, "", "changed").unwrap_err(),
            PlannerError::EmptyTitle
        );
        assert_eq!(planner.appointments()[0].notes, "notes");
        assert!(planner.set_selected_date("tomorrow").is_err());
    }

    /// PERSIST-002 (B-516): the temp + rename commit must leave the previous
    /// file untouched when the write fails, and leave no temp litter on a
    /// successful save.
    #[test]
    fn save_is_atomic_and_a_failed_save_keeps_the_previous_file() {
        let dir = test_temp::IsolatedTempDir::new("atomic", module_path!());
        let path = dir.path().join("calendar.tsv");

        let mut planner = CalendarPlanner::default();
        planner.add("Standup", "team").unwrap();
        planner.save_to(&path).unwrap();
        let saved = std::fs::read_to_string(&path).unwrap();
        assert!(saved.contains("Standup"));

        // Block the atomic temp slot with a directory: the save fails and
        // the previous file is untouched.
        let temporary = path.with_extension("tsv.tmp");
        std::fs::create_dir(&temporary).unwrap();
        planner.add("Review", "notes").unwrap();
        assert!(planner.save_to(&path).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), saved);
        std::fs::remove_dir(&temporary).unwrap();

        planner.save_to(&path).unwrap();
        let updated = std::fs::read_to_string(&path).unwrap();
        assert!(updated.contains("Review"));
        assert!(
            !temporary.exists(),
            "no temp file survives a successful save"
        );
    }

    /// B-1726 regression: consecutive/concurrent callers and twin `#[path]`
    /// module mounts must get distinct temp directories and clean them up on drop.
    #[test]
    fn isolated_temp_dir_isolates_concurrent_and_twin_module_dirs_b1726() {
        let module_tag = test_temp::sanitize_module(module_path!());
        let paths: Vec<PathBuf> = {
            let handles: Vec<_> = (0..4)
                .map(|_| {
                    std::thread::spawn(|| {
                        (0..4)
                            .map(|_| {
                                let dir = test_temp::IsolatedTempDir::new("b1726", module_path!());
                                assert!(dir.path().is_dir(), "temp dir must exist on disk");
                                dir
                            })
                            .collect::<Vec<_>>()
                    })
                })
                .collect();

            let mut guards = Vec::new();
            let mut seen = HashSet::new();
            for handle in handles {
                for dir in handle.join().expect("thread join") {
                    let name = dir
                        .path()
                        .file_name()
                        .and_then(|n| n.to_str())
                        .expect("utf-8 temp dir name");
                    assert!(
                        name.contains(&module_tag),
                        "temp dir name {name} must carry module tag {module_tag}"
                    );
                    assert!(
                        seen.insert(dir.path().to_path_buf()),
                        "duplicate temp dir allocated: {}",
                        dir.path().display()
                    );
                    guards.push(dir);
                }
            }

            let twin_a = test_temp::IsolatedTempDir::new(
                "b1726",
                "gui_calendar_planner::calendar_planner_core::tests",
            );
            let twin_b = test_temp::IsolatedTempDir::new(
                "b1726",
                "gui_calendar_planner::showcase_forms::calendar_planner_core::tests",
            );
            assert_ne!(twin_a.path(), twin_b.path());
            assert!(seen.insert(twin_a.path().to_path_buf()));
            assert!(seen.insert(twin_b.path().to_path_buf()));
            guards.push(twin_a);
            guards.push(twin_b);
            seen.into_iter().collect()
        };

        for path in paths {
            assert!(
                !path.exists(),
                "RAII drop must remove isolated temp dir {}",
                path.display()
            );
        }
    }
}

#[cfg(test)]
mod polish_tests {
    use super::*;
    #[test]
    fn timed_ics_roundtrip_and_recurrence_refusal() {
        let mut source = CalendarPlanner::default();
        source
            .upsert_timed("Review, specs; rust", "line one\nline two \\n", "14:30")
            .unwrap();
        let mut target = CalendarPlanner::default();
        assert_eq!(target.import_ics(&source.export_ics()).unwrap(), 1);
        assert_eq!(target.appointments()[0].time, "14:30");
        assert_eq!(
            target.appointments()[0].notes,
            source.appointments()[0].notes
        );
        let count = target.appointments().len();
        assert!(target
            .import_ics(
                &source
                    .export_ics()
                    .replace("END:VEVENT", "RRULE:FREQ=DAILY\r\nEND:VEVENT")
            )
            .is_err());
        assert_eq!(target.appointments().len(), count);
        assert!(source.upsert_timed("bad", "", "25:10").is_err());
        assert_eq!(source.appointments()[0].time, "14:30");
        assert!(source.set_selected_date("2026-02-30").is_err());
    }
    #[test]
    fn migrate_v1_to_all_day_without_losing_escapes() {
        let root = super::test_temp::IsolatedTempDir::new("migration", module_path!());
        let path = root.path().join("appointments.tsv");
        fs::write(
            &path,
            "version\t1\n42\t2026-09-15\tReview\tfirst\\nsecond\\\\n\n",
        )
        .unwrap();
        let mut planner = CalendarPlanner::default();
        planner.load_from(&path).unwrap();
        assert_eq!(planner.appointments()[0].id, 42);
        assert_eq!(planner.appointments()[0].notes, "first\nsecond\\n");
        assert!(planner.appointments()[0].time.is_empty());
        planner.save_to(&path).unwrap();
        let saved = planner.appointments().to_vec();
        planner.load_from(&path).unwrap();
        assert_eq!(planner.appointments(), saved);
    }
}

#[cfg(test)]
mod ics_validation_tests {
    use super::*;
    #[test]
    fn folded_unicode_roundtrip_and_invalid_datetime_are_atomic() {
        let mut planner = CalendarPlanner::default();
        planner
            .upsert_timed(&"é".repeat(100), "first\nsecond", "23:59")
            .unwrap();
        let body = planner.export_ics();
        assert!(body.contains("\r\n "));
        let mut target = CalendarPlanner::default();
        target.import_ics(&body).unwrap();
        assert_eq!(
            target.appointments()[0].title,
            planner.appointments()[0].title
        );
        for bad in [
            body.replace("T235900", "1235900"),
            body.replace("DTSTART:", "DTSTART;TZID=UTC:"),
            body.replace("END:VCALENDAR", ""),
            body.replace("END:VEVENT", "DTSTART:20260915T235900\r\nEND:VEVENT"),
        ] {
            let before = target.appointments().to_vec();
            assert!(target.import_ics(&bad).is_err());
            assert_eq!(target.appointments(), before);
        }
    }
}
