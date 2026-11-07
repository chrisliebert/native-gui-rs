#!/usr/bin/env python3
"""Cross-backend screenshot report for the manual Screenshots workflow.

Reads a tree of fresh captures (``<candidates>/<lane>/{apps,demos,widgets,...}``
as written by the existing ``scripts/capture_*`` lanes with ``--output-dir``),
compares every capture against the blessed pHash baselines in
``docs/screenshots/baselines/<lane>.json`` with the same algorithm and
thresholds as ``scripts/visual_regression.py``, and writes one self-contained
report directory:

* ``index.html``   - open in a browser: summary per backend, a "needs review"
  list (baseline | fresh | diff side by side), and a grid with one row per
  manifest example and one column per backend.
* ``report.json``  - the same data for tooling.
* ``summary.md``   - short Markdown summary (the workflow appends it to the
  job summary page).
* ``images/``      - thumbnails and full-size images the HTML links to.

With ``--baseline-update-dir`` it also stages a ready-to-commit baseline
update (fresh PNGs plus merged ``baselines/<lane>.json``). Nothing under
``docs/`` is modified by this script.

Pillow is optional: with it the report gets small thumbnails and diff
heatmaps; without it full-size images are linked and no heatmap is drawn. The
pHash numbers always come from ``visual_regression.py`` itself so the report
and the CI gate cannot disagree.

Usage::

    python3 scripts/screenshot_report.py --candidates target/screenshot-candidates \
        --out target/screenshot-report [--baseline-update-dir target/screenshot-baseline-update]
"""

import argparse
import hashlib
import html
import json
import os
import shutil
import statistics
import sys
from pathlib import Path
from typing import Any, Dict, List, Optional

sys.path.insert(0, str(Path(__file__).resolve().parent))
import visual_regression as vr  # noqa: E402  (sibling script, stdlib only)

try:  # optional, only for thumbnails and diff heatmaps
    from PIL import Image as PILImage, ImageChops, ImageOps  # type: ignore

    HAVE_PIL = True
except Exception:  # pragma: no cover - depends on the runner
    HAVE_PIL = False

ROOT = vr.ROOT
LANE_ORDER = ["linux", "windows", "macos", "web", "tui"]
LANE_LABEL = {
    "linux": "Linux · GTK4",
    "windows": "Windows · Win32",
    "macos": "macOS · Cocoa",
    "web": "Web · WASM",
    "tui": "TUI · cell grid",
}
NATIVE_LANES = ("linux", "windows", "macos")
# Statuses that block (same set the CI gate fails on, minus "new"/"missing",
# which a partial or filtered manual run produces legitimately).
REGRESSION = ("changed", "dimensions", "unreadable")
INFO = ("scale-only", "new", "not-captured")
THUMB_WIDTH = 360
BLANK_STDDEV = 3.0  # 32x32 luminance grid std-dev below this looks blank
ASPECT_TOLERANCE = 0.35  # vs the median aspect of the native lanes


def _fingerprint(path: Path) -> Dict[str, Any]:
    data = path.read_bytes()
    out: Dict[str, Any] = {"sha256": hashlib.sha256(data).hexdigest()}
    image = vr.decode_png(data)
    grid, mean_gray = vr._gray_grid(image)
    flat = [v for row in grid for v in row]
    out.update(
        width=image.width,
        height=image.height,
        phash=vr._phash_from_grid(grid),
        mean_gray=round(mean_gray, 1),
        stddev=round(statistics.pstdev(flat), 2),
    )
    return out


def _scale_ratio(cw: int, ch: int, bw: int, bh: int) -> Optional[float]:
    """Return 2.0 / 0.5 when one image is a Retina (2x) copy of the other."""
    for ratio in (2.0, 0.5):
        if bw and bh and abs(cw * ratio - bw) <= 0.03 * bw and abs(ch * ratio - bh) <= 0.03 * bh:
            return ratio
    return None


def compare_capture(lane: str, rel: str, cand: Path, base: Optional[Dict[str, Any]], threshold: int) -> Dict[str, Any]:
    rec: Dict[str, Any] = {"lane": lane, "path": rel, "threshold": threshold, "hamming": None}
    try:
        fp = _fingerprint(cand)
    except vr.PNGDecodeError as exc:
        rec.update(status="unreadable", detail=str(exc))
        return rec
    rec.update(width=fp["width"], height=fp["height"], mean_gray=fp["mean_gray"], stddev=fp["stddev"])
    if base is None:
        rec.update(status="new", detail="not in the blessed baseline")
        return rec
    rec.update(baseline_width=base.get("width"), baseline_height=base.get("height"))
    if fp["sha256"] == base.get("sha256"):
        rec.update(status="pass", hamming=0, detail="byte-identical")
        return rec
    hamming = vr.hamming_distance(fp["phash"], int(base["phash"], 16))
    rec["hamming"] = hamming
    same_dims = (fp["width"], fp["height"]) == (base.get("width"), base.get("height"))
    if same_dims:
        if hamming > threshold:
            rec.update(status="changed", detail=f"pHash {hamming}/{vr.HASH_BITS} > {threshold}")
        else:
            rec.update(status="pass", detail=f"pHash {hamming}/{vr.HASH_BITS}")
        return rec
    dims = f"{fp['width']}x{fp['height']} vs baseline {base.get('width')}x{base.get('height')}"
    ratio = _scale_ratio(fp["width"], fp["height"], base.get("width") or 0, base.get("height") or 0)
    if ratio is not None and hamming <= threshold:
        rec.update(
            status="scale-only",
            detail=f"{dims}: same picture at {'2x' if ratio == 2.0 else '1x'} vs a "
            f"{'1x' if ratio == 2.0 else 'Retina 2x'} baseline (pHash {hamming})",
        )
    else:
        rec.update(status="dimensions" if ratio is None else "changed", detail=f"{dims}; pHash {hamming}")
    return rec


def _thumb(src: Path, dest: Path) -> None:
    dest.parent.mkdir(parents=True, exist_ok=True)
    if HAVE_PIL:
        with PILImage.open(src) as im:
            im = im.convert("RGB")
            if im.width > THUMB_WIDTH:
                im = im.resize((THUMB_WIDTH, max(1, round(im.height * THUMB_WIDTH / im.width))))
            im.save(dest, optimize=True)
    else:
        shutil.copyfile(src, dest)


def _diff(base: Path, cand: Path, dest: Path) -> bool:
    if not HAVE_PIL:
        return False
    with PILImage.open(base) as b, PILImage.open(cand) as c:
        b, c = b.convert("RGB"), c.convert("RGB")
        if c.size != b.size:
            c = c.resize(b.size)
        delta = ImageOps.autocontrast(ImageChops.difference(b, c).convert("L"))
        heat = ImageOps.colorize(delta, black="#ffffff", white="#d00000")
        dest.parent.mkdir(parents=True, exist_ok=True)
        heat.save(dest, optimize=True)
    return True


def _rel(p: Path, root: Path) -> str:
    return os.path.relpath(p, root).replace(os.sep, "/")


def build(args: argparse.Namespace) -> int:
    out: Path = args.out
    out.mkdir(parents=True, exist_ok=True)
    img_root = out / "images"
    committed_root: Path = args.committed
    baseline_dir: Path = args.baselines
    manifest = json.loads(args.manifest.read_text(encoding="utf-8"))
    lanes = [l for l in LANE_ORDER if (args.candidates / l).is_dir() and any((args.candidates / l).rglob("*.png"))]
    status_files = {}
    for lane in LANE_ORDER:
        s = args.candidates / f"{lane}.status"
        if s.is_file():
            status_files[lane] = s.read_text(encoding="utf-8").strip()

    records: Dict[str, Dict[str, Dict[str, Any]]] = {}  # lane -> rel -> record
    for lane in lanes:
        lane_dir = args.candidates / lane
        bpath = baseline_dir / f"{lane}.json"
        baseline = vr.load_baseline(bpath)["files"] if bpath.is_file() else {}
        threshold = vr.LANE_THRESHOLDS.get(lane, 6)
        lane_recs: Dict[str, Dict[str, Any]] = {}
        for png in vr._lane_files(lane_dir):
            rel = png.relative_to(lane_dir).as_posix()
            rec = compare_capture(lane, rel, png, baseline.get(rel), threshold)
            thumb = img_root / lane / "thumb" / rel
            full = img_root / lane / "fresh" / rel
            full.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(png, full)
            _thumb(png, thumb)
            rec["fresh"] = _rel(full, out)
            rec["thumb"] = _rel(thumb, out)
            committed = committed_root / lane / rel
            if rec["status"] not in ("pass", "new") and committed.is_file():
                bcopy = img_root / lane / "baseline" / rel
                bcopy.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(committed, bcopy)
                rec["baseline_image"] = _rel(bcopy, out)
                dpath = img_root / lane / "diff" / rel
                if _diff(committed, png, dpath):
                    rec["diff_image"] = _rel(dpath, out)
            lane_recs[rel] = rec
        for rel in sorted(set(baseline) - set(lane_recs)):
            lane_recs[rel] = {
                "lane": lane,
                "path": rel,
                "status": "not-captured",
                "detail": "in the baseline but not captured by this run (filtered run or capture failure; see the lane log)",
            }
        records[lane] = lane_recs

    # Manifest grid + cross-platform checks.
    rows: List[Dict[str, Any]] = []
    for entry in manifest.get("entries", []):
        cells: Dict[str, Dict[str, Any]] = {}
        for lane in LANE_ORDER:
            plat = entry.get("platforms", {}).get(lane, {})
            mstatus = plat.get("status", "absent")
            rel = None
            if (plat.get("path") or "").startswith(f"screenshots/{lane}/"):
                rel = plat["path"][len(f"screenshots/{lane}/"):]
            cell: Dict[str, Any] = {"manifest_status": mstatus, "path": rel}
            if lane in records and rel and rel in records[lane]:
                cell.update(records[lane][rel])
            elif lane not in records:
                cell["status"] = "lane-not-run"
            elif mstatus == "unsupported":
                cell["status"] = "unsupported"
            else:
                cell["status"] = "not-captured"
            cells[lane] = cell
        flags: List[str] = []
        captured = [l for l in lanes if cells[l].get("fresh")]
        for lane in lanes:
            c = cells[lane]
            if c.get("status") == "not-captured" and captured and c["manifest_status"] == "captured":
                flags.append(f"{lane}: no capture this run while {', '.join(l for l in captured)} captured")
            if c.get("stddev") is not None and c["stddev"] < BLANK_STDDEV:
                flags.append(f"{lane}: looks blank (luminance std-dev {c['stddev']})")
        aspects = {
            l: cells[l]["width"] / cells[l]["height"]
            for l in NATIVE_LANES
            if cells.get(l, {}).get("width") and cells[l].get("height")
        }
        if len(aspects) >= 2:
            med = statistics.median(aspects.values())
            for l, a in aspects.items():
                if abs(a - med) / med > ASPECT_TOLERANCE:
                    flags.append(f"{l}: aspect {a:.2f} vs {med:.2f} median of native backends")
        rows.append({"id": entry.get("id"), "title": entry.get("title", entry.get("id")),
                     "category": entry.get("category", ""), "cells": cells, "flags": flags})

    lane_summary = []
    for lane in lanes:
        counts: Dict[str, int] = {}
        for rec in records[lane].values():
            counts[rec["status"]] = counts.get(rec["status"], 0) + 1
        lane_summary.append({"lane": lane, "label": LANE_LABEL[lane], "counts": counts,
                             "capture_exit": status_files.get(lane),
                             "threshold": vr.LANE_THRESHOLDS.get(lane)})
    regressions = [r for lane in lanes for r in records[lane].values() if r["status"] in REGRESSION]
    flagged_rows = [r for r in rows if r["flags"]]
    missing_lanes = [l for l in LANE_ORDER if l not in lanes]

    meta = {
        "generated": vr._utc_now(),
        "mode": args.mode,
        "run_url": args.run_url,
        "ref": args.ref,
        "lanes_captured": lanes,
        "lanes_missing": missing_lanes,
        "capture_status": status_files,
        "pillow": HAVE_PIL,
    }
    payload = {"schema": "native-gui-screenshot-report/1", "meta": meta, "lanes": lane_summary,
               "regressions": regressions, "cross_platform_flags": [{"id": r["id"], "flags": r["flags"]} for r in flagged_rows],
               "records": records, "rows": rows}
    (out / "report.json").write_text(json.dumps(payload, indent=2, sort_keys=True) + "\n", encoding="utf-8")
    (out / "index.html").write_text(_html(meta, lane_summary, regressions, rows, lanes), encoding="utf-8")
    (out / "summary.md").write_text(_markdown(meta, lane_summary, regressions, flagged_rows), encoding="utf-8")

    if args.baseline_update_dir:
        _stage_baseline_update(args, lanes, records)

    print(f"screenshot-report: {len(lanes)} lane(s), {len(regressions)} regression(s), "
          f"{len(flagged_rows)} cross-platform flag row(s) -> {out / 'index.html'}")
    return 1 if (args.fail_on_regression and regressions) else 0


def _stage_baseline_update(args: argparse.Namespace, lanes: List[str], records: Dict[str, Dict[str, Dict[str, Any]]]) -> None:
    """Stage fresh PNGs plus merged baseline JSONs as a ready-to-commit tree."""
    dest: Path = args.baseline_update_dir
    shots = dest / "docs" / "screenshots"
    generated = vr._utc_now()
    for lane in lanes:
        lane_dir = args.candidates / lane
        fresh = vr.build_lane_baseline(lane_dir)
        bpath = args.baselines / f"{lane}.json"
        merged = dict(vr.load_baseline(bpath)["files"]) if bpath.is_file() else {}
        merged.update(fresh)  # partial (filtered) runs only replace what they captured
        vr.write_baseline(shots / "baselines" / f"{lane}.json", lane, merged, generated)
        for rel in fresh:
            target = shots / lane / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(lane_dir / rel, target)
    scale_lanes = sorted({r["lane"] for l in lanes for r in records[l].values() if r["status"] == "scale-only"})
    note = [
        "# Screenshot baseline update",
        "",
        "Generated by the manual Screenshots workflow (mode: update-baselines).",
        "Review the screenshot report first, then from the repository root:",
        "",
        "```sh",
        "unzip screenshot-baseline-update.zip -d /tmp/shot-update",
        "cp -R /tmp/shot-update/docs/screenshots/. docs/screenshots/",
        "python3 scripts/visual_regression.py      # must pass now",
        "python3 scripts/update_screenshot_gallery.py",
        "git add docs/screenshots && git commit -m 'docs(screenshots): re-bless <lanes> from run <id>'",
        "```",
        "",
        f"Lanes in this update: {', '.join(lanes)}.",
        "Baseline JSONs are merged: fingerprints for captures this run did not take are kept.",
    ]
    if scale_lanes:
        note += ["", f"WARNING: {', '.join(scale_lanes)} captures differ from the committed ones only in scale "
                 "(for macOS: hosted runners are 1x, the committed gallery is Retina 2x). Blessing them "
                 "changes the gallery resolution; skip those lanes if that is not intended."]
    dest.mkdir(parents=True, exist_ok=True)
    (dest / "APPLY.md").write_text("\n".join(note) + "\n", encoding="utf-8")


BADGE = {
    "pass": ("#1a7f37", "match"), "changed": ("#cf222e", "CHANGED"), "dimensions": ("#cf222e", "SIZE"),
    "unreadable": ("#cf222e", "UNREADABLE"), "scale-only": ("#9a6700", "scale only"),
    "new": ("#0969da", "new"), "not-captured": ("#6e7781", "not captured"),
    "lane-not-run": ("#afb8c1", "lane not run"), "unsupported": ("#afb8c1", "unsupported"),
}


def _badge(status: str) -> str:
    color, text = BADGE.get(status, ("#6e7781", status))
    return f'<span class="b" style="background:{color}">{html.escape(text)}</span>'


def _img(href: Optional[str], src: Optional[str], alt: str) -> str:
    if not src:
        return '<div class="ph">—</div>'
    return f'<a href="{html.escape(href or src)}" target="_blank"><img loading="lazy" src="{html.escape(src)}" alt="{html.escape(alt)}"></a>'


def _html(meta, lane_summary, regressions, rows, lanes) -> str:
    e = html.escape
    parts = ["<!doctype html><html><head><meta charset='utf-8'><title>Native GUI screenshot report</title><style>",
             "body{font:14px system-ui,sans-serif;margin:20px;color:#1f2328}table{border-collapse:collapse}",
             "td,th{border:1px solid #d0d7de;padding:6px;vertical-align:top}th{background:#f6f8fa;position:sticky;top:0;z-index:1}",
             ".b{color:#fff;border-radius:10px;padding:1px 8px;font-size:12px;white-space:nowrap}",
             "img{max-width:300px;max-height:240px;display:block;border:1px solid #eee;background:#fff}",
             ".ph{width:120px;height:60px;color:#999;display:flex;align-items:center;justify-content:center}",
             ".flag{color:#9a6700}.reg td{background:#fff5f5}small{color:#57606a}.cmp img{max-width:420px;max-height:420px}",
             "label{margin-right:16px}</style></head><body>",
             "<h1>Native GUI — cross-backend screenshot report</h1>",
             f"<p><small>Generated {e(meta['generated'])} · mode <b>{e(meta['mode'])}</b> · ref {e(meta['ref'] or '-')}"
             + (f" · <a href='{e(meta['run_url'])}'>workflow run</a>" if meta.get("run_url") else "") + "</small></p>"]
    if meta["lanes_missing"]:
        parts.append(f"<p><b>Backends not captured in this run:</b> {e(', '.join(LANE_LABEL[l] for l in meta['lanes_missing']))} "
                     "(disabled in the dispatch inputs, or the capture job failed before producing images). "
                     "Mock has no pixel output, so it never appears here.</p>")
    parts.append("<h2>Summary</h2><table><tr><th>Backend</th><th>Capture exit</th><th>match</th><th>regressions</th>"
                 "<th>scale only</th><th>new</th><th>not captured</th><th>pHash threshold</th></tr>")
    for s in lane_summary:
        c = s["counts"]
        reg = sum(c.get(k, 0) for k in REGRESSION)
        parts.append(f"<tr><td>{e(s['label'])}</td><td>{e(str(s['capture_exit'] or '?'))}</td><td>{c.get('pass', 0)}</td>"
                     f"<td><b style='color:{'#cf222e' if reg else '#1a7f37'}'>{reg}</b></td><td>{c.get('scale-only', 0)}</td>"
                     f"<td>{c.get('new', 0)}</td><td>{c.get('not-captured', 0)}</td><td>{s['threshold']}/64</td></tr>")
    parts.append("</table><p><small>Regression = changed pHash beyond the lane threshold, or a size change that is not a clean "
                 "1x/2x rescale; same algorithm and thresholds as <code>scripts/visual_regression.py</code> "
                 "(policy: docs/quality/visual-regression.md).</small></p>")

    parts.append(f"<h2>Needs review: {len(regressions)} regression(s) vs blessed baselines</h2>")
    if regressions:
        parts.append("<table class='cmp'><tr><th>Capture</th><th>Blessed (committed)</th><th>This run</th><th>Diff</th></tr>")
        for r in regressions:
            parts.append(f"<tr class='reg'><td><b>{e(LANE_LABEL[r['lane']])}</b><br><code>{e(r['path'])}</code><br>"
                         f"{_badge(r['status'])}<br><small>{e(r.get('detail', ''))}</small></td>"
                         f"<td>{_img(r.get('baseline_image'), r.get('baseline_image'), 'baseline')}</td>"
                         f"<td>{_img(r.get('fresh'), r.get('fresh'), 'fresh')}</td>"
                         f"<td>{_img(r.get('diff_image'), r.get('diff_image'), 'diff')}</td></tr>")
        parts.append("</table>")
    else:
        parts.append("<p>None — every fresh capture matches its blessed baseline within threshold.</p>")

    parts.append("<h2>All examples across backends</h2>"
                 "<p><label><input type='checkbox' id='onlyIssues'> only rows with a regression or cross-platform flag</label>"
                 "<label><input type='checkbox' id='hideEmpty' checked> hide examples with no capture in this run</label>"
                 "<input id='q' placeholder='filter by name' style='padding:4px'></p>"
                 "<table id='grid'><tr><th>Example</th>" + "".join(f"<th>{e(LANE_LABEL[l])}</th>" for l in LANE_ORDER) + "</tr>")
    for row in rows:
        issue = bool(row["flags"]) or any(c.get("status") in REGRESSION for c in row["cells"].values())
        empty = not any(c.get("fresh") for c in row["cells"].values())
        parts.append(f"<tr data-issue='{int(issue)}' data-empty='{int(empty)}' data-name='{e(row['id'] + ' ' + row['title']).lower()}'"
                     + (" class='reg'" if issue else "") + f"><td><b>{e(row['title'])}</b><br><code>{e(row['id'])}</code>"
                     f"<br><small>{e(row['category'])}</small>"
                     + "".join(f"<div class='flag'>⚠ {e(f)}</div>" for f in row["flags"]) + "</td>")
        for lane in LANE_ORDER:
            c = row["cells"][lane]
            dims = f"{c['width']}×{c['height']}" if c.get("width") else ""
            ham = f" · pHash {c['hamming']}" if c.get("hamming") not in (None, 0) else ""
            parts.append(f"<td>{_img(c.get('fresh'), c.get('thumb'), row['id'] + ' ' + lane)}{_badge(c.get('status', '?'))}"
                         f"<br><small>{e(dims + ham)}</small></td>")
        parts.append("</tr>")
    parts.append("</table><script>"
                 "const g=document.getElementById('grid'),o=document.getElementById('onlyIssues'),h=document.getElementById('hideEmpty'),q=document.getElementById('q');"
                 "function f(){for(const r of g.querySelectorAll('tr[data-name]')){const s=(!o.checked||r.dataset.issue==='1')&&(!h.checked||r.dataset.empty==='0')&&r.dataset.name.includes(q.value.toLowerCase());r.style.display=s?'':'none';}}"
                 "o.onchange=f;h.onchange=f;q.oninput=f;f();</script></body></html>")
    return "\n".join(parts)


def _markdown(meta, lane_summary, regressions, flagged_rows) -> str:
    lines = ["## Screenshot report", "",
             f"Mode: `{meta['mode']}` · backends captured: {', '.join(meta['lanes_captured']) or 'none'}"
             + (f" · not captured: {', '.join(meta['lanes_missing'])}" if meta["lanes_missing"] else ""), "",
             "| Backend | capture exit | match | regressions | scale only | new | not captured |", "|---|---|---|---|---|---|---|"]
    for s in lane_summary:
        c = s["counts"]
        lines.append(f"| {s['label']} | {s['capture_exit'] or '?'} | {c.get('pass', 0)} | {sum(c.get(k, 0) for k in REGRESSION)} | "
                     f"{c.get('scale-only', 0)} | {c.get('new', 0)} | {c.get('not-captured', 0)} |")
    lines += ["", f"**{len(regressions)} regression(s)**, {len(flagged_rows)} example(s) with cross-platform flags.",
              "Download the `screenshot-report` artifact and open `index.html` for the side-by-side grid."]
    for r in regressions[:30]:
        lines.append(f"- `{r['lane']}/{r['path']}`: {r['status']} — {r.get('detail', '')}")
    return "\n".join(lines) + "\n"


def main(argv: Optional[List[str]] = None) -> int:
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("--candidates", type=Path, required=True, help="fresh capture tree: <dir>/<lane>/...")
    p.add_argument("--out", type=Path, default=ROOT / "target" / "screenshot-report")
    p.add_argument("--committed", type=Path, default=ROOT / "docs" / "screenshots")
    p.add_argument("--baselines", type=Path, default=ROOT / "docs" / "screenshots" / "baselines")
    p.add_argument("--manifest", type=Path, default=ROOT / "docs" / "screenshots" / "manifest.json")
    p.add_argument("--baseline-update-dir", type=Path, default=None)
    p.add_argument("--mode", default="preview")
    p.add_argument("--run-url", default="")
    p.add_argument("--ref", default="")
    p.add_argument("--fail-on-regression", action="store_true")
    return build(p.parse_args(argv))


if __name__ == "__main__":
    sys.exit(main())
