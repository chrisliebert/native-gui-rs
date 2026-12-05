//! Shared WebView demo content: a built-in page served at a fixed address
//! so the example works offline, and the toolbar it uses.

#![allow(dead_code)]

use native_gui::{IconRole, ToolId, ToolSpec, ToolbarItem};

/// Address the built-in page is served at.
pub const HOME: &str = "https://demo.native-gui.invalid/";

pub const TOOL_BACK: ToolId = ToolId(1);
pub const TOOL_FORWARD: ToolId = ToolId(2);
pub const TOOL_RELOAD: ToolId = ToolId(3);
pub const TOOL_STOP: ToolId = ToolId(4);
pub const TOOL_HOME: ToolId = ToolId(5);
pub const TOOL_GREET: ToolId = ToolId(10);
pub const TOOL_TITLE: ToolId = ToolId(11);

/// Browser-style tools with art-provider icons.
pub fn toolbar_items() -> Vec<ToolbarItem> {
    let tool = |id: ToolId, label: &str, role: IconRole, tip: &str| {
        ToolbarItem::Tool(ToolSpec::new(id, label).with_icon(role).with_tooltip(tip))
    };
    vec![
        tool(TOOL_BACK, "Back", IconRole::NavigateBack, "Go back"),
        tool(
            TOOL_FORWARD,
            "Forward",
            IconRole::NavigateForward,
            "Go forward",
        ),
        tool(TOOL_RELOAD, "Reload", IconRole::Refresh, "Reload the page"),
        tool(TOOL_STOP, "Stop", IconRole::Stop, "Stop loading"),
        tool(TOOL_HOME, "Home", IconRole::Home, "Show the built-in page"),
        ToolbarItem::Separator,
        tool(
            TOOL_GREET,
            "Send",
            IconRole::Information,
            "Send a message to the page",
        ),
        tool(
            TOOL_TITLE,
            "Title",
            IconRole::Question,
            "Ask the page for its title by script",
        ),
    ]
}

/// The built-in page. Its button posts a message to the application and it
/// shows the messages the application sends back.
pub const PAGE: &str = r#"<!doctype html>
<html>
<head>
<meta charset="utf-8">
<title>Native GUI WebView</title>
<style>
  :root { color-scheme: light; }
  body { margin: 0; font: 15px/1.5 system-ui, -apple-system, "Segoe UI", sans-serif;
         background: #f4f6fb; color: #1d2433; }
  header { background: linear-gradient(135deg, #2f5bd3, #6a3fd0); color: white;
           padding: 22px 28px; }
  header h1 { margin: 0; font-size: 22px; }
  header p { margin: 4px 0 0; opacity: 0.85; }
  main { padding: 18px 28px; display: grid; gap: 14px;
         grid-template-columns: repeat(auto-fit, minmax(220px, 1fr)); }
  .card { background: white; border-radius: 10px; padding: 14px 16px;
          box-shadow: 0 1px 3px rgba(20, 30, 60, 0.12); }
  .card h2 { margin: 0 0 6px; font-size: 15px; color: #2f5bd3; }
  button { font: inherit; border: 0; border-radius: 6px; padding: 6px 14px;
           background: #2f5bd3; color: white; cursor: pointer; }
  #inbox { min-height: 1.5em; color: #4a5468; }
  code { background: #eef1f8; padding: 1px 5px; border-radius: 4px; overflow-wrap: anywhere; }
</style>
</head>
<body>
<header>
  <h1>Native GUI WebView</h1>
  <p>A page hosted by the platform web engine inside a native window.</p>
</header>
<main>
  <section class="card">
    <h2>Page to application</h2>
    <p>The button calls <code>window.nativeGui.postMessage</code>.</p>
    <button id="ping">Say hello</button>
  </section>
  <section class="card">
    <h2>Application to page</h2>
    <p>Use <b>Send</b> on the toolbar.</p>
    <div id="inbox">No messages yet.</div>
  </section>
  <section class="card">
    <h2>Navigation policy</h2>
    <p>Links outside the allowed prefix are refused:
       <a href="https://example.com/">example.com</a></p>
  </section>
</main>
<script>
  var count = 0;
  document.getElementById('ping').addEventListener('click', function () {
    count += 1;
    window.nativeGui.postMessage('hello #' + count + ' from the page');
  });
  window.nativeGui.addEventListener('message', function (event) {
    document.getElementById('inbox').textContent = 'Received: ' + event.data;
  });
</script>
</body>
</html>
"#;
