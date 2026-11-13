# Part I — Foundations

*Reader's note: this short page introduces the part. The chapters follow in order.*

Part I is the part you read once and return to. It answers three questions before you
write a line of application code:

1. **Why does this library exist?** Chapter 1 makes the case for native controls
   with measured evidence, and states where webviews and custom renderers
   are the better choice.
2. **Where does it sit?** Chapter 2 maps the Rust GUI landscape into four families
   and places Native GUI on that map. Two things set it apart: a fixed list of widget
   kinds that every backend must handle (rather than an open-ended toolkit), and a
   headless Mock lane that runs the whole app with no screen.
3. **How does it work?** Chapter 3 gets a window on screen; Chapters 4 and 5 take the
   architecture and the widget model apart far enough that every later chapter has
   an anchor.

If you are an application developer, read all five chapters before Part II. If you
are evaluating the project, Chapters 1 and 2 stand alone. If you are a contributor,
you will reread Chapters 4 and 5 constantly — they are the shared vocabulary of every
design discussion in this project.

**What you will be able to do after this part:** explain why native controls are
worth their constraint (with the measured trade-offs); sketch the library's layers
from memory; create, configure, attach, and inspect widgets on the
Mock lane; and decide knowingly whether the native path fits your product. Budget
roughly ninety minutes for reading, plus hands-on time for Chapter 3's exercises.

**Chapters in this part:**

- [Chapter 1: Why Native](ch-01-why-native.md)
- [Chapter 2: The Rust GUI Landscape](ch-02-rust-gui-landscape.md)
- [Chapter 3: Hello, Window](ch-03-hello-window.md)
- [Chapter 4: The Architecture: One Model, Four Desktop Lanes](ch-04-architecture.md)
- [Chapter 5: The Widget Model](ch-05-widget-model.md)
