//! Shared application core for the TODO/kanban board example.
//!
//! `gui_todo_board` runs this module on a native backend (GTK4 or Win32);
//! `mock_todo_board` runs the exact same module headlessly on `MockBackend`.
//!
//! The module is generic over `B: Backend` and contains no platform-specific
//! code: layout, state transitions, and rendering are identical on every
//! backend. Anything platform-specific (message handling, CSS, painting)
//! belongs in the library backends — see `AGENTS.md`.

use std::path::Path;

use native_gui_rs::declarative::{DeclarativeUi, Node};
use native_gui_rs::{
    Backend, Color, GuiError, GuiResult, MenuItemId, Ui, UiEvent, WidgetId, WidgetKind,
};
use taffy::style::FlexDirection;

/// Workflow columns, left to right.
///
/// Adding a column is a two-line change: add the variant here and in
/// [`Column::ALL`]. Everything else (widgets, rendering, moves) is driven
/// by these two lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    ToDo,
    InProgress,
    Done,
}

impl Column {
    pub const ALL: [Column; 3] = [Column::ToDo, Column::InProgress, Column::Done];

    pub fn index(self) -> usize {
        match self {
            Column::ToDo => 0,
            Column::InProgress => 1,
            Column::Done => 2,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Column::ToDo => "To Do",
            Column::InProgress => "In Progress",
            Column::Done => "Done",
        }
    }

    /// Soft accent tint for the column background.
    pub fn accent(self) -> Color {
        match self {
            Column::ToDo => Color::rgb(232, 240, 252),     // soft blue
            Column::InProgress => Color::rgb(252, 243, 224), // soft amber
            Column::Done => Color::rgb(230, 245, 233),     // soft green
        }
    }

    pub fn next(self) -> Option<Column> {
        match self {
            Column::ToDo => Some(Column::InProgress),
            Column::InProgress => Some(Column::Done),
            Column::Done => None,
        }
    }

    pub fn prev(self) -> Option<Column> {
        match self {
            Column::ToDo => None,
            Column::InProgress => Some(Column::ToDo),
            Column::Done => Some(Column::InProgress),
        }
    }
}

/// A single board task.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Task {
    pub id: u64,
    pub title: String,
}

/// The whole application state. Serializes straight to `kanban_tasks.json`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AppState {
    pub todo: Vec<Task>,
    pub in_progress: Vec<Task>,
    pub done: Vec<Task>,
    #[serde(skip)]
    pub next_id: u64,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            todo: Vec::new(),
            in_progress: Vec::new(),
            done: Vec::new(),
            next_id: 1,
        }
    }
}

impl AppState {
    pub fn column(&self, col: Column) -> &[Task] {
        match col {
            Column::ToDo => &self.todo,
            Column::InProgress => &self.in_progress,
            Column::Done => &self.done,
        }
    }

    fn column_mut(&mut self, col: Column) -> &mut Vec<Task> {
        match col {
            Column::ToDo => &mut self.todo,
            Column::InProgress => &mut self.in_progress,
            Column::Done => &mut self.done,
        }
    }

    /// Returns `title`, deduplicated against all existing task titles by
    /// appending ` (2)`, ` (3)`, … so title-based selection stays unambiguous.
    pub fn unique_title(&self, title: &str) -> String {
        let taken = |candidate: &str| {
            self.todo
                .iter()
                .chain(self.in_progress.iter())
                .chain(self.done.iter())
                .any(|task| task.title == candidate)
        };
        if !taken(title) {
            return title.to_owned();
        }
        for n in 2.. {
            let candidate = format!("{title} ({n})");
            if !taken(&candidate) {
                return candidate;
            }
        }
        unreachable!("candidate titles always terminate");
    }

    /// `(done, total)` — used for the progress bar and status line.
    pub fn progress(&self) -> (usize, usize) {
        let total = self.todo.len() + self.in_progress.len() + self.done.len();
        (self.done.len(), total)
    }

    fn max_id(&self) -> u64 {
        self.todo
            .iter()
            .chain(self.in_progress.iter())
            .chain(self.done.iter())
            .map(|task| task.id)
            .max()
            .unwrap_or(0)
    }
}

/// Widget ids owned by one column.
pub struct ColumnWidgets {
    pub header: WidgetId,
    pub list: WidgetId,
    pub move_left: WidgetId,
    pub move_right: WidgetId,
    pub delete: WidgetId,
}

impl ColumnWidgets {
    fn empty() -> Self {
        Self {
            header: WidgetId(0),
            list: WidgetId(0),
            move_left: WidgetId(0),
            move_right: WidgetId(0),
            delete: WidgetId(0),
        }
    }
}

/// Every widget id the board owns.
///
/// Built once in [`TodoBoard::build`] and never created or destroyed
/// afterwards — the shared API updates widgets in place (there is no
/// `remove`/`hide` yet, see backlog), which keeps backends simple.
pub struct Widgets {
    pub window: WidgetId,
    pub input: WidgetId,
    pub add_button: WidgetId,
    pub clear_done_button: WidgetId,
    pub progress: WidgetId,
    pub progress_label: WidgetId,
    pub status: WidgetId,
    pub todo: ColumnWidgets,
    pub in_progress: ColumnWidgets,
    pub done: ColumnWidgets,
    pub menu_new_task: MenuItemId,
    pub menu_clear_done: MenuItemId,
    pub menu_quit: MenuItemId,
}

impl Widgets {
    pub fn column(&self, col: Column) -> &ColumnWidgets {
        match col {
            Column::ToDo => &self.todo,
            Column::InProgress => &self.in_progress,
            Column::Done => &self.done,
        }
    }
}

/// User intent. Produced by [`TodoBoard::handle_event`], applied by
/// [`TodoBoard::apply`]. Keeping actions separate from widgets makes the
/// state machine directly testable on the mock backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    AddTask(String),
    MoveTask { from: Column, index: usize, to: Column },
    DeleteTask { from: Column, index: usize },
    ClearDone,
    Quit,
}

pub struct TodoBoard {
    pub state: AppState,
    pub widgets: Widgets,
    /// Selection per column, by task title, mirrored from native events.
    pub selection: [Option<String>; 3],
    /// Live draft text from the add-task input.
    pub draft: Option<String>,
}

/// One column of the board as a declarative node.
fn column_node<'a>(col: Column, widgets: &'a mut ColumnWidgets) -> Node<'a> {
    let mut node = Node::new(WidgetKind::Container)
        .flex_direction(FlexDirection::Column)
        .flex_grow(1.0)
        .padding(8.0)
        .gap(6.0, 6.0)
        .bg_color(col.accent());

    node.children.push(
        Node::new(WidgetKind::Label)
            .text(col.title())
            .bind_id(&mut widgets.header),
    );

    let mut action_row = Node::new(WidgetKind::Container)
        .flex_direction(FlexDirection::Row)
        .gap(4.0, 4.0);
    action_row.children.push(
        Node::new(WidgetKind::Button)
            .text("←")
            .bind_id(&mut widgets.move_left),
    );
    action_row.children.push(
        Node::new(WidgetKind::Button)
            .text("→")
            .bind_id(&mut widgets.move_right),
    );
    action_row.children.push(
        Node::new(WidgetKind::Button)
            .text("✕")
            .bind_id(&mut widgets.delete),
    );
    node.children.push(action_row);

    node.children.push(
        Node::new(WidgetKind::DataList)
            .flex_grow(1.0)
            .bg_color(Color::rgb(255, 255, 255))
            .bind_id(&mut widgets.list),
    );

    node
}

impl TodoBoard {
    /// Builds the full widget skeleton and native menu on `ui`.
    pub fn build<B: Backend>(ui: &mut Ui<B>) -> GuiResult<Self> {
        let mut widgets = Widgets {
            window: WidgetId(0),
            input: WidgetId(0),
            add_button: WidgetId(0),
            clear_done_button: WidgetId(0),
            progress: WidgetId(0),
            progress_label: WidgetId(0),
            status: WidgetId(0),
            todo: ColumnWidgets::empty(),
            in_progress: ColumnWidgets::empty(),
            done: ColumnWidgets::empty(),
            menu_new_task: MenuItemId(0),
            menu_clear_done: MenuItemId(0),
            menu_quit: MenuItemId(0),
        };

        // Column nodes borrow locals first so the three mutable field
        // borrows stay statically disjoint.
        let mut todo_widgets = ColumnWidgets::empty();
        let mut in_progress_widgets = ColumnWidgets::empty();
        let mut done_widgets = ColumnWidgets::empty();

        let mut window_node = Node::new(WidgetKind::Window)
            .text("Task Board — native-gui-rs")
            .bind_id(&mut widgets.window);

        let mut root = Node::new(WidgetKind::Container)
            .flex_direction(FlexDirection::Column)
            .padding(12.0)
            .gap(10.0, 10.0);

        // Header: title, progress bar, percentage.
        let mut header = Node::new(WidgetKind::Container)
            .flex_direction(FlexDirection::Row)
            .gap(10.0, 10.0);
        header.children.push(
            Node::new(WidgetKind::Label)
                .text("Task Board")
                .flex_grow(1.0),
        );
        header.children.push(
            Node::new(WidgetKind::ProgressBar)
                .flex_grow(2.0)
                .bind_id(&mut widgets.progress),
        );
        header.children.push(
            Node::new(WidgetKind::Label)
                .text("0%")
                .bind_id(&mut widgets.progress_label),
        );
        root.children.push(header);

        // Add-task row.
        let mut add_row = Node::new(WidgetKind::Container)
            .flex_direction(FlexDirection::Row)
            .gap(8.0, 8.0);
        add_row.children.push(
            Node::new(WidgetKind::TextInput)
                .flex_grow(1.0)
                .bind_id(&mut widgets.input),
        );
        add_row.children.push(
            Node::new(WidgetKind::Button)
                .text("Add Task")
                .bind_id(&mut widgets.add_button),
        );
        add_row.children.push(
            Node::new(WidgetKind::Button)
                .text("Clear Done")
                .bind_id(&mut widgets.clear_done_button),
        );
        root.children.push(add_row);

        // Board row: the three columns.
        let mut board_row = Node::new(WidgetKind::Container)
            .flex_direction(FlexDirection::Row)
            .gap(10.0, 10.0)
            .flex_grow(1.0);
        board_row
            .children
            .push(column_node(Column::ToDo, &mut todo_widgets));
        board_row
            .children
            .push(column_node(Column::InProgress, &mut in_progress_widgets));
        board_row
            .children
            .push(column_node(Column::Done, &mut done_widgets));
        root.children.push(board_row);

        // Status bar.
        root.children.push(
            Node::new(WidgetKind::Label)
                .text("0 tasks")
                .bind_id(&mut widgets.status),
        );

        window_node.children.push(root);
        ui.render(&mut window_node)?;

        widgets.todo = todo_widgets;
        widgets.in_progress = in_progress_widgets;
        widgets.done = done_widgets;

        // Native menu (GTK PopoverMenuBar / Win32 menu bar).
        let menu = ui.create_menu()?;
        let file = ui.add_submenu(menu, "File")?;
        widgets.menu_new_task = ui.add_menu_item_with_shortcut(file, "New Task", Some("Ctrl+N"))?;
        widgets.menu_clear_done = ui.add_menu_item(file, "Clear Done")?;
        widgets.menu_quit = ui.add_menu_item_with_shortcut(file, "Quit", Some("Ctrl+Q"))?;
        ui.attach_menu_to_window(widgets.window, menu)?;

        Ok(Self {
            state: AppState::default(),
            widgets,
            selection: [None, None, None],
            draft: None,
        })
    }

    /// Maps one native event to a list of actions. Pure state-machine code:
    /// no widget updates happen here, so it runs identically on every
    /// backend and in tests.
    pub fn handle_event(&mut self, event: UiEvent) -> Vec<Action> {
        let mut actions = Vec::new();
        match event {
            UiEvent::Clicked { widget_id } => {
                if widget_id == self.widgets.add_button {
                    if let Some(draft) = self.draft.take() {
                        let title = draft.trim().to_owned();
                        if !title.is_empty() {
                            actions.push(Action::AddTask(title));
                        }
                    }
                } else if widget_id == self.widgets.clear_done_button {
                    actions.push(Action::ClearDone);
                } else {
                    for col in Column::ALL {
                        let column_widgets = self.widgets.column(col);
                        if widget_id == column_widgets.move_left {
                            if let (Some(index), Some(target)) =
                                (self.selected_index(col), col.prev())
                            {
                                actions.push(Action::MoveTask {
                                    from: col,
                                    index,
                                    to: target,
                                });
                            }
                        } else if widget_id == column_widgets.move_right {
                            if let (Some(index), Some(target)) =
                                (self.selected_index(col), col.next())
                            {
                                actions.push(Action::MoveTask {
                                    from: col,
                                    index,
                                    to: target,
                                });
                            }
                        } else if widget_id == column_widgets.delete {
                            if let Some(index) = self.selected_index(col) {
                                actions.push(Action::DeleteTask { from: col, index });
                            }
                        }
                    }
                }
            }
            UiEvent::TextChanged { widget_id, text } if widget_id == self.widgets.input => {
                self.draft = Some(text);
            }
            UiEvent::SelectionChanged { widget_id, selected, index: _ } => {
                let column_index = Column::ALL
                    .into_iter()
                    .find(|col| widget_id == self.widgets.column(*col).list)
                    .map(|col| col.index());
                if let Some(index) = column_index {
                    self.selection[index] = selected;
                }
            }
            UiEvent::MenuItemSelected { item_id, .. } => {
                if item_id == self.widgets.menu_new_task {
                    if let Some(draft) = self.draft.take() {
                        let title = draft.trim().to_owned();
                        if !title.is_empty() {
                            actions.push(Action::AddTask(title));
                        }
                    }
                } else if item_id == self.widgets.menu_clear_done {
                    actions.push(Action::ClearDone);
                } else if item_id == self.widgets.menu_quit {
                    actions.push(Action::Quit);
                }
            }
            UiEvent::WindowClosed { .. } => actions.push(Action::Quit),
            _ => {}
        }
        actions
    }

    /// Applies actions to the state. Returns `(mutations, quit)`.
    pub fn apply(&mut self, actions: &[Action]) -> (usize, bool) {
        let mut mutations = 0;
        let mut quit = false;
        for action in actions {
            match action {
                Action::AddTask(title) => {
                    let title = self.state.unique_title(title);
                    let id = self.state.next_id;
                    self.state.next_id += 1;
                    self.state.todo.push(Task { id, title });
                    self.draft = None;
                    mutations += 1;
                }
                Action::MoveTask { from, index, to } => {
                    let from_tasks = self.state.column_mut(*from);
                    if *index < from_tasks.len() {
                        let task = from_tasks.remove(*index);
                        self.state.column_mut(*to).push(task);
                        self.selection[from.index()] = None;
                        self.selection[to.index()] = None;
                        mutations += 1;
                    }
                }
                Action::DeleteTask { from, index } => {
                    let tasks = self.state.column_mut(*from);
                    if *index < tasks.len() {
                        tasks.remove(*index);
                        self.selection[from.index()] = None;
                        mutations += 1;
                    }
                }
                Action::ClearDone => {
                    mutations += self.state.done.len();
                    self.state.done.clear();
                    self.selection[Column::Done.index()] = None;
                }
                Action::Quit => quit = true,
            }
        }
        (mutations, quit)
    }

    /// Syncs every widget with the current state. Called after each
    /// dispatch batch; cheap no-op when nothing changed.
    pub fn render<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        for col in Column::ALL {
            let column_widgets = self.widgets.column(col);
            let tasks = self.state.column(col);
            ui.set_text(
                column_widgets.header,
                &format!("{} · {}", col.title(), tasks.len()),
            )?;
            let titles: Vec<String> = tasks.iter().map(|task| task.title.clone()).collect();
            ui.set_data_list_items(column_widgets.list, &titles)?;
            if let Some(selected) = self.selection[col.index()].as_ref() {
                if let Some(index) = tasks.iter().position(|task| &task.title == selected) {
                    let _ = ui.set_selected_index(column_widgets.list, index);
                }
            }
        }

        let (done, total) = self.state.progress();
        let percent = if total == 0 { 0 } else { (done * 100) / total };
        ui.set_value(self.widgets.progress, percent as i32)?;
        ui.set_text(self.widgets.progress_label, &format!("{percent}%"))?;
        ui.set_text(
            self.widgets.status,
            &format!(
                "{total} tasks · {} in progress · {done} done",
                self.state.in_progress.len()
            ),
        )?;
        ui.set_text(self.widgets.input, self.draft.as_deref().unwrap_or(""))?;
        Ok(())
    }

    fn selected_index(&self, col: Column) -> Option<usize> {
        let selected = self.selection[col.index()].as_ref()?;
        self.state
            .column(col)
            .iter()
            .position(|task| &task.title == selected)
    }

    /// Saves state as pretty JSON.
    pub fn save_to(&self, path: &Path) -> GuiResult<()> {
        let json = serde_json::to_string_pretty(&self.state)
            .map_err(|err| GuiError::Backend(err.to_string()))?;
        std::fs::write(path, json).map_err(|err| GuiError::Backend(err.to_string()))
    }

    /// Loads state from a previous session; silently keeps defaults when the
    /// file is missing or corrupt, then re-derives the id counter.
    pub fn load_from(&mut self, path: &Path) {
        if let Ok(json) = std::fs::read_to_string(path) {
            if let Ok(state) = serde_json::from_str::<AppState>(&json) {
                self.state = state;
            }
        }
        self.state.next_id = self.state.max_id().saturating_add(1);
    }
}
