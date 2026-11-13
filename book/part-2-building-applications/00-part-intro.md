# Part II — Building Applications

*Reader's note: this short page introduces the part.*

Part II is the working half of the book. It assumes you have read Part I — or at
least Chapters 3 and 4 — and takes you through every application-facing subsystem in
the order a real application needs them:

- **Chapter 6** takes apart the notepad example (`gui_text_editor`), a small but
  complete application, from its plain-Rust core to its native shell.
- **Chapter 7** covers the bootstrap (`app::run`, `App`, `Routes`, `Bindings`) that
  every modern example uses.
- **Chapter 8** is about time: state, reactive signals, lifecycle, and the layout
  engine.
- **Chapter 9** is the event system in full — the largest and most important chapter
  for day-to-day correctness.
- **Chapters 10 and 11** cover menus, shortcuts, dialogs, pickers, and close
  interception.
- **Chapter 12** handles theming, styling, and stock art.
- **Chapter 13** is data: lists, trees, grids, and their models.
- **Chapter 14** is the escape hatch: canvas scenes, raster surfaces, and custom
  painting.
- **Chapters 15 and 16** finish the application with background work, persistence,
  and settings.
- **Chapters 36 and 37** get the app out the door: packaging and distribution for
  each platform, and making sure people who use screen readers or keyboards can use
  what you built.

Every chapter teaches through code that exists in `apps/native-gui-examples/examples/`
(referenced throughout as `examples/...`) and names the file it draws from, so you can
run the thing you just read about. When a chapter mentions a difference between
backends, it appears as a **Platform note**; when a capability is partial, as an
**Honesty** note with its backlog ID.

**Chapters in this part:**

- [Chapter 6: Anatomy of a Real App: Notepad](ch-06-notepad-walkthrough.md)
- [Chapter 7: App Bootstrap and Typed Routing](ch-07-app-bootstrap-and-routing.md)
- [Chapter 8: State, Lifecycle, and Layout](ch-08-state-lifecycle-layout.md)
- [Chapter 9: Events and Input](ch-09-events-and-input.md)
- [Chapter 10: Menus, Shortcuts, and Context Menus](ch-10-menus-and-shortcuts.md)
- [Chapter 11: Dialogs, Pickers, and Modals](ch-11-dialogs-and-modals.md)
- [Chapter 12: Themes, Styling, and Stock Art](ch-12-themes-styling-artprov.md)
- [Chapter 13: Data Widgets: Lists, Trees, and Grids](ch-13-data-widgets.md)
- [Chapter 14: Canvas, Surfaces, and Custom Painting](ch-14-canvas-and-painting.md)
- [Chapter 15: Background Work and Async UI](ch-15-background-work.md)
- [Chapter 16: Persistence and Settings](ch-16-persistence-settings.md)
- [Chapter 36: Packaging, Distribution, and Shipping](ch-36-packaging-and-shipping.md)
- [Chapter 37: Accessibility](ch-37-accessibility.md)
