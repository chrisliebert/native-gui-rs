# HTTP Inspector — Action Showcase

> **Generated file — never hand-edit.** Regenerate with `python scripts/update_screenshot_gallery.py`; the action list comes from `docs/screenshots/showcase.json`, which `apps/native-gui-examples/tests/showcase_tours.rs` keeps in sync.

Example: [`gui_http_inspector`](../../apps/native-gui-examples/examples/gui_http_inspector.rs). Start any action directly with `NATIVE_GUI_SHOWCASE_STEP=<id> cargo run --features <backend> --example gui_http_inspector`.

**Sample data.** Acme Cloud Platform API: production REST endpoints with bearer authentication, saved collections, and 200 OK JSON responses with timeline latency metrics.

## Actions

- [Inspector overview](#overview) — *Launch*
- [Request headers editor](#tab-headers) — *Request › Headers tab*
- [Request body payload](#tab-body) — *Request › Body tab*
- [Saved request collections](#tab-collections) — *Request › Collections tab*
- [Select saved endpoint](#select-collection) — *Collections › Item pick*
- [Load selected request](#load-request) — *Collections › Load Selected*
- [Raw response body](#tab-resp-raw) — *Response › Raw Body tab*
- [Response headers view](#tab-resp-headers) — *Response › Headers tab*
- [Network timeline metrics](#tab-resp-timeline) — *Response › Timeline tab*
- [Add custom request header](#add-header) — *Headers › Add Header*
- [Clear all request headers](#clear-headers) — *Headers › Clear*
- [Save request to collection](#save-request) — *Toolbar › Save*
- [Export collection as JSON](#export-collection) — *Collections › Export JSON*
- [Duplicate a saved request](#duplicate-request) — *Collections › Duplicate request*
- [Copy response body](#copy-response) — *Copy response body*
- [Delete request from collection](#delete-request) — *Collections › Delete Selected*
- [Change HTTP method](#change-method) — *Toolbar › Method ComboBox*
- [Send request](#send-request) — *Toolbar › Send*

<a id="overview"></a>

## Inspector overview

**Trigger:** Launch · **Step id:** `overview`

Configured API request bar, status 200 OK, latency breakdown, and formatted response JSON.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_http_inspector/overview.png"><img src="../screenshots/windows/showcase/gui_http_inspector/overview.png" width="480" alt="HTTP Inspector: Inspector overview (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_http_inspector/overview.png"><img src="../screenshots/macos/showcase/gui_http_inspector/overview.png" width="480" alt="HTTP Inspector: Inspector overview (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_http_inspector/overview.png"><img src="../screenshots/linux/showcase/gui_http_inspector/overview.png" width="480" alt="HTTP Inspector: Inspector overview (Linux)"></a> |

<a id="tab-headers"></a>

## Request headers editor

**Trigger:** Request › Headers tab · **Step id:** `tab-headers`

Shows configured HTTP request headers with name/value inputs.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_http_inspector/tab-headers.png"><img src="../screenshots/windows/showcase/gui_http_inspector/tab-headers.png" width="480" alt="HTTP Inspector: Request headers editor (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_http_inspector/tab-headers.png"><img src="../screenshots/macos/showcase/gui_http_inspector/tab-headers.png" width="480" alt="HTTP Inspector: Request headers editor (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_http_inspector/tab-headers.png"><img src="../screenshots/linux/showcase/gui_http_inspector/tab-headers.png" width="480" alt="HTTP Inspector: Request headers editor (Linux)"></a> |

<a id="tab-body"></a>

## Request body payload

**Trigger:** Request › Body tab · **Step id:** `tab-body`

Editor for raw request payload and JSON bodies.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_http_inspector/tab-body.png"><img src="../screenshots/windows/showcase/gui_http_inspector/tab-body.png" width="480" alt="HTTP Inspector: Request body payload (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_http_inspector/tab-body.png"><img src="../screenshots/macos/showcase/gui_http_inspector/tab-body.png" width="480" alt="HTTP Inspector: Request body payload (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_http_inspector/tab-body.png"><img src="../screenshots/linux/showcase/gui_http_inspector/tab-body.png" width="480" alt="HTTP Inspector: Request body payload (Linux)"></a> |

<a id="tab-collections"></a>

## Saved request collections

**Trigger:** Request › Collections tab · **Step id:** `tab-collections`

Lists stored endpoint templates in the Acme Cloud collection.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_http_inspector/tab-collections.png"><img src="../screenshots/windows/showcase/gui_http_inspector/tab-collections.png" width="480" alt="HTTP Inspector: Saved request collections (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_http_inspector/tab-collections.png"><img src="../screenshots/macos/showcase/gui_http_inspector/tab-collections.png" width="480" alt="HTTP Inspector: Saved request collections (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_http_inspector/tab-collections.png"><img src="../screenshots/linux/showcase/gui_http_inspector/tab-collections.png" width="480" alt="HTTP Inspector: Saved request collections (Linux)"></a> |

<a id="select-collection"></a>

## Select saved endpoint

**Trigger:** Collections › Item pick · **Step id:** `select-collection`

Highlights the POST /deployments request in the saved list.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_http_inspector/select-collection.png"><img src="../screenshots/windows/showcase/gui_http_inspector/select-collection.png" width="480" alt="HTTP Inspector: Select saved endpoint (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_http_inspector/select-collection.png"><img src="../screenshots/macos/showcase/gui_http_inspector/select-collection.png" width="480" alt="HTTP Inspector: Select saved endpoint (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_http_inspector/select-collection.png"><img src="../screenshots/linux/showcase/gui_http_inspector/select-collection.png" width="480" alt="HTTP Inspector: Select saved endpoint (Linux)"></a> |

<a id="load-request"></a>

## Load selected request

**Trigger:** Collections › Load Selected · **Step id:** `load-request`

Applies the saved endpoint to the active URL and method inputs.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_http_inspector/load-request.png"><img src="../screenshots/windows/showcase/gui_http_inspector/load-request.png" width="480" alt="HTTP Inspector: Load selected request (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_http_inspector/load-request.png"><img src="../screenshots/macos/showcase/gui_http_inspector/load-request.png" width="480" alt="HTTP Inspector: Load selected request (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_http_inspector/load-request.png"><img src="../screenshots/linux/showcase/gui_http_inspector/load-request.png" width="480" alt="HTTP Inspector: Load selected request (Linux)"></a> |

<a id="tab-resp-raw"></a>

## Raw response body

**Trigger:** Response › Raw Body tab · **Step id:** `tab-resp-raw`

Unformatted raw response body payload view.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_http_inspector/tab-resp-raw.png"><img src="../screenshots/windows/showcase/gui_http_inspector/tab-resp-raw.png" width="480" alt="HTTP Inspector: Raw response body (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_http_inspector/tab-resp-raw.png"><img src="../screenshots/macos/showcase/gui_http_inspector/tab-resp-raw.png" width="480" alt="HTTP Inspector: Raw response body (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_http_inspector/tab-resp-raw.png"><img src="../screenshots/linux/showcase/gui_http_inspector/tab-resp-raw.png" width="480" alt="HTTP Inspector: Raw response body (Linux)"></a> |

<a id="tab-resp-headers"></a>

## Response headers view

**Trigger:** Response › Headers tab · **Step id:** `tab-resp-headers`

Server response headers table with content types and cache directives.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_http_inspector/tab-resp-headers.png"><img src="../screenshots/windows/showcase/gui_http_inspector/tab-resp-headers.png" width="480" alt="HTTP Inspector: Response headers view (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_http_inspector/tab-resp-headers.png"><img src="../screenshots/macos/showcase/gui_http_inspector/tab-resp-headers.png" width="480" alt="HTTP Inspector: Response headers view (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_http_inspector/tab-resp-headers.png"><img src="../screenshots/linux/showcase/gui_http_inspector/tab-resp-headers.png" width="480" alt="HTTP Inspector: Response headers view (Linux)"></a> |

<a id="tab-resp-timeline"></a>

## Network timeline metrics

**Trigger:** Response › Timeline tab · **Step id:** `tab-resp-timeline`

DNS, TCP, TLS handshake, and content transfer latency metrics.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_http_inspector/tab-resp-timeline.png"><img src="../screenshots/windows/showcase/gui_http_inspector/tab-resp-timeline.png" width="480" alt="HTTP Inspector: Network timeline metrics (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_http_inspector/tab-resp-timeline.png"><img src="../screenshots/macos/showcase/gui_http_inspector/tab-resp-timeline.png" width="480" alt="HTTP Inspector: Network timeline metrics (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_http_inspector/tab-resp-timeline.png"><img src="../screenshots/linux/showcase/gui_http_inspector/tab-resp-timeline.png" width="480" alt="HTTP Inspector: Network timeline metrics (Linux)"></a> |

<a id="add-header"></a>

## Add custom request header

**Trigger:** Headers › Add Header · **Step id:** `add-header`

Adds a custom X-Trace-Id header to the request.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_http_inspector/add-header.png"><img src="../screenshots/windows/showcase/gui_http_inspector/add-header.png" width="480" alt="HTTP Inspector: Add custom request header (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_http_inspector/add-header.png"><img src="../screenshots/macos/showcase/gui_http_inspector/add-header.png" width="480" alt="HTTP Inspector: Add custom request header (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_http_inspector/add-header.png"><img src="../screenshots/linux/showcase/gui_http_inspector/add-header.png" width="480" alt="HTTP Inspector: Add custom request header (Linux)"></a> |

<a id="clear-headers"></a>

## Clear all request headers

**Trigger:** Headers › Clear · **Step id:** `clear-headers`

Empties the current request's header list.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_http_inspector/clear-headers.png"><img src="../screenshots/windows/showcase/gui_http_inspector/clear-headers.png" width="480" alt="HTTP Inspector: Clear all request headers (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_http_inspector/clear-headers.png"><img src="../screenshots/macos/showcase/gui_http_inspector/clear-headers.png" width="480" alt="HTTP Inspector: Clear all request headers (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_http_inspector/clear-headers.png"><img src="../screenshots/linux/showcase/gui_http_inspector/clear-headers.png" width="480" alt="HTTP Inspector: Clear all request headers (Linux)"></a> |

<a id="save-request"></a>

## Save request to collection

**Trigger:** Toolbar › Save · **Step id:** `save-request`

Appends the active request into the collection.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_http_inspector/save-request.png"><img src="../screenshots/windows/showcase/gui_http_inspector/save-request.png" width="480" alt="HTTP Inspector: Save request to collection (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_http_inspector/save-request.png"><img src="../screenshots/macos/showcase/gui_http_inspector/save-request.png" width="480" alt="HTTP Inspector: Save request to collection (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_http_inspector/save-request.png"><img src="../screenshots/linux/showcase/gui_http_inspector/save-request.png" width="480" alt="HTTP Inspector: Save request to collection (Linux)"></a> |

<a id="export-collection"></a>

## Export collection as JSON

**Trigger:** Collections › Export JSON · **Step id:** `export-collection`

Exports the request collection schema to disk.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_http_inspector/export-collection.png"><img src="../screenshots/windows/showcase/gui_http_inspector/export-collection.png" width="480" alt="HTTP Inspector: Export collection as JSON (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_http_inspector/export-collection.png"><img src="../screenshots/macos/showcase/gui_http_inspector/export-collection.png" width="480" alt="HTTP Inspector: Export collection as JSON (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_http_inspector/export-collection.png"><img src="../screenshots/linux/showcase/gui_http_inspector/export-collection.png" width="480" alt="HTTP Inspector: Export collection as JSON (Linux)"></a> |

<a id="duplicate-request"></a>

## Duplicate a saved request

**Trigger:** Collections › Duplicate request · **Step id:** `duplicate-request`

Makes an independent copy of the selected saved request.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_http_inspector/duplicate-request.png"><img src="../screenshots/windows/showcase/gui_http_inspector/duplicate-request.png" width="480" alt="HTTP Inspector: Duplicate a saved request (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_http_inspector/duplicate-request.png"><img src="../screenshots/macos/showcase/gui_http_inspector/duplicate-request.png" width="480" alt="HTTP Inspector: Duplicate a saved request (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_http_inspector/duplicate-request.png"><img src="../screenshots/linux/showcase/gui_http_inspector/duplicate-request.png" width="480" alt="HTTP Inspector: Duplicate a saved request (Linux)"></a> |

<a id="copy-response"></a>

## Copy response body

**Trigger:** Copy response body · **Step id:** `copy-response`

Copies the raw response payload to the clipboard.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_http_inspector/copy-response.png"><img src="../screenshots/windows/showcase/gui_http_inspector/copy-response.png" width="480" alt="HTTP Inspector: Copy response body (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_http_inspector/copy-response.png"><img src="../screenshots/macos/showcase/gui_http_inspector/copy-response.png" width="480" alt="HTTP Inspector: Copy response body (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_http_inspector/copy-response.png"><img src="../screenshots/linux/showcase/gui_http_inspector/copy-response.png" width="480" alt="HTTP Inspector: Copy response body (Linux)"></a> |

<a id="delete-request"></a>

## Delete request from collection

**Trigger:** Collections › Delete Selected · **Step id:** `delete-request`

Removes the selected template from the collection.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_http_inspector/delete-request.png"><img src="../screenshots/windows/showcase/gui_http_inspector/delete-request.png" width="480" alt="HTTP Inspector: Delete request from collection (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_http_inspector/delete-request.png"><img src="../screenshots/macos/showcase/gui_http_inspector/delete-request.png" width="480" alt="HTTP Inspector: Delete request from collection (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_http_inspector/delete-request.png"><img src="../screenshots/linux/showcase/gui_http_inspector/delete-request.png" width="480" alt="HTTP Inspector: Delete request from collection (Linux)"></a> |

<a id="change-method"></a>

## Change HTTP method

**Trigger:** Toolbar › Method ComboBox · **Step id:** `change-method`

Switches method from GET to POST.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_http_inspector/change-method.png"><img src="../screenshots/windows/showcase/gui_http_inspector/change-method.png" width="480" alt="HTTP Inspector: Change HTTP method (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_http_inspector/change-method.png"><img src="../screenshots/macos/showcase/gui_http_inspector/change-method.png" width="480" alt="HTTP Inspector: Change HTTP method (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_http_inspector/change-method.png"><img src="../screenshots/linux/showcase/gui_http_inspector/change-method.png" width="480" alt="HTTP Inspector: Change HTTP method (Linux)"></a> |

<a id="send-request"></a>

## Send request

**Trigger:** Toolbar › Send · **Step id:** `send-request`

Dispatches the request across the transport layer.

| Windows | macOS | Linux |
|---|---|---|
| <a href="../screenshots/windows/showcase/gui_http_inspector/send-request.png"><img src="../screenshots/windows/showcase/gui_http_inspector/send-request.png" width="480" alt="HTTP Inspector: Send request (Windows)"></a> | <a href="../screenshots/macos/showcase/gui_http_inspector/send-request.png"><img src="../screenshots/macos/showcase/gui_http_inspector/send-request.png" width="480" alt="HTTP Inspector: Send request (macOS)"></a> | <a href="../screenshots/linux/showcase/gui_http_inspector/send-request.png"><img src="../screenshots/linux/showcase/gui_http_inspector/send-request.png" width="480" alt="HTTP Inspector: Send request (Linux)"></a> |
