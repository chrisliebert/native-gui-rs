#!/usr/bin/env python3
"""Focused fixtures for the legacy GTK screenshot-manifest verifier."""

from __future__ import annotations

import json
import os
import struct
import subprocess
import tempfile
import unittest
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
VERIFIER = ROOT / "scripts" / "verify_screenshot_manifest.sh"


def png_chunk(kind: bytes, data: bytes) -> bytes:
    return (
        struct.pack(">I", len(data))
        + kind
        + data
        + struct.pack(">I", zlib.crc32(kind + data) & 0xFFFFFFFF)
    )


def write_png(path: Path, width: int, height: int, *, indexed_1bit: bool = False) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    if indexed_1bit:
        bit_depth, color_type = 1, 3
        row = b"\x00" + bytes((width + 7) // 8)
    else:
        bit_depth, color_type = 8, 6
        row = b"\x00" + bytes((255, 255, 255, 255)) * width
    raw = row * height
    ihdr = struct.pack(">IIBBBBB", width, height, bit_depth, color_type, 0, 0, 0)
    chunks = [png_chunk(b"IHDR", ihdr)]
    if indexed_1bit:
        chunks.append(png_chunk(b"PLTE", b"\x00\x00\x00\xff\xff\xff"))
    chunks.extend((png_chunk(b"IDAT", zlib.compress(raw)), png_chunk(b"IEND", b"")))
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + b"".join(chunks))


class ScreenshotManifestVerifierTests(unittest.TestCase):
    def run_verifier(self, entries: list[dict], images: dict[str, tuple[int, int, bool]] | None = None):
        images = images or {}
        with tempfile.TemporaryDirectory() as directory:
            base = Path(directory)
            examples = base / "examples"
            docs = base / "docs"
            examples.mkdir()
            features = []
            gallery_lines = []
            for entry in entries:
                name = entry["feature"]
                (examples / f"{name}.rs").write_text("fn main() {}\n", encoding="utf-8")
                feature = dict(entry)
                features.append(feature)
                image = images.get(name)
                if image:
                    width, height, indexed_1bit = image
                    shot = feature["screenshot"]
                    png_path = docs / shot
                    write_png(png_path, width, height, indexed_1bit=indexed_1bit)
                    if indexed_1bit:
                        self.assertLess(png_path.stat().st_size, 200)
                if feature["status"] == "captured":
                    gallery_lines.append(
                        f"![{name}](screenshots/linux/widgets/{name}.png)"
                    )
            manifest = base / "manifest.json"
            manifest.write_text(json.dumps({"features": features}), encoding="utf-8")
            gallery = docs / "screenshot-gallery.md"
            gallery.parent.mkdir(parents=True, exist_ok=True)
            gallery.write_text("\n".join(gallery_lines), encoding="utf-8")
            env = os.environ.copy()
            env.update(
                NATIVE_GUI_MANIFEST=str(manifest),
                NATIVE_GUI_GALLERY=str(gallery),
                NATIVE_GUI_EXAMPLES_DIR=str(examples),
            )
            return subprocess.run(
                ["bash", str(VERIFIER)],
                cwd=ROOT,
                env=env,
                text=True,
                capture_output=True,
                check=False,
            )

    @staticmethod
    def entry(name: str, status: str = "captured") -> dict:
        return {
            "feature": name,
            "screenshot": f"screenshots/linux/widgets/{name}.png",
            "status": status,
        }

    def test_gtk_unsupported_dialogs_may_be_pending_without_images(self) -> None:
        result = self.run_verifier(
            [
                self.entry("gui_widget_color_dialog", "pending"),
                self.entry("gui_widget_font_dialog", "pending"),
                self.entry("gui_widget_window"),
            ],
            {"gui_widget_window": (640, 480, True)},
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("3 features validated", result.stdout)

    def test_other_pending_cell_is_rejected(self) -> None:
        result = self.run_verifier([self.entry("gui_widget_button", "pending")])
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("gui_widget_button has status 'pending'", result.stdout)

    def test_captured_entry_without_image_is_rejected(self) -> None:
        result = self.run_verifier([self.entry("gui_widget_button")])
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("gui_widget_button screenshot file missing", result.stdout)

    def test_pending_dialog_with_an_image_is_rejected(self) -> None:
        result = self.run_verifier(
            [self.entry("gui_widget_color_dialog", "pending")],
            {"gui_widget_color_dialog": (640, 480, False)},
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("gui_widget_color_dialog has status 'pending'", result.stdout)

    def test_bare_window_with_wrong_dimensions_is_rejected(self) -> None:
        result = self.run_verifier(
            [self.entry("gui_widget_window")],
            {"gui_widget_window": (639, 480, False)},
        )
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("gui_widget_window screenshot decodes to a single uniform colour", result.stdout)


if __name__ == "__main__":
    unittest.main()
