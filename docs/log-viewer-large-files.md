# Log Viewer large-file windows

The viewer opens at EOF instead of replaying the whole log. It scans backward
in 4 KiB chunks to find the last 256 complete physical lines, then reads forward
and follows appends. An unterminated suffix is retained as a bounded partial
line; it is not displayed until its newline arrives. Rotation and truncation
reseed from the replacement file's tail as well.

The toolbar supports:

- **Start**: the first 256 complete physical lines.
- **Older**: up to 256 lines immediately before the current window.
- **Newer**: up to 256 lines immediately after the current window.
- **Tail**: the latest 256 lines, then live following (also resumes Pause).

Browsing does not keep consuming appends. Navigation can load a page even while
paused. At the start/end boundaries the current edge page remains available.
The status bar shows file size, loaded byte range, and browsing/following mode.
Severity and literal-text filters apply only to the loaded window, not the
entire file. All loaded entries are available in the scrollable rows area.
Multiline continuations may combine several physical lines into one entry.

There is no full-file read, mmap, or full-file line index. File-size-independent
storage consists of the bounded 256-entry model, 4 KiB input/scan buffers,
256 physical-line start offsets, a bounded partial line, and the existing
bounded worker queue/chunk of decoded frames. Oversized/invalid lines retain
the existing explicit rejection behavior. Initial and navigated windows use
cancellable queue backpressure so a slow consumer cannot silently lose a page;
live bursts still report explicit queue losses. A very long physical line can
require scanning many chunks (possibly back to byte zero), but never requires
keeping that line or those chunks in memory together.

Regression coverage: `cargo test --offline -p native-gui-examples --test log_viewer`.
The tests include a 60,000-line / 2.52 MB log, a sparse file exceeding 4 GiB,
page boundaries, appends, partial UTF-8, oversized suffixes, large-file resets,
paused navigation, full-queue cancellation, and mock-shell toolbar events.
