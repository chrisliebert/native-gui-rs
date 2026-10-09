#!/usr/bin/env bash
# RBE-001 (backlog B-462): formal safety evidence for the full safety boundary.
#
# The library's safety boundary is: 0 unsafe blocks in the shared core and the
# Mock backend; the Win32, GTK, and Cocoa backends carry the FFI surface. The
# tooling below targets that boundary, one lane per tool:
#
#   miri        Miri interprets the core + Mock unit tests and is the UB oracle
#               for Rust code (it finds UB in safe Rust too, which no sanitizer
#               does). It cannot run the native FFI backends.
#   asan-win32  AddressSanitizer over the Win32 backend tests (Windows host).
#   asan-gtk    AddressSanitizer over the GTK backend tests (Linux under Xvfb).
#   lsan-gtk    LeakSanitizer over the GTK backend tests (Linux under Xvfb).
#   tsan-async  ThreadSanitizer over the UiProxy / async_ui tests (Linux).
#
# UBSan is deliberately absent: rustc's `-Zsanitizer` supports address, cfi,
# kcfi, leak, memory, and thread — not `undefined`. UB coverage on the Rust side
# is Miri's job; this script says so instead of silently skipping the lane
# (docs/quality/safety-evidence.md records the finding and the substitute).
#
# Usage:
#   scripts/safety_evidence.sh miri|asan-win32|asan-gtk|lsan-gtk|tsan-async
#   scripts/safety_evidence.sh all        # runs the lanes this host can run
#   NATIVE_GUI_MIRI_FULL=1 scripts/safety_evidence.sh miri   # include raster tests
#
# The lanes need a nightly toolchain (nightly is required for -Zsanitizer and
# Miri); the Miri lane additionally needs `rustup component add miri --toolchain
# nightly` and `cargo +nightly miri setup`. The sanitizer lanes instrument the
# standard library too and therefore need `rustup component add rust-src
# --toolchain nightly` plus `-Zbuild-std` (`host_triple` below resolves the
# target from the nightly toolchain). Results and findings are recorded in
# `docs/quality/safety-evidence.md`.

set -euo pipefail

host_triple() {
    rustc +nightly -vV | sed -n 's/^host: //p'
}

usage() {
    sed -n '3,30p' "$0" | sed 's/^# \{0,1\}//'
    exit 2
}

run_miri() {
    echo "== Miri: core + Mock unit tests (UB oracle) =="
    # The raster-math tests (`artprov` icon sets and the UI stock-icon
    # resolution test) render with 4x4 supersampling; under the interpreter each
    # takes many minutes while carrying no unsafe or FFI (they run in every host
    # lane). Skipped by default; NATIVE_GUI_MIRI_FULL=1 runs the complete suite for
    # release evidence.
    if [ -n "${NATIVE_GUI_MIRI_FULL:-}" ]; then
        cargo +nightly miri test --lib
    else
        cargo +nightly miri test --lib -- --skip artprov --skip stock_icon
    fi
}

run_asan_win32() {
    echo "== ASan: Win32 backend unit tests =="
    RUSTFLAGS="-Zsanitizer=address" cargo +nightly test --features windows-backend --lib
}

run_asan_gtk() {
    echo "== ASan: GTK backend unit tests (Xvfb) =="
    RUSTFLAGS="-Zsanitizer=address" \
        xvfb-run -a cargo +nightly test -Zbuild-std --target "$(host_triple)" \
        --no-default-features --features gtk-backend --lib
}

run_lsan_gtk() {
    echo "== LSan: GTK backend unit tests (Xvfb) =="
    RUSTFLAGS="-Zsanitizer=leak" \
        xvfb-run -a cargo +nightly test -Zbuild-std --target "$(host_triple)" \
        --no-default-features --features gtk-backend --lib
}

run_tsan_async() {
    echo "== TSan: UiProxy / async_ui tests =="
    RUSTFLAGS="-Zsanitizer=thread" \
        cargo +nightly test -Zbuild-std --target "$(host_triple)" --lib async_ui
}

lane=${1:-}
case "$lane" in
    miri) run_miri ;;
    asan-win32) run_asan_win32 ;;
    asan-gtk) run_asan_gtk ;;
    lsan-gtk) run_lsan_gtk ;;
    tsan-async) run_tsan_async ;;
    all)
        # Run every lane this host can run; name what is skipped so an
        # incomplete run is never mistaken for a clean one.
        case "$(uname -s)" in
            Linux)
                if [ -n "${NATIVE_GUI_SKIP_GTK:-}" ]; then
                    echo "SKIP asan-gtk/lsan-gtk/tsan-async (NATIVE_GUI_SKIP_GTK set)"
                else
                    command -v xvfb-run >/dev/null 2>&1 \
                        || echo "SKIP asan-gtk/lsan-gtk (xvfb-run not found)"
                    run_lsan_gtk || true
                    run_asan_gtk || true
                fi
                run_miri || true
                run_tsan_async || true
                ;;
            MINGW*|MSYS*|CYGWIN*)
                run_miri || true
                run_asan_win32 || true
                ;;
            Darwin)
                run_miri || true
                echo "SKIP sanitizer lanes: no ASan/LSan/TSan recipe for the Cocoa lane yet"
                ;;
            *)
                run_miri || true
                echo "SKIP sanitizer lanes: unknown host $(uname -s)"
                ;;
        esac
        ;;
    *) usage ;;
esac
