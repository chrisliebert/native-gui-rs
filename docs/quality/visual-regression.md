# Visual Regression Policy

Turn screenshot capture into regression evidence: every covered capture under
`docs/screenshots/<lane>/` is compared against a blessed baseline stored in
`docs/screenshots/baselines/<lane>.json`, and drift fails CI until it is
reviewed and the baseline is re-blessed.

This closes IRB-003 / **B-429** (baseline workflow, thresholds, artifact
retention, update review, per-platform exceptions) and DEFENSE-004 / **B-329**
(automated perceptual comparison of the Linux/GTK screenshots). It extends the
existing manifest check - `scripts/verify_screenshot_manifest.sh` proves a
capture *exists and is not empty*; this policy proves it still *looks like what
was blessed*, which is what catches a widget that renders at half size, with
clipped text, or with wrong colors.

| Piece | Where |
|---|---|
| Checker | `scripts/visual_regression.py` (stdlib only: no Pillow, numpy, or ImageMagick) |
| Baselines | `docs/screenshots/baselines/<lane>.json` (committed fingerprints) |
| CI job | `visual-regression` in `.github/workflows/ci.yml` |
| Failure artifacts | `target/visual-regression/report.md` / `report.json` |

## Scope and lanes

The checker compares one *lane* at a time - a directory under
`docs/screenshots/` - against that lane's baseline JSON.

| Lane | Mode | pHash threshold (bits of 64) | Dimension gate |
|---|---|---|---|
| `linux` | blocking | 6 | exact |
| `windows` | blocking | 6 | exact |
| `macos` | blocking | 6 | exact |
| `web` | blocking | 6 | exact (window clip) |
| `tui` | blocking | 0 | exact (640x384) |

The threshold table above is **machine-pinned**: `python
scripts/visual_regression.py --self-test` parses it and fails if it disagrees
with the checker's constants, and the CI job runs the self-test before every
comparison. Changing a threshold is a reviewed policy change, never a silent
tweak to make a red run green.

## Algorithm

1. **SHA-256 fast path.** A capture whose file hash matches the baseline passes
   without decoding. A normal CI run therefore only decodes the captures that
   actually changed.
2. **Exact dimension gate.** Width/height must equal the baseline exactly;
   a crop, resize, or DPI change fails immediately with both sizes reported.
3. **pHash (perceptual hash, DCT).** The decoder supports 8-bit,
   non-interlaced PNGs (color types 0/2/3/4/6 - all formats present in the
   committed lanes). The image is converted to luminance, box-averaged to a
   32x32 grid, transformed with a separable DCT-II, and the 8x8 low-frequency
   block is reduced to 64 bits by comparing each coefficient against the
   median of the 63 non-DC coefficients.
4. **Hamming distance.** The candidate hash is XOR-compared to the blessed
   hash; the number of differing bits must be at most the lane threshold.

The algorithm is deterministic and dependency-free, so a red run reproduces
exactly on any host with any Python 3.10+ interpreter.

Known limitations:

- Alpha-channel-only changes are invisible to the RGB luminance hash; captures
  in the covered lanes are opaque, so this has no practical effect today.
- pHash is sensitive to structure (shifts, flips, scaling, large color or
  contrast changes) and deliberately tolerant of tiny antialiasing noise; it is
  not a pixel diff. Intentional restyles still have to pass review, because a
  restyle changes many coefficients and trips the threshold.
- SSIM was considered and rejected for the first cut: it needs per-pixel
  comparisons and a blur/window implementation that adds code and runtime
  without changing the pass/fail classes this policy needs. The hamming
  distance plus the exact dimension gate covers the regression classes named
  in the defense findings.

## Result vocabulary

| Status | Meaning | Fails CI |
|---|---|---|
| `pass` | Byte-identical to the baseline, or pHash within the threshold | No |
| `changed` | Same dimensions, pHash hamming distance above the threshold | Yes |
| `dimensions` | Width/height differ from the baseline | Yes |
| `missing` | A blessed capture is absent from the tree | Yes |
| `unreadable` | The PNG cannot be decoded (truncated, wrong format) | Yes |
| `new` | A capture exists that no review has blessed yet | Yes |

`new` is a review gate, not a bug: any change to a covered lane - re-capture,
new example, renamed asset - must update the baseline in the same change (see
the update review flow). `--allow-new` only suppresses that gate for local
scratch runs; CI never passes it.

## Baseline update review flow

1. **Capture or change intentionally.** Re-captures come from the owning
   capture lane (`scripts/capture_gui_widget_screenshots.sh`,
   `scripts/capture_linux_screenshots.sh`,
   `scripts/capture_windows_screenshots.ps1`,
   `scripts/capture_web_screenshots.sh`,
   `scripts/capture_tui_screenshots.sh`); there is no other way to
   produce new pixels.
2. **Inspect the new capture.** Open the changed PNG and sweep it for the
   screenshot-review defect classes (blank, clipped, contaminated, wrong window).
   Re-blessing without a human actually looking at the image would make the gate ineffective.
3. **Regenerate the gallery/manifests** (`python
   scripts/update_screenshot_gallery.py`) and verify
   (`bash scripts/verify_screenshot_manifest.sh`, `python
   scripts/update_screenshot_gallery.py --verify`).
4. **Re-bless the lane** with `python scripts/visual_regression.py --update
   --lanes <lane>`. This rewrites `docs/screenshots/baselines/<lane>.json`:
   the diff shows exactly which fingerprints changed, which is the review
   record.
5. **Commit capture and baseline together.** A capture change whose baseline
   does not move leaves CI red on purpose; a baseline change without a capture
   change should be explained in the commit message.
6. **CI confirms** the `visual-regression` job is green.

## Failure response runbook

1. Read `target/visual-regression/report.md` (CI uploads it as the
   `visual-regression-report` artifact): it names the lane, file, status,
   hamming distance, and both dimension sets.
2. Classify:
   - *Intended visual change* -> follow the update review flow above.
   - *Unintended regression* -> fix the backend/example in its owning lane,
     re-capture through the normal capture scripts, then follow the update
     review flow with the corrected pixels. File an issue (or internal backlog row) if
     the fix is deferred.
   - *Capture-harness noise* (window manager difference, theme drift) ->
     treat as a capture-lane defect first: pin or report the environment
     difference; do not re-bless until the fresh capture is inspected.
3. Never lower a threshold or delete a baseline to make a run green. Threshold
   changes are policy changes (see Scope and lanes).

## Artifact retention

| Artifact | Retention | Where |
|---|---|---|
| Baselines | Permanent (git history is the record) | `docs/screenshots/baselines/*.json` |
| Failure/run report | 30 days (CI upload `retention-days: 30`) | `target/visual-regression/report.md` / `report.json` |
| Compared captures | Permanent (committed lanes); retained alternates per `docs/README.md` | `docs/screenshots/<lane>/` |
| Capture logs | Permanent (committed, small) | `docs/screenshots/logs/` |

Reports are rewritten by every run; the committed baseline diff is the durable
evidence of what changed when.

## Per-platform exceptions

| Lane / directory | Status | Rationale | Re-instatement |
|---|---|---|---|
| `macos` | blocking | Graduated to blocking lane (B-1142); 279 captures guarded against content drift | Active blocking lane |
| `blog` | exempt | Marketing composites assembled out of captures (B-344), not lane output | Not planned; re-bless manually if it ever becomes automated |
| `brand` | exempt | Brand art, not application captures | Not planned |
| `logs` | n/a | Capture logs, not images | Not applicable |
| `docs/screenshots/baselines/**` | never compared | Holds the baselines themselves | Not applicable |

Each exemption is named here deliberately: `--self-test` fails if an exempt
lane disappears from this document, so the list cannot drift away from the
checker's `EXEMPT_LANES`.

## CI wiring

The `visual-regression` job in `.github/workflows/ci.yml` runs on every push
and pull request:

```yaml
- run: python3 scripts/visual_regression.py --self-test
- run: python3 scripts/visual_regression.py
- uploads target/visual-regression/ as visual-regression-report (30 days, on failure)
```

No Rust build, no display, no capture run: the job only reads committed
captures and baselines, so it is fast and cannot interfere with the native
test lanes. Add it to the required status checks in the repository settings
alongside the other CI jobs.

## Fresh captures on every backend (manual workflow)

`.github/workflows/screenshots.yml` ("Screenshots") re-captures the gallery on
hosted runners and builds a cross-backend report. It only runs when started by
hand, never on push or pull request:

```bash
gh workflow run screenshots.yml --ref <branch> -f mode=preview
gh workflow run screenshots.yml --ref <branch> -f macos_cocoa=false -f examples="gui_calculator"
```

Inputs pick the lanes (Linux/GTK4, Windows/Win32, macOS/Cocoa on by default;
Web + TUI off), the example category, and an optional example list. Each lane
runs its existing `scripts/capture_*` script with `--output-dir` under
`target/`, so the run never edits `docs/`. Mock draws no pixels and has no lane.

Download the `screenshot-report` artifact from the run page and open
`index.html`: a per-backend summary, every regression as blessed | fresh |
diff, and a grid of each example across all backends with cross-platform
flags. `scripts/screenshot_report.py` uses this document's algorithm and
thresholds. It also reports `scale only` when a capture matches its baseline
at 1x vs 2x (hosted macOS runners are 1x; the committed macOS gallery is
Retina 2x).

With `mode=update-baselines` the run also uploads `screenshot-baseline-update`:
fresh PNGs and merged `baselines/<lane>.json` laid out like `docs/screenshots/`,
plus `APPLY.md`. Applying it is the reviewed commit described in the update
review flow above; the workflow never pushes.

## Local usage

```bash
python scripts/visual_regression.py                    # check blocking lanes
python scripts/visual_regression.py --json             # machine-readable report
python scripts/visual_regression.py --self-test        # fixtures (no repo state)
python scripts/visual_regression.py --update           # re-bless after review
python scripts/visual_regression.py --lanes linux      # one lane
python scripts/visual_regression.py --candidate-dir target/scratch
```

`--threshold N` overrides the hamming threshold for local experiments only;
CI always uses the policy table above.

## Evidence and verification

- **Self-test**: `python scripts/visual_regression.py --self-test` builds
  synthetic PNGs in memory (all three committed color types), checks decode
  round-trips, hash determinism, flip sensitivity above threshold, crop
  dimension change, and drives the full CLI through pass/fail/missing/new
  scenarios in a temporary tree. It also pins this document's table to the
  checker constants.
- **Detector proof (B-329 acceptance)**: mode A - the checker passes on the
  unchanged committed tree; mode B - a scratch copy of one lane with a
  seeded horizontal flip and a crop fails with `changed` and `dimensions`
  statuses in `report.json`. Both runs are recorded in the B-329 backlog row.
- **Manifest complement**: `scripts/verify_screenshot_manifest.sh` still owns
  existence/size/gallery integrity; this policy owns content drift.

## Related documents

- `docs/quality/testing-matrix.md` - the live CI matrix and capture workflow this
  policy plugs into.
- `docs/screenshot-gallery.md` - the single generated visual gallery.
- `docs/quality/release-checklist.md` - release gating; run this checker before
  tagging so a stale lane cannot ship as "current".
- the internal backlog - B-329, B-429, B-441, B-447 for the open capture work.
