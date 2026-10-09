# Exporting a design from the WYSIWYG editor

The WYSIWYG editor can turn the current design into a Rust source file or a
small runnable native-gui project. The workflow uses the editor's existing
`.native-gui-design.json` document model and validator; it does not define a second
design schema.

## Export workflow

1. Edit the design in the existing designer. File > Save and File > Open keep
   the versioned design document, and Edit > Undo/Redo plus the live preview
   continue to use the same editor shell.
2. Choose **File > Export Rust source…** or **File > Export runnable project…**.
   Select an existing destination folder in the native folder chooser.
3. Review the confirmation dialog. It names the destination, lists every file
   that will be written, and displays diagnostics for capabilities that cannot
   be projected to portable `Ui` operations.
4. Confirm to write, or cancel without changing files. Existing destination
   files/projects are refused; the exporter never silently replaces them.
   Export errors are reported in the editor status line.
   If rollback also fails, that error names each residual path and cleanup
   failure after the original cause. Inspect those paths before retrying;
   a failed export is never reported as success.

The editor reserves space for the inspector, text input, Apply/Toggle buttons,
and status at its 960x600 startup size and recalculates that layout on resize.
The full-resolution canvas scrolls inside its own viewport without changing
design coordinates. At smaller sizes, oversized editor panes scroll rather
than shrinking or hiding controls.

Rust export creates `<design-name>.rs`. Project export creates a new
`<design-name>/` folder containing:

```text
Cargo.toml
README.md
design.native-gui-design.json
src/main.rs
```

The standalone `.rs` file imports the `native-gui` crate and is intended as
`src/main.rs` in an existing application; it does not include a manifest. Use
**Export runnable project…** when you want the checkout-local `Cargo.toml`,
backend feature declarations, and run instructions generated alongside it.

The design name is normalized to a safe lowercase Rust package/folder name.
The generated application builds the same widget tree on Mock by default and
selects the native backend when built with the matching feature. The project
README lists the GTK4, Win32, and Cocoa feature commands. Export only writes
text files: it does not execute commands found in a design, install
dependencies, or launch the generated project.

## Checkout-local dependency

`Cargo.toml` points at the Native GUI checkout from which the export was made. The
generated project and README state this explicitly: native-gui is not treated as an
available crates.io dependency. Keep that checkout at the recorded path or
edit the `native-gui` path dependency if you move the project or use another
checkout. This is a local development export, not a self-contained published
package.

## Capability diagnostics

Generated code follows the same parent-first create, property-set, attach, and
show pipeline as the designer's live preview. Design fields without a matching
portable operation are left in the saved JSON and called out before export;
currently this includes radio `groupName`, split-pane `splitRatio`, flow-layout
flex/gap/padding/margin data, explicit flow geometry, and sibling `z` orders
that differ from document order. The corresponding preview/export omission is
not silently represented as native parity. Review those diagnostics before
using the generated app.

## Verification

The scoped export tests round-trip and validate the design document, compare
the generated statements with the Mock preview's tree/properties, compile and
run an exported checkout-local project with default features, and exercise
escaping, schema/property errors, collision refusal, and filesystem failure
reporting:

```sh
cargo test --test design_export
cargo check --example gui_wysiwyg_editor
cargo check --example gui_wysiwyg_editor --features gtk-backend
```
