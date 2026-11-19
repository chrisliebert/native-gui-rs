//! Wrapping flow layout for GTK containers (`ContainerWrap::Wrap`, B-1481).
//!
//! GTK4 boxes never wrap, so a container that asks for wrapping swaps its
//! `GtkBoxLayout` for this layout manager. Children keep their natural size
//! along the main axis and move to a new line (or column) when the next one
//! would overflow, the same way the shared flex layout and Win32 wrap them.

use gtk::glib;
use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk4 as gtk;
use std::cell::Cell;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct WrapLayout {
        pub(super) vertical: Cell<bool>,
        pub(super) reverse: Cell<bool>,
        pub(super) spacing: Cell<i32>,
        /// Main-axis extent of the last allocation. Parents such as
        /// `GtkScrolledWindow` measure the cross axis without a for-size, so
        /// the line count is taken from the width the row really received.
        pub(super) last_extent: Cell<i32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for WrapLayout {
        const NAME: &'static str = "NativeGuiWrapLayout";
        type Type = super::WrapLayout;
        type ParentType = gtk::LayoutManager;
    }

    impl ObjectImpl for WrapLayout {}

    impl LayoutManagerImpl for WrapLayout {
        fn request_mode(&self, _widget: &gtk::Widget) -> gtk::SizeRequestMode {
            if self.vertical.get() {
                gtk::SizeRequestMode::WidthForHeight
            } else {
                gtk::SizeRequestMode::HeightForWidth
            }
        }

        fn measure(
            &self,
            widget: &gtk::Widget,
            orientation: gtk::Orientation,
            for_size: i32,
        ) -> (i32, i32, i32, i32) {
            let main = self.main_orientation();
            let spacing = self.spacing.get().max(0);
            let children = visible_children(widget);
            if children.is_empty() {
                return (0, 0, -1, -1);
            }
            if orientation == main {
                // Main axis: wrapping lets the container shrink to its widest
                // child; its natural size keeps every child on one line.
                let mut minimum = 0;
                let mut natural = 0;
                for (index, child) in children.iter().enumerate() {
                    let (child_min, child_nat, _, _) = child.measure(main, -1);
                    minimum = minimum.max(child_min);
                    natural += child_nat + if index > 0 { spacing } else { 0 };
                }
                (minimum, natural, -1, -1)
            } else {
                let extent = if for_size >= 0 {
                    for_size
                } else if self.last_extent.get() > 0 {
                    self.last_extent.get()
                } else {
                    self.measure(widget, main, -1).1
                };
                let lines = self.lines(&children, extent);
                let cross: i32 = lines.iter().map(|line| line.cross).sum::<i32>()
                    + spacing * (lines.len() as i32 - 1).max(0);
                (cross, cross, -1, -1)
            }
        }

        fn allocate(&self, widget: &gtk::Widget, width: i32, height: i32, _baseline: i32) {
            let vertical = self.vertical.get();
            let spacing = self.spacing.get().max(0);
            let children = visible_children(widget);
            let (extent, cross_extent) = if vertical {
                (height, width)
            } else {
                (width, height)
            };
            let lines = self.lines(&children, extent);
            let previous = self.last_extent.replace(extent);
            if previous != extent {
                let previous_lines = if previous > 0 {
                    self.lines(&children, previous).len()
                } else {
                    self.lines(
                        &children,
                        self.measure(widget, self.main_orientation(), -1).1,
                    )
                    .len()
                };
                if previous_lines != lines.len() {
                    // The line count changed with the new width: ask the
                    // parents for a new cross size once this pass is done.
                    let weak = widget.downgrade();
                    glib::idle_add_local_once(move || {
                        if let Some(widget) = weak.upgrade() {
                            widget.queue_resize();
                        }
                    });
                }
            }
            let total_cross: i32 = lines.iter().map(|line| line.cross).sum::<i32>()
                + spacing * (lines.len() as i32 - 1).max(0);
            let span = cross_extent.max(total_cross);
            let mut cross_pos = 0;
            for line in &lines {
                // WrapReverse stacks the lines from the far cross edge.
                let line_pos = if self.reverse.get() {
                    span - cross_pos - line.cross
                } else {
                    cross_pos
                };
                let mut main_pos = 0;
                for &(child_index, main_size) in &line.items {
                    let child = &children[child_index];
                    let (x, y, w, h) = if vertical {
                        (line_pos, main_pos, line.cross, main_size)
                    } else {
                        (main_pos, line_pos, main_size, line.cross)
                    };
                    child.size_allocate(&gtk::Allocation::new(x, y, w, h), -1);
                    main_pos += main_size + spacing;
                }
                cross_pos += line.cross + spacing;
            }
        }
    }

    pub(super) struct Line {
        /// `(child index, main-axis size)` for each child on the line.
        pub(super) items: Vec<(usize, i32)>,
        pub(super) cross: i32,
    }

    impl WrapLayout {
        pub(super) fn main_orientation(&self) -> gtk::Orientation {
            if self.vertical.get() {
                gtk::Orientation::Vertical
            } else {
                gtk::Orientation::Horizontal
            }
        }

        /// Breaks the children into lines that fit `extent` on the main axis.
        pub(super) fn lines(&self, children: &[gtk::Widget], extent: i32) -> Vec<Line> {
            let main = self.main_orientation();
            let cross_orientation = if self.vertical.get() {
                gtk::Orientation::Horizontal
            } else {
                gtk::Orientation::Vertical
            };
            let spacing = self.spacing.get().max(0);
            let mut lines: Vec<Line> = Vec::new();
            let mut used = 0;
            for (index, child) in children.iter().enumerate() {
                let (child_min, child_nat, _, _) = child.measure(main, -1);
                let size = if extent > 0 {
                    child_nat.min(extent).max(child_min)
                } else {
                    child_nat
                };
                let starts_line = match lines.last() {
                    None => true,
                    Some(line) => {
                        !line.items.is_empty() && extent > 0 && used + spacing + size > extent
                    }
                };
                if starts_line {
                    lines.push(Line {
                        items: Vec::new(),
                        cross: 0,
                    });
                    used = size;
                } else {
                    used += spacing + size;
                }
                let (_, cross_nat, _, _) = child.measure(cross_orientation, size);
                let line = lines.last_mut().expect("a line was just pushed");
                line.items.push((index, size));
                line.cross = line.cross.max(cross_nat);
            }
            lines
        }
    }

    fn visible_children(widget: &gtk::Widget) -> Vec<gtk::Widget> {
        let mut children = Vec::new();
        let mut next = widget.first_child();
        while let Some(child) = next {
            next = child.next_sibling();
            if child.should_layout() {
                children.push(child);
            }
        }
        children
    }
}

glib::wrapper! {
    /// Layout manager that wraps a container's children onto new lines.
    pub struct WrapLayout(ObjectSubclass<imp::WrapLayout>)
        @extends gtk::LayoutManager;
}

impl WrapLayout {
    pub(crate) fn new(orientation: gtk::Orientation, spacing: i32, reverse: bool) -> Self {
        let layout: Self = glib::Object::new();
        layout.set_orientation(orientation);
        layout.set_spacing(spacing);
        layout.imp().reverse.set(reverse);
        layout
    }

    pub(crate) fn orientation(&self) -> gtk::Orientation {
        self.imp().main_orientation()
    }

    pub(crate) fn set_orientation(&self, orientation: gtk::Orientation) {
        self.imp()
            .vertical
            .set(orientation == gtk::Orientation::Vertical);
        self.layout_changed();
    }

    pub(crate) fn spacing(&self) -> i32 {
        self.imp().spacing.get()
    }

    pub(crate) fn set_spacing(&self, spacing: i32) {
        self.imp().spacing.set(spacing.max(0));
        self.layout_changed();
    }
}
