//! Minimal Slint comparator app (BIZ-003, B-1655).
//!
//! One empty window titled `Benchmark Comparator` (640x480) so release
//! binary size, time-to-window, and post-show working set compare with the
//! native-gui `gui_widget_window` example.

slint::slint! {
    #[edition = "1.19"]
    export component Empty inherits Window {
        title: "Benchmark Comparator";
        preferred-width: 640px;
        preferred-height: 480px;
    }
}

fn main() {
    Empty::new().expect("create window").run().expect("run");
}
