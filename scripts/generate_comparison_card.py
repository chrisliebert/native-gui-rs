#!/usr/bin/env python3
"""Generate decorated 3-platform comparison slide cards (1400x860 px) for the book.

Composites native screenshots from Windows (Win32), macOS (Cocoa), and Linux (GTK4)
into a polished, dark-themed presentation card matching the book's visual identity.
"""

from __future__ import annotations

import argparse
import os
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont, ImageFilter

# Default dimensions and palette matching the book's slide card aesthetic
CANVAS_WIDTH = 1400
CANVAS_HEIGHT = 860

COLOR_CANVAS_BG = (14, 23, 40)        # #0E1728
COLOR_CARD_BG = (21, 31, 50)          # #151F32
COLOR_CARD_BORDER = (42, 59, 92)      # #2A3B5C
COLOR_PANEL_BG = (11, 18, 32)         # #0B1220
COLOR_PANEL_BORDER = (30, 41, 59)     # #1E293B
COLOR_TEXT_PRIMARY = (255, 255, 255)  # #FFFFFF
COLOR_TEXT_MUTED = (148, 163, 184)    # #94A3B8
COLOR_TEXT_DIM = (100, 116, 139)      # #64748B
COLOR_ACCENT_CYAN = (66, 211, 235)    # #42D3EB
COLOR_ACCENT_MAGENTA = (215, 104, 255)# #D768FF
COLOR_ACCENT_EMERALD = (52, 211, 153) # #34D399


def load_font(size: int, bold: bool = False) -> ImageFont.ImageFont:
    """Find a clean sans-serif font across Windows, macOS, or Linux."""
    candidates = []
    if bold:
        candidates = [
            r"C:\Windows\Fonts\segoeuib.ttf",
            r"C:\Windows\Fonts\arialbd.ttf",
            "/System/Library/Fonts/SFProText-Bold.otf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
            "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
        ]
    else:
        candidates = [
            r"C:\Windows\Fonts\segoeui.ttf",
            r"C:\Windows\Fonts\arial.ttf",
            "/System/Library/Fonts/SFProText-Regular.otf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
        ]

    for c in candidates:
        if os.path.exists(c):
            try:
                return ImageFont.truetype(c, size)
            except Exception:
                continue

    return ImageFont.load_default()


def create_comparison_card(
    title: str,
    subtitle: str,
    win_path: str,
    mac_path: str,
    lin_path: str,
    output_path: str,
    accent: tuple[int, int, int] = COLOR_ACCENT_CYAN,
    example_id: str | None = None,
) -> None:
    canvas = Image.new("RGBA", (CANVAS_WIDTH, CANVAS_HEIGHT), COLOR_CANVAS_BG)
    draw = ImageDraw.Draw(canvas)

    # 1. Main outer card
    card_margin = 28
    card_rect = [card_margin, card_margin, CANVAS_WIDTH - card_margin, CANVAS_HEIGHT - card_margin]
    card_radius = 16
    draw.rounded_rectangle(card_rect, radius=card_radius, fill=COLOR_CARD_BG, outline=COLOR_CARD_BORDER, width=2)

    # 2. Top accent stripe
    accent_margin_x = 44
    accent_y = 44
    accent_height = 5
    draw.rounded_rectangle(
        [accent_margin_x, accent_y, CANVAS_WIDTH - accent_margin_x, accent_y + accent_height],
        radius=3,
        fill=accent,
    )

    # 3. Typography: Title & Subtitle
    font_title = load_font(30, bold=True)
    font_subtitle = load_font(17, bold=False)
    font_badge = load_font(13, bold=True)
    font_footer_bold = load_font(15, bold=True)
    font_footer_sub = load_font(13, bold=False)

    title_x = 54
    title_y = 66
    draw.text((title_x, title_y), title.upper(), fill=COLOR_TEXT_PRIMARY, font=font_title)

    subtitle_y = title_y + 44
    draw.text((title_x, subtitle_y), subtitle, fill=COLOR_TEXT_MUTED, font=font_subtitle)

    # 4. Three Platform Panels
    panel_y = 155
    panel_height = 615
    panel_width = 404
    panel_gap = 24
    start_x = 54

    platforms = [
        ("WINDOWS 11 (WIN32)", win_path, (0, 120, 212)),
        ("MACOS (COCOA)", mac_path, (168, 85, 247)),
        ("LINUX (GTK4)", lin_path, (233, 84, 32)),
    ]

    for idx, (label, img_path, badge_color) in enumerate(platforms):
        px = start_x + idx * (panel_width + panel_gap)
        panel_rect = [px, panel_y, px + panel_width, panel_y + panel_height]

        # Panel container background
        draw.rounded_rectangle(panel_rect, radius=12, fill=COLOR_PANEL_BG, outline=COLOR_PANEL_BORDER, width=1)

        # Platform badge pill at top of panel
        badge_padding_x = 12
        badge_padding_y = 5
        badge_text_bbox = draw.textbbox((0, 0), label, font=font_badge)
        bw = (badge_text_bbox[2] - badge_text_bbox[0]) + 2 * badge_padding_x
        bh = (badge_text_bbox[3] - badge_text_bbox[1]) + 2 * badge_padding_y

        badge_x = px + (panel_width - bw) // 2
        badge_y = panel_y + 14
        draw.rounded_rectangle(
            [badge_x, badge_y, badge_x + bw, badge_y + bh],
            radius=6,
            fill=(26, 36, 56),
            outline=badge_color,
            width=1,
        )
        draw.text((badge_x + badge_padding_x, badge_y + badge_padding_y - 1), label, fill=COLOR_TEXT_PRIMARY, font=font_badge)

        # Load and fit screenshot into the panel
        if os.path.exists(img_path):
            screenshot = Image.open(img_path).convert("RGBA")
            # Target box inside panel
            content_x = px + 12
            content_y = badge_y + bh + 14
            max_w = panel_width - 24
            max_h = (panel_y + panel_height - 14) - content_y

            # Compute aspect scale
            sw, sh = screenshot.size
            scale = min(max_w / sw, max_h / sh)
            new_w = max(1, int(sw * scale))
            new_h = max(1, int(sh * scale))

            resized = screenshot.resize((new_w, new_h), Image.Resampling.LANCZOS)

            # Center inside content box
            dest_x = content_x + (max_w - new_w) // 2
            dest_y = content_y + (max_h - new_h) // 2

            # Subtle drop shadow behind window
            shadow_offset = 4
            shadow_box = [dest_x + shadow_offset, dest_y + shadow_offset, dest_x + new_w + shadow_offset, dest_y + new_h + shadow_offset]
            draw.rounded_rectangle(shadow_box, radius=6, fill=(5, 8, 15, 180))

            # Composite screenshot
            canvas.alpha_composite(resized, (dest_x, dest_y))

            # Window border
            draw.rounded_rectangle([dest_x, dest_y, dest_x + new_w, dest_y + new_h], radius=4, outline=(51, 65, 85, 200), width=1)
        else:
            # Fallback if image missing
            err_text = f"Asset not found:\n{os.path.basename(img_path)}"
            draw.text((px + 30, panel_y + 200), err_text, fill=(239, 68, 68), font=font_subtitle)

    # 5. Footer Area
    footer_y = CANVAS_HEIGHT - 66
    draw.text((title_x, footer_y), "WIN32 · COCOA · GTK4", fill=accent, font=font_footer_bold)

    sub_footer = "GENUINE OPERATING SYSTEM CONTROLS · ONE SHARED RUST API"
    if example_id:
        sub_footer += f" · RUNNABLE EXAMPLE: {example_id}"
    draw.text((title_x, footer_y + 22), sub_footer, fill=COLOR_TEXT_DIM, font=font_footer_sub)

    # Save output
    os.makedirs(os.path.dirname(os.path.abspath(output_path)), exist_ok=True)
    canvas.save(output_path, "PNG", optimize=True)
    print(f"Generated comparison card: {output_path} ({CANVAS_WIDTH}x{CANVAS_HEIGHT})")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description="Generate 3-platform comparison slide cards.")
    parser.add_argument("--example", required=True, help="Widget example name, e.g. gui_widget_window")
    parser.add_argument("--title", required=True, help="Card title")
    parser.add_argument("--subtitle", required=True, help="Card subtitle")
    parser.add_argument("--output", required=True, help="Target PNG file path")
    parser.add_argument("--accent", choices=["cyan", "magenta", "emerald"], default="cyan")
    args = parser.parse_args()

    accent_map = {
        "cyan": COLOR_ACCENT_CYAN,
        "magenta": COLOR_ACCENT_MAGENTA,
        "emerald": COLOR_ACCENT_EMERALD,
    }

    win = f"docs/screenshots/windows/widgets/{args.example}.png"
    mac = f"docs/screenshots/macos/widgets/{args.example}.png"
    lin = f"docs/screenshots/linux/widgets/{args.example}.png"

    create_comparison_card(
        title=args.title,
        subtitle=args.subtitle,
        win_path=win,
        mac_path=mac,
        lin_path=lin,
        output_path=args.output,
        accent=accent_map[args.accent],
        example_id=f"examples/{args.example}.rs",
    )

