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

use native_gui::declarative::{DeclarativeUi, Node};
use native_gui::layout::FlexDirection;
use native_gui::{
    Backend, Bindings, Color, GuiError, GuiResult, IconRole, MenuItemId, Routes, Theme, ThemeMode,
    ThemeOverride, Ui, UiEvent, WidgetId, WidgetKind,
};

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

    /// Soft accent tint for the column background, resolved for the active
    /// theme mode (DX-010: the dark palette keeps each column's hue but
    /// drops the luminance so the tint reads as a surface, not a highlight).
    pub fn accent(self, mode: ThemeMode) -> Color {
        match (self, mode) {
            (Column::ToDo, ThemeMode::Light) => Color::rgb(232, 240, 252), // soft blue
            (Column::InProgress, ThemeMode::Light) => Color::rgb(252, 243, 224), // soft amber
            (Column::Done, ThemeMode::Light) => Color::rgb(230, 245, 233), // soft green
            (Column::ToDo, ThemeMode::Dark) => Color::rgb(0x2A, 0x33, 0x43), // deep blue
            (Column::InProgress, ThemeMode::Dark) => Color::rgb(0x40, 0x38, 0x25), // deep amber
            (Column::Done, ThemeMode::Dark) => Color::rgb(0x28, 0x3A, 0x2E), // deep green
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

/// Format version of [`AppState`]. Bump when the shape changes; old files
/// are rejected instead of half-loaded.
pub const CURRENT_VERSION: u32 = 1;

/// A single board task.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Task {
    pub id: u64,
    pub title: String,
}

/// The whole application state. Serializes straight to `kanban_tasks.json`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AppState {
    pub version: u32,
    pub todo: Vec<Task>,
    pub in_progress: Vec<Task>,
    pub done: Vec<Task>,
    #[serde(skip)]
    pub next_id: u64,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            version: CURRENT_VERSION,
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

    /// Id of the task at `index` in `col`, when that position exists.
    pub fn task_id_at(&self, col: Column, index: usize) -> Option<u64> {
        self.column(col).get(index).map(|task| task.id)
    }

    /// `(column, index)` of the task with `id`, if it exists anywhere.
    pub fn locate(&self, id: u64) -> Option<(Column, usize)> {
        Column::ALL.into_iter().find_map(|col| {
            self.column(col)
                .iter()
                .position(|task| task.id == id)
                .map(|index| (col, index))
        })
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
    pub container: WidgetId,
    pub header: WidgetId,
    pub list: WidgetId,
    pub move_left: WidgetId,
    pub move_right: WidgetId,
    pub delete: WidgetId,
}

impl ColumnWidgets {
    fn empty() -> Self {
        Self {
            container: WidgetId(0),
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
/// afterwards — the shared API updates widgets in place, which keeps
/// backends simple.
pub struct Widgets {
    pub window: WidgetId,
    pub title: WidgetId,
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

/// A selection mirrored from native events. The index is authoritative
/// (task titles may repeat); the title is kept for feedback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub title: String,
    pub index: usize,
}

/// User intent. Produced by [`TodoBoard::handle_event`], applied by
/// [`TodoBoard::apply`]. Task references use ids, never indexes, so an
/// action stays valid even when an earlier action in the same batch shifts
/// the lists. Keeping actions separate from widgets makes the state
/// machine directly testable on the mock backend.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    AddTask(String),
    MoveTask {
        task_id: u64,
        to: Column,
    },
    /// Drag and drop: move a task into `to` before position `index`
    /// (clamped; `index == len` appends). Same-column drops reorder.
    DropTask {
        task_id: u64,
        to: Column,
        index: usize,
    },
    DeleteTask {
        task_id: u64,
    },
    ClearDone,
    Quit,
}

/// Typed messages produced by the board's event-route table (DX-004).
///
/// The former `handle_event` match is now a [`Routes`] table built from the
/// widget ids plus one [`TodoBoard::handle_message`] arm per message, so the
/// widget-id comparisons live in one place and unrouted events are ignored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoardMessage {
    /// Add the current draft (Add button or the New Task menu item).
    AddDraft,
    /// Add the submitted text (Enter on the task input).
    SubmitDraft(String),
    /// The draft input changed.
    DraftChanged(String),
    /// Remove every task from the Done column.
    ClearDone,
    /// Quit the app (Quit menu item or the window closing).
    Quit,
    /// A column list selection changed.
    Select {
        col: Column,
        selected: Option<String>,
        index: Option<usize>,
    },
    /// Move the selected task of `col` one column left.
    MoveLeft(Column),
    /// Move the selected task of `col` one column right.
    MoveRight(Column),
    /// Delete the selected task of `col`.
    Delete(Column),
    /// A row drag began in `col`'s list.
    DragStarted { col: Column, indices: Vec<usize> },
    /// Rows were dropped onto `col`'s list before `target_index`.
    Dropped {
        col: Column,
        target_index: usize,
        source_indices: Vec<usize>,
    },
}

pub struct TodoBoard {
    pub state: AppState,
    pub widgets: Widgets,
    routes: Routes<BoardMessage>,
    /// Selection per column, by (title, index), mirrored from native events.
    pub selection: [Option<Selection>; 3],
    /// Column the in-flight row drag started from: `Dropped` only carries
    /// the target list, so the source comes from the preceding `DragStarted`.
    pub drag_from: Option<Column>,
    /// Live draft text from the add-task input.
    pub draft: Option<String>,
    /// Transient feedback shown next to the status line (e.g. save errors).
    pub note: Option<String>,
    /// Retained widget writers (DX-005): render passes call them
    /// unconditionally and unchanged values are skipped, so idle renders do
    /// no native work without per-column dirty flags.
    bindings: Bindings,
    /// Pending clear for the text input control (e.g. after AddTask).
    pub clear_input: bool,
    /// Last submitted task title to make Add idempotent within a submit
    /// batch and suppress asynchronous echo from native text controls (B-1465).
    pub last_submitted: Option<String>,
}

/// One column of the board as a declarative node.
fn column_node<'a>(col: Column, theme: &Theme, widgets: &'a mut ColumnWidgets) -> Node<'a> {
    let spacing = theme.spacing;
    let mut node = Node::new(WidgetKind::Container)
        .flex_direction(FlexDirection::Column)
        .flex_grow(1.0)
        .padding(spacing.md as f32)
        .gap(spacing.md as f32, spacing.md as f32)
        .bg_color(col.accent(theme.mode))
        .bind_id(&mut widgets.container);

    node.children.push(
        Node::new(WidgetKind::Label)
            .text(col.title())
            .bind_id(&mut widgets.header),
    );

    let mut action_row = Node::new(WidgetKind::Container)
        .flex_direction(FlexDirection::Row)
        .min_height(32.0)
        .gap(spacing.sm as f32, spacing.sm as f32);
    action_row.children.push(
        Node::new(WidgetKind::Button)
            .icon(IconRole::NavigateBack)
            .bind_id(&mut widgets.move_left),
    );
    action_row.children.push(
        Node::new(WidgetKind::Button)
            .icon(IconRole::NavigateForward)
            .bind_id(&mut widgets.move_right),
    );
    action_row.children.push(
        Node::new(WidgetKind::Button)
            .icon(IconRole::Delete)
            .bind_id(&mut widgets.delete),
    );
    node.children.push(action_row);

    node.children.push(
        Node::new(WidgetKind::DataList)
            .flex_grow(1.0)
            .bg_color(theme.colors.surface)
            .bind_id(&mut widgets.list),
    );

    node
}

/// Builds the board's event-route table once the widget ids are known
/// (DX-004).
///
/// Fixed messages cover the buttons and menu items; payload mappers cover the
/// input (`TextChanged`/`TextSubmitted`), each column list (`SelectionChanged`
/// carries the column), and the window (only `WindowClosed` maps to `Quit`,
/// so resize events stay unrouted).
fn build_routes(widgets: &Widgets) -> Routes<BoardMessage> {
    let mut routes = Routes::new();

    routes.on(widgets.add_button, BoardMessage::AddDraft);
    routes.on(widgets.clear_done_button, BoardMessage::ClearDone);
    routes.on_menu(widgets.menu_new_task, BoardMessage::AddDraft);
    routes.on_menu(widgets.menu_clear_done, BoardMessage::ClearDone);
    routes.on_menu(widgets.menu_quit, BoardMessage::Quit);

    routes.on_event(widgets.window, |event| match event {
        UiEvent::WindowClosed { .. } => Some(BoardMessage::Quit),
        _ => None,
    });
    routes.on_event(widgets.input, |event| match event {
        UiEvent::TextChanged { text, .. } => Some(BoardMessage::DraftChanged(text.clone())),
        UiEvent::TextSubmitted { text, .. } => Some(BoardMessage::SubmitDraft(text.clone())),
        _ => None,
    });

    for col in Column::ALL {
        let column_widgets = widgets.column(col);
        routes.on(column_widgets.move_left, BoardMessage::MoveLeft(col));
        routes.on(column_widgets.move_right, BoardMessage::MoveRight(col));
        routes.on(column_widgets.delete, BoardMessage::Delete(col));
        routes.on_event(column_widgets.list, move |event| match event {
            UiEvent::SelectionChanged {
                selected, index, ..
            } => Some(BoardMessage::Select {
                col,
                selected: selected.clone(),
                index: *index,
            }),
            UiEvent::DragStarted { indices, .. } => Some(BoardMessage::DragStarted {
                col,
                indices: indices.clone(),
            }),
            UiEvent::Dropped {
                target_index,
                source_indices,
                ..
            } => Some(BoardMessage::Dropped {
                col,
                target_index: *target_index,
                source_indices: source_indices.clone(),
            }),
            _ => None,
        });
    }

    routes
}

impl TodoBoard {
    /// Builds the full widget skeleton and native menu on `ui`.
    pub fn build<B: Backend>(ui: &mut Ui<B>) -> GuiResult<Self> {
        // DX-010 demo-styling contract: app-style pairs adopt the built-in
        // theme at startup and take their flow spacing from its scale, so the
        // same composition reads natively (dark background, consistent insets)
        // on every backend and stays reproducible for captures.
        ui.set_theme_mode(ThemeMode::Dark)?;
        let theme = ui.theme().clone();
        let spacing = theme.spacing;

        let mut widgets = Widgets {
            window: WidgetId(0),
            title: WidgetId(0),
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
            .text("Task Board — Native GUI")
            .bind_id(&mut widgets.window);

        let mut root = Node::new(WidgetKind::Container)
            .flex_direction(FlexDirection::Column)
            .padding(spacing.lg as f32)
            .gap(spacing.md as f32, spacing.md as f32);

        // Header: title, progress bar, percentage.
        let mut header = Node::new(WidgetKind::Container)
            .flex_direction(FlexDirection::Row)
            .min_height(36.0)
            .gap(spacing.md as f32, spacing.md as f32);
        header.children.push(
            Node::new(WidgetKind::Label)
                .text("Task Board")
                .flex_grow(1.0)
                .bind_id(&mut widgets.title),
        );
        header.children.push(
            Node::new(WidgetKind::ProgressBar)
                .flex_grow(2.0)
                .bind_id(&mut widgets.progress),
        );
        header.children.push(
            Node::new(WidgetKind::Label)
                .text("0%")
                .min_width(48.0)
                .bind_id(&mut widgets.progress_label),
        );
        root.children.push(header);

        // Add-task row.
        let mut add_row = Node::new(WidgetKind::Container)
            .flex_direction(FlexDirection::Row)
            .min_height(36.0)
            .gap(spacing.md as f32, spacing.md as f32);
        add_row.children.push(
            Node::new(WidgetKind::TextInput)
                .flex_grow(1.0)
                .bind_id(&mut widgets.input),
        );
        add_row.children.push(
            Node::new(WidgetKind::Button)
                .text("Add Task")
                .icon(IconRole::New)
                .bind_id(&mut widgets.add_button),
        );
        add_row.children.push(
            Node::new(WidgetKind::Button)
                .text("Clear Done")
                .icon(IconRole::Delete)
                .bind_id(&mut widgets.clear_done_button),
        );
        root.children.push(add_row);

        // Board row: the three columns.
        let mut board_row = Node::new(WidgetKind::Container)
            .flex_direction(FlexDirection::Row)
            .gap(spacing.md as f32, spacing.md as f32)
            .flex_grow(1.0);
        board_row
            .children
            .push(column_node(Column::ToDo, &theme, &mut todo_widgets));
        board_row.children.push(column_node(
            Column::InProgress,
            &theme,
            &mut in_progress_widgets,
        ));
        board_row
            .children
            .push(column_node(Column::Done, &theme, &mut done_widgets));
        root.children.push(board_row);

        // Status bar.
        root.children.push(
            Node::new(WidgetKind::Label)
                .text("0 tasks")
                .bind_id(&mut widgets.status),
        );

        window_node.children.push(root);
        ui.render(&mut window_node)?;

        // Heading typography from the theme scale (portable across lanes;
        // per-widget `ThemeOverride::Padding` stays out of the contract - it
        // is a typed Win32/Cocoa refusal, so spacing uses container
        // padding/gaps).
        widgets.todo = todo_widgets;
        widgets.in_progress = in_progress_widgets;
        widgets.done = done_widgets;

        // Heading typography from the theme scale (portable across lanes;
        // per-widget `ThemeOverride::Padding` stays out of the contract - it
        // is a typed Win32/Cocoa refusal, so spacing uses container
        // padding/gaps). Runs after the column ids are assigned.
        ui.set_theme_override(
            widgets.title,
            ThemeOverride::FontSize(theme.typography.heading_size),
        )?;
        for col in Column::ALL {
            ui.set_theme_override(
                widgets.column(col).header,
                ThemeOverride::FontSize(theme.typography.title_size),
            )?;
        }

        // Native menu (GTK PopoverMenuBar / Win32 menu bar).
        let menu = ui.create_menu()?;
        let file = ui.add_submenu(menu, "File")?;
        widgets.menu_new_task = ui.add_menu_item_with_shortcut(file, "New Task", Some("Ctrl+N"))?;
        widgets.menu_clear_done = ui.add_menu_item(file, "Clear Done")?;
        widgets.menu_quit = ui.add_menu_item_with_shortcut(file, "Quit", Some("Ctrl+Q"))?;
        ui.attach_menu_to_window(widgets.window, menu)?;

        // Tooltips for the action buttons and input controls.
        for col in Column::ALL {
            let column_widgets = widgets.column(col);
            // The column list has no label of its own; the header above it
            // also carries the task count, which would date the name.
            ui.set_accessible_name(column_widgets.list, col.title())?;
            ui.set_tooltip(
                column_widgets.move_left,
                &format!(
                    "Move the selected task to {}",
                    col.prev()
                        .map(|column| column.title())
                        .unwrap_or("nothing (already leftmost)")
                ),
            )?;
            ui.set_tooltip(
                column_widgets.move_right,
                &format!(
                    "Move the selected task to {}",
                    col.next()
                        .map(|column| column.title())
                        .unwrap_or("nothing (already rightmost)")
                ),
            )?;
            ui.set_tooltip(column_widgets.delete, "Delete the selected task")?;
            // The buttons show only their stock icon; an arrow glyph next to
            // the arrow icon read as a doubled label. Screen readers get a name.
            ui.set_accessible_name(column_widgets.move_left, "Move left")?;
            ui.set_accessible_name(column_widgets.move_right, "Move right")?;
            ui.set_accessible_name(column_widgets.delete, "Delete task")?;
        }
        ui.set_tooltip(widgets.input, "Type a task, then press Enter")?;
        ui.set_tooltip(widgets.add_button, "Add the task from the input")?;
        ui.set_tooltip(widgets.clear_done_button, "Remove all completed tasks")?;

        // Drag and drop: every column list is both a row drag source and a
        // drop target, so tasks can be dragged between (and within) columns.
        for col in Column::ALL {
            ui.set_row_drag(widgets.column(col).list, true, true)?;
        }

        // Column containers: vertical-only scrolling, preventing horizontal
        // scroll when task items are selected or focused (B-1465).
        for col in Column::ALL {
            ui.set_container_scroll(widgets.column(col).container, true, false)?;
        }

        // DX-004: route each widget/menu id to a typed message once, now that
        // the ids exist; `handle_event` then only translates and dispatches.
        let routes = build_routes(&widgets);

        Ok(Self {
            state: AppState::default(),
            widgets,
            routes,
            selection: [None, None, None],
            drag_from: None,
            draft: None,
            note: None,
            bindings: Bindings::default(),
            clear_input: false,
            last_submitted: None,
        })
    }

    /// Maps one native event to a list of actions through the board's route
    /// table (DX-004): [`Routes`] decides which [`BoardMessage`] the event
    /// carries and [`Self::handle_message`] owns the state transition, so the
    /// former `widget_id ==` chains are gone and unrouted events are ignored.
    pub fn handle_event(&mut self, event: UiEvent) -> Vec<Action> {
        match self.routes.translate(&event) {
            Some(message) => self.handle_message(message),
            None => Vec::new(),
        }
    }

    /// Applies one routed message to the state machine. Pure state-machine
    /// code: no widget updates happen here, so it runs identically on every
    /// backend and in tests.
    pub fn handle_message(&mut self, message: BoardMessage) -> Vec<Action> {
        let mut actions = Vec::new();
        match message {
            BoardMessage::AddDraft => {
                if let Some(draft) = self.draft.take() {
                    let title = draft.trim().to_owned();
                    if !title.is_empty() && self.last_submitted.as_deref() != Some(&title) {
                        self.last_submitted = Some(title.clone());
                        actions.push(Action::AddTask(title));
                    }
                }
            }
            BoardMessage::SubmitDraft(text) => {
                let title = text.trim().to_owned();
                self.draft = None;
                if !title.is_empty() && self.last_submitted.as_deref() != Some(&title) {
                    self.last_submitted = Some(title.clone());
                    actions.push(Action::AddTask(title));
                }
            }
            BoardMessage::DraftChanged(text) => {
                let trimmed = text.trim();
                if trimmed.is_empty() {
                    self.draft = None;
                } else if self.last_submitted.as_deref() == Some(trimmed) {
                    // Suppress echo of the just-submitted text.
                    self.last_submitted = None;
                    self.draft = None;
                    self.clear_input = true;
                } else {
                    // User typed fresh text: clear the submitted echo guard.
                    self.last_submitted = None;
                    self.draft = Some(text);
                }
            }
            BoardMessage::ClearDone => actions.push(Action::ClearDone),
            BoardMessage::Quit => actions.push(Action::Quit),
            BoardMessage::Select {
                col,
                selected,
                index,
            } => {
                self.selection[col.index()] = match (selected, index) {
                    (Some(title), Some(index)) => Some(Selection { title, index }),
                    _ => None,
                };
            }
            BoardMessage::MoveLeft(col) => match (self.take_selected_id(col), col.prev()) {
                (Some(task_id), Some(target)) => {
                    actions.push(Action::MoveTask {
                        task_id,
                        to: target,
                    });
                }
                (None, _) => self.set_note("Select a task first"),
                _ => self.set_note("Already at the leftmost column"),
            },
            BoardMessage::MoveRight(col) => match (self.take_selected_id(col), col.next()) {
                (Some(task_id), Some(target)) => {
                    actions.push(Action::MoveTask {
                        task_id,
                        to: target,
                    });
                }
                (None, _) => self.set_note("Select a task first"),
                _ => self.set_note("Already at the rightmost column"),
            },
            BoardMessage::Delete(col) => {
                if let Some(task_id) = self.take_selected_id(col) {
                    actions.push(Action::DeleteTask { task_id });
                } else {
                    self.set_note("Select a task first");
                }
            }
            BoardMessage::DragStarted { col, .. } => self.drag_from = Some(col),
            BoardMessage::Dropped {
                col,
                target_index,
                source_indices,
            } => {
                let task_id = self.drag_from.take().and_then(|from| {
                    source_indices
                        .first()
                        .and_then(|&index| self.state.task_id_at(from, index))
                });
                match task_id {
                    Some(task_id) => actions.push(Action::DropTask {
                        task_id,
                        to: col,
                        index: target_index,
                    }),
                    None => self.set_note("Drag a task from a column"),
                }
            }
        }
        actions
    }

    /// Consumes the selection of `col` and resolves it to a task id.
    fn take_selected_id(&mut self, col: Column) -> Option<u64> {
        let selection = self.selection[col.index()].take()?;
        self.state.task_id_at(col, selection.index)
    }

    fn set_note(&mut self, note: &str) {
        self.note = Some(note.to_owned());
    }

    /// Applies actions to the state. Returns `(mutations, quit)`.
    pub fn apply(&mut self, actions: &[Action]) -> (usize, bool) {
        let mut mutations = 0;
        let mut quit = false;
        let mut last_added_in_batch: Option<String> = None;
        for action in actions {
            match action {
                Action::AddTask(title) => {
                    // B-1465: make Add idempotent per submit batch (ignore duplicate
                    // submit with identical text in the same batch).
                    if last_added_in_batch.as_deref() == Some(title.as_str()) {
                        continue;
                    }
                    last_added_in_batch = Some(title.clone());

                    let id = self.state.next_id;
                    self.state.next_id += 1;
                    self.state.todo.push(Task {
                        id,
                        title: title.clone(),
                    });
                    self.draft = None;
                    self.clear_input = true;
                    mutations += 1;
                }
                Action::MoveTask { task_id, to } => {
                    if let Some((from, index)) = self.state.locate(*task_id) {
                        let task = self.state.column_mut(from).remove(index);
                        self.state.column_mut(*to).push(task);
                        self.selection[from.index()] = None;
                        self.selection[to.index()] = None;
                        mutations += 1;
                    }
                }
                Action::DropTask { task_id, to, index } => {
                    if let Some((from, current)) = self.state.locate(*task_id) {
                        let task = self.state.column_mut(from).remove(current);
                        // Removing first shifts later rows up by one within
                        // the same column.
                        let mut index = *index;
                        if from == *to && current < index {
                            index -= 1;
                        }
                        let target = self.state.column_mut(*to);
                        let index = index.min(target.len());
                        let title = task.title.clone();
                        target.insert(index, task);
                        // Keep the dropped task selected where it landed.
                        self.selection[from.index()] = None;
                        self.selection[to.index()] = Some(Selection { title, index });
                        if from != *to || current != index {
                            mutations += 1;
                        }
                    }
                }
                Action::DeleteTask { task_id } => {
                    if let Some((from, index)) = self.state.locate(*task_id) {
                        self.state.column_mut(from).remove(index);
                        self.selection[from.index()] = None;
                        mutations += 1;
                    }
                }
                Action::ClearDone => {
                    if !self.state.done.is_empty() {
                        self.state.done.clear();
                        self.selection[Column::Done.index()] = None;
                        mutations += 1;
                    }
                }
                Action::Quit => quit = true,
            }
        }
        (mutations, quit)
    }

    /// Syncs the model into the widgets through the retained [`Bindings`] and
    /// returns how many widget writes happened.
    ///
    /// The writers run unconditionally and skip values that are already
    /// current, so an idle render performs zero native work and returns `0`
    /// (DX-005; the former per-column dirty flags are gone).
    pub fn render<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<usize> {
        let before = self.bindings.writes();
        let mut selection_writes = 0;

        for col in Column::ALL {
            let column_widgets = self.widgets.column(col);
            let tasks = self.state.column(col);
            self.bindings.text(
                ui,
                column_widgets.header,
                &format!("{} · {}", col.title(), tasks.len()),
            )?;

            let titles: Vec<String> = tasks
                .iter()
                .map(|task| ellipsize_title(&task.title, MAX_DISPLAY_TITLE_CHARS))
                .collect();
            if self.bindings.rows(ui, column_widgets.list, &titles)? {
                // The list actually reloaded, so restore the selection by
                // position (titles may repeat), clamped to the new list
                // length, then re-mirror what is now displayed.
                if let Some(selection) = self.selection[col.index()].clone() {
                    let index = selection.index.min(tasks.len().saturating_sub(1));
                    let _ = ui.set_selected_index(column_widgets.list, index);
                    selection_writes += 1;
                    if let Some(task) = tasks.get(index) {
                        self.selection[col.index()] = Some(Selection {
                            title: task.title.clone(),
                            index,
                        });
                    } else {
                        self.selection[col.index()] = None;
                    }
                }
            }
        }

        let (done, total) = self.state.progress();
        let percent = (done * 100).checked_div(total).unwrap_or(0);
        self.bindings
            .value(ui, self.widgets.progress, percent as i32)?;
        self.bindings
            .text(ui, self.widgets.progress_label, &format!("{percent}%"))?;

        let mut status = status_text(&self.state);
        if let Some(note) = self.note.take() {
            status.push_str(" — ");
            status.push_str(&note);
        }
        self.bindings.text(ui, self.widgets.status, &status)?;

        // B-1465: do not rewrite the input from draft on every render; clear only
        // when explicitly requested (e.g. after AddTask).
        let mut input_writes = 0;
        if self.clear_input {
            self.clear_input = false;
            ui.set_text(self.widgets.input, "")?;
            input_writes += 1;
        }

        Ok(self.bindings.writes() - before + selection_writes + input_writes)
    }

    /// Forces the next [`Self::render`] to rewrite every widget, for example
    /// after [`Self::load_from`] replaced the state.
    pub fn mark_all_dirty(&mut self) {
        self.bindings.clear();
        self.clear_input = true;
    }

    /// Saves state as pretty JSON via an atomic temp-file rename.
    pub fn save_to(&self, path: &Path) -> GuiResult<()> {
        let json = serde_json::to_string_pretty(&self.state)
            .map_err(|err| GuiError::Backend(err.to_string()))?;
        let temp = path.with_extension("json.tmp");
        std::fs::write(&temp, json).map_err(|err| GuiError::Backend(err.to_string()))?;
        std::fs::rename(&temp, path).map_err(|err| GuiError::Backend(err.to_string()))
    }

    /// Loads state from a previous session; silently keeps defaults when the
    /// file is missing, corrupt, or written by an incompatible version, then
    /// re-derives the id counter and refreshes the UI.
    pub fn load_from(&mut self, path: &Path) {
        if let Ok(json) = std::fs::read_to_string(path) {
            if let Ok(state) = serde_json::from_str::<AppState>(&json) {
                if state.version == CURRENT_VERSION {
                    self.state = state;
                }
            }
        }
        self.state.next_id = self.state.max_id().saturating_add(1);
        self.mark_all_dirty();
    }
}

/// Canonical status line for a state. Shared by `render` and by tests so
/// the two can never drift apart.
pub fn status_text(state: &AppState) -> String {
    let (done, total) = state.progress();
    format!(
        "{total} tasks · {} in progress · {done} done",
        state.in_progress.len()
    )
}

/// Maximum character length displayed per task in the list before ellipsizing (B-1465).
/// Prevents row content from exceeding column width and causing sideways scrolling.
pub const MAX_DISPLAY_TITLE_CHARS: usize = 36;

/// Truncates / ellipsizes long titles so they never exceed the column width and cause
/// sideways scrolling (B-1465). Full title remains preserved in AppState / Task.
pub fn ellipsize_title(title: &str, max_chars: usize) -> String {
    let char_count = title.chars().count();
    if char_count <= max_chars {
        title.to_owned()
    } else {
        let mut truncated: String = title.chars().take(max_chars.saturating_sub(1)).collect();
        truncated.push('…');
        truncated
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ellipsize_title_under_limit() {
        let short = "Write tests";
        assert_eq!(ellipsize_title(short, MAX_DISPLAY_TITLE_CHARS), short);
    }

    #[test]
    fn test_ellipsize_title_exact_limit() {
        let exact: String = "a".repeat(MAX_DISPLAY_TITLE_CHARS);
        assert_eq!(ellipsize_title(&exact, MAX_DISPLAY_TITLE_CHARS), exact);
    }

    #[test]
    fn test_ellipsize_title_long_ascii() {
        let long = "This is a very long task title that definitely exceeds thirty-six characters";
        let ellipsized = ellipsize_title(long, MAX_DISPLAY_TITLE_CHARS);
        assert_eq!(ellipsized.chars().count(), MAX_DISPLAY_TITLE_CHARS);
        assert!(ellipsized.ends_with('…'));
        assert!(long.starts_with(&ellipsized[..ellipsized.len() - '…'.len_utf8()]));
    }

    #[test]
    fn test_ellipsize_title_unicode() {
        let unicode = "🦀 Rust 任务 🚀 — 这是一个非常长非常长非常长非常长的任务标题测试超过限制";
        assert!(unicode.chars().count() > MAX_DISPLAY_TITLE_CHARS);
        let ellipsized = ellipsize_title(unicode, MAX_DISPLAY_TITLE_CHARS);
        assert_eq!(ellipsized.chars().count(), MAX_DISPLAY_TITLE_CHARS);
        assert!(ellipsized.ends_with('…'));
    }

    #[test]
    fn test_apply_idempotency_per_batch() {
        let mut board = TodoBoard {
            state: AppState::default(),
            widgets: Widgets {
                window: WidgetId(0),
                title: WidgetId(0),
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
            },
            routes: Routes::new(),
            selection: [None, None, None],
            drag_from: None,
            draft: None,
            note: None,
            bindings: Bindings::default(),
            clear_input: false,
            last_submitted: None,
        };

        // Two identical AddTask actions in the same batch: only one task is added.
        let (mutations, _) = board.apply(&[
            Action::AddTask("Duplicate task".to_owned()),
            Action::AddTask("Duplicate task".to_owned()),
        ]);
        assert_eq!(mutations, 1);
        assert_eq!(board.state.todo.len(), 1);
        assert_eq!(board.state.todo[0].title, "Duplicate task");

        // Separate batch preserves duplicate tasks (F3).
        let (mutations, _) = board.apply(&[Action::AddTask("Duplicate task".to_owned())]);
        assert_eq!(mutations, 1);
        assert_eq!(board.state.todo.len(), 2);
    }

    #[test]
    fn test_submit_echo_suppression_and_subsequent_typing() {
        let mut board = TodoBoard {
            state: AppState::default(),
            widgets: Widgets {
                window: WidgetId(0),
                title: WidgetId(0),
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
            },
            routes: Routes::new(),
            selection: [None, None, None],
            drag_from: None,
            draft: Some("Task 1".to_owned()),
            note: None,
            bindings: Bindings::default(),
            clear_input: false,
            last_submitted: None,
        };

        // Submit "Task 1"
        let actions = board.handle_message(BoardMessage::SubmitDraft("Task 1".to_owned()));
        assert_eq!(actions, vec![Action::AddTask("Task 1".to_owned())]);
        assert_eq!(board.draft, None);
        assert_eq!(board.last_submitted.as_deref(), Some("Task 1"));

        // Asynchronous echo of "Task 1" arriving right after submit is suppressed
        let actions = board.handle_message(BoardMessage::DraftChanged("Task 1".to_owned()));
        assert!(actions.is_empty());
        assert_eq!(board.draft, None);
        assert_eq!(board.last_submitted, None);

        // Subsequent typing of "Task 2" is recorded properly and not suppressed
        let actions = board.handle_message(BoardMessage::DraftChanged("Task 2".to_owned()));
        assert!(actions.is_empty());
        assert_eq!(board.draft.as_deref(), Some("Task 2"));
    }

    #[test]
    fn progress_label_reserves_width_for_three_digit_percentage() {
        let mut ui = Ui::new(native_gui::backend::mock::MockBackend::with_natural_sizes());
        let board = TodoBoard::build(&mut ui).expect("build todo board");
        ui.set_layout_root(board.widgets.window)
            .expect("layout root");
        ui.set_size(board.widgets.window, 980, 640)
            .expect("window size");
        ui.compute_layout(board.widgets.window, 980.0, 640.0)
            .expect("compute layout");
        let rect = ui
            .layout_rect(board.widgets.progress_label)
            .expect("progress label rect");
        assert!(
            rect.width >= 48.0,
            "progress_label width ({}) must fit 25%/100% without right-edge clipping (B-1694)",
            rect.width
        );
    }
}
