# Markdown editor tools

The editor keeps one live Markdown source control; it does not add a split
preview, page-layout engine, or another parser dependency.

- **Edit:** Find (Ctrl+F), Replace (Ctrl+H), Go to Line (Ctrl+G), Copy as HTML.
  Find wraps, with optional case sensitivity (ASCII case folding); replacements
  are undoable. Copy as HTML puts the generated HTML source on the text clipboard.
- **View:** heading outline with click-to-jump, zoom (50–300%), built-in spell
  checking. Reading time uses 200 words/minute; the footer also counts selected
  words. Native selection is read before editing commands and on watch ticks.
- **Lists:** Enter continues bullets, numbers, tasks, and quotes; an empty item
  ends the list. Tab/Shift+Tab nest/outdent list items. Format also provides
  Indent/Outdent List Item (Ctrl+]/Ctrl+[).
- **Insert:** basic Markdown table rows and columns, and Paste Image. A clipboard
  screenshot is saved as a numbered PNG beside a saved document and linked with
  a relative Markdown path; untitled documents use the app-data pasted folder.
- **File:** Export HTML uses the existing Markdown parser; Print / Save as PDF
  opens generated HTML in the OS handler and asks the browser to print. The
  handler must support HTML/JavaScript and printing. Images reference the source
  directory via an encoded file URL; HTML exports do not bundle image assets.
  Raw Markdown HTML is deliberately passed through, not sanitised.
- Saved documents autosave after two quiet 2-second watch ticks. Unsaved new
  documents do not autosave. Clean files reload when disk metadata changes;
  dirty files prompt first. Declining reload disables autosave to avoid silently
  overwriting outside changes. Explicit Save can still overwrite. Missing files
  are not automatically reloaded. Carets are restored when a document reopens.
  Zoom, spell-check and autosave toggles are session settings.

## Native support

NSTextView uses continuous spell checking; Windows RichEdit uses the OS's
`IMF_SPELLCHECKING` option where available. GTK4's GtkTextView has no built-in
spell checker, so the command reports that limitation rather than adding a
spell/dictionary dependency. Clipboard images, file dialogs, timers, and the OS
HTML handler depend on backend support. Native Cocoa/Win32 code can be
cross-checked on Linux, but interactive spell checking, screenshot paste and
print dialogs still need tests on those operating systems.

## Large files

Analysis spans are cached/shared, undo stores patches rather than document
snapshots, and native text edits use a UTF-8-safe common-prefix/suffix diff.
Ordinary paragraph edits reparse only their dirty block and shift subsequent
spans. Changes to ambiguous block structures/reference definitions fall back to
a full parse for correctness. No full document copy or parse is introduced for
caret/status refresh; the native selection is polled on quiet ticks/commands,
not every keystroke. The native text event itself and restyling still have costs
proportional to document/spans size; this is not virtualised editing.

Regression coverage lives in `showcase_editor_tours` (including embedded
`markdown_core` unit tests) and `mock_markdown_editor`.
