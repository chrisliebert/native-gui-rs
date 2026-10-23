#!/usr/bin/env python3
"""End-to-end stdio smoke test for the native-gui-mcp server (MCP-001/MCP-002).

Spawns the server binary, runs a scripted MCP session over newline-delimited
JSON-RPC 2.0 on stdio, and asserts the responses:

    initialize -> notifications/initialized -> ping -> tools/list
-> tools/call widget_catalog -> tools/call verification_plan
-> exec-class refusals (example_run gui_*, run_lane unknown)
-> EOF shutdown

A second phase drives the serialized backlog tools against a scratch
repository (validate, claim, competing claim, update) so the write path is
exercised end to end without touching the real `docs/backlog.md`.

Exit code 0 means every check passed. Output is one line per check.

Usage:
    python3 scripts/mcp_stdio_smoke.py                # cargo run -p native-gui-mcp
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
SERVER_NAME = "native-gui-mcp"
STARTUP_TIMEOUT = 300.0
READ_TIMEOUT = 60.0


def resolve_binary(binary: str | None) -> str | None:
    if binary:
        return binary
    repo_root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    target_dir = os.environ.get("CARGO_TARGET_DIR", os.path.join(repo_root, "target"))
    exe_name = "native-gui-mcp.exe" if os.name == "nt" else "native-gui-mcp"
    candidate = os.path.join(target_dir, "debug", exe_name)
    if os.path.isfile(candidate):
        bin_mtime = os.path.getmtime(candidate)
        mcp_dir = os.path.join(repo_root, "tools", "mcp")
        stale = False
        for root, _, files in os.walk(mcp_dir):
            for file in files:
                if file.endswith((".rs", ".toml")):
                    if os.path.getmtime(os.path.join(root, file)) > bin_mtime:
                        stale = True
                        break
            if stale:
                break
        if not stale:
            return candidate
    return None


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


def arrays_declare_items(schema) -> bool:
    """True when every array-typed node in `schema` declares its `items` schema.

    Editor tool validation (VS Code) rejects a whole tool whose parameters
    include an array without `items` — `tool parameters array type must have
    items` — so this mirrors the crate-level guard in `tools/mcp/src/lib.rs`
    against the JSON the server actually serves.
    """
    if isinstance(schema, dict):
        if schema.get("type") == "array" and "items" not in schema:
            return False
        return all(arrays_declare_items(value) for value in schema.values())
    if isinstance(schema, list):
        return all(arrays_declare_items(value) for value in schema)
    return True


def spawn(binary: str | None, repo_root: str | None = None) -> subprocess.Popen:
    if binary:
        command = [binary]
    else:
        command = ["cargo", "run", "--quiet", "-p", "native-gui-mcp", "--"]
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


def receive(
    smoke: Smoke, lines: "queue.Queue", name: str, timeout: float = READ_TIMEOUT
) -> dict | None:
    try:
        line = lines.get(timeout=timeout)
    except queue.Empty:
        smoke.check(name, False, f"no response within {timeout:.0f}s")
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
    root = tempfile.mkdtemp(prefix="native-gui-mcp-smoke-")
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
            receive(smoke, lines, "scratch initialize responds", timeout=STARTUP_TIMEOUT)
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
        help="prebuilt native-gui-mcp executable (default: cargo run -p native-gui-mcp)",
    )
    args = parser.parse_args()

    smoke = Smoke()
    binary = resolve_binary(args.binary)
    process = spawn(binary)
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
        response = receive(smoke, lines, "initialize responds", timeout=STARTUP_TIMEOUT)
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
                "backlog_claim",
                "backlog_update",
                "backlog_append",
                "verification_plan",
                "run_lane",
                "gallery_verify",
                "example_run",
            ):
                smoke.check(f"tools/list includes {expected}", expected in names, f"got {names!r}")
            smoke.check(
                "every tool carries a schema",
                all(tool.get("inputSchema", {}).get("type") == "object" for tool in tools),
            )
            smoke.check(
                "every array schema declares items",
                all(arrays_declare_items(tool.get("inputSchema", {})) for tool in tools),
                "editor tool validation drops tools whose array parameters lack `items`",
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
                    "crates/native-gui-win32/src/lib.rs",
                    "docs/backlog.md",
                    "apps/native-gui-examples/examples/gui_text_editor.rs",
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
            {"name": "gui_text_editor"},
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

        # 7. Serialized backlog tools against a scratch repository.
        run_backlog_round_trip(smoke, binary)

        # 8. EOF shutdown: closing stdin must end the server cleanly.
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
