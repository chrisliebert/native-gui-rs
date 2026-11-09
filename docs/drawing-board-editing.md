# Drawing Board editing

- **Image → Crop to selection** uses the Select-tool marquee. No selection reports an error.
- **Image → Resize…** accepts `width x height` in pixels (1–8192 per dimension), scales pixels with Triangle filtering, and scales live text origins. Font sizes remain unchanged.
- **Image → Rotate** offers clockwise/counterclockwise 90° and 180°. An active pixel selection rotates in place (pixels outside the canvas are clipped); otherwise the entire canvas, including live text, rotates. Undo restores dimensions, pixels, and text source.
- **Text**: click the canvas, type, then Enter or click elsewhere on the canvas to commit a live text object. Select or Text can click an existing object; drag to move, Enter to edit its string, Delete/Backspace to remove it. Escape cancels an active edit. Movement, committed edits, font changes, and deletion are undoable.
- **Tools → Font…** seeds the native font chooser from the active/selected text or the current default. Acceptance stores family, size, bold, and italic; cancellation changes nothing. Unsupported backends report a notice. Glyphs still use the built-in bitmap rasterizer, not system-font shaping; family is retained as metadata and influences monospace layout.
- **Fill** remains in the toolbar (F / Ctrl+6). It changes the raster layer, including alpha, underneath live text without flattening or deleting objects.
- **File → New transparent canvas** starts with alpha zero. **Image → Clear to transparent** clears pixels and text (undoable). Eraser removes raster alpha. The **Alpha** toolbar control sets primary-color alpha from 0 to 255, including Fill and new text. A checkerboard previews transparency but is never saved.
- **File → Import…** stamps an image at the pixel selection's origin, or (0,0), without changing the current document path. It is undoable; PNG alpha is composited correctly.
- **File → Export…** writes a composited copy without changing the current path or dirty state. PNG, JPEG, GIF, BMP, and WebP use the already-enabled image encoders. PNG preserves alpha; JPEG flattens onto white. Native file choosers have a typed-path fallback.

Text remains editable **in-session**, including after Save/Export and undo/redo. Image formats are flattened representations: reopening a saved PNG/JPEG (or another image format) does **not** recover text objects. No layered document format is introduced here.
