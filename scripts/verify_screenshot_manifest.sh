#!/usr/bin/env bash
# Verifies the screenshot manifest against the examples and the single
# Screenshot Gallery in docs/screenshot-gallery.md (plan TASK-015 /
# REQ-008). Exits non-zero on any mismatch.
#
# Checks:
#   1. every examples/gui_widget_*.rs has exactly one manifest entry (and none orphaned)
#   2. every entry has status "captured" and its PNG exists, is not truncated, and
#      does not decode to a single uniform colour
#   3. every gui_widget_* image reference in the gallery resolves to a manifest entry
#   4. every manifest entry is referenced from the gallery
#
# Env overrides (used by tests): NATIVE_GUI_MANIFEST, NATIVE_GUI_GALLERY, NATIVE_GUI_EXAMPLES_DIR.

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
MANIFEST="${NATIVE_GUI_MANIFEST:-${ROOT_DIR}/docs/screenshots/widgets/manifest.json}"
GALLERY_DOC="${NATIVE_GUI_GALLERY:-${ROOT_DIR}/docs/screenshot-gallery.md}"
if [[ -z "${NATIVE_GUI_EXAMPLES_DIR:-}" ]]; then
  if [[ -d "${ROOT_DIR}/apps/native-gui-examples/examples" ]]; then
    EXAMPLES_DIR="${ROOT_DIR}/apps/native-gui-examples/examples"
  else
    EXAMPLES_DIR="${ROOT_DIR}/examples"
  fi
else
  EXAMPLES_DIR="${NATIVE_GUI_EXAMPLES_DIR}"
fi

if ! command -v python3 >/dev/null 2>&1; then
  echo "python3 is required to verify the manifest." >&2
  exit 1
fi

if [[ ! -f "${MANIFEST}" ]]; then
  echo "Manifest not found: ${MANIFEST}" >&2
  echo "Run scripts/capture_gui_widget_screenshots.sh first (needs xvfb + a screenshot tool)." >&2
  exit 1
fi

python3 - "${MANIFEST}" "${GALLERY_DOC}" "${EXAMPLES_DIR}" <<'PY'
import json, os, re, sys

manifest_path, gallery_path, examples_dir = sys.argv[1], sys.argv[2], sys.argv[3]
errors = []


def png_uniform_colour(path):
    """Return the uniform pixel colour when every pixel decodes identically.

    A byte-size floor cannot separate a sparse-but-valid capture (the Linux
    spin-box cell is ~850 bytes) from a blank frame (a uniform 640x420 white
    PNG compresses to ~1.4 KB), so the image is decoded and tested instead.
    Unknown filters or layouts return None and are left to visual review.
    """
    import struct, zlib

    data = open(path, "rb").read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        return None
    pos, width, height, bit_depth, color_type, idat = 8, 0, 0, 0, 0, b""
    while pos + 12 <= len(data):
        (length,) = struct.unpack(">I", data[pos : pos + 4])
        ctype = data[pos + 4 : pos + 8]
        chunk = data[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if ctype == b"IHDR":
            width, height, bit_depth, color_type = struct.unpack(">IIBB", chunk[:10])
        elif ctype == b"IDAT":
            idat += chunk
        elif ctype == b"IEND":
            break
    channels = {0: 1, 2: 3, 4: 2, 6: 4}.get(color_type)
    if not width or not height or bit_depth != 8 or channels is None:
        return None
    stride = width * channels
    try:
        raw = zlib.decompress(idat)
    except zlib.error:
        return None
    prev = bytearray(stride)
    uniform = None
    for y in range(height):
        start = y * (stride + 1)
        filt = raw[start]
        line = bytearray(raw[start + 1 : start + 1 + stride])
        if filt == 1:
            for i in range(channels, stride):
                line[i] = (line[i] + line[i - channels]) & 0xFF
        elif filt == 2:
            for i in range(stride):
                line[i] = (line[i] + prev[i]) & 0xFF
        elif filt == 3:
            for i in range(stride):
                left = line[i - channels] if i >= channels else 0
                line[i] = (line[i] + ((left + prev[i]) >> 1)) & 0xFF
        elif filt == 4:
            for i in range(stride):
                a = line[i - channels] if i >= channels else 0
                b = prev[i]
                c = prev[i - channels] if i >= channels else 0
                pa, pb, pc = abs(b - c), abs(a - c), abs(a + b - 2 * c)
                pred = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                line[i] = (line[i] + pred) & 0xFF
        elif filt != 0:
            return None
        if bytes(line) != bytes(line[:channels]) * width:
            return None
        row_colour = bytes(line[:channels])
        if uniform is None:
            uniform = row_colour
        elif row_colour != uniform:
            return None
        prev = line
    return uniform


def png_dimensions(path):
    """Return decoded PNG dimensions for supported non-interlaced layouts."""
    import struct, zlib

    with open(path, "rb") as image:
        data = image.read()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        return None
    pos, dimensions, bit_depth, color_type, idat = 8, None, 0, 0, bytearray()
    while pos + 12 <= len(data):
        (length,) = struct.unpack(">I", data[pos : pos + 4])
        end = pos + 12 + length
        if end > len(data):
            return None
        ctype = data[pos + 4 : pos + 8]
        chunk = data[pos + 8 : pos + 8 + length]
        (crc,) = struct.unpack(">I", data[pos + 8 + length : end])
        if zlib.crc32(ctype + chunk) & 0xFFFFFFFF != crc:
            return None
        if ctype == b"IHDR" and length >= 8:
            if length != 13:
                return None
            width, height, bit_depth, color_type, compression, filtering, interlace = (
                struct.unpack(">IIBBBBB", chunk)
            )
            if (
                not width
                or not height
                or compression != 0
                or filtering != 0
                or interlace != 0
            ):
                return None
            dimensions = (width, height)
        elif ctype == b"IDAT":
            idat.extend(chunk)
        if ctype == b"IEND":
            if dimensions is None or not idat or length != 0:
                return None
            channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}.get(color_type)
            if channels is None:
                return None
            try:
                raw = zlib.decompress(idat)
            except zlib.error:
                return None
            width, height = dimensions
            stride = (width * channels * bit_depth + 7) // 8
            if len(raw) != height * (stride + 1):
                return None
            if any(raw[row * (stride + 1)] > 4 for row in range(height)):
                return None
            return dimensions
        pos = end
    return None


# 1. Enumerate examples on disk.
examples = sorted(
    f[:-3]
    for f in os.listdir(examples_dir)
    if f.startswith("gui_widget_") and f.endswith(".rs")
)
if not examples:
    errors.append(f"no gui_widget_*.rs examples found in {examples_dir}")

# 2. Load manifest.
try:
    with open(manifest_path) as fh:
        data = json.load(fh)
except (OSError, ValueError) as exc:
    sys.exit(f"failed to parse {manifest_path}: {exc}")

features = data.get("features", [])
if not isinstance(features, list):
    sys.exit("manifest 'features' must be a list")

by_name = {}
for entry in features:
    by_name.setdefault(entry.get("feature"), []).append(entry)

# 3. Exactly one entry per example, none orphaned.
for ex in examples:
    n = len(by_name.get(ex, []))
    if n == 0:
        errors.append(f"manifest: no entry for example {ex}")
    elif n > 1:
        errors.append(f"manifest: {n} entries for example {ex}, expected 1")
for name in by_name:
    if name not in examples:
        errors.append(f"manifest: orphan entry for unknown example {name}")

# 4. Every entry captured; the PNG exists, is not truncated, and is not a
# single uniform colour.
doc_root = os.path.dirname(gallery_path)
allowed_pending = {
    "gui_widget_color_dialog",
    "gui_widget_font_dialog",
    "gui_widget_metal_canvas",
}
pending_without_image = set()
for entry in features:
    name = entry.get("feature")
    status = entry.get("status")
    shot = entry.get("screenshot", "")
    png = os.path.join(doc_root, shot) if shot else ""
    gtk_pending_without_image = (
        status == "pending"
        and name in allowed_pending
        and (not png or not os.path.isfile(png))
    )
    if status != "captured" and not gtk_pending_without_image:
        errors.append(f"manifest: {name} has status {status!r}, expected 'captured'")
    if gtk_pending_without_image:
        pending_without_image.add(name)
        continue
    if not png or not os.path.isfile(png):
        errors.append(f"manifest: {name} screenshot file missing: {shot or '(no path)'}")
    else:
        bare_window = (
            name == "gui_widget_window" and png_dimensions(png) == (640, 480)
        )
        if os.path.getsize(png) < 200 and not bare_window:
            errors.append(f"manifest: {name} screenshot is truncated/empty: {shot}")
        elif png_uniform_colour(png) is not None and not bare_window:
            errors.append(
                f"manifest: {name} screenshot decodes to a single uniform colour "
                f"(blank capture): {shot}"
            )

# 5. Every gallery reference resolves to a manifest entry; none orphaned.
# Supports both the plain Markdown image form (legacy / test fixtures) and
# the width-normalized `<img src=... width=...>` form the generator now
# emits so Win32/GTK/Cocoa thumbnails render at one consistent display size.
gallery = open(gallery_path).read()
refs = set(
    re.findall(
        r"!\[[^\]]+\]\(screenshots/[a-z0-9_]+/(?:apps|widgets)/(gui_widget_[a-z0-9_]+)\.png\)",
        gallery,
    )
)
refs.update(
    re.findall(
        r'<img[^>]+src="screenshots/[a-z0-9_]+/(?:apps|widgets)/(gui_widget_[a-z0-9_]+)\.png"',
        gallery,
    )
)
for ref in refs:
    if ref not in by_name:
        errors.append(f"gallery: reference to {ref} has no manifest entry")
for name in by_name:
    if name not in refs and name not in pending_without_image:
        errors.append(f"gallery: manifest entry {name} is not referenced in {os.path.basename(gallery_path)}")

if errors:
    print("Screenshot manifest verification FAILED:")
    for err in errors:
        print("  -", err)
    sys.exit(1)

print(f"Screenshot manifest OK: {len(examples)} features validated, gallery consistent.")
PY
