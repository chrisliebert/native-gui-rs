from pathlib import Path
import re
import subprocess
import tempfile
import os

ROOT = Path('.').resolve()
native_gui = (ROOT / 'crates' / 'native-gui').resolve()
target_dir = ROOT / "target" / "book-samples-target"

MAIN = re.compile(r'(?m)^\s*(?:pub\s+)?fn\s+main\s*\(')

# Test function
def check_snippet(source: str, prelude: str = None) -> tuple[bool, str]:
    with tempfile.TemporaryDirectory() as td:
        tdp = Path(td)
        (tdp / "src" / "bin").mkdir(parents=True)
        deps = [f'native-gui = {{ path = "{native_gui.as_posix()}" }}']
        if prelude and "drawing_board_core.rs" in prelude:
            deps.append('image = { version = "0.25", default-features = false, features = ["png", "jpeg"] }')
        manifest = f'''[package]
name = "test-snip"
version = "0.0.0"
edition = "2021"
publish = false

[dependencies]
{chr(10).join(deps)}
'''
        (tdp / "Cargo.toml").write_text(manifest, encoding="utf-8")
        src = source
        if not MAIN.search(src):
            src = "fn main() {\n" + src + "\n}"
        if prelude:
            p_path = (ROOT / prelude).resolve().as_posix()
            src = f'#[path = "{p_path}"]\n#[allow(dead_code, unused_imports)]\nmod __prelude;\n#[allow(unused_imports)]\nuse __prelude::*;\n' + src
        (tdp / "src" / "bin" / "test.rs").write_text(src, encoding="utf-8")

        res = subprocess.run(
            ["cargo", "check", "--bin", "test", "--message-format=short", "--quiet"],
            cwd=tdp,
            capture_output=True,
            text=True,
            env={**os.environ, "CARGO_TARGET_DIR": str(target_dir), "CARGO_TERM_COLOR": "never"}
        )
        return res.returncode == 0, res.stderr + res.stdout

# Let's inspect some candidate files
for ch in [
    ("book/part-1-foundations/ch-03-hello-window.md", 23),
    ("book/part-1-foundations/ch-03-hello-window.md", 232),
    ("book/part-1-foundations/ch-05-widget-model.md", 140),
    ("book/part-1-foundations/ch-05-widget-model.md", 429),
    ("book/part-2-building-applications/ch-07-app-bootstrap-and-routing.md", 98),
    ("book/part-2-building-applications/ch-08-state-lifecycle-layout.md", 40),
    ("book/part-2-building-applications/ch-08-state-lifecycle-layout.md", 222),
    ("book/part-2-building-applications/ch-08-state-lifecycle-layout.md", 262),
    ("book/part-2-building-applications/ch-10-menus-and-shortcuts.md", 247),
    ("book/part-2-building-applications/ch-12-themes-styling-artprov.md", 303),
    ("book/part-2-building-applications/ch-12-themes-styling-artprov.md", 396),
    ("book/part-2-building-applications/ch-12-themes-styling-artprov.md", 422),
    ("book/part-2-building-applications/ch-12-themes-styling-artprov.md", 561),
    ("book/part-2-building-applications/ch-14-canvas-and-painting.md", 30),
    ("book/part-2-building-applications/ch-15-background-work.md", 52),
    ("book/part-2-building-applications/ch-37-accessibility.md", 295),
    ("book/part-3-backends/ch-18-mock-backend.md", 110),
    ("book/part-3-backends/ch-18-mock-backend.md", 146),
    ("book/part-3-backends/ch-39-error-handling.md", 195),
    ("book/part-4-quality/ch-24-test-matrix.md", 253),
    ("book/part-4-quality/ch-28-advanced-controls.md", 265),
    ("book/part-4-quality/ch-38-debugging-and-diagnostics.md", 41),
]:
    lines = Path(ch[0]).read_text('utf-8').splitlines()
    # find block at or near ch[1]
    idx = ch[1] - 1
    while idx < len(lines) and lines[idx].strip() != '```rust':
        idx += 1
    if idx < len(lines):
        body = []
        j = idx + 1
        while j < len(lines) and not lines[j].startswith('```'):
            body.append(lines[j])
            j += 1
        code = '\n'.join(body)
        ok, err = check_snippet(code)
        print(f"{ch[0]}:{idx+1} -> {'OK' if ok else 'FAIL'}")
        if not ok:
            print("  " + "\n  ".join(err.splitlines()[:3]))
