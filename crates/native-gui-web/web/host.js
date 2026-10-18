//! Browser host adapters for Native GUI.
//!
//! Install one of these on `window.nativeGuiHost` before starting the wasm
//! application:
//!
//! ```js
//! window.nativeGuiHost = NativeGuiHost.local({
//!   "demo.double": ({ value }) => value * 2,
//! });
//!
//! // or, full stack:
//! window.nativeGuiHost = await NativeGuiHost.mcp({ endpoint: "/mcp" });
//! ```
//!
//! The Rust side sees only `mode`, `operations`, `label`, and an `invoke`
//! function returning a JSON string. That keeps the application identical in
//! standalone and full-stack deployments.

(function (root, factory) {
  "use strict";

  const api = factory();
  if (typeof module === "object" && module.exports) {
    module.exports = api;
  }
  if (root) {
    root.NativeGuiHost = api;
  }
})(typeof globalThis !== "undefined" ? globalThis : this, function () {
  "use strict";

  const DEFAULT_PROTOCOL_VERSION = "2025-06-18";
  const CLIENT_INFO = { name: "native-gui-web-host", version: "1.0.0" };

  function normalizeArgs(value) {
    if (value !== null && typeof value === "object" && !Array.isArray(value)) {
      return value;
    }
    return { value };
  }

  function parseArgs(argsJson) {
    if (argsJson === undefined || argsJson === null || argsJson === "") {
      return {};
    }
    return normalizeArgs(JSON.parse(argsJson));
  }

  function parseSse(text) {
    const messages = [];
    const blocks = String(text).split(/\r?\n\r?\n/);
    for (const block of blocks) {
      const data = block
        .split(/\r?\n/)
        .filter((line) => line.startsWith("data:"))
        .map((line) => line.slice(5).replace(/^ /, ""))
        .join("\n");
      if (!data) {
        continue;
      }
      try {
        messages.push(JSON.parse(data));
      } catch (_error) {
        // Ignore keep-alive or non-JSON SSE comments.
      }
    }
    return messages;
  }

  function extractText(result) {
    if (!result || !Array.isArray(result.content)) {
      return "";
    }
    return result.content
      .filter((item) => item && item.type === "text")
      .map((item) => item.text)
      .join("\n");
  }

  function local(handlers, options) {
    const config = options || {};
    const operations = Object.keys(handlers || {});

    return {
      mode: config.mode || "standalone",
      operations,
      label: config.label || "local",
      invoke: async function (operation, argsJson) {
        const handler = handlers[operation];
        if (typeof handler !== "function") {
          throw new Error("host does not support operation `" + operation + "`");
        }
        const result = await handler(parseArgs(argsJson));
        return JSON.stringify(result === undefined ? null : result);
      },
    };
  }

  async function mcp(options) {
    const config = options || {};
    if (!config.endpoint) {
      throw new Error("NativeGuiHost.mcp: `endpoint` is required");
    }
    const fetchImpl = config.fetch || config.fetchImpl || (typeof fetch === "function" ? fetch : null);
    if (!fetchImpl) {
      throw new Error("NativeGuiHost.mcp: no fetch implementation available");
    }

    const endpoint = config.endpoint;
    const credentials = config.credentials || "same-origin";
    const protocolVersion = config.protocolVersion || DEFAULT_PROTOCOL_VERSION;
    const baseHeaders = Object.assign({}, config.headers || {});
    let sessionId = null;
    let nextId = 0;
    let tools = [];
    let operations = [];

    function requestHeaders() {
      const headers = Object.assign(
        {
          "content-type": "application/json",
          accept: "application/json, text/event-stream",
        },
        baseHeaders,
      );
      if (config.token) {
        headers.authorization = "Bearer " + config.token;
      }
      if (sessionId) {
        headers["mcp-session-id"] = sessionId;
      }
      return headers;
    }

    async function rpc(method, params) {
      const id = ++nextId;
      const response = await fetchImpl(endpoint, {
        method: "POST",
        headers: requestHeaders(),
        credentials,
        body: JSON.stringify({ jsonrpc: "2.0", id, method, params }),
      });

      const responseSession = response.headers.get("mcp-session-id");
      if (responseSession) {
        sessionId = responseSession;
      }

      if (response.status === 202) {
        return null;
      }
      if (!response.ok) {
        const detail = await response.text().catch(() => "");
        throw new Error("MCP HTTP " + response.status + (detail ? ": " + detail : ""));
      }

      const contentType = (response.headers.get("content-type") || "").toLowerCase();
      let message;
      if (contentType.includes("text/event-stream")) {
        const text = await response.text();
        const messages = parseSse(text);
        message =
          messages.find((item) => item && item.id === id) ||
          messages.find((item) => item && (item.result !== undefined || item.error !== undefined)) ||
          messages[messages.length - 1];
      } else {
        message = await response.json();
      }

      if (!message) {
        throw new Error("MCP returned no JSON-RPC response");
      }
      if (message.error) {
        const error = new Error(message.error.message || "MCP error");
        error.code = message.error.code;
        error.data = message.error.data;
        throw error;
      }
      return message.result;
    }

    async function notify(method, params) {
      await fetchImpl(endpoint, {
        method: "POST",
        headers: requestHeaders(),
        credentials,
        body: JSON.stringify({ jsonrpc: "2.0", method, params }),
      }).catch(() => undefined);
    }

    async function refreshTools() {
      const list = await rpc("tools/list", {});
      tools = Array.isArray(list && list.tools) ? list.tools : [];
      if (Array.isArray(config.tools) && config.tools.length > 0) {
        const allowed = new Set(config.tools);
        tools = tools.filter((tool) => allowed.has(tool.name));
      }
      operations = tools.map((tool) => tool.name);
      return tools;
    }

    await rpc("initialize", {
      protocolVersion,
      capabilities: {},
      clientInfo: CLIENT_INFO,
    });
    await notify("notifications/initialized");
    await refreshTools();

    return {
      mode: "fullstack",
      operations,
      label: config.label || endpoint,
      tools,
      refreshTools,
      close: async function () {
        if (!sessionId) {
          return;
        }
        await fetchImpl(endpoint, {
          method: "DELETE",
          headers: requestHeaders(),
          credentials,
        }).catch(() => undefined);
      },
      invoke: async function (operation, argsJson) {
        if (operations.indexOf(operation) === -1) {
          throw new Error("host does not expose operation `" + operation + "`");
        }
        const result = await rpc("tools/call", {
          name: operation,
          arguments: parseArgs(argsJson),
        });
        if (result && result.isError) {
          throw new Error(extractText(result) || "MCP tool call failed");
        }
        if (result && result.structuredContent !== undefined) {
          return JSON.stringify(result.structuredContent);
        }
        const text = extractText(result);
        if (!text) {
          return "null";
        }
        try {
          JSON.parse(text);
          return text;
        } catch (_error) {
          return JSON.stringify(text);
        }
      },
    };
  }

  function install(host) {
    const target = typeof globalThis !== "undefined" ? globalThis : null;
    if (!target) {
      throw new Error("NativeGuiHost.install: no global object available");
    }
    target.nativeGuiHost = host;
    return host;
  }

  return { local: local, mcp: mcp, install: install, _parseSse: parseSse };
});
