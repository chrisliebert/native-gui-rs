# Part V — Case Studies

*Reader's note: this short page introduces the part.*

![The TODO board: the smallest complete application in the case-study family](../../docs/screenshots/windows/apps/gui_todo_board.png)
*Figure P5.1: The TODO board — the smallest complete application in the case-study family (gui_todo_board; Windows Win32).*

Documentation explains parts; architecture shows assemblies. Part V follows five
complete applications from requirements to shipped example, each built with the
patterns from Part II and each exercising a different corner of the library:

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
headless walkthrough → lessons.** The `examples/common/` pattern — one
backend-agnostic core, thin `gui_*` and `mock_*` entry points — is the architecture
every one of these applications converges on; by the end of the part you will be
able to apply it to your own product.

**Chapters in this part:**

- [Chapter 29: Case Study: A File Manager](ch-29-file-manager.md)
- [Chapter 30: Case Study: A Paint App](ch-30-paint-app.md)
- [Chapter 31: Case Study: A Photo Gallery](ch-31-photo-gallery.md)
- [Chapter 32: Case Study: The WYSIWYG Builder](ch-32-wysiwyg-builder.md)
- [Chapter 33: Migrating from Webview Shells and Toolkits](ch-33-migrating-from-webviews.md)
