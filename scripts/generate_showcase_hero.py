#!/usr/bin/env python3
"""Generate hero showcase images for the Native GUI README.md.

Composites native screenshots from Windows 11 (Win32), macOS (Cocoa), and Linux (GTK4)
into an eye-catching, modern hero banner that visually conveys the value proposition
of Native GUI in under 10 seconds.
"""

from __future__ import annotations

import json
import os
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont, ImageFilter

CANVAS_WIDTH = 1440
CANVAS_HEIGHT = 720

# Modern dark theme palette
COLOR_BG_TOP = (13, 21, 39)        # #0D1527
COLOR_BG_BOTTOM = (8, 12, 22)      # #080C16
COLOR_CARD_BG = (17, 24, 39)       # #111827
COLOR_CARD_BORDER = (37, 49, 74)   # #25314A
COLOR_PANEL_HEADER = (24, 34, 53)  # #182235

COLOR_TEXT_PRIMARY = (255, 255, 255)
COLOR_TEXT_SECONDARY = (165, 180, 202)  # #A5B4CA
COLOR_TEXT_MUTED = (100, 116, 139)      # #64748B

COLOR_CYAN = (56, 189, 248)       # #38BDF8
COLOR_PURPLE = (192, 132, 252)    # #C084FC
COLOR_ORANGE = (251, 146, 60)     # #FB923C
COLOR_EMERALD = (52, 211, 153)    # #34D399


def load_font(size: int, bold: bool = False) -> ImageFont.ImageFont:
    """Find a clean sans-serif font across Windows, macOS, or Linux."""
    candidates = []
    if bold:
        candidates = [
            r"C:\Windows\Fonts\segoeuib.ttf",
            r"C:\Windows\Fonts\arialbd.ttf",
            "/System/Library/Fonts/SFProText-Bold.otf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ]
    else:
        candidates = [
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\arial.ttf",
            "/System/Library/Fonts/SFProText-Regular.otf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        ]

    for c in candidates:
        if os.path.exists(c):
            try:
                return ImageFont.truetype(c, size)
            except Exception:
                continue

    return ImageFont.load_default()


COMPARISON_JSON = Path(__file__).resolve().parent / "benchmarks" / "chart-data" / "comparison.json"


ARM64_JSON = COMPARISON_JSON.with_name("comparison-arm64.json")


def _native_row(path: Path) -> dict | None:
    if not path.exists():
        return None
    rows = json.loads(path.read_text(encoding="utf-8-sig"))
    return next((r for r in rows if r.get("name") == "native-gui"), None)


def _short_cpu(host: dict) -> str:
    cpu = host["cpu"].replace("(R)", "").replace("(TM)", "")
    for gen in ("12th Gen ", "13th Gen ", "14th Gen "):
        cpu = cpu.replace(gen, "")
    cpu = cpu.split(" - ")[0] + (" " + cpu.split(" - ")[1] if " - " in cpu else "")
    return " ".join(cpu.replace("Intel Core", "Core").split())


def benchmark_badge_text(path: Path = COMPARISON_JSON, arm_path: Path = ARM64_JSON) -> str:
    """Badge numbers come from the measured native-gui rows in comparison.json
    (x64) and comparison-arm64.json (ARM64), each labelled with its machine so
    the card matches the README headline. Values use MiB like comparison.md.
    """
    mib = 1024 * 1024
    parts = []
    for label, p in (("x64", path), ("ARM64", arm_path)):
        row = _native_row(p)
        if not row:
            continue
        ttw = row["ttw"]["median_ms"]
        ttw_text = f"{ttw:.1f}" if ttw < 100 else f"{ttw:.0f}"
        parts.append(
            f"{label}: {ttw_text} ms to first window, {row['ws']['working_set_bytes'] / mib:.1f} MiB working set, "
            f"{row['size'] / mib:.2f} MiB exe"
        )
    return "   |   ".join(parts)


def benchmark_fine_print(path: Path = COMPARISON_JSON, arm_path: Path = ARM64_JSON) -> str | None:
    """One short spec line per machine the badge numbers were measured on.

    Built from the `host` object run_comparison.ps1 writes into each row, so
    the card never states a spec that was not read from the benchmark host.
    """
    lines = []
    for label, p in (("x64", path), ("ARM64", arm_path)):
        row = _native_row(p)
        host = row.get("host") if row else None
        if not host:
            continue
        ram = f"{round(host['ram_bytes'] / 1024**3)} GB"
        if host.get("ram_type") and host.get("ram_mts"):
            ram += f" {host['ram_type']}-{host['ram_mts']}"
        os_name = host["os"].removeprefix("Microsoft ")
        line = (
            f"{label}: {_short_cpu(host)} ({host['cores']}C/{host['threads']}T)  ·  {ram}  ·  "
            f"{os_name} {host['os_display_version']} build {host['os_build']}"
        )
        if host.get("run_date"):
            line += f"  ·  measured {host['run_date']}"
        lines.append(line)
    if not lines:
        return None
    runs = _native_row(path)["ttw"]
    lines[-1] += f"  ·  release builds, median of {runs['runs']} launches after {runs.get('warmup_runs')} warm-ups"
    return "\n".join(lines)


def build_hero_showcase(
    app_name: str,
    title: str,
    subtitle: str,
    win_path: str,
    mac_path: str,
    lin_path: str,
    output_path: str,
) -> None:
    # 1. Base gradient canvas
    canvas = Image.new("RGBA", (CANVAS_WIDTH, CANVAS_HEIGHT), COLOR_BG_BOTTOM)
    draw = ImageDraw.Draw(canvas)

    # Vertical background gradient
    for y in range(CANVAS_HEIGHT):
        ratio = y / CANVAS_HEIGHT
        r = int(COLOR_BG_TOP[0] * (1 - ratio) + COLOR_BG_BOTTOM[0] * ratio)
        g = int(COLOR_BG_TOP[1] * (1 - ratio) + COLOR_BG_BOTTOM[1] * ratio)
        b = int(COLOR_BG_TOP[2] * (1 - ratio) + COLOR_BG_BOTTOM[2] * ratio)
        draw.line([(0, y), (CANVAS_WIDTH, y)], fill=(r, g, b, 255))

    # Top accent line with gradient glow
    for x in range(CANVAS_WIDTH):
        t = x / CANVAS_WIDTH
        if t < 0.5:
            tr = t * 2
            r = int(COLOR_CYAN[0] * (1 - tr) + COLOR_PURPLE[0] * tr)
            g = int(COLOR_CYAN[1] * (1 - tr) + COLOR_PURPLE[1] * tr)
            b = int(COLOR_CYAN[2] * (1 - tr) + COLOR_PURPLE[2] * tr)
        else:
            tr = (t - 0.5) * 2
            r = int(COLOR_PURPLE[0] * (1 - tr) + COLOR_ORANGE[0] * tr)
            g = int(COLOR_PURPLE[1] * (1 - tr) + COLOR_ORANGE[1] * tr)
            b = int(COLOR_PURPLE[2] * (1 - tr) + COLOR_ORANGE[2] * tr)
        draw.line([(x, 0), (x, 3)], fill=(r, g, b, 255))

    font_badge = load_font(12, bold=True)
    font_title = load_font(28, bold=True)
    font_sub = load_font(16, bold=False)
    font_panel_title = load_font(15, bold=True)
    font_panel_pill = load_font(12, bold=True)
    font_panel_foot = load_font(12, bold=False)
    font_bottom_pill = load_font(13, bold=True)

    # 2. Top Pill Tag
    top_badge_text = "NO WEBVIEW  ·  CONTROLS DRAWN BY THE OS  ·  HEADLESS CI TESTING"
    bbox = draw.textbbox((0, 0), top_badge_text, font=font_badge)
    tb_w = bbox[2] - bbox[0] + 24
    tb_h = bbox[3] - bbox[1] + 10
    tb_x = (CANVAS_WIDTH - tb_w) // 2
    tb_y = 26
    draw.rounded_rectangle(
        [tb_x, tb_y, tb_x + tb_w, tb_y + tb_h],
        radius=12,
        fill=(22, 33, 56),
        outline=(56, 189, 248, 180),
        width=1,
    )
    draw.text((tb_x + 12, tb_y + 4), top_badge_text, fill=COLOR_CYAN, font=font_badge)

    # 3. Main Title & Subtitle
    title_bbox = draw.textbbox((0, 0), title, font=font_title)
    t_w = title_bbox[2] - title_bbox[0]
    draw.text(((CANVAS_WIDTH - t_w) // 2, 62), title, fill=COLOR_TEXT_PRIMARY, font=font_title)

    sub_bbox = draw.textbbox((0, 0), subtitle, font=font_sub)
    s_w = sub_bbox[2] - sub_bbox[0]
    draw.text(((CANVAS_WIDTH - s_w) // 2, 104), subtitle, fill=COLOR_TEXT_SECONDARY, font=font_sub)

    # 4. Three Platform Cards
    panel_y = 142
    panel_h = 512
    margin_x = 36
    panel_gap = 20
    panel_w = (CANVAS_WIDTH - 2 * margin_x - 2 * panel_gap) // 3

    platforms = [
        {
            "name": "Windows 11",
            "pill": "Win32 Direct FFI",
            "color": COLOR_CYAN,
            "path": win_path,
            "footer": "user32.dll / comctl32 · Segoe UI · Direct FFI",
        },
        {
            "name": "macOS 27",
            "pill": "Cocoa / AppKit",
            "color": COLOR_PURPLE,
            "path": mac_path,
            "footer": "In-process objc2 AppKit · SF Pro · Zero IPC",
        },
        {
            "name": "Linux",
            "pill": "GTK4 / libadwaita",
            "color": COLOR_ORANGE,
            "path": lin_path,
            "footer": "Native GTK4 · Wayland & X11 · Cantarell",
        },
    ]

    for idx, plat in enumerate(platforms):
        px = margin_x + idx * (panel_w + panel_gap)
        panel_rect = [px, panel_y, px + panel_w, panel_y + panel_h]

        # Draw card container
        draw.rounded_rectangle(
            panel_rect,
            radius=12,
            fill=COLOR_CARD_BG,
            outline=COLOR_CARD_BORDER,
            width=1,
        )

        # Panel header banner
        header_h = 44
        draw.rounded_rectangle(
            [px, panel_y, px + panel_w, panel_y + header_h],
            radius=12,
            fill=COLOR_PANEL_HEADER,
            outline=COLOR_CARD_BORDER,
            width=1,
        )
        # Rectify bottom corners of header
        draw.rectangle([px, panel_y + header_h - 12, px + panel_w, panel_y + header_h], fill=COLOR_PANEL_HEADER)

        # Platform Name
        draw.text((px + 16, panel_y + 12), plat["name"], fill=COLOR_TEXT_PRIMARY, font=font_panel_title)

        # Platform Badge Pill
        p_text = plat["pill"]
        p_bbox = draw.textbbox((0, 0), p_text, font=font_panel_pill)
        pw = p_bbox[2] - p_bbox[0] + 16
        ph = p_bbox[3] - p_bbox[1] + 8
        p_x = px + panel_w - pw - 14
        p_y = panel_y + 10
        draw.rounded_rectangle(
            [p_x, p_y, p_x + pw, p_y + ph],
            radius=6,
            fill=(18, 26, 43),
            outline=plat["color"],
            width=1,
        )
        draw.text((p_x + 8, p_y + 3), p_text, fill=plat["color"], font=font_panel_pill)

        # Screenshot placement area
        content_x = px + 14
        content_y = panel_y + header_h + 12
        max_img_w = panel_w - 28
        max_img_h = panel_h - header_h - 56

        img_path = plat["path"]
        if os.path.exists(img_path):
            screenshot = Image.open(img_path).convert("RGBA")
            sw, sh = screenshot.size
            scale = min(max_img_w / sw, max_img_h / sh)
            new_w = max(1, int(sw * scale))
            new_h = max(1, int(sh * scale))

            resized = screenshot.resize((new_w, new_h), Image.Resampling.LANCZOS)

            dest_x = content_x + (max_img_w - new_w) // 2
            dest_y = content_y + (max_img_h - new_h) // 2

            # Drop shadow
            shadow_offset = 5
            shadow_box = [
                dest_x + shadow_offset,
                dest_y + shadow_offset,
                dest_x + new_w + shadow_offset,
                dest_y + new_h + shadow_offset,
            ]
            draw.rounded_rectangle(shadow_box, radius=8, fill=(0, 0, 0, 160))

            # Composite screenshot
            canvas.alpha_composite(resized, (dest_x, dest_y))

            # Window border
            draw.rounded_rectangle(
                [dest_x, dest_y, dest_x + new_w, dest_y + new_h],
                radius=6,
                outline=(60, 75, 105, 180),
                width=1,
            )
        else:
            draw.text((content_x + 20, content_y + 100), f"Missing: {img_path}", fill=(240, 80, 80), font=font_sub)

        # Panel Footer
        foot_y = panel_y + panel_h - 32
        foot_text = plat["footer"]
        f_bbox = draw.textbbox((0, 0), foot_text, font=font_panel_foot)
        fw = f_bbox[2] - f_bbox[0]
        draw.text((px + (panel_w - fw) // 2, foot_y), foot_text, fill=COLOR_TEXT_MUTED, font=font_panel_foot)

    # 5. Bottom feature pill
    fine = benchmark_fine_print()
    bottom_y = CANVAS_HEIGHT - (62 if fine else 44)
    b_text = benchmark_badge_text()
    b_bbox = draw.textbbox((0, 0), b_text, font=font_bottom_pill)
    bw = b_bbox[2] - b_bbox[0]
    draw.text(((CANVAS_WIDTH - bw) // 2, bottom_y), b_text, fill=COLOR_EMERALD, font=font_bottom_pill)

    # Fine print: the machine the badge numbers came from.
    if fine:
        font_fine = load_font(12)
        for i, line in enumerate(fine.split("\n")):
            f_bbox = draw.textbbox((0, 0), line, font=font_fine)
            fw = f_bbox[2] - f_bbox[0]
            draw.text(((CANVAS_WIDTH - fw) // 2, CANVAS_HEIGHT - 38 + i * 16), line, fill=COLOR_TEXT_SECONDARY, font=font_fine)

    os.makedirs(os.path.dirname(os.path.abspath(output_path)), exist_ok=True)
    canvas.save(output_path, "PNG", optimize=True)
    print(f"Generated hero showcase: {output_path} ({CANVAS_WIDTH}x{CANVAS_HEIGHT})")


if __name__ == "__main__":
    # 1. Flagship app showcase: TODO Board
    build_hero_showcase(
        app_name="gui_todo_board",
        title="ONE RUST CODEBASE. THREE NATIVE OPERATING SYSTEMS.",
        subtitle="Genuine native controls on Windows (Win32), macOS (Cocoa), and Linux (GTK4) — same code, no webview.",
        win_path="docs/screenshots/windows/apps/gui_todo_board.png",
        mac_path="docs/screenshots/macos/apps/gui_todo_board.png",
        lin_path="docs/screenshots/linux/apps/gui_todo_board.png",
        output_path="docs/screenshots/comparisons/showcase_hero.png",
    )

    # 1b. Todo-board card (same captures as the hero, older title used by some docs)
    build_hero_showcase(
        app_name="gui_todo_board",
        title="NATIVE GUI: ONE CODEBASE, THREE NATIVE DESKTOPS",
        subtitle="The exact same Rust application running with genuine Win32, AppKit (macOS), and GTK4 (Linux) controls.",
        win_path="docs/screenshots/windows/apps/gui_todo_board.png",
        mac_path="docs/screenshots/macos/apps/gui_todo_board.png",
        lin_path="docs/screenshots/linux/apps/gui_todo_board.png",
        output_path="docs/screenshots/comparisons/showcase_todo_board.png",
    )

    # 2. Controls Lab showcase: Deep widget catalog
    build_hero_showcase(
        app_name="gui_controls_lab",
        title="GENUINE PLATFORM WIDGETS & CONTROLS",
        subtitle="Real Win32 controls, real AppKit views, and real GTK4 widgets with platform styling, fonts, and accessibility.",
        win_path="docs/screenshots/windows/apps/gui_controls_lab.png",
        mac_path="docs/screenshots/macos/apps/gui_controls_lab.png",
        lin_path="docs/screenshots/linux/apps/gui_controls_lab.png",
        output_path="docs/screenshots/comparisons/showcase_controls_lab.png",
    )

    # 3. CSV Workbench showcase: Production complexity
    build_hero_showcase(
        app_name="gui_csv_editor",
        title="FULL DESKTOP APPLICATIONS",
        subtitle="Tabular data grids, menus, dialogs, formula engines, and responsive layouts without a browser runtime.",
        win_path="docs/screenshots/windows/apps/gui_csv_editor.png",
        mac_path="docs/screenshots/macos/apps/gui_csv_editor.png",
        lin_path="docs/screenshots/linux/apps/gui_csv_editor.png",
        output_path="docs/screenshots/comparisons/showcase_csv_editor.png",
    )

    # 4. Visual GUI Builder showcase: WYSIWYG Designer
    build_hero_showcase(
        app_name="gui_wysiwyg_editor",
        title="VISUAL GUI BUILDER & LAYOUT DESIGNER",
        subtitle="Interactive WYSIWYG editor with drag-and-drop hierarchy, live property inspector, and code export.",
        win_path="docs/screenshots/windows/apps/gui_wysiwyg_editor.png",
        mac_path="docs/screenshots/macos/apps/gui_wysiwyg_editor.png",
        lin_path="docs/screenshots/linux/apps/gui_wysiwyg_editor.png",
        output_path="docs/screenshots/comparisons/showcase_builder.png",
    )

    # 5. Native System Dialogs & Pickers showcase
    build_hero_showcase(
        app_name="gui_dialog_confirm",
        title="GENUINE NATIVE SYSTEM DIALOGS",
        subtitle="File pickers, modal alerts, color selectors, and font panels matching native OS look and feel.",
        win_path="docs/screenshots/windows/widgets/gui_dialog_confirm.png",
        mac_path="docs/screenshots/macos/widgets/gui_dialog_confirm.png",
        lin_path="docs/screenshots/linux/widgets/gui_dialog_confirm.png",
        output_path="docs/screenshots/comparisons/showcase_dialogs.png",
    )

    # 6. Portable Toolbars showcase
    build_hero_showcase(
        app_name="gui_widget_toolbar",
        title="PORTABLE NATIVE SYSTEM TOOLBARS",
        subtitle="Native OS toolbar strips with system icons, toggle buttons, exclusive radio groups, and dropdowns.",
        win_path="docs/screenshots/windows/widgets/gui_widget_toolbar.png",
        mac_path="docs/screenshots/macos/widgets/gui_widget_toolbar.png",
        lin_path="docs/screenshots/linux/widgets/gui_widget_toolbar.png",
        output_path="docs/screenshots/comparisons/showcase_toolbars.png",
    )

    # 7. Text Input Choices showcase
    build_hero_showcase(
        app_name="gui_text_editor",
        title="NATIVE TEXT EDITING & INPUT CONTROLS",
        subtitle="Single-line entries, multiline text areas with word wrap, and styled documents with native cursor and IME.",
        win_path="docs/screenshots/windows/apps/gui_text_editor.png",
        mac_path="docs/screenshots/macos/apps/gui_text_editor.png",
        lin_path="docs/screenshots/linux/apps/gui_text_editor.png",
        output_path="docs/screenshots/comparisons/showcase_text_inputs.png",
    )

    # 8. GPU Canvases showcase
    build_hero_showcase(
        app_name="gui_gpu_paint",
        title="HARDWARE-ACCELERATED GPU CANVASES",
        subtitle="Direct Vulkan surfaces on Windows and Linux, and native Apple Metal layers on macOS, in the same process.",
        win_path="docs/screenshots/windows/demos/gui_gpu_paint.png",
        mac_path="docs/screenshots/macos/demos/gui_gpu_paint.png",
        lin_path="docs/screenshots/linux/demos/gui_gpu_paint.png",
        output_path="docs/screenshots/comparisons/showcase_gpu_canvas.png",
    )
