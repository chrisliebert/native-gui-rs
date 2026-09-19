//! Golden sample for the MCP `ui_snippet` tool (B-284).
//!
//! The block between the two markers below is **generated** — it is the output
//! of `ngrs-mcp --tool ui_snippet` for
//! `tools/mcp/tests/fixtures/ui_snippet_demo_spec.json`, and the unit test in
//! `tools/mcp/src/authoring.rs` fails when the two drift (regenerate with the
//! tool instead of editing the block by hand). Because CI type-checks every
//! example with default features, this file is also the proof that a generated
//! snippet compiles unmodified.

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{Ui, WidgetKind};

fn main() {
    let mut ui = Ui::new(MockBackend::default());

    // >>> ui_snippet (generated)
    native_gui_rs::ui! { ui =>
        window root: "Widget playground" => {
            container form (direction: horizontal): {
                label greeting: "Hello from ui_snippet",
                text_input name: "Ada",
                checkbox newsletter (checked: true): "Send me release notes",
            },
            container actions: {
                button go: "Run",
                slider zoom (value: 7),
                progress_bar progress,
            },
            any grid: [WidgetKind::DataGrid],
        }
    }
    // <<< ui_snippet (generated)

    ui.show(root).expect("show the playground window");
    println!(
        "ui_snippet golden example: {root:?} + {} widgets",
        ui.widget_count()
    );
}
