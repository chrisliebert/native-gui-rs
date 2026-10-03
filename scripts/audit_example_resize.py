#!/usr/bin/env python3
"""Resize audit for the native `gui_*` examples (B-819).

Launches every example under X11 (normally Xvfb), captures its main window at
the default size, enlarged and shrunk, and measures how much of the area a
window gains when it is enlarged is actually used by content. Writes a
Markdown/JSON report plus a contact sheet per example so a reviewer can check
the resize principles in `docs/guides/resize-guidelines.md` quickly.

Usage (Linux, GTK lane):

    cargo build --examples --features gtk-backend
    xvfb-run -a -s "-screen 0 1920x1080x24" python3 scripts/audit_example_resize.py
    python3 scripts/audit_example_resize.py --only gui_notepad gui_paint

Requires `xdotool`, ImageMagick `import`, and Pillow. The metric is a
heuristic: a gained band with almost no non-background pixels means the
layout ignored the resize; a used band still needs a visual check (the
contact sheets) for overlap or clipping.
"""

from __future__ import annotations

import argparse
import json
import os
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_OUT = ROOT / "target" / "resize-audit"
ENLARGED = (1700, 1000)
UNUSED_THRESHOLD = 0.03
# Per-channel difference that counts as "not window background". GTK's
# default window background (#f6f5f4) and a white list/grid differ by 9-11,
# so the tolerance must stay well below that.
COLOR_TOLERANCE = 4
# GTK Adwaita window background; an unused gained band is (almost) only this
# color. Content that reaches the window edge (a grown text area or list) is
# a different color, so it is never mistaken for background.
WINDOW_BACKGROUND = (0xF6, 0xF5, 0xF4)
# Windows that cannot be resized meaningfully (dialog-only demos) or that
# need interaction before a main window exists.
SKIP: dict[str, str] = {}


def run(cmd: list[str], **kwargs) -> subprocess.CompletedProcess:
    return subprocess.run(cmd, capture_output=True, text=True, **kwargs)


def windows_for_pid(pid: int) -> list[tuple[str, int, int]]:
    found = run(["xdotool", "search", "--onlyvisible", "--pid", str(pid)])
    result = []
    for wid in found.stdout.split():
        geometry = run(["xdotool", "getwindowgeometry", "--shell", wid]).stdout
        fields = dict(line.split("=", 1) for line in geometry.splitlines() if "=" in line)
        try:
            width, height = int(fields["WIDTH"]), int(fields["HEIGHT"])
        except (KeyError, ValueError):
            continue
        if width >= 120 and height >= 120:
            result.append((wid, width, height))
    return result


def main_window(pid: int, timeout: float) -> tuple[str, int, int] | None:
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        windows = windows_for_pid(pid)
        if windows:
            return max(windows, key=lambda item: item[1] * item[2])
        time.sleep(0.25)
    return None


def window_size(wid: str) -> tuple[int, int]:
    geometry = run(["xdotool", "getwindowgeometry", "--shell", wid]).stdout
    fields = dict(line.split("=", 1) for line in geometry.splitlines() if "=" in line)
    return int(fields.get("WIDTH", 0)), int(fields.get("HEIGHT", 0))


def capture(wid: str, path: Path) -> bool:
    return run(["import", "-window", wid, str(path)]).returncode == 0 and path.exists()


def resize(wid: str, width: int, height: int, settle: float) -> tuple[int, int]:
    run(["xdotool", "windowsize", wid, str(width), str(height)])
    time.sleep(settle)
    return window_size(wid)


def band_usage(image, box: tuple[int, int, int, int], background) -> float | None:
    left, top, right, bottom = box
    if right - left < 16 or bottom - top < 16:
        return None
    region = image.crop(box).convert("RGB")
    pixels = region.getdata()
    used = sum(
        1
        for pixel in pixels
        if max(abs(pixel[0] - background[0]), abs(pixel[1] - background[1]), abs(pixel[2] - background[2]))
        > COLOR_TOLERANCE
    )
    return used / max(1, len(pixels))


def contact_sheet(paths: list[tuple[str, Path]], destination: Path) -> None:
    from PIL import Image, ImageDraw

    frames = []
    for label, path in paths:
        if path.exists():
            frame = Image.open(path).convert("RGB")
            scale = 420 / max(1, frame.height)
            frame = frame.resize((max(1, int(frame.width * scale)), 420))
            frames.append((label, frame))
    if not frames:
        return
    sheet = Image.new("RGB", (sum(f.width for _, f in frames) + 12 * len(frames), 446), (40, 40, 40))
    draw = ImageDraw.Draw(sheet)
    x = 0
    for label, frame in frames:
        sheet.paste(frame, (x, 24))
        draw.text((x + 4, 4), label, fill=(255, 255, 255))
        x += frame.width + 12
    sheet.save(destination)


def score(record: dict, enlarged: Path, background=WINDOW_BACKGROUND) -> None:
    from PIL import Image

    if not enlarged.exists() or "default" not in record:
        record["status"] = "capture-failed"
        return
    width, height = record["default"]
    image = Image.open(enlarged)
    big_w, big_h = image.size
    record["right_use"] = band_usage(image, (width + 8, 40, big_w - 8, big_h - 8), background)
    record["bottom_use"] = band_usage(image, (8, height + 8, big_w - 8, big_h - 8), background)
    uses = [use for use in (record["right_use"], record["bottom_use"]) if use is not None]
    record["status"] = "unused-growth" if uses and min(uses) < UNUSED_THRESHOLD else "ok"


def audit(example: str, binary: Path, out: Path, args) -> dict:
    from PIL import Image

    record: dict = {"example": example}
    profile = Path(tempfile.mkdtemp(prefix=f"resize-{example}-"))
    env = dict(os.environ)
    env.update(
        {
            "HOME": str(profile),
            "XDG_CONFIG_HOME": str(profile / "config"),
            "XDG_DATA_HOME": str(profile / "data"),
            "XDG_CACHE_HOME": str(profile / "cache"),
            "NGRS_FILE_MANAGER_FOLDER": str(profile),
            "NGRS_BATCH_RENAMER_FOLDER": str(profile),
        }
    )
    if args.gallery_folder:
        env["NGRS_GALLERY_FOLDER"] = str(args.gallery_folder)
    log = open(out / f"{example}.log", "w", encoding="utf-8")
    process = subprocess.Popen([str(binary)], cwd=ROOT, env=env, stdout=log, stderr=log, start_new_session=True)
    try:
        window = main_window(process.pid, args.window_timeout)
        if window is None:
            record["status"] = "no-window"
            return record
        wid, width, height = window
        time.sleep(args.startup_delay)
        width, height = window_size(wid)
        record["default"] = [width, height]
        shots = {
            "default": out / f"{example}-default.png",
            "enlarged": out / f"{example}-enlarged.png",
            "shrunk": out / f"{example}-shrunk.png",
        }
        capture(wid, shots["default"])
        target = (max(ENLARGED[0], width + 200), max(ENLARGED[1], height + 150))
        record["enlarged"] = list(resize(wid, *target, args.settle))
        capture(wid, shots["enlarged"])
        shrink = (max(360, int(width * 0.7)), max(280, int(height * 0.7)))
        record["shrink_request"] = list(shrink)
        record["shrunk"] = list(resize(wid, *shrink, args.settle))
        capture(wid, shots["shrunk"])
        record["alive"] = process.poll() is None

        score(record, shots["enlarged"], args.window_bg)
        contact_sheet(
            [(f"{key} {record.get(key, '')}", path) for key, path in shots.items()],
            out / f"{example}-sheet.png",
        )
        return record
    finally:
        try:
            os.killpg(process.pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, signal.SIGKILL)
        log.close()
        shutil.rmtree(profile, ignore_errors=True)


def write_report(records: list[dict], out: Path) -> None:
    (out / "report.json").write_text(json.dumps(records, indent=2), encoding="utf-8")
    lines = [
        "# Example resize audit",
        "",
        "| Example | Status | Default | Enlarged | Right use | Bottom use | Shrunk (requested) |",
        "| --- | --- | --- | --- | --- | --- | --- |",
    ]

    def fmt(value) -> str:
        if value is None:
            return "-"
        if isinstance(value, float):
            return f"{value:.0%}"
        if isinstance(value, list):
            return "x".join(str(v) for v in value)
        return str(value)

    for record in records:
        lines.append(
            "| {example} | {status} | {default} | {enlarged} | {right} | {bottom} | {shrunk} ({request}) |".format(
                example=record["example"],
                status=record.get("status", "-"),
                default=fmt(record.get("default")),
                enlarged=fmt(record.get("enlarged")),
                right=fmt(record.get("right_use")),
                bottom=fmt(record.get("bottom_use")),
                shrunk=fmt(record.get("shrunk")),
                request=fmt(record.get("shrink_request")),
            )
        )
    (out / "report.md").write_text("\n".join(lines) + "\n", encoding="utf-8")


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--only", nargs="*", help="Example names to audit (default: every gui_* example)")
    parser.add_argument("--out", type=Path, default=DEFAULT_OUT)
    parser.add_argument("--bin-dir", type=Path, default=ROOT / "target" / "debug" / "examples")
    parser.add_argument("--gallery-folder", type=Path, help="Folder for NGRS_GALLERY_FOLDER")
    parser.add_argument("--window-timeout", type=float, default=15.0)
    parser.add_argument("--startup-delay", type=float, default=1.5)
    parser.add_argument("--settle", type=float, default=1.2)
    parser.add_argument(
        "--window-bg",
        type=lambda text: tuple(int(text.lstrip("#")[i : i + 2], 16) for i in (0, 2, 4)),
        default=WINDOW_BACKGROUND,
        help="Theme window background as #rrggbb (default: GTK Adwaita #f6f5f4)",
    )
    parser.add_argument(
        "--rescore",
        action="store_true",
        help="Recompute metrics from the captures in --out without launching anything",
    )
    args = parser.parse_args()

    if args.rescore:
        records = json.loads((args.out / "report.json").read_text(encoding="utf-8"))
        for record in records:
            if "default" in record:
                score(record, args.out / f"{record['example']}-enlarged.png", args.window_bg)
        write_report(records, args.out)
        flagged = [record for record in records if record.get("status") != "ok"]
        print(f"{len(records)} examples rescored, {len(flagged)} flagged")
        return 0

    if not os.environ.get("DISPLAY"):
        print("No DISPLAY; run under xvfb-run -a -s '-screen 0 1920x1080x24'", file=sys.stderr)
        return 2
    names = args.only or sorted(path.stem for path in (ROOT / "examples").glob("gui_*.rs"))
    args.out.mkdir(parents=True, exist_ok=True)
    records = []
    for name in names:
        if name in SKIP:
            records.append({"example": name, "status": f"skipped: {SKIP[name]}"})
            continue
        binary = args.bin_dir / name
        if not binary.exists():
            records.append({"example": name, "status": "missing-binary"})
            continue
        record = audit(name, binary, args.out, args)
        print(f"{name}: {record.get('status')} right={record.get('right_use')} bottom={record.get('bottom_use')}", flush=True)
        records.append(record)
        write_report(records, args.out)
    write_report(records, args.out)
    flagged = [record for record in records if record.get("status") != "ok"]
    print(f"{len(records)} examples audited, {len(flagged)} flagged; report: {args.out / 'report.md'}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
