---
name: pen-test
description: 'Execute penetration testing, adversarial input/IPC injection, format fuzzing, resource exhaustion chaos testing, and exploit prevention audits across Native GUI core and native backends (Win32, GTK, Cocoa).'
argument-hint: '[scope, e.g. "full pentest", "win32 ipc fuzzing", "dnd/clipboard injection", "image bomb testing"]'
---

# Penetration Testing & Exploit Prevention Skill

Executes systematic penetration testing, adversarial payload injection, format fuzzing, and resource-exhaustion stress testing across `native-gui` core and native platform backends. Designed to identify exploitable edge cases, IPC vulnerabilities, memory corruption risks, and denial-of-service vectors before release.

---

## Threat Model & Attack Surfaces

Native desktop libraries bridge untrusted application inputs directly to operating system kernel/GUI subsystems. The primary attack surfaces for Native GUI are:

```mermaid
flowchart TD
    Ext["External Attack Surfaces"] --> M1["1. Asset & Format Ingestion<br/>(Image bombs, rich text, JSON ASTs)"]
    Ext --> M2["2. IPC & Native Messaging<br/>(Win32 WM_*, GTK D-Bus, Cocoa Pasteboard)"]
    Ext --> M3["3. Drag & Drop / Clipboard<br/>(URI path traversal, MIME confusion, COM handles)"]
    Ext --> M4["4. OS Resource Exhaustion<br/>(GDI/USER handle exhaustion, modal reentrancy)"]
    Ext --> M5["5. Tooling & MCP Interfaces<br/>(Command injection, path traversal in stdio servers)"]
```

1. **Asset & Format Ingestion**: Malicious image files (decompression bombs, malformed EXIF/color profiles), deeply nested declarative layout trees, and rich-text markup parsing.
2. **IPC & Window Message Injection**: Unprivileged or cross-process window messages (`SendMessageW`/`PostMessageW`) exploiting window procedures, reentrant layout invalidation, or message filter bypasses.
3. **Drag & Drop / Clipboard Injection**: Malformed `file://` URIs, directory traversal (`../../`), UNC path smuggling (`\\host\share`), custom MIME payload spoofing, and COM `IDropTarget`/`STGMEDIUM` reference leaks.
4. **OS Resource Exhaustion (DoS)**: GDI and USER handle leaks on Windows (10,000 handle OS quota), message queue flooding, and nested modal loop deadlocks.
5. **Tooling & MCP Protocols**: Input path traversal or command injection via stdio JSON-RPC MCP servers (`tools/mcp`, the `native-gui-mcp` crate).

---

## Step-by-Step Penetration Testing Workflow

### Step 1: Preflight Verification
Confirm baseline integrity before running adversarial tests:
```bash
python scripts/check_all.py
cargo test --lib
cargo check --examples
```

---

### Step 2: Content Parsing & Asset Ingestion Pentest

1. **Image Decompression Bomb Verification**:
   - Verify that all image decoders reject or clamp decompression bombs where small file sizes decompress to gigabytes of raster memory.
   - Run the dedicated cover-crop and memory-cap tests:
     ```bash
     cargo test -p native-gui-examples --test showcase_utility_tours -- pg116_010_downscale_on_load_memory_cap
     cargo test -p native-gui-examples --test showcase_utility_tours -- pg116_011_decompression_bomb_rejection
     cargo test -p native-gui-examples --test showcase_utility_tours -- pg116_015_truncated_file_safety
     ```
   - Invariant: Peak memory consumption during image load must never exceed the declared ceiling (e.g. 64 MB), and truncated/malformed headers must return typed `ThumbnailError::InvalidHeader`, `ThumbnailError::ImageExceedsSafeDimensionLimit`, or `ThumbnailError::DecodeError` without panicking.

2. **Declarative Layout Tree Recursion Limit**:
   - Test deeply nested ASTs in declarative builders and window-state JSON persistence.
   - Run layout depth validation:
     ```bash
     cargo test -p native-gui-core --test layout_sizing -- test_max_layout_depth_limit
     ```
   - Invariant: Tree nesting beyond maximum depth limits must return an error rather than overflowing the stack.

---

### Step 3: Native Window Message & IPC Pentest (Win32 Focus)

Windows applications operate in a shared interactive window station (`WinSta0`). Other processes at the same integrity level can post messages to application `HWND`s.

1. **Message Procedure Reentrancy & Fuzzing**:
   - Audit message handling in `crates/native-gui-win32/src/lib.rs` and `crates/native-gui-win32/src/window.rs`.
   - Ensure unexpected window messages (`WM_CLOSE`, `WM_DESTROY`, `WM_SYSCOMMAND`, `WM_COPYDATA`) dispatched during synchronous modal pumps do not wedge event loops:
     ```bash
     cargo test -p native-gui-mock --test modal_loops
     cargo test -p native-gui-win32 --lib -- test_win32_backend_transient_popup_lifecycle_and_owner_close
     ```
2. **Text & Cue Banner Fuzzing**:
   - Test `set_placeholder_text` and `set_text` with strings containing null bytes (`\0`), format string sequences (`%s`, `%n`), UTF-16 surrogates, and strings $> 65{,}536$ characters.
   - Invariant: Native controls must safely truncate or sanitize strings without buffer overruns.

---

### Step 4: Clipboard & Drag-and-Drop (DnD) Injection Pentest

1. **Path Traversal in Dropped File URIs**:
   - Verify that file drop targets reject malicious file paths:
     - Directory traversal: `file:///path/to/../../../../etc/passwd` or `C:\app\..\..\Windows\System32`
     - UNC network shares: `\\evil-host\share\payload`
     - Windows reserved device names: `CON`, `PRN`, `AUX`, `NUL`, `COM1`, `LPT1`
   - Invariant: File drop handlers must canonicalize paths and restrict access within intended application boundaries.

2. **MIME Payload Integrity**:
   - Test drag sessions with mismatched MIME types (e.g. claiming `text/plain` but providing arbitrary binary data).
   - Invariant: Backend drop targets must reject unregistered MIME types cleanly with typed `DragEffect::None`.

---

### Step 5: OS Resource & GDI Exhaustion Testing (Chaos Test)

On Windows, each process is capped at 10,000 GDI handles and 10,000 USER handles. Leaking brushes or fonts during repaint will crash the process or destabilize the desktop.

1. **GDI Handle Leak Sweep**:
   - Run the handle probe in PowerShell to verify zero GDI/USER handle leakage across 1,000 rapid repaints:
     ```powershell
     $p = Get-Process -Id $PID
     $gdiBefore = $p.GdiHandles
     $userBefore = $p.UserHandles
     # Execute test batch
     $p.Refresh()
     $deltaGdi = $p.GdiHandles - $gdiBefore
     $deltaUser = $p.UserHandles - $userBefore
     Write-Host "GDI Delta: $deltaGdi, USER Delta: $deltaUser"
     ```
   - Invariant: Net delta must be zero after widget tree teardown.

2. **GDI / Resource Exhaustion Recovery**:
   - Run the typed resource exhaustion test:
     ```bash
     cargo test -p native-gui-win32 --lib -- tests::win32_failures_classify_resource_exhaustion
     cargo test -p native-gui-win32 --lib -- tests::gdi_exhaustion_surfaces_as_typed_errors_and_recovers
     ```
   - Invariant: Memory allocation failure from the OS must surface as typed `GuiError::ResourceExhausted` without panicking.

---

### Step 6: Tooling & MCP Server Sandboxing Pentest

`native-gui-mcp` exposes inspection and execution tools over stdio JSON-RPC.

1. **Path Traversal Audit**:
   - Verify that tool arguments accepting paths (e.g. `--args-file`, `changed_paths`, export paths) reject paths resolving outside the workspace root (`../../`).
2. **Command Injection Guard**:
   - Verify that examples run through MCP tools never execute raw shell commands with unsanitized user arguments.
3. **Validation**:
   ```bash
   python scripts/check_all.py
   python scripts/check_corruption.py
   python scripts/check_content_shrink.py
   ```

---

## Pentest Reporting Format

When filing findings from a penetration testing session:

- **Vulnerability Category**: Asset Ingestion / IPC Fuzzing / DnD Traversal / Resource Leak / Tooling.
- **Severity**:
  - `P0`: Arbitrary code execution, memory corruption, uncontained GDI exhaustion crash, path traversal to sensitive system files.
  - `P1`: Denial of service via image/decompression bomb, unhandled IPC panic, memory leak on repeated interaction.
  - `P2`: Minor information disclosure, lack of sanitization on non-critical clipboard formats.
- **Reproduction**: Exact command, input payload, or script to reproduce the defect.
- **Remediation**: File a structured row in `$NATIVE_GUI_PLANNING_DIR/backlog.md` with targeted fixes in the affected backend or core crate.

