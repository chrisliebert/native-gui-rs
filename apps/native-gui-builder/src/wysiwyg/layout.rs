//! Adaptive shell and left-column geometry for the WYSIWYG visual designer.
//!
//! Provides proportional heights, non-overlapping bounds, and container
//! geometry for the shell, canvas viewport, inspector/actions, and left pane controls:
//! - Palette `DataList` (available widget kinds)
//! - Widget Tree `DataList` (document node hierarchy)
//! - Recents `DataList` (recent design files or placeholder notice)

use native_gui::{Backend, ContainerDirection, GuiError, GuiResult, Ui, WidgetId};

/// Proportional ratios for the left-column lists within available height.
pub const PALETTE_HEIGHT_RATIO: f32 = 0.45;
pub const TREE_HEIGHT_RATIO: f32 = 0.35;
#[allow(dead_code)]
pub const RECENTS_HEIGHT_RATIO: f32 = 0.20;

/// Uniform spacing between list controls in the left column.
pub const LEFT_COL_GAP: i32 = 6;

/// Default shell vertical decoration heights.
pub const TOOLBAR_HEIGHT: i32 = 36;
pub const TABS_HEIGHT: i32 = 30;
pub const STATUS_HEIGHT: i32 = 24;
pub const ROOT_GAP: i32 = 6;
pub const CENTER_GAP: i32 = 3;
pub const SPLIT_GAP: i32 = 8;
pub const SPLIT_RATIO: u8 = 30;
pub const INSPECTOR_HEIGHT: i32 = 32;
pub const INPUT_HEIGHT: i32 = 28;
pub const ACTION_HEIGHT: i32 = 28;
pub const MIN_CANVAS_VIEWPORT_HEIGHT: i32 = 64;

#[derive(Debug, Clone, Copy)]
pub struct EditorWidgets {
    pub window: WidgetId,
    pub column: WidgetId,
    pub toolbar: WidgetId,
    pub tabs: WidgetId,
    pub split: WidgetId,
    pub left: WidgetId,
    pub palette: WidgetId,
    pub tree: WidgetId,
    pub recents: WidgetId,
    pub center: WidgetId,
    pub canvas_viewport: WidgetId,
    pub canvas: WidgetId,
    pub inspector: WidgetId,
    pub input: WidgetId,
    pub apply: WidgetId,
    pub toggle: WidgetId,
    /// Controls hosted inside `toggle` when it is a horizontal action row
    /// (for example the Toggle Checked button and the colour picker). Backends
    /// do not measure containers, so the row height is taken from these
    /// children; otherwise a native control taller than [`ACTION_HEIGHT`]
    /// (GTK buttons are ~34 px) overflows the fixed row into the status bar
    /// (B-1395). Empty when `toggle` is a single leaf control. When `apply`
    /// is listed here it shares the action row instead of taking a full-width
    /// row of its own, which leaves that height to the canvas viewport
    /// (B-1561: the GTK sample design's bottom buttons were clipped).
    pub toggle_row: [Option<WidgetId>; 3],
    pub status: WidgetId,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EditorLayout {
    pub left_width: i32,
    pub right_width: i32,
    pub split_height: i32,
    pub canvas_viewport_height: i32,
}

/// Keeps the editing controls outside the scrollable, full-resolution canvas.
/// The public Ui layout tree carries no-shrink styles for genuinely oversized
/// content so a small viewport scrolls instead of clipping or rescaling input.
pub fn apply_editor_layout<B: Backend>(
    ui: &mut Ui<B>,
    widgets: EditorWidgets,
    width: i32,
    height: i32,
) -> GuiResult<EditorLayout> {
    apply_editor_layout_with_chat(ui, widgets, width, height, None)
}

/// Reserves a bottom panel below the split only while the assistant is enabled.
pub fn apply_editor_layout_with_chat<B: Backend>(
    ui: &mut Ui<B>,
    widgets: EditorWidgets,
    width: i32,
    height: i32,
    chat: Option<(WidgetId, i32)>,
) -> GuiResult<EditorLayout> {
    if width <= 0 || height <= 0 {
        return Err(GuiError::Backend(
            "editor viewport must be positive".to_owned(),
        ));
    }
    let natural_height = |id, minimum| {
        ui.backend()
            .natural_size(id)
            .map_or(minimum, |(_, h)| h.max(minimum))
    };
    let toolbar_height = match ui.backend().natural_size(widgets.toolbar) {
        Some((_, 0)) => 0,
        Some((_, h)) => h.max(TOOLBAR_HEIGHT),
        None => TOOLBAR_HEIGHT,
    };
    let tabs_height = natural_height(widgets.tabs, TABS_HEIGHT)
        .max(ui.min_tabs_height(widgets.tabs).ceil() as i32);
    // The status label is measured like the other leaves: a fixed 24 px row
    // clipped the status text on lanes whose label font is taller (B-1395).
    let status_height = natural_height(widgets.status, STATUS_HEIGHT);
    let inspector_height = natural_height(widgets.inspector, INSPECTOR_HEIGHT);
    let input_height = natural_height(widgets.input, INPUT_HEIGHT);
    let apply_in_row = widgets.toggle_row.contains(&Some(widgets.apply));
    let apply_height = natural_height(widgets.apply, ACTION_HEIGHT);
    let apply_width = ui
        .backend()
        .natural_size(widgets.apply)
        .map_or(120, |(w, _)| w.max(120));
    // The row is as tall as its tallest control, *including* Apply. Excluding
    // Apply (to keep a GTK-tall Apply from stretching the row) left shorter
    // mates at their own size, so Win32 "Apply Text" (~40 px) sat next to a
    // 28 px "Pick background color…" with misaligned tops. Starting from the
    // container's natural size is also wrong: backends do not measure
    // containers, but a pre-sized row can already reflect Apply's height.
    let toggle_height = widgets
        .toggle_row
        .iter()
        .flatten()
        .map(|&child| natural_height(child, ACTION_HEIGHT))
        .chain(std::iter::once(if apply_in_row {
            ACTION_HEIGHT
        } else {
            natural_height(widgets.toggle, ACTION_HEIGHT)
        }))
        .max()
        .unwrap_or(ACTION_HEIGHT);
    let root_gaps = if toolbar_height > 0 { 3 } else { 2 };
    let split_height = (height
        - toolbar_height
        - tabs_height
        - status_height
        - root_gaps * ROOT_GAP
        - chat.map_or(0, |(_, height)| height + ROOT_GAP))
    .max(1);
    let left_width = (width * i32::from(SPLIT_RATIO) / 100).max(1);
    let right_width = (width - left_width - SPLIT_GAP).max(1);
    let canvas_viewport_height = (split_height
        - inspector_height
        - input_height
        - if apply_in_row {
            0
        } else {
            apply_height + CENTER_GAP
        }
        - toggle_height
        - 3 * CENTER_GAP)
        .max(MIN_CANVAS_VIEWPORT_HEIGHT);

    for (id, gap) in [
        (widgets.column, ROOT_GAP),
        (widgets.left, LEFT_COL_GAP),
        (widgets.center, CENTER_GAP),
        (widgets.canvas_viewport, 0),
    ] {
        ui.set_container_direction(id, ContainerDirection::Vertical)?;
        ui.set_container_gap(id, gap)?;
        ui.set_container_padding(id, 0)?;
    }
    ui.set_container_direction(widgets.split, ContainerDirection::Horizontal)?;
    ui.set_container_scroll(widgets.column, true, true)?;
    ui.set_container_scroll(widgets.left, true, false)?;
    ui.set_container_scroll(widgets.center, true, true)?;
    ui.set_container_scroll(widgets.canvas_viewport, true, true)?;
    set_root_layout_style(ui, widgets.column)?;

    for (id, w, h) in [
        (widgets.tabs, width, tabs_height),
        (widgets.split, width, split_height),
        (widgets.left, left_width, split_height),
        (widgets.center, right_width, split_height),
        (widgets.canvas_viewport, right_width, canvas_viewport_height),
        (widgets.canvas, 720, 480),
        (widgets.inspector, right_width, inspector_height),
        (widgets.input, right_width, input_height),
        if apply_in_row {
            (widgets.apply, apply_width, toggle_height)
        } else {
            (widgets.apply, right_width, apply_height)
        },
        (widgets.toggle, right_width, toggle_height),
        (widgets.status, width, status_height),
    ] {
        ui.set_size(id, w, h)?;
        set_fixed_layout_style(ui, id, (id == widgets.split).then_some(SPLIT_GAP))?;
    }
    if toolbar_height > 0 {
        ui.set_size(widgets.toolbar, width, toolbar_height)?;
        set_fixed_layout_style(ui, widgets.toolbar, None)?;
    }
    if let Some((panel, panel_height)) = chat {
        ui.set_size(panel, width, panel_height)?;
        set_fixed_layout_style(ui, panel, None)?;
    }
    // Every action-row control shares the row height so mixed native defaults
    // (Win32 Button vs ColorDialog, GTK's taller Apply) stay aligned.
    for &child in widgets.toggle_row.iter().flatten() {
        let width = if child == widgets.apply {
            apply_width
        } else {
            ui.widget(child)
                .and_then(|spec| spec.size)
                .map(|(w, _)| w)
                .or_else(|| ui.backend().natural_size(child).map(|(w, _)| w))
                .unwrap_or(120)
                .max(120)
        };
        ui.set_size(child, width, toggle_height)?;
        set_fixed_layout_style(ui, child, None)?;
    }
    apply_left_col_layout(
        ui,
        widgets.left,
        widgets.palette,
        widgets.tree,
        widgets.recents,
        left_width,
        split_height,
    )?;
    for id in [widgets.palette, widgets.tree, widgets.recents] {
        set_fixed_layout_style(ui, id, None)?;
    }
    ui.compute_layout(widgets.window, width as f32, height as f32)?;
    Ok(EditorLayout {
        left_width,
        right_width,
        split_height,
        canvas_viewport_height,
    })
}

/// Sets the expandable root layout style on the container widget (B-1084).
fn set_root_layout_style<B: Backend>(ui: &mut Ui<B>, widget: WidgetId) -> GuiResult<()> {
    let mut style = ui.layout_style(widget)?;
    // Percent axes mark computed native geometry as expandable, not a size floor.
    style.size = native_gui::layout::Size {
        width: native_gui::layout::Dimension::percent(1.0),
        height: native_gui::layout::Dimension::percent(1.0),
    };
    style.min_size = native_gui::layout::Size {
        width: native_gui::layout::Dimension::length(0.0),
        height: native_gui::layout::Dimension::length(0.0),
    };
    style.flex_grow = 1.0;
    style.flex_shrink = 1.0;
    ui.set_layout_style(widget, style)
}

/// Sets fixed-size layout style with non-shrinking flex properties and optional gap (B-1084).
fn set_fixed_layout_style<B: Backend>(
    ui: &mut Ui<B>,
    widget: WidgetId,
    gap: Option<i32>,
) -> GuiResult<()> {
    let mut style = ui.layout_style(widget)?;
    style.flex_shrink = 0.0;
    if let Some(gap) = gap {
        style.gap = native_gui::layout::Size {
            width: native_gui::layout::LengthPercentage::length(gap as f32),
            height: native_gui::layout::LengthPercentage::length(gap as f32),
        };
    }
    ui.set_layout_style(widget, style)
}

/// Computed bounds and offsets for the left-column list controls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LeftColLayout {
    pub palette_height: i32,
    pub tree_height: i32,
    pub recents_height: i32,
    pub palette_y: i32,
    pub tree_y: i32,
    pub recents_y: i32,
}

impl LeftColLayout {
    /// Computes proportional heights and vertical offsets for the palette, tree,
    /// and recents lists given the total available height of `left_col`.
    pub fn compute(left_height: i32) -> Self {
        let total_gaps = 2 * LEFT_COL_GAP;
        let available = (left_height - total_gaps).max(60);
        let palette_h = ((available as f32) * PALETTE_HEIGHT_RATIO).round() as i32;
        let tree_h = ((available as f32) * TREE_HEIGHT_RATIO).round() as i32;
        let recents_h = (available - palette_h - tree_h).max(20);

        let palette_y = 0;
        let tree_y = palette_h + LEFT_COL_GAP;
        let recents_y = tree_y + tree_h + LEFT_COL_GAP;

        Self {
            palette_height: palette_h,
            tree_height: tree_h,
            recents_height: recents_h,
            palette_y,
            tree_y,
            recents_y,
        }
    }
}

/// Applies proportional non-overlapping bounds to the left column's list controls.
pub fn apply_left_col_layout<B: Backend>(
    ui: &mut Ui<B>,
    left_col: WidgetId,
    palette: WidgetId,
    tree_list: WidgetId,
    recents_list: WidgetId,
    left_width: i32,
    left_height: i32,
) -> GuiResult<LeftColLayout> {
    ui.set_container_direction(left_col, ContainerDirection::Vertical)?;
    ui.set_container_gap(left_col, LEFT_COL_GAP)?;

    let layout = LeftColLayout::compute(left_height);

    ui.set_size(palette, left_width, layout.palette_height)?;
    ui.set_position(palette, 0, layout.palette_y)?;

    ui.set_size(tree_list, left_width, layout.tree_height)?;
    ui.set_position(tree_list, 0, layout.tree_y)?;

    ui.set_size(recents_list, left_width, layout.recents_height)?;
    ui.set_position(recents_list, 0, layout.recents_y)?;

    Ok(layout)
}

/// Computes the left column width and split height for a given window size.
pub fn compute_split_dimensions(window_width: i32, window_height: i32) -> (i32, i32, i32, i32) {
    let split_y = TOOLBAR_HEIGHT + TABS_HEIGHT + 2 * ROOT_GAP;
    let split_h =
        (window_height - TOOLBAR_HEIGHT - TABS_HEIGHT - STATUS_HEIGHT - 3 * ROOT_GAP).max(1);

    let divider = SPLIT_GAP;
    let left_w = (window_width * i32::from(SPLIT_RATIO) / 100).max(1);
    let right_w = (window_width - left_w - divider).max(1);

    (left_w, right_w, split_y, split_h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui::{backend::mock::MockBackend, WidgetKind};

    fn editor() -> (Ui<MockBackend>, EditorWidgets) {
        editor_on(MockBackend::default())
    }

    fn editor_on(backend: MockBackend) -> (Ui<MockBackend>, EditorWidgets) {
        let mut ui = Ui::new(backend);
        let window = ui.create(WidgetKind::Window, Some("Designer")).unwrap();
        let column = ui.create(WidgetKind::Container, None).unwrap();
        let toolbar = ui.create(WidgetKind::Toolbar, None).unwrap();
        let tabs = ui.create(WidgetKind::Tabs, None).unwrap();
        let tab_page = ui.create(WidgetKind::Container, None).unwrap();
        ui.attach(tabs, tab_page).unwrap();
        let split = ui
            .create_with(WidgetKind::SplitPane, |spec| {
                spec.split_ratio = Some(SPLIT_RATIO);
            })
            .unwrap();
        let left = ui.create(WidgetKind::Container, None).unwrap();
        let palette = ui.create(WidgetKind::DataList, None).unwrap();
        let tree = ui.create(WidgetKind::DataList, None).unwrap();
        let recents = ui.create(WidgetKind::DataList, None).unwrap();
        let center = ui.create(WidgetKind::Container, None).unwrap();
        let canvas_viewport = ui.create(WidgetKind::Container, None).unwrap();
        let canvas = ui.create(WidgetKind::Canvas, None).unwrap();
        let inspector = ui
            .create(
                WidgetKind::Label,
                Some("Node #2\nButton\nParent #1\nx=10 y=20 width=120 height=32"),
            )
            .unwrap();
        let input = ui.create(WidgetKind::TextInput, None).unwrap();
        let apply = ui.create(WidgetKind::Button, Some("Apply text")).unwrap();
        let toggle = ui
            .create(WidgetKind::Button, Some("Toggle checked"))
            .unwrap();
        let status = ui.create(WidgetKind::Label, Some("Ready")).unwrap();
        for (parent, child) in [
            (window, column),
            (column, toolbar),
            (column, tabs),
            (column, split),
            (column, status),
            (split, left),
            (split, center),
            (left, palette),
            (left, tree),
            (left, recents),
            (center, canvas_viewport),
            (canvas_viewport, canvas),
            (center, inspector),
            (center, input),
            (center, apply),
            (center, toggle),
        ] {
            ui.attach(parent, child).unwrap();
        }
        let rows: Vec<String> = (0..100).map(|i| format!("Row {i}")).collect();
        for id in [palette, tree, recents] {
            ui.set_data_list_items(id, &rows).unwrap();
        }
        let chooser = ui
            .create(WidgetKind::FileChooserDialog, Some("Hidden chooser"))
            .unwrap();
        ui.attach(column, chooser).unwrap();
        ui.hide(chooser).unwrap();
        ui.set_layout_root(window).unwrap();
        let widgets = EditorWidgets {
            window,
            column,
            toolbar,
            tabs,
            split,
            left,
            palette,
            tree,
            recents,
            center,
            canvas_viewport,
            canvas,
            inspector,
            input,
            apply,
            toggle,
            toggle_row: [None, None, None],
            status,
        };
        (ui, widgets)
    }

    fn assert_contained(ui: &Ui<MockBackend>, child: WidgetId, parent: WidgetId) {
        let child = ui.widget(child).unwrap();
        let parent = ui.widget(parent).unwrap();
        let (x, y) = child.position.unwrap();
        let (w, h) = child.size.unwrap();
        let (pw, ph) = parent.size.unwrap();
        assert!(w > 0 && h > 0);
        assert!(x >= 0 && y >= 0);
        assert!(x + w <= pw && y + h <= ph, "{child:?} outside {parent:?}");
    }

    #[test]
    fn assistant_panel_reserves_space_and_disabled_layout_restores_it() {
        let (mut ui, widgets) = editor();
        let panel = ui.create(WidgetKind::Container, None).unwrap();
        ui.attach(widgets.column, panel).unwrap();
        for (width, height) in [(960, 600), (640, 480), (1280, 900)] {
            ui.show(panel).unwrap();
            let enabled = apply_editor_layout_with_chat(
                &mut ui,
                widgets,
                width,
                height,
                Some((panel, super::super::ai_chat_ui::PANEL_HEIGHT)),
            )
            .unwrap();
            for id in [widgets.split, widgets.status, panel] {
                assert_contained(&ui, id, widgets.column);
            }
            assert_eq!(
                ui.widget(panel).unwrap().size.unwrap().1,
                super::super::ai_chat_ui::PANEL_HEIGHT
            );
            ui.hide(panel).unwrap();
            let disabled = apply_editor_layout(&mut ui, widgets, width, height).unwrap();
            assert_eq!(
                disabled.split_height - enabled.split_height,
                super::super::ai_chat_ui::PANEL_HEIGHT + ROOT_GAP
            );
        }
    }

    #[test]
    fn adaptive_editor_keeps_inspector_actions_and_status_in_bounds_on_resize() {
        let (mut ui, widgets) = editor();
        for (width, height) in [(960, 600), (640, 480), (1280, 900), (960, 600)] {
            let layout = apply_editor_layout(&mut ui, widgets, width, height).unwrap();
            assert_eq!(layout.left_width, width * i32::from(SPLIT_RATIO) / 100);
            assert_eq!(layout.left_width + layout.right_width + SPLIT_GAP, width);
            for id in [widgets.toolbar, widgets.tabs, widgets.split, widgets.status] {
                assert_contained(&ui, id, widgets.column);
            }
            for id in [widgets.left, widgets.center] {
                assert_contained(&ui, id, widgets.split);
            }
            for id in [widgets.palette, widgets.tree, widgets.recents] {
                assert_contained(&ui, id, widgets.left);
            }
            let right_controls = [
                widgets.canvas_viewport,
                widgets.inspector,
                widgets.input,
                widgets.apply,
                widgets.toggle,
            ];
            let mut bottom = 0;
            for id in right_controls {
                assert_contained(&ui, id, widgets.center);
                let spec = ui.widget(id).unwrap();
                assert!(spec.position.unwrap().1 >= bottom);
                bottom = spec.position.unwrap().1 + spec.size.unwrap().1;
            }
            assert_eq!(ui.widget(widgets.canvas).unwrap().size, Some((720, 480)));
            let viewport = ui.widget(widgets.canvas_viewport).unwrap();
            assert!(viewport.container_scroll_vertical && viewport.container_scroll_horizontal);
            assert_eq!(
                ui.widget(widgets.column).unwrap().container_gap,
                Some(ROOT_GAP)
            );
            assert_eq!(
                ui.widget(widgets.center).unwrap().container_gap,
                Some(CENTER_GAP)
            );
        }
    }

    #[test]
    fn undersized_editor_scrolls_content_instead_of_shrinking_controls() {
        let (mut ui, widgets) = editor();
        apply_editor_layout(&mut ui, widgets, 400, 250).unwrap();
        assert!(ui.widget(widgets.center).unwrap().container_scroll_vertical);
        assert!(ui.widget(widgets.column).unwrap().container_scroll_vertical);
        assert!(
            ui.widget(widgets.canvas_viewport).unwrap().size.unwrap().1
                >= MIN_CANVAS_VIEWPORT_HEIGHT
        );
        for id in [widgets.input, widgets.apply, widgets.toggle] {
            assert!(ui.widget(id).unwrap().size.unwrap().1 >= ACTION_HEIGHT);
        }
    }

    #[test]
    fn root_fills_menu_excluded_content_without_a_fixed_native_size_floor() {
        let (mut ui, widgets) = editor();
        assert_eq!(ui.widget(widgets.column).unwrap().size, None);
        // A 600px native window has 573px content after its 27px menu.
        for height in [600, 573, 453, 573] {
            apply_editor_layout(&mut ui, widgets, 960, height).unwrap();
            let style = ui.layout_style(widgets.column).unwrap();
            assert_eq!(
                style.size.width,
                native_gui::layout::Dimension::percent(1.0)
            );
            assert_eq!(
                style.size.height,
                native_gui::layout::Dimension::percent(1.0)
            );
            assert_eq!(style.flex_grow, 1.0);
            assert_eq!(style.flex_shrink, 1.0);
            assert_eq!(
                style.min_size.height,
                native_gui::layout::Dimension::length(0.0)
            );
            assert_eq!(
                style.min_size.width,
                native_gui::layout::Dimension::length(0.0)
            );
            assert_eq!(ui.widget(widgets.column).unwrap().size, Some((960, height)));
            assert!(
                ui.widget(widgets.tabs).unwrap().size.unwrap().1
                    >= ui.min_tabs_height(widgets.tabs).ceil() as i32
            );
            let total: i32 = [widgets.toolbar, widgets.tabs, widgets.split, widgets.status]
                .into_iter()
                .map(|id| ui.widget(id).unwrap().size.unwrap().1)
                .sum();
            assert_eq!(total + 3 * ROOT_GAP, height);
            let status = ui.widget(widgets.status).unwrap();
            assert_eq!(status.position.unwrap().1 + status.size.unwrap().1, height);
            assert_contained(&ui, widgets.status, widgets.column);
        }
    }

    /// B-878: the example requests a 960x600 content area, but its menu bar
    /// lives in the non-client frame and shrinks the client below that when the
    /// window is sized before the menu exists. The shell must therefore fit the
    /// bottom bar (Apply/Toggle) and the status inside the content height it is
    /// laid out for, with the status strictly below the toggle button.
    #[test]
    fn bottom_bar_and_status_stay_inside_the_content_height() {
        let (mut ui, widgets) = editor();
        apply_editor_layout(&mut ui, widgets, 960, 600).unwrap();

        let content_height = ui.widget(widgets.column).unwrap().size.unwrap().1;
        let status = ui.widget(widgets.status).unwrap();
        let (status_y, status_h) = (status.position.unwrap().1, status.size.unwrap().1);
        // The bottom-most visible child ends exactly at the content edge.
        assert_eq!(status_y + status_h, content_height);
        for id in [widgets.toolbar, widgets.tabs, widgets.split, widgets.status] {
            let spec = ui.widget(id).unwrap();
            let bottom = spec.position.unwrap().1 + spec.size.unwrap().1;
            assert!(
                bottom <= content_height,
                "{id:?} bottom {bottom} overflows the {content_height}px content"
            );
        }

        // Toggle lives in the split's center column, so its absolute bottom is
        // the split's offset plus the center's offset plus its own bottom.
        let split = ui.widget(widgets.split).unwrap();
        let center = ui.widget(widgets.center).unwrap();
        let toggle = ui.widget(widgets.toggle).unwrap();
        let toggle_bottom = split.position.unwrap().1
            + center.position.unwrap().1
            + toggle.position.unwrap().1
            + toggle.size.unwrap().1;
        assert!(
            status_y >= toggle_bottom,
            "status (top {status_y}) overlaps the toggle button (bottom {toggle_bottom})"
        );
    }

    /// Action-row buttons keep one shared height even when a mate was
    /// pre-sized shorter (Win32 Apply Text vs. Pick background color…).
    #[test]
    fn action_row_buttons_share_one_height() {
        let (mut ui, mut widgets) = editor_on(MockBackend::with_natural_sizes());
        let row = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(row, ContainerDirection::Horizontal)
            .unwrap();
        let picker = ui
            .create(WidgetKind::Button, Some("Pick background color…"))
            .unwrap();
        ui.hide(widgets.toggle).unwrap();
        ui.attach(widgets.center, row).unwrap();
        ui.attach(row, widgets.apply).unwrap();
        ui.attach(row, picker).unwrap();
        ui.set_size(widgets.apply, 120, 40).unwrap();
        ui.set_size(picker, 220, 26).unwrap();
        widgets.toggle = row;
        widgets.toggle_row = [Some(widgets.apply), Some(picker), None];
        apply_editor_layout(&mut ui, widgets, 960, 600).unwrap();
        let apply_h = ui.widget(widgets.apply).unwrap().size.unwrap().1;
        let picker_h = ui.widget(picker).unwrap().size.unwrap().1;
        let row_h = ui.widget(row).unwrap().size.unwrap().1;
        assert_eq!(apply_h, picker_h, "Apply and picker must share one height");
        assert_eq!(apply_h, row_h, "both buttons must fill the action row");
        assert!(apply_h >= ACTION_HEIGHT);
        let apply_y = ui.widget(widgets.apply).unwrap().position.unwrap().1;
        let picker_y = ui.widget(picker).unwrap().position.unwrap().1;
        assert_eq!(apply_y, picker_y, "button tops must line up");
    }

    /// B-1561: Apply Text listed in the action row shares it, so the canvas
    /// viewport gains the full-width row Apply used to take.
    #[test]
    fn apply_in_action_row_gives_its_height_to_the_canvas() {
        let (mut ui, mut widgets) = editor_on(MockBackend::with_natural_sizes());
        apply_editor_layout(&mut ui, widgets, 960, 600).unwrap();
        let before = ui.widget(widgets.canvas_viewport).unwrap().size.unwrap().1;
        let row = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(row, ContainerDirection::Horizontal)
            .unwrap();
        let picker = ui
            .create(WidgetKind::Button, Some("Pick background color…"))
            .unwrap();
        ui.hide(widgets.toggle).unwrap();
        ui.attach(widgets.center, row).unwrap();
        ui.attach(row, widgets.apply).unwrap();
        ui.attach(row, picker).unwrap();
        widgets.toggle = row;
        widgets.toggle_row = [Some(widgets.apply), Some(picker), None];
        let layout = apply_editor_layout(&mut ui, widgets, 960, 600).unwrap();
        assert!(
            layout.canvas_viewport_height > before,
            "canvas must gain Apply's row ({before} -> {})",
            layout.canvas_viewport_height
        );
        let apply = ui.widget(widgets.apply).unwrap().size.unwrap();
        assert!(
            apply.0 < layout.right_width,
            "Apply is no longer full width"
        );
    }

    /// B-1395: the example's bottom row is a horizontal container holding the
    /// Toggle Checked button and the colour picker. Backends do not measure
    /// containers, so the row used to be fixed at `ACTION_HEIGHT` (28 px) even
    /// when its buttons were taller, and the colour picker overflowed into
    /// the status bar (GTK r5 capture). The row height now comes from its
    /// children and the status keeps its measured height.
    #[test]
    fn action_row_height_comes_from_its_children_and_stays_above_status() {
        let (mut ui, mut widgets) = editor_on(MockBackend::with_natural_sizes());
        let row = ui.create(WidgetKind::Container, None).unwrap();
        ui.set_container_direction(row, ContainerDirection::Horizontal)
            .unwrap();
        let toggle = ui
            .create(WidgetKind::Button, Some("Toggle Checked"))
            .unwrap();
        let picker = ui
            .create(WidgetKind::Button, Some("Pick background color…"))
            .unwrap();
        // The fixture's single-leaf toggle is replaced by the example's row.
        ui.hide(widgets.toggle).unwrap();
        ui.attach(widgets.center, row).unwrap();
        ui.attach(row, toggle).unwrap();
        ui.attach(row, picker).unwrap();
        widgets.toggle = row;
        widgets.toggle_row = [Some(toggle), Some(picker), None];
        let natural_button = MockBackend::mock_natural_size(ui.widget(picker).unwrap())
            .unwrap()
            .1;
        assert!(
            natural_button > ACTION_HEIGHT,
            "fixture must be taller than the floor"
        );
        for (width, height) in [(960, 600), (1280, 900)] {
            apply_editor_layout(&mut ui, widgets, width, height).unwrap();
            let row_spec = ui.widget(row).unwrap();
            assert!(row_spec.size.unwrap().1 >= natural_button);
            let split = ui.widget(widgets.split).unwrap();
            let center = ui.widget(widgets.center).unwrap();
            let row_bottom = split.position.unwrap().1
                + center.position.unwrap().1
                + row_spec.position.unwrap().1
                + row_spec.size.unwrap().1;
            let status = ui.widget(widgets.status).unwrap();
            assert!(
                status.position.unwrap().1 >= row_bottom,
                "status overlaps the action row ({row_bottom})"
            );
            assert_eq!(
                status.position.unwrap().1 + status.size.unwrap().1,
                height,
                "status ends at the content edge"
            );
        }
    }

    #[test]
    fn zero_height_native_toolbar_hides_chrome_slot_and_drops_gap() {
        let (mut ui, widgets) = editor_on(MockBackend::with_natural_sizes());
        ui.backend_mut()
            .set_natural_size_override(widgets.toolbar, (0, 0));
        apply_editor_layout(&mut ui, widgets, 960, 600).unwrap();

        assert!(
            ui.is_visible(widgets.toolbar),
            "chrome toolbar must stay visible so macOS does not hide NSToolbar (B-1692)"
        );
        let tabs = ui.widget(widgets.tabs).unwrap();
        assert_eq!(
            tabs.position.unwrap().1,
            0,
            "tabs start at top when native toolbar lives in window chrome"
        );
        let status = ui.widget(widgets.status).unwrap();
        assert_eq!(
            status.position.unwrap().1 + status.size.unwrap().1,
            600,
            "status bar stays flush at bottom edge"
        );
        let split = ui.widget(widgets.split).unwrap();
        let total = tabs.size.unwrap().1 + split.size.unwrap().1 + status.size.unwrap().1;
        assert_eq!(total + 2 * ROOT_GAP, 600);
    }
}
