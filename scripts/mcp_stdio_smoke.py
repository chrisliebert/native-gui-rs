#!/usr/bin/env python3
"""End-to-end stdio smoke test for the ngrs-mcp server (MCP-001/MCP-002/MCP-004/MCP-005).

Spawns the server binary, runs a scripted MCP session over newline-delimited
JSON-RPC 2.0 on stdio, and asserts the responses:

    initialize -> notifications/initialized -> ping -> tools/list (with
annotations) -> tools/call widget_catalog -> tools/call verification_plan
-> exec-class refusals (example_run gui_*, run_lane unknown)
-> resources/list, resources/read (incl. a traversal refusal),
   resources/templates/list -> prompts/list, prompts/get (incl. an unknown
   prompt) -> tools/call widget_props, ui_snippet
-> EOF shutdown

A second phase drives the serialized backlog tools plus backlog_board and
new_example_pair against a scratch repository (validate, claim, competing
claim, update, board snapshot, scaffolding conflict) so the write path is
exercised end to end without touching the real `docs/backlog.md`.

Exit code 0 means every check passed. Output is one line per check.

Usage:
    python3 scripts/mcp_stdio_smoke.py                # cargo run -p ngrs-mcp
    python3 scripts/mcp_stdio_smoke.py --binary PATH  # prebuilt executable
"""

from __future__ import annotations

import argparse
import json
import os
import queue
import shutil
import subprocess
import sys
import tempfile
import threading
import time

PROTOCOL_VERSION = "2025-06-18"
SERVER_NAME = "ngrs-mcp"
READ_TIMEOUT = 30.0


class Smoke:
    """Collects named checks so one failure does not abort the session."""

    def __init__(self) -> None:
        self.failures = 0
        self.passes = 0

    def check(self, name: str, condition: bool, detail: str = "") -> bool:
        if condition:
            self.passes += 1
            print(f"[pass] {name}")
            return True
        self.failures += 1
        suffix = f" ({detail})" if detail else ""
        print(f"[fail] {name}{suffix}")
        return False

    def summary(self) -> int:
        print(f"mcp stdio smoke: {self.passes} passed, {self.failures} failed")
        return 1 if self.failures else 0


def spawn(binary: str | None, repo_root: str | None = None) -> subprocess.Popen:
    if binary:
        command = [binary]
    else:
        command = ["cargo", "run", "--quiet", "-p", "ngrs-mcp", "--"]
    if repo_root:
        command += ["--repo-root", repo_root]
    return subprocess.Popen(
        command,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        encoding="utf-8",
        bufsize=1,
    )


def start_reader(process: subprocess.Popen) -> "queue.Queue":
    lines: "queue.Queue[str | None]" = queue.Queue()

    def pump() -> None:
        assert process.stdout is not None
        for line in process.stdout:
            lines.put(line)
        lines.put(None)

    thread = threading.Thread(target=pump, daemon=True)
    thread.start()
    return lines


def send(process: subprocess.Popen, message: dict) -> None:
    assert process.stdin is not None
    process.stdin.write(json.dumps(message) + "\n")
    process.stdin.flush()


def receive(smoke: Smoke, lines: "queue.Queue", name: str) -> dict | None:
    try:
        line = lines.get(timeout=READ_TIMEOUT)
    except queue.Empty:
        smoke.check(name, False, f"no response within {READ_TIMEOUT:.0f}s")
        return None
    if line is None:
        smoke.check(name, False, "server closed stdout early")
        return None
    try:
        return json.loads(line)
    except json.JSONDecodeError as error:
        smoke.check(name, False, f"non-JSON line: {error}: {line!r}")
        return None


def call_tool(
    smoke: Smoke,
    process: subprocess.Popen,
    lines: "queue.Queue",
    call_id: int,
    name: str,
    arguments: dict,
    check_name: str,
) -> dict | None:
    """Calls one tool and returns `{is_error, payload}` (payload = parsed text)."""
    send(
        process,
        {
            "jsonrpc": "2.0",
            "id": call_id,
            "method": "tools/call",
            "params": {"name": name, "arguments": arguments},
        },
    )
    response = receive(smoke, lines, check_name)
    if response is None:
        return None
    result = response.get("result", {})
    content = result.get("content", [])
    text = content[0].get("text", "") if content else ""
    try:
        payload = json.loads(text)
    except json.JSONDecodeError:
        payload = None
    return {"is_error": result.get("isError"), "payload": payload}


def run_backlog_round_trip(smoke: Smoke, binary: str | None) -> None:
    """Phase 2: serialize a claim/update/validate cycle on a scratch repo."""
    root = tempfile.mkdtemp(prefix="ngrs-mcp-smoke-")
    try:
        docs = os.path.join(root, "docs")
        os.makedirs(docs, exist_ok=True)
        with open(os.path.join(docs, "backlog.md"), "w", encoding="utf-8") as handle:
            handle.write(
                "# Backlog\n\n"
                "| ID | Priority | Item | Source | Status | Claimed by | Plan | Notes |\n"
                "| --- | --- | --- | --- | --- | --- | --- | --- |\n"
                "| B-001 | P1 | alpha | src | open | | | |\n"
                "| B-002 | P1 | beta | src | open | | | |\n"
            )

        process = spawn(binary, root)
        lines = start_reader(process)
        try:
            send(
                process,
                {
                    "jsonrpc": "2.0",
                    "id": 20,
                    "method": "initialize",
                    "params": {"protocolVersion": PROTOCOL_VERSION, "capabilities": {}},
                },
            )
            receive(smoke, lines, "scratch initialize responds")
            send(process, {"jsonrpc": "2.0", "method": "notifications/initialized"})

            validate = call_tool(
                smoke, process, lines, 21, "backlog_validate", {}, "backlog_validate responds"
            )
            if validate is not None:
                payload = validate["payload"] or {}
                smoke.check(
                    "backlog_validate reports the scratch repo clean",
                    validate["is_error"] is False and payload.get("issue_count") == 0,
                    f"{validate}",
                )
                smoke.check(
                    "backlog_validate counts both rows",
                    payload.get("rows") == 2,
                    f"rows: {payload.get('rows')!r}",
                )

            claim = call_tool(
                smoke,
                process,
                lines,
                22,
                "backlog_claim",
                {"id": "B-001", "agent": "smoke-agent 2026-09-13 04:00 UTC"},
                "backlog_claim responds",
            )
            if claim is not None:
                payload = claim["payload"] or {}
                smoke.check(
                    "backlog_claim wins the open row",
                    claim["is_error"] is False and payload.get("claimed") is True,
                    f"{claim}",
                )

            rival = call_tool(
                smoke,
                process,
                lines,
                23,
                "backlog_claim",
                {"id": "B-001", "agent": "rival 2026-09-13 04:01 UTC"},
                "second claim responds",
            )
            if rival is not None:
                payload = rival["payload"] or {}
                smoke.check(
                    "second claim on the same row is a typed conflict",
                    rival["is_error"] is True
                    and payload.get("error", {}).get("kind") == "conflict",
                    f"{rival}",
                )

            update = call_tool(
                smoke,
                process,
                lines,
                24,
                "backlog_update",
                {"id": "B-001", "append_notes": "smoke verification"},
                "backlog_update responds",
            )
            if update is not None:
                payload = update["payload"] or {}
                smoke.check(
                    "backlog_update appends notes",
                    update["is_error"] is False and payload.get("updated") is True,
                    f"{update}",
                )

            with open(os.path.join(docs, "backlog.md"), encoding="utf-8") as handle:
                table = handle.read()
            smoke.check(
                "scratch table records the winning claimant",
                "| claimed | smoke-agent 2026-09-13 04:00 UTC |" in table,
                table[:200],
            )

            board = call_tool(
                smoke, process, lines, 25, "backlog_board", {}, "backlog_board responds"
            )
            if board is not None:
                payload = board["payload"] or {}
                smoke.check(
                    "backlog_board counts the scratch statuses",
                    board["is_error"] is False
                    and payload.get("by_status", {}).get("claimed") == 1
                    and payload.get("by_status", {}).get("open") == 1,
                    f"{payload.get('by_status')!r}",
                )
                smoke.check(
                    "backlog_board flags the old claim as takeover-eligible",
                    payload.get("wip_count") == 1
                    and len(payload.get("stale_claims", [])) == 1
                    and payload["stale_claims"][0].get("takeover_eligible") is True,
                    f"stale: {payload.get('stale_claims')!r}",
                )
                smoke.check(
                    "backlog_board reports the next free id",
                    payload.get("next_free_id") == "B-003",
                    f"next: {payload.get('next_free_id')!r}",
                )

            pair = call_tool(
                smoke,
                process,
                lines,
                26,
                "new_example_pair",
                {"name": "smoke_pair"},
                "new_example_pair responds",
            )
            if pair is not None:
                payload = pair["payload"] or {}
                created = payload.get("created", [])
                smoke.check(
                    "new_example_pair writes the core and both entries",
                    pair["is_error"] is False
                    and created
                    and all(
                        os.path.isfile(os.path.join(root, path)) for path in created
                    ),
                    f"created: {created!r}",
                )

            rival_pair = call_tool(
                smoke,
                process,
                lines,
                27,
                "new_example_pair",
                {"name": "smoke_pair"},
                "second pair write responds",
            )
            if rival_pair is not None:
                payload = rival_pair["payload"] or {}
                smoke.check(
                    "a second example pair write is a typed conflict",
                    rival_pair["is_error"] is True
                    and payload.get("error", {}).get("kind") == "conflict",
                    f"{rival_pair}",
                )
        finally:
            if process.stdin is not None:
                try:
                    process.stdin.close()
                except OSError:
                    pass
            try:
                process.wait(timeout=10)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
            if process.stderr is not None:
                noise = process.stderr.read()
                if noise.strip():
                    print("--- scratch server stderr ---")
                    print(noise.rstrip())
    finally:
        shutil.rmtree(root, ignore_errors=True)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--binary",
        help="prebuilt ngrs-mcp executable (default: cargo run -p ngrs-mcp)",
    )
    args = parser.parse_args()

    smoke = Smoke()
    process = spawn(args.binary)
    lines = start_reader(process)

    try:
        # 1. initialize -> capabilities + protocol revision.
        send(
            process,
            {
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": PROTOCOL_VERSION,
                    "capabilities": {},
                    "clientInfo": {"name": "mcp_stdio_smoke", "version": "1.0"},
                },
            },
        )
        response = receive(smoke, lines, "initialize responds")
        if response is not None:
            result = response.get("result", {})
            smoke.check(
                "initialize protocol version",
                result.get("protocolVersion") == PROTOCOL_VERSION,
                f"got {result.get('protocolVersion')!r}",
            )
            smoke.check(
                "initialize server name",
                result.get("serverInfo", {}).get("name") == SERVER_NAME,
                f"got {result.get('serverInfo', {}).get('name')!r}",
            )
            smoke.check(
                "initialize advertises tools",
                "tools" in result.get("capabilities", {}),
                f"capabilities: {result.get('capabilities')!r}",
            )

        # 2. initialized notification gets no response; ping still answers.
        send(process, {"jsonrpc": "2.0", "method": "notifications/initialized"})
        send(process, {"jsonrpc": "2.0", "id": 2, "method": "ping"})
        response = receive(smoke, lines, "ping responds after notification")
        if response is not None:
            smoke.check(
                "notification produced no response",
                response.get("id") == 2,
                f"expected id 2, got {response.get('id')!r}",
            )
            smoke.check("ping returns a result", "result" in response)

        # 3. tools/list -> every registered tool carries a schema.
        send(process, {"jsonrpc": "2.0", "id": 3, "method": "tools/list"})
        response = receive(smoke, lines, "tools/list responds")
        if response is not None:
            tools = response.get("result", {}).get("tools", [])
            names = [tool.get("name") for tool in tools]
            for expected in (
                "widget_catalog",
                "example_parity",
                "backlog_query",
                "backlog_validate",
                "backlog_board",
                "backlog_claim",
                "backlog_update",
                "backlog_append",
                "verification_plan",
                "run_lane",
                "gallery_verify",
                "example_run",
                "widget_props",
                "ui_snippet",
                "new_widget_scaffold",
                "new_example_pair",
                "docs_lookup",
                "design_validate",
                "design_scaffold",
                "design_audit",
                "design_to_rust",
            ):
                smoke.check(f"tools/list includes {expected}", expected in names, f"got {names!r}")
            smoke.check(
                "every tool carries a schema",
                all(tool.get("inputSchema", {}).get("type") == "object" for tool in tools),
            )
            smoke.check(
                "every tool carries a title and behavior hints",
                all(
                    isinstance(tool.get("title"), str)
                    and tool["title"]
                    and isinstance(tool.get("annotations"), dict)
                    and isinstance(tool["annotations"].get("readOnlyHint"), bool)
                    and isinstance(tool["annotations"].get("idempotentHint"), bool)
                    for tool in tools
                ),
            )

        # 4. tools/call widget_catalog -> valid JSON payload with the catalog.
        send(
            process,
            {
                "jsonrpc": "2.0",
                "id": 4,
                "method": "tools/call",
                "params": {"name": "widget_catalog", "arguments": {}},
            },
        )
        response = receive(smoke, lines, "tools/call responds")
        if response is not None:
            result = response.get("result", {})
            smoke.check("tool call is not an error", result.get("isError") is False)
            content = result.get("content", [])
            text = content[0].get("text", "") if content else ""
            try:
                payload = json.loads(text)
            except json.JSONDecodeError:
                payload = None
            smoke.check(
                "tool payload parses as JSON",
                isinstance(payload, dict),
                f"text: {text[:120]!r}",
            )
            if isinstance(payload, dict):
                smoke.check(
                    "widget catalog is non-trivial",
                    isinstance(payload.get("count"), int) and payload["count"] >= 20,
                    f"count: {payload.get('count')!r}",
                )

        # 5. Verification routing: the pure plan tool answers with runnable lanes.
        planned = call_tool(
            smoke,
            process,
            lines,
            5,
            "verification_plan",
            {
                "changed_paths": [
                    "src/backend/windows_win32.rs",
                    "docs/backlog.md",
                    "examples/gui_notepad.rs",
                ]
            },
            "verification_plan responds",
        )
        if planned is not None:
            payload = planned["payload"] or {}
            lanes = [lane.get("id") for lane in payload.get("lanes", [])]
            smoke.check(
                "verification_plan is not an error",
                planned["is_error"] is False,
                f"{planned}",
            )
            for expected in ("mock_tests", "check_examples", "backlog_check"):
                smoke.check(
                    f"verification_plan routes to {expected}",
                    expected in lanes,
                    f"lanes: {lanes!r}",
                )
            smoke.check(
                "every lane is runnable here or explains why not",
                all(
                    lane.get("available_on_this_host") is True
                    or isinstance(lane.get("unavailable_reason"), str)
                    for lane in payload.get("lanes", [])
                ),
                f"lanes: {payload.get('lanes')!r}",
            )
            smoke.check(
                "plan lanes carry exact commands and exit criteria",
                bool(payload.get("lanes"))
                and all(
                    isinstance(lane.get("command"), str)
                    and lane["command"]
                    and isinstance(lane.get("exit_criteria"), str)
                    for lane in payload["lanes"]
                ),
                f"lanes: {payload.get('lanes')!r}",
            )
            smoke.check(
                "plan advertises the known lane vocabulary",
                isinstance(payload.get("known_lanes"), list)
                and len(payload["known_lanes"]) >= 10,
                f"known: {payload.get('known_lanes')!r}",
            )
            smoke.check(
                "plan lists host-runnable lanes",
                isinstance(payload.get("runnable_on_this_host"), list)
                and "mock_tests" in payload["runnable_on_this_host"],
                f"runnable: {payload.get('runnable_on_this_host')!r}",
            )

        # 6. Exec-class refusals: no unattended GUI windows, no unlisted commands.
        refused = call_tool(
            smoke,
            process,
            lines,
            6,
            "example_run",
            {"name": "gui_notepad"},
            "example_run refuses gui examples",
        )
        if refused is not None:
            payload = refused["payload"] or {}
            smoke.check(
                "example_run refuses gui_* unattended",
                refused["is_error"] is True
                and payload.get("error", {}).get("kind") == "invalid_arguments",
                f"{refused}",
            )

        refused = call_tool(
            smoke,
            process,
            lines,
            7,
            "run_lane",
            {"lane": "definitely_not_a_lane"},
            "run_lane rejects unknown lanes",
        )
        if refused is not None:
            payload = refused["payload"] or {}
            smoke.check(
                "run_lane rejects unlisted commands",
                refused["is_error"] is True
                and payload.get("error", {}).get("kind") == "invalid_arguments",
                f"{refused}",
            )

        # 7. Resources: curated list, template read, and traversal refusal.
        send(process, {"jsonrpc": "2.0", "id": 70, "method": "resources/list"})
        response = receive(smoke, lines, "resources/list responds")
        if response is not None:
            resources = response.get("result", {}).get("resources", [])
            uris = [entry.get("uri") for entry in resources]
            smoke.check(
                "resources/list exposes the backlog and the skills",
                "ngrs://repo/docs/backlog.md" in uris
                and any(uri and uri.startswith("ngrs://skill/") for uri in uris),
                f"uris: {uris!r}",
            )
            smoke.check(
                "every resource carries a mime type",
                all(isinstance(entry.get("mimeType"), str) for entry in resources),
            )

        send(
            process,
            {
                "jsonrpc": "2.0",
                "id": 71,
                "method": "resources/read",
                "params": {"uri": "ngrs://repo/Cargo.toml"},
            },
        )
        response = receive(smoke, lines, "resources/read responds")
        if response is not None:
            contents = response.get("result", {}).get("contents", [{}])
            smoke.check(
                "resources/read returns the requested file text",
                "native-gui-rs" in contents[0].get("text", ""),
                f"contents: {str(contents)[:160]!r}",
            )

        send(
            process,
            {
                "jsonrpc": "2.0",
                "id": 72,
                "method": "resources/read",
                "params": {"uri": "ngrs://repo/../escape"},
            },
        )
        response = receive(smoke, lines, "traversal read responds")
        if response is not None:
            smoke.check(
                "resources/read refuses paths outside the checkout",
                response.get("error", {}).get("code") == -32002,
                f"{response}",
            )

        send(process, {"jsonrpc": "2.0", "id": 73, "method": "resources/templates/list"})
        response = receive(smoke, lines, "resources/templates/list responds")
        if response is not None:
            templates = response.get("result", {}).get("resourceTemplates", [])
            smoke.check(
                "resources/templates/list publishes ngrs://repo/{path}",
                any(entry.get("uriTemplate") == "ngrs://repo/{path}" for entry in templates),
                f"templates: {templates!r}",
            )

        # 8. Prompts: the skills are invokable, and unknown names are typed.
        send(process, {"jsonrpc": "2.0", "id": 80, "method": "prompts/list"})
        response = receive(smoke, lines, "prompts/list responds")
        if response is not None:
            prompts = response.get("result", {}).get("prompts", [])
            names = [entry.get("name") for entry in prompts]
            smoke.check(
                "prompts/list mirrors the repository skills",
                all(
                    name in names
                    for name in (
                        "add-widget",
                        "test-matrix",
                        "gallery-review",
                        "book-update",
                        "macos-verify",
                        "cocoa-backend",
                        "verify-changes",
                        "claim-backlog-item",
                    )
                ),
                f"names: {names!r}",
            )

        send(
            process,
            {
                "jsonrpc": "2.0",
                "id": 81,
                "method": "prompts/get",
                "params": {"name": "add-widget", "arguments": {"task": "Timeline kind"}},
            },
        )
        response = receive(smoke, lines, "prompts/get responds")
        if response is not None:
            messages = response.get("result", {}).get("messages", [])
            text = messages[0].get("content", {}).get("text", "") if messages else ""
            smoke.check(
                "prompts/get serves the skill with the task attached",
                "Timeline kind" in text and "WidgetKind" in text,
                f"text: {text[:160]!r}",
            )

        send(
            process,
            {
                "jsonrpc": "2.0",
                "id": 82,
                "method": "prompts/get",
                "params": {"name": "no-such-prompt"},
            },
        )
        response = receive(smoke, lines, "unknown prompt responds")
        if response is not None:
            smoke.check(
                "unknown prompts are invalid-params errors",
                response.get("error", {}).get("code") == -32602,
                f"{response}",
            )

        # 9. Authoring tools: properties and snippet generation.
        properties = call_tool(
            smoke,
            process,
            lines,
            90,
            "widget_props",
            {"kind": "Checkbox"},
            "widget_props responds",
        )
        if properties is not None:
            payload = properties["payload"] or {}
            setters = [entry.get("setter") for entry in payload.get("properties", [])]
            smoke.check(
                "widget_props reports the library's setter table",
                properties["is_error"] is False and "set_checked" in setters,
                f"setters: {setters!r}",
            )

        snippet = call_tool(
            smoke,
            process,
            lines,
            91,
            "ui_snippet",
            {
                "spec": {
                    "title": "Smoke",
                    "children": [
                        {"kind": "Label", "name": "greeting", "text": "hi"},
                        {"kind": "Slider", "name": "zoom", "value": 3},
                    ],
                }
            },
            "ui_snippet responds",
        )
        if snippet is not None:
            payload = snippet["payload"] or {}
            code = payload.get("code", "")
            smoke.check(
                "ui_snippet renders a ui! block with the requested nodes",
                snippet["is_error"] is False
                and "native_gui_rs::ui!" in code
                and 'label greeting: "hi"' in code
                and "slider zoom (value: 3)" in code,
                f"code: {code[:200]!r}",
            )

        # 10. Serialized backlog tools against a scratch repository.
        run_backlog_round_trip(smoke, args.binary)

        # 11. EOF shutdown: closing stdin must end the server cleanly.
        assert process.stdin is not None
        process.stdin.close()
        try:
            exit_code = process.wait(timeout=10)
            smoke.check("server exits on stdin EOF", exit_code == 0, f"exit code {exit_code}")
        except subprocess.TimeoutExpired:
            process.kill()
            smoke.check("server exits on stdin EOF", False, "did not exit within 10s")

        # stdout must have carried protocol lines only (reader drained it).
        drain_deadline = time.time() + 2.0
        while time.time() < drain_deadline:
            try:
                leftover = lines.get(timeout=0.1)
            except queue.Empty:
                break
            if leftover:
                smoke.check(
                    "stdout carries protocol lines only",
                    False,
                    f"unexpected extra line: {leftover[:120]!r}",
                )
    finally:
        if process.poll() is None:
            process.kill()
        if process.stderr is not None:
            noise = process.stderr.read()
            if noise.strip():
                print("--- server stderr ---")
                print(noise.rstrip())

    return smoke.summary()


if __name__ == "__main__":
    sys.exit(main())
