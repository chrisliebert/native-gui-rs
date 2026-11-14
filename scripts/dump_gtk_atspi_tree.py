#!/usr/bin/env python3
"""Dump the AT-SPI accessibility tree of a launched GTK application.

CAP-001b evidence tool (backlog B-205): runs a fixture binary inside a
D-Bus session, waits for its accessibility tree to appear on the AT-SPI
bus, and writes an indented role/name/description dump for review.

Usage (inside a session bus plus an X display):

    dbus-run-session -- xvfb-run -a \\
        python3 scripts/dump_gtk_atspi_tree.py \\
        --output target/atspi-evidence/gui_drawing_board.txt \\
        target/debug/examples/gui_drawing_board

Build the fixture for the GTK lane first, e.g.
``cargo build --features gtk-backend --example gui_drawing_board``. The script
exits non-zero when the fixture never appears on the bus, so capture
lanes can gate on it.
"""

import argparse
import pathlib
import subprocess
import sys
import time

try:
    import gi

    gi.require_version("Atspi", "2.0")
    from gi.repository import Atspi
except Exception as err:  # pragma: no cover - environment guard
    print(f"error: the Atspi GI typelib is required ({err})", file=sys.stderr)
    sys.exit(2)


def find_app(pid: int, timeout: float):
    """Return the AT-SPI application node owned by ``pid``, or ``None``."""
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        desktop = Atspi.get_desktop(0)
        for index in range(desktop.get_child_count()):
            app = desktop.get_child_at_index(index)
            try:
                if app.get_process_id() == pid:
                    return app
            except Exception:
                continue
        time.sleep(0.25)
    return None


def describe(node, depth: int, lines: list) -> None:
    """Append one indented ``role: name / description`` line per node."""
    try:
        role = node.get_role_name()
    except Exception:
        role = "unknown"
    try:
        name = node.get_name() or ""
    except Exception:
        name = ""
    try:
        description = node.get_description() or ""
    except Exception:
        description = ""
    # GTK descriptions wrap and pad; collapse them for a readable artifact.
    description = " ".join(description.split())
    lines.append(f"{'  ' * depth}{role}: name={name!r} description={description!r}")

    try:
        count = node.get_child_count()
    except Exception:
        return
    for index in range(count):
        child = node.get_child_at_index(index)
        if child is not None:
            describe(child, depth + 1, lines)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", required=True, help="artifact path to write")
    parser.add_argument(
        "--timeout",
        type=float,
        default=25.0,
        help="seconds to wait for the fixture on the AT-SPI bus",
    )
    parser.add_argument(
        "--settle",
        type=float,
        default=3.0,
        help="seconds to wait after the app appears before dumping",
    )
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()

    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command:
        parser.error("no fixture command given")

    Atspi.init()

    proc = subprocess.Popen(command)
    try:
        app = find_app(proc.pid, args.timeout)
        if app is None:
            print(
                "error: the fixture never appeared on the AT-SPI bus",
                file=sys.stderr,
            )
            return 1
        # Let the fixture finish building its widget graph and paint once,
        # then re-resolve the node (pyatspi caches stale references).
        time.sleep(args.settle)
        app = find_app(proc.pid, args.timeout)
        if app is None:
            print(
                "error: the fixture disappeared from the AT-SPI bus",
                file=sys.stderr,
            )
            return 1

        lines: list = []
        describe(app, 0, lines)
        output = pathlib.Path(args.output)
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_text("\n".join(lines) + "\n", encoding="utf-8")
        print(f"wrote {len(lines)} nodes to {output}")
        return 0
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()


if __name__ == "__main__":
    sys.exit(main())
