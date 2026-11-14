import base64
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TARGET_WASM = ROOT / "target" / "wasm32-unknown-unknown" / "debug" / "native_gui_web.wasm"
STAGE = ROOT / "target" / "web-stage"
PKG = STAGE / "pkg"

def main():
    print("Building native-gui-web for wasm32-unknown-unknown...")
    subprocess.run(["cargo", "build", "--target", "wasm32-unknown-unknown", "-p", "native-gui-web"], cwd=ROOT, check=True)

    PKG.mkdir(parents=True, exist_ok=True)
    wasm_bindgen = shutil.which("wasm-bindgen")
    if not wasm_bindgen:
        cargo_bin = Path.home() / ".cargo" / "bin" / ("wasm-bindgen.exe" if sys.platform == "win32" else "wasm-bindgen")
        if cargo_bin.is_file():
            wasm_bindgen = str(cargo_bin)
        else:
            raise FileNotFoundError("wasm-bindgen executable not found on PATH or ~/.cargo/bin")
    print(f"Running wasm-bindgen ({wasm_bindgen})...")
    subprocess.run([wasm_bindgen, str(TARGET_WASM), "--out-dir", str(PKG), "--target", "web"], cwd=ROOT, check=True)

    print("Copying index.html...")
    shutil.copy2(ROOT / "crates" / "native-gui-web" / "web" / "index.html", STAGE / "index.html")

    print("Encoding wasm_base64.js...")
    wasm_bg = PKG / "native_gui_web_bg.wasm"
    with open(wasm_bg, "rb") as f:
        data = f.read()
    b64 = base64.b64encode(data).decode("ascii")
    with open(STAGE / "wasm_base64.js", "w", encoding="ascii") as f:
        f.write(f'export const wasmBase64 = "{b64}";\n')

    print(f"Staged web shell ready at {STAGE}")

if __name__ == "__main__":
    main()

