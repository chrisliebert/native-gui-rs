# Part I — Foundations

*Reader's note: this short page introduces the part. The chapters follow in order.*

![A native window with genuine OS controls](../../docs/screenshots/blog/native-window.png)
*Figure P1.1: A native window with genuine operating-system controls — the book's starting claim (authored card; Windows Win32 capture).*

Part I is the part you read once and return to. It answers three questions before you
write a line of application code:

1. **Why does this library exist?** Chapter 1 makes the case for native controls
   with measured evidence, and states honestly where webviews and custom renderers
   are the better choice.
2. **Where does it sit?** Chapter 2 maps the Rust GUI landscape into four families
   and places `native-gui-rs` — with its closed vocabulary and its headless Mock
   lane — precisely on the map.
3. **How does it work?** Chapter 3 gets a window on screen; Chapters 4 and 5 take the
   architecture and the widget model apart far enough that every later chapter has
   an anchor.

If you are an application developer, read all five chapters before Part II. If you
are evaluating the project, Chapters 1 and 2 stand alone. If you are a contributor,
you will reread Chapter 4 and 5 constantly — they are the shared vocabulary of every
design discussion in this project.

**What you will be able to do after this part:** explain why native controls are
worth their constraint (with the measured trade-offs); read the layered architecture
without looking at a diagram; create, configure, attach, and inspect widgets on the
Mock lane; and decide knowingly whether the native path fits your product. Budget
roughly ninety minutes for reading, plus hands-on time for Chapter 3's exercises.

**Chapters in this part:**

- [Chapter 1: Why Native](ch-01-why-native.md)
- [Chapter 2: The Rust GUI Landscape](ch-02-rust-gui-landscape.md)
- [Chapter 3: Hello, Window](ch-03-hello-window.md)
- [Chapter 4: The Architecture: One Model, Four Lanes](ch-04-architecture.md)
- [Chapter 5: The Widget Model](ch-05-widget-model.md)
