# Root cleanup -- 2026-10-05

Images relocated out of the repository root on 2026-10-05 so the root holds
only project-level files. Nothing here is referenced by code, scripts, the
screenshot gallery (`docs/screenshots/manifest.json`), or documentation;
`git log` keeps the full history for every file.

## `test_*.png` -- Win32 capture-debugging artifacts

Seventeen one-off captures produced in a single Win32 session on 2026-10-03
while developing the screenshot-capture paths around B-577 and the B-704
CSV-editor work (BitBlt, `PrintWindow` / `WM_PRINT` variants, recursive and
thread copies, physical vs logical tabs). They were swept into commits
`b2df230`, `85d85a2`, `f115965`, and `655c132` by repository-wide `git add`
and never referenced afterwards; they are kept only as a record of the
capture-method experiments.

| File | Experiment |
|---|---|
| `test_bitblt.png` | `BitBlt` window capture |
| `test_force_fore.png` | `ForceForegroundWindow` + capture |
| `test_front_dc.png` | front DC capture |
| `test_recursive.png` | recursive child-window capture |
| `test_screen_direct.png` | direct screen capture |
| `test_thread_copy.png` | render-thread copy capture |
| `test_pw_0.png` .. `test_pw_3.png` | `PrintWindow` flag variants |
| `test_tabs.png`, `test_tabs_physical.png`, `test_tab_direct_pw.png`, `test_tab_wmprint.png` | tab-strip capture experiments |
| `test_gui_artprov.png`, `test_gui_widget_combo_box.png`, `test_gui_widget_theme.png` | example-window probe captures |

## `logo.svg`, `mark.svg` -- duplicate brand assets

Byte-identical copies of the canonical brand artwork in
`docs/screenshots/brand/` (there, `logo.svg` and `mark.svg` currently hold the
same contents; see `docs/business/brand-guidelines.md` section 5.3). The root
copies predate the 2026-09 documentation reorganization and are preserved here
rather than deleted; the canonical files remain authoritative for all uses.

Both groups can be deleted outright if the raw-file history is ever judged
unnecessary -- no live consumer points at them.
