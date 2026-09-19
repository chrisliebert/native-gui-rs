# Accessibility evidence

Runtime accessibility evidence (AT-SPI on Linux today; UIA and NSAccessibility
artifacts belong here when their lanes capture them) that backs the CAP-001
claims. These are run evidence, not normative documentation: the capabilities
themselves are documented in [widget-reference.md](../widget-reference.md) and
[widget-expansion-roadmap.md](../widget-expansion-roadmap.md), and the capture
workflow lives in [testing-matrix.md](../testing-matrix.md).

| Artifact | Lane | Backs |
|---|---|---|
| [gtk-atspi-2026-09-19.txt](gtk-atspi-2026-09-19.txt) | Linux / GTK4 (XFCE4/X11 session) | B-205 `CAP-001b` — accessible names/descriptions on the GTK lane (including the empty-text-button fix), the `GtkDrawingArea` limit now reported as a typed `UnsupportedCapability` (B-499), and the application-name fix so the bus no longer announces the apps as "Unnamed" (B-500) |

Regenerate with `scripts/atspi_dump.py`, which walks the accessibility bus with
`python3-pyatspi` (install `python3-pyatspi`; needs a running session bus with
at-spi2-core and a real display):

```console
cargo build --features gtk-backend --example gui_access --example gui_paint
GDK_BACKEND=x11 ./target/debug/examples/gui_access &
python3 scripts/atspi_dump.py --window "Accessibility inspector" --out tree.txt
```

`python3 scripts/atspi_dump.py --list-apps` shows what is on the bus, and
`--depth N` bounds large trees.
