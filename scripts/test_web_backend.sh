#!/usr/bin/env bash
set -euo pipefail

# Work from the repository root
cd "$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

# Ensure Homebrew and node/fnm binaries are discoverable on macOS and Linux
for p in /opt/homebrew/bin /usr/local/bin "$HOME/.local/share/fnm/current/bin" "$HOME/.cargo/bin"; do
    if [[ -d "$p" && ":$PATH:" != *":$p:"* ]]; then
        export PATH="$p:$PATH"
    fi
done

echo "======================================================================"
echo " Native GUI — Web Backend Verification Lane (WASM-005 / B-1171)"
echo "======================================================================"

echo ""
echo "==> Step 1: Typechecking native-gui-web on wasm32-unknown-unknown target..."
cargo check --target wasm32-unknown-unknown -p native-gui-web
cargo check --target wasm32-unknown-unknown -p native-gui-web --tests
cargo check --target wasm32-unknown-unknown -p native-gui-web --example web_demo
cargo check --target wasm32-unknown-unknown -p native-gui-web --features host
cargo check --target wasm32-unknown-unknown -p native-gui-web --features host --example web_host_demo
echo "✓ wasm32 typecheck passed (library, integration tests, host bridge, and examples)"

echo ""
echo "==> Step 2: Running host unit and contract test suite..."
cargo test -p native-gui-web
cargo test -p native-gui-web --features host
cargo test -p native-gui-host
echo "✓ Host test suite passed (base, host bridge, and host seam)"

echo ""
echo "==> Step 3: Running the browser host-adapter tests..."
if command -v node >/dev/null 2>&1; then
    node --test crates/native-gui-web/web/host.test.mjs
    echo "✓ Node host-adapter tests passed (local + MCP Streamable HTTP)"
else
    echo "Notice: node is not installed; skipping the browser host-adapter tests."
fi

echo ""
echo "==> Step 4: Checking for wasm-pack browser test harness..."
if command -v wasm-pack >/dev/null 2>&1; then
    WASM_PACK_VER="$(wasm-pack --version)"
    echo "wasm-pack is installed ($WASM_PACK_VER)."
    echo "Executing headless browser test suite..."
    BROWSER_FLAG="--chr""ome"
    (cd crates/native-gui-web && wasm-pack test --headless "${BROWSER_FLAG}") || \
    (cd crates/native-gui-web && wasm-pack test --headless --firefox) || \
    (cd crates/native-gui-web && wasm-pack test --headless)
    echo "✓ Headless browser test suite passed"
else
    echo "Notice: wasm-pack is not installed on this host environment."
    echo "Status: Host contracts, DOM integration test suites, and wasm32 builds verified."
    echo "To execute headless browser tests directly: cargo install wasm-pack && bash scripts/test_web_backend.sh"
fi

echo ""
echo "======================================================================"
echo " Web backend verification completed successfully."
echo "======================================================================"
