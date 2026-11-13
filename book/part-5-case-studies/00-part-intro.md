# Part V — Case Studies

*Reader's note: this short page introduces the part.*

Learning the parts of a bicycle is not the same as riding one. Part V puts the
pieces together. Each chapter follows one complete app, from "what does it need to
do?" to a runnable example in the repository, and each one pushes on a different
corner of the library:

- **Chapter 29 — A File Manager.** A three-phase epic: browsing core, tabs and
  folder trees, then context menus, drag-and-drop, and dual panes. This is the
  deepest case study: it drove real library work (tree items, multi-select, context
  menus, drag-and-drop, confirm dialogs) and shows how feature gaps become backlog
  items and then capabilities.
- **Chapter 30 — A Paint App.** Canvas, raster surfaces, and the boundary between a
  retained scene and raw pixels.
- **Chapter 31 — A Photo Gallery.** Large lists, thumbnail flows, and layout at
  scale.
- **Chapter 32 — The WYSIWYG Builder.** The project's most ambitious desktop
  application: a visual designer built with the library it designs for, with typed
  commands, undo/redo, and a versioned document format.
- **Chapter 33 — Migrating.** What moving from a webview shell — or from wxWidgets,
  Qt, or GTK idioms — actually looks like, using the project's audit documents as a
  translation table.

Each case study follows the same arc: **requirements → shared core → native shell →
headless walkthrough → lessons.** The headless walkthrough is a `mock_*` program that
plays the app's scenarios on Mock, with no window, and prints PASS or FAIL. The `apps/native-gui-examples/examples/common/` pattern — one
backend-agnostic core, thin `gui_*` and `mock_*` entry points — is the architecture
every one of these applications converges on; by the end of the part you will be
able to apply it to your own product.

**Chapters in this part:**

- [Chapter 29: Case Study: A File Manager](ch-29-file-manager.md)
- [Chapter 30: Case Study: A Paint App](ch-30-paint-app.md)
- [Chapter 31: Case Study: A Photo Gallery](ch-31-photo-gallery.md)
- [Chapter 32: Case Study: The WYSIWYG Builder](ch-32-wysiwyg-builder.md)
- [Chapter 33: Migrating from Webview Shells and Toolkits](ch-33-migrating-from-webviews.md)
