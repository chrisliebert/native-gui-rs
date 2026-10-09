//! Shared state and projection for the interactive DataGrid example.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SortColumn {
    Id,
    Title,
    Owner,
    Status,
    Priority,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Task {
    pub id: u32,
    pub title: String,
    pub owner: String,
    pub status: String,
    pub priority: String,
}

#[derive(Debug, Clone)]
pub struct TaskTable {
    tasks: Vec<Task>,
    filter: String,
    sort_column: SortColumn,
    ascending: bool,
    selected_id: Option<u32>,
    message: String,
}

impl TaskTable {
    pub fn sample() -> Self {
        Self {
            tasks: vec![
                Task {
                    id: 101,
                    title: "Ship native menus".to_owned(),
                    owner: "Mina".to_owned(),
                    status: "In progress".to_owned(),
                    priority: "High".to_owned(),
                },
                Task {
                    id: 102,
                    title: "Polish keyboard flow".to_owned(),
                    owner: "Jon".to_owned(),
                    status: "Ready".to_owned(),
                    priority: "Medium".to_owned(),
                },
                Task {
                    id: 103,
                    title: "Add screenshot gallery".to_owned(),
                    owner: "Priya".to_owned(),
                    status: "Review".to_owned(),
                    priority: "Low".to_owned(),
                },
                Task {
                    id: 104,
                    title: "Test clipboard parity".to_owned(),
                    owner: "Mina".to_owned(),
                    status: "Done".to_owned(),
                    priority: "High".to_owned(),
                },
                Task {
                    id: 105,
                    title: "Document Canvas events".to_owned(),
                    owner: "Alex".to_owned(),
                    status: "Ready".to_owned(),
                    priority: "Medium".to_owned(),
                },
            ],
            filter: String::new(),
            sort_column: SortColumn::Id,
            ascending: true,
            selected_id: None,
            message: "Select a row or double-click to advance its status".to_owned(),
        }
    }

    pub fn set_filter(&mut self, filter: &str) {
        self.filter = filter.trim().to_lowercase();
        self.message = if self.filter.is_empty() {
            "Showing all tasks".to_owned()
        } else {
            format!("Filter: {}", self.filter)
        };
    }

    pub fn toggle_sort(&mut self, column: SortColumn) {
        if self.sort_column == column {
            self.ascending = !self.ascending;
        } else {
            self.sort_column = column;
            self.ascending = true;
        }
        self.message = format!(
            "Sorted by {} {}",
            self.sort_label(),
            if self.ascending { "up" } else { "down" }
        );
    }

    pub fn select(&mut self, row_index: usize) {
        let visible_tasks = self.visible_tasks();
        let Some(task) = visible_tasks.get(row_index) else {
            self.selected_id = None;
            return;
        };
        self.selected_id = Some(task.id);
        self.message = format!("Selected #{}: {}", task.id, task.title);
    }

    pub fn activate(&mut self, row_index: usize) {
        let Some(task_id) = self.visible_tasks().get(row_index).map(|task| task.id) else {
            return;
        };
        self.selected_id = Some(task_id);
        if let Some(task) = self.tasks.iter_mut().find(|task| task.id == task_id) {
            task.status = match task.status.as_str() {
                "Ready" => "In progress".to_owned(),
                "In progress" => "Review".to_owned(),
                "Review" => "Done".to_owned(),
                _ => "Ready".to_owned(),
            };
            self.message = format!("Advanced #{} to {}", task.id, task.status);
        }
    }

    pub fn rows(&self) -> Vec<Vec<String>> {
        let mut rows = vec![vec![
            "ID".to_owned(),
            "Task".to_owned(),
            "Owner".to_owned(),
            "Status".to_owned(),
            "Priority".to_owned(),
        ]];
        rows.extend(self.visible_tasks().into_iter().map(|task| {
            vec![
                task.id.to_string(),
                task.title.clone(),
                task.owner.clone(),
                task.status.clone(),
                task.priority.clone(),
            ]
        }));
        rows
    }

    pub fn message(&self) -> &str {
        &self.message
    }

    #[allow(dead_code)]
    pub fn selected_id(&self) -> Option<u32> {
        self.selected_id
    }

    #[allow(dead_code)]
    pub fn visible_count(&self) -> usize {
        self.visible_tasks().len()
    }

    fn visible_tasks(&self) -> Vec<Task> {
        let mut tasks: Vec<Task> = self
            .tasks
            .iter()
            .filter(|task| {
                self.filter.is_empty()
                    || task.title.to_lowercase().contains(&self.filter)
                    || task.owner.to_lowercase().contains(&self.filter)
                    || task.status.to_lowercase().contains(&self.filter)
                    || task.priority.to_lowercase().contains(&self.filter)
            })
            .cloned()
            .collect();
        tasks.sort_by(|left, right| {
            let ordering = match self.sort_column {
                SortColumn::Id => left.id.cmp(&right.id),
                SortColumn::Title => left.title.cmp(&right.title),
                SortColumn::Owner => left.owner.cmp(&right.owner),
                SortColumn::Status => left.status.cmp(&right.status),
                SortColumn::Priority => left.priority.cmp(&right.priority),
            };
            if self.ascending {
                ordering
            } else {
                ordering.reverse()
            }
        });
        tasks
    }

    fn sort_label(&self) -> &'static str {
        match self.sort_column {
            SortColumn::Id => "ID",
            SortColumn::Title => "task",
            SortColumn::Owner => "owner",
            SortColumn::Status => "status",
            SortColumn::Priority => "priority",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_and_sorts_visible_rows() {
        let mut table = TaskTable::sample();
        table.set_filter("mina");
        assert_eq!(table.visible_count(), 2);
        table.toggle_sort(SortColumn::Title);
        assert_eq!(table.rows()[1][1], "Ship native menus");
    }

    #[test]
    fn activation_advances_status_and_preserves_identity() {
        let mut table = TaskTable::sample();
        table.select(0);
        assert_eq!(table.selected_id(), Some(101));
        table.activate(0);
        assert!(table.message().contains("In progress") || table.message().contains("Review"));
        assert_eq!(table.selected_id(), Some(101));
    }
}
