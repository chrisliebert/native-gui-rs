//! Backend-agnostic calendar planner model used by the native and Mock examples.
#![allow(dead_code)]

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

pub const SCHEMA_VERSION: u32 = 1;
pub const APP_DIR: &str = "native-gui/calendar-planner";
pub const FILE_NAME: &str = "appointments.tsv";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Appointment {
    pub id: u64,
    pub date: String,
    pub title: String,
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlannerError {
    InvalidDate,
    EmptyTitle,
    UnknownAppointment(u64),
}

impl std::fmt::Display for PlannerError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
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
            .map(|item| item.title.clone())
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

    pub fn save_to(&mut self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut body = format!("version\t{SCHEMA_VERSION}\n");
        for item in &self.appointments {
            body.push_str(&format!(
                "{}\t{}\t{}\t{}\n",
                item.id,
                item.date,
                escape(&item.title),
                escape(&item.notes)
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
        if lines.next() != Some("version\t1") {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "unsupported planner version",
            ));
        }
        let mut appointments = Vec::new();
        for line in lines {
            let fields: Vec<_> = line.splitn(4, '\t').collect();
            if fields.len() != 4 {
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
            });
        }
        self.next_id = appointments.iter().map(|item| item.id).max().unwrap_or(0) + 1;
        self.saved = appointments.clone();
        self.appointments = appointments;
        self.selected_id = None;
        self.message = format!("Loaded {} appointment(s)", self.appointments.len());
        Ok(true)
    }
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
        Ok(())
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
    value
        .replace("\\n", "\n")
        .replace("\\t", "\t")
        .replace("\\\\", "\\")
}

#[cfg(test)]
mod tests {
    use super::*;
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
        let dir = std::env::temp_dir().join(format!("native_gui_planner_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("calendar.tsv");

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
        let _ = std::fs::remove_dir_all(&dir);
    }
}
