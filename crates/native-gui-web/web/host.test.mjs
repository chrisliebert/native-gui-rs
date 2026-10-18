import assert from "node:assert/strict";
import test from "node:test";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const NativeGuiHost = require("./host.js");

test("local host reports capabilities and serializes results", async () => {
  const host = NativeGuiHost.local({
    "demo.double": ({ value }) => Number(value) * 2,
  });

  assert.equal(host.mode, "standalone");
  assert.deepEqual(host.operations, ["demo.double"]);
  assert.equal(host.label, "local");
  assert.equal(await host.invoke("demo.double", JSON.stringify({ value: 21 })), "42");
  await assert.rejects(() => host.invoke("demo.missing", "{}"), /does not support/);
});

test("local host normalizes scalar arguments to { value }", async () => {
  let seen;
  const host = NativeGuiHost.local({
    "demo.echo": (args) => {
      seen = args;
      return args;
    },
  });

  assert.equal(await host.invoke("demo.echo", "21"), JSON.stringify({ value: 21 }));
  assert.deepEqual(seen, { value: 21 });
});

function jsonRpc(id, result) {
  return new Response(JSON.stringify({ jsonrpc: "2.0", id, result }), {
    headers: { "content-type": "application/json" },
  });
}

function sseRpc(id, result) {
  const payload = JSON.stringify({ jsonrpc: "2.0", id, result });
  return new Response("event: message\ndata: " + payload + "\n\n", {
    headers: { "content-type": "text/event-stream" },
  });
}

test("mcp host initializes, lists tools, and calls tools/call", async () => {
  const requests = [];
  let sawSessionHeader = false;

  const fakeFetch = async (url, init) => {
    if (init.method === "DELETE") {
      requests.push({ url, method: "DELETE", headers: init.headers });
      return new Response(null, { status: 204 });
    }
    const body = JSON.parse(init.body);
    requests.push({ url, method: init.method, body, headers: init.headers });

    if (!body.id) {
      return new Response(null, { status: 202 });
    }
    if (body.method === "initialize") {
      return new Response(
        JSON.stringify({
          jsonrpc: "2.0",
          id: body.id,
          result: {
            protocolVersion: "2025-06-18",
            capabilities: {},
            serverInfo: { name: "fixture", version: "1.0.0" },
          },
        }),
        {
          headers: {
            "content-type": "application/json",
            "mcp-session-id": "session-1",
          },
        },
      );
    }
    if (body.method === "tools/list") {
      sawSessionHeader = init.headers["mcp-session-id"] === "session-1";
      return jsonRpc(body.id, {
        tools: [
          { name: "demo.double", inputSchema: { type: "object" } },
          { name: "demo.admin", inputSchema: { type: "object" } },
        ],
      });
    }
    if (body.method === "tools/call") {
      return jsonRpc(body.id, {
        structuredContent: { doubled: body.params.arguments.value * 2 },
      });
    }
    throw new Error("unexpected method " + body.method);
  };

  const host = await NativeGuiHost.mcp({
    endpoint: "https://example.test/mcp",
    fetchImpl: fakeFetch,
    tools: ["demo.double"],
  });

  assert.equal(host.mode, "fullstack");
  assert.deepEqual(host.operations, ["demo.double"]);
  assert.equal(host.label, "https://example.test/mcp");
  assert.ok(sawSessionHeader, "session id must be sent after initialize");

  const response = await host.invoke("demo.double", JSON.stringify({ value: 21 }));
  assert.deepEqual(JSON.parse(response), { doubled: 42 });

  const toolCall = requests.find((request) => request.body.method === "tools/call");
  assert.equal(toolCall.body.params.name, "demo.double");
  assert.deepEqual(toolCall.body.params.arguments, { value: 21 });

  await host.close();
  assert.ok(requests.some((request) => request.method === "DELETE"));
});

test("mcp host parses SSE responses and normalizes text content", async () => {
  const fakeFetch = async (_url, init) => {
    const body = JSON.parse(init.body);
    if (!body.id) {
      return new Response(null, { status: 202 });
    }
    if (body.method === "initialize") {
      return jsonRpc(body.id, { protocolVersion: "2025-06-18", capabilities: {} });
    }
    if (body.method === "tools/list") {
      return jsonRpc(body.id, { tools: [{ name: "demo.double" }] });
    }
    if (body.method === "tools/call") {
      return sseRpc(body.id, { content: [{ type: "text", text: "84" }] });
    }
    throw new Error("unexpected method " + body.method);
  };

  const host = await NativeGuiHost.mcp({ endpoint: "/mcp", fetchImpl: fakeFetch });
  assert.equal(await host.invoke("demo.double", "21"), "84");
});

test("mcp host rejects tool errors and disallowed operations", async () => {
  const fakeFetch = async (_url, init) => {
    const body = JSON.parse(init.body);
    if (!body.id) {
      return new Response(null, { status: 202 });
    }
    if (body.method === "initialize") {
      return jsonRpc(body.id, {});
    }
    if (body.method === "tools/list") {
      return jsonRpc(body.id, { tools: [{ name: "demo.fail" }] });
    }
    if (body.method === "tools/call") {
      return jsonRpc(body.id, {
        isError: true,
        content: [{ type: "text", text: "backend refused" }],
      });
    }
    throw new Error("unexpected method " + body.method);
  };

  const host = await NativeGuiHost.mcp({ endpoint: "/mcp", fetchImpl: fakeFetch });
  await assert.rejects(() => host.invoke("demo.fail", "{}"), /backend refused/);
  await assert.rejects(() => host.invoke("demo.missing", "{}"), /does not expose/);
});

test("host install sets the global bridge", () => {
  const host = NativeGuiHost.local({ "demo.ping": () => "pong" });
  NativeGuiHost.install(host);
  assert.equal(globalThis.nativeGuiHost, host);
  delete globalThis.nativeGuiHost;
});
