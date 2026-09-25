#!/usr/bin/env bash
# Automated Mobile (Android & iOS) Screenshot Capture Harness for native-gui-rs.
# Captures mobile host UI views via ADB screencap and xcrun simctl io screenshot.
# Reference: docs/platforms/mobile-platform-five-year-plan.md (B-106 - B-117)

set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TARGET_OS="${1:-android}" # android | ios
OUTPUT_DIR="${ROOT_DIR}/docs/screenshots/${TARGET_OS}"
LOG_DIR="${ROOT_DIR}/docs/screenshots/logs"

usage() {
  cat <<'EOF'
Usage: scripts/capture_mobile_screenshots.sh <android|ios> [options]

Captures screenshot artifacts from running Android emulator or iOS simulator instances.
Tied to future mobile milestones (docs/platforms/mobile-platform-five-year-plan.md).

Options:
  --example <name>   Capture a specific example
  -h, --help         Show this help
EOF
}

mkdir -p "${OUTPUT_DIR}/widgets"
mkdir -p "${OUTPUT_DIR}/apps"
mkdir -p "${LOG_DIR}"

if [[ "${TARGET_OS}" == "android" ]]; then
  echo "=== Android Screenshot Capture Harness ==="
  if ! command -v adb >/dev/null 2>&1; then
    echo "Notice: ADB not detected in PATH. Ensure Android SDK platform-tools are installed."
    echo "When Android View host targets (B-106/B-107) are launched on emulator:"
    echo "  adb exec-out screencap -p > docs/screenshots/android/widgets/<example>.png"
    exit 0
  fi
elif [[ "${TARGET_OS}" == "ios" ]]; then
  echo "=== iOS Simulator Screenshot Capture Harness ==="
  if ! command -v xcrun >/dev/null 2>&1; then
    echo "Notice: xcrun not available on this host. Requires macOS + Xcode developer tools."
    echo "When iOS UIKit host targets (B-106/B-112) are launched on simulator:"
    echo "  xcrun simctl io booted screenshot docs/screenshots/ios/widgets/<example>.png"
    exit 0
  fi
else
  echo "Unknown mobile target: ${TARGET_OS}" >&2
  usage
  exit 1
fi
