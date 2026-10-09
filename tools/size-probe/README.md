# `tools/size-probe` — Native GUI Size Probe & Budget Guardrails

A standalone, non-published (`publish = false`) binary and measurement tool that serves as a continuous integration size guardrail (B-826 / LEAN-P5).

## Purpose

1. **Strict Binary Size Budgeting**: Builds a minimal `hello-button` application using `native-gui` with `--no-default-features` across release profiles (`release-small`, `release-fast`, `release`) and backends.
2. **Automated CI Failure**: Fails if stripped binary size exceeds the committed budget by more than **5%**.
3. **Dependency Graph Inspection**: Produces clean `cargo tree -e normal` snapshots of the minimal dependency graph.
4. **Packaging Verification**: Validates crate packaging allowlists and enforces that internal tooling is never published.

## Committed Budgets (2026-10-03 Baseline)

| Platform / Backend | Profile | Committed Budget | Fail Threshold (+5%) |
|---|---|---|---|
| **Linux (GTK4)** | `release-small` (`opt-level = "s"`, LTO, abort, strip) | **0.90 MB** (943 KB) | 0.945 MB (990 KB) |
| **Linux (GTK4)** | `release-fast` (`opt-level = 3`, LTO, abort, strip) | **1.41 MB** (1,444 KB) | 1.480 MB (1,516 KB) |
| **Linux (GTK4)** | `release` (standard release profile + strip) | **1.41 MB** (1,444 KB) | 1.480 MB (1,516 KB) |
| **Headless (Mock)** | `release-small` | **0.38 MB** (389 KB) | 0.399 MB (408 KB) |
| **Headless (Mock)** | `release` / `release-fast` | **0.40 MB** (409 KB) | 0.420 MB (430 KB) |
| **Windows (Win32)** | `release-small` | **0.85 MB** (870 KB) | 0.892 MB (913 KB) |
| **Windows (Win32)** | `release` / `release-fast` | **1.20 MB** (1,228 KB) | 1.260 MB (1,289 KB) |
| **macOS (Cocoa)** | `release-small` | **0.85 MB** (870 KB) | 0.892 MB (913 KB) |
| **macOS (Cocoa)** | `release` / `release-fast` | **1.20 MB** (1,228 KB) | 1.260 MB (1,289 KB) |

## Usage

Run the measurement script from repository root or from `tools/size-probe`:

```bash
# Measure current host's default profile (release-small)
./tools/size-probe/measure.sh

# Measure all profiles (release-small, release-fast, release)
./tools/size-probe/measure.sh --profile all

# Measure headless mock backend
./tools/size-probe/measure.sh --backend mock --profile all

# Generate JSON report for CI
./tools/size-probe/measure.sh --json

# Output dependency tree snapshot
./tools/size-probe/measure.sh --tree
```

## Running Tests

Unit tests for the measurement script:

```bash
python3 -m unittest discover -s tools/size-probe -p "*_test.py"
```
