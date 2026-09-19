#!/usr/bin/env python3
"""AT-SPI tree dumper — Linux accessibility evidence harness (B-205, CAP-001b).

Walks the Accessibility Bus for a target application window and prints every
node's role, announced name, description, and key states. This is the Linux
counterpart of the Win32 `AccessibleObjectFromWindow` smoke: it proves that
`Ui::set_accessible_name`/`set_accessible_description` reach real GTK widgets
as AT-SPI `Name`/`Description` properties, not just the shared model.

Requirements: `python3-pyatspi` (Ubuntu: python3-pyatspi) and a running
session bus with at-spi2-core — on a normal desktop session both are present.

Usage::

    python3 scripts/atspi_dump.py --list-apps
    python3 scripts/atspi_dump.py --window NativeGuiRsAccess
    python3 scripts/atspi_dump.py --window NativeGuiRsAccess --out evidence.txt

Exit codes: 0 dumped, 1 no matching application/window, 2 usage or missing
dependency.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

STATE_LABELS = ("enabled", "focusable", "focused", "showing", "visible")


def load_desktop():
    try:
        import pyatspi  # type: ignore[import-not-found]
    except ImportError:
        print(
            "error: pyatspi is not available — install python3-pyatspi "
            "(AT-SPI evidence is Linux-only)",
            file=sys.stderr,
        )
        raise SystemExit(2)
    return pyatspi, pyatspi.Registry.getDesktop(0)


def state_names(node, pyatspi) -> list[str]:
    try:
        states = node.getState().getStates()
    except Exception:
        return []
    names = {pyatspi.stateToString(state) for state in states}
    return [label for label in STATE_LABELS if label in names]


def node_record(node, pyatspi, depth: int) -> dict:
    return {
        "depth": depth,
        "role": node.getRoleName(),
        "name": node.name or "",
        "description": node.description or "",
        "states": state_names(node, pyatspi),
    }


def walk(node, pyatspi, depth: int, max_depth: int, records: list[dict]) -> None:
    records.append(node_record(node, pyatspi, depth))
    if depth >= max_depth:
        return
    try:
        children = list(node)
    except Exception:
        return
    for child in children:
        walk(child, pyatspi, depth + 1, max_depth, records)


def render(records: list[dict], title: str) -> str:
    lines = [f"# AT-SPI tree: {title}"]
    for record in records:
        indent = "  " * record["depth"]
        name = record["name"] or "(unnamed)"
        line = f"{indent}[{record['role']}] {name}"
        if record["description"]:
            line += f" — desc: {record['description']}"
        if record["states"]:
            line += f" [{','.join(record['states'])}]"
        lines.append(line)
    return "\n".join(lines) + "\n"


def list_apps(pyatspi, desktop) -> int:
    for app in desktop:
        pid = getattr(app, "pid", "?")
        print(f"{app.name} (pid {pid})")
        for frame in app:
            print(f"  window: {frame.name}")
    return 0


def find_frames(desktop, window: str, pid: int | None):
    matches = []
    for app in desktop:
        if pid is not None and getattr(app, "pid", None) != pid:
            continue
        for frame in app:
            if window.lower() in (frame.name or "").lower():
                matches.append((app, frame))
    return matches


def self_test() -> int:
    records = [
        {"depth": 0, "role": "frame", "name": "Demo", "description": "", "states": ["showing"]},
        {
            "depth": 1,
            "role": "push button",
            "name": "Save",
            "description": "Saves the document",
            "states": ["enabled", "focusable"],
        },
    ]
    rendered = render(records, "Demo")
    expected = (
        "# AT-SPI tree: Demo\n"
        "[frame] Demo [showing]\n"
        "  [push button] Save — desc: Saves the document [enabled,focusable]\n"
    )
    if rendered != expected:
        print("FAIL: render output drifted")
        print(rendered)
        return 1
    print("OK: 1 fixture passed")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--list-apps", action="store_true", help="list accessibility applications and windows")
    parser.add_argument("--window", help="substring match on the window (frame) name")
    parser.add_argument("--pid", type=int, help="restrict to this process id")
    parser.add_argument("--depth", type=int, default=8, help="maximum tree depth (default 8)")
    parser.add_argument("--out", type=Path, help="write the tree here instead of stdout")
    parser.add_argument("--self-test", action="store_true", help="run the formatter fixture")
    args = parser.parse_args(argv)

    if args.self_test:
        return self_test()
    if not args.window and not args.list_apps:
        parser.error("either --window NAME or --list-apps is required")

    pyatspi, desktop = load_desktop()
    if args.list_apps:
        return list_apps(pyatspi, desktop)

    frames = find_frames(desktop, args.window, args.pid)
    if not frames:
        print(
            f"error: no window matching {args.window!r} on the accessibility bus "
            "(is the app running on this display, and at-spi2-core active?)",
            file=sys.stderr,
        )
        return 1

    blocks = []
    for app, frame in frames:
        records: list[dict] = []
        walk(frame, pyatspi, 0, args.depth, records)
        title = f"{app.name} / {frame.name} (pid {getattr(app, 'pid', '?')})"
        blocks.append(render(records, title))

    output = "\n".join(blocks)
    if args.out:
        args.out.write_text(output, encoding="utf-8")
        print(f"wrote {args.out} ({len(output.splitlines())} lines)")
    else:
        sys.stdout.write(output)
    return 0


if __name__ == "__main__":
    sys.exit(main())
