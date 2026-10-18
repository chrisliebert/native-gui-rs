#!/usr/bin/env python3
"""Audit and compile Rust fences in *The Native Contract* without guessing context.

A fence is compiled only when the line immediately above it opts in:

* ``<!-- sample: standalone -->`` — a self-contained program compiled with
  plain ``rustc`` (std only).
* ``<!-- sample: standalone crate=native-gui -->`` — a program compiled inside a
  throwaway Cargo project that depends on the workspace's ``native-gui`` crate,
  so real field, method, and type names are checked, not just Rust syntax.
* ``<!-- sample: standalone crate=native-gui prelude=<repo-relative .rs> -->`` —
  the same, with the ``prelude`` module path-included before the sample and
  glob-imported, for listings that exercise an example-owned engine such as
  ``apps/native-gui-examples/examples/common/drawing_board_core.rs``.

Samples without a ``fn main`` are wrapped in one, so a listing may remain a
sequence of statements. Every other Rust fence is reported as a fragment,
including samples described in prose as verified fragments. This conservative
policy prevents a teaching excerpt from being misrepresented as a complete
program.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from dataclasses import asdict, dataclass
from pathlib import Path

MARKER = re.compile(r"^<!--\s*sample:\s*(.*?)\s*-->$")
MAIN = re.compile(r"(?m)^\s*(?:pub\s+)?fn\s+main\s*\(")

# Prelude files whose module needs an extra crate to compile. The paint engine
# uses the `image` codecs for its open/save paths; the book's compiled excerpt
# only exercises the raster stroke API, but the module must still type-check.
PRELUDE_DEPENDENCIES: dict[str, tuple[str, ...]] = {
    "apps/native-gui-examples/examples/common/drawing_board_core.rs": (
        'image = { version = "0.25", default-features = false, features = ["png", "jpeg"] }',
    ),
}


@dataclass(frozen=True)
class Sample:
    path: str
    line: int
    classification: str
    source: str
    crate: str | None = None
    prelude: str | None = None


def parse_marker(line: str) -> tuple[str, dict[str, str]]:
    """Classify one fence marker; unknown spellings stay fragments."""
    match = MARKER.match(line.strip())
    if not match:
        return "fragment", {}
    tokens = match.group(1).split()
    if not tokens or tokens[0] != "standalone":
        return "fragment", {}
    options: dict[str, str] = {}
    for token in tokens[1:]:
        key, separator, value = token.partition("=")
        if separator and key and value:
            options[key] = value
    return "standalone", options


def extract_samples(root: Path) -> list[Sample]:
    """Extract Rust fences and classify only explicit standalone opt-ins."""
    samples: list[Sample] = []
    for path in sorted(root.rglob("*.md")):
        lines = path.read_text(encoding="utf-8").splitlines()
        index = 0
        while index < len(lines):
            if lines[index].strip() != "```rust":
                index += 1
                continue
            start = index + 1
            index += 1
            body: list[str] = []
            while index < len(lines) and not lines[index].startswith("```"):
                body.append(lines[index])
                index += 1
            marker = lines[start - 2].strip() if start >= 2 else ""
            classification, options = parse_marker(marker)
            samples.append(
                Sample(
                    path=path.relative_to(root).as_posix(),
                    line=start,
                    classification=classification,
                    source="\n".join(body),
                    crate=options.get("crate"),
                    prelude=options.get("prelude"),
                )
            )
            index += 1
    return samples


def compile_plain(sample: Sample) -> str | None:
    """Compile one std-only sample with rustc; return an error string or None."""
    with tempfile.TemporaryDirectory() as directory:
        source = Path(directory) / "sample.rs"
        source.write_text(sample.source, encoding="utf-8")
        result = subprocess.run(
            ["rustc", "--edition", "2021", str(source)],
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            check=False,
        )
    if result.returncode:
        return f"{sample.path}:{sample.line}: {result.stderr.strip()}"
    return None


def _sample_program(sample: Sample, root: Path) -> tuple[str, int]:
    """Render a crate-backed sample as a bin, wrapping bare statements."""
    source = sample.source
    offset = 0
    if not MAIN.search(source):
        source = "fn main() {\n" + source + "\n}"
        offset = 1
    if sample.prelude:
        prelude = (root / sample.prelude).resolve()
        source = (
            f'#[path = "{prelude.as_posix()}"]\n'
            "#[allow(dead_code, unused_imports)]\n"
            "mod __sample_prelude;\n"
            "#[allow(unused_imports)]\n"
            "use __sample_prelude::*;\n"
            + source
        )
        offset += 5
    return source, offset


def compile_crate_samples(samples: list[Sample], root: Path, cache_dir: Path | None) -> list[str]:
    """Type-check every crate-backed sample in one throwaway Cargo project."""
    crate_samples = [
        sample
        for sample in samples
        if sample.classification == "standalone" and sample.crate
    ]
    if not crate_samples:
        return []

    failures: list[str] = []
    supported = {"native-gui"}
    for sample in crate_samples:
        if sample.crate not in supported:
            failures.append(
                f"{sample.path}:{sample.line}: unsupported sample crate `{sample.crate}`"
            )
    crate_samples = [sample for sample in crate_samples if sample.crate in supported]
    if not crate_samples:
        return failures

    native_gui = (root / "crates" / "native-gui").resolve()
    if not (native_gui / "Cargo.toml").is_file():
        return failures + [f"native-gui crate not found at {native_gui}"]

    dependencies = [f'native-gui = {{ path = "{native_gui.as_posix()}" }}']
    for sample in crate_samples:
        if sample.prelude:
            dependencies.extend(PRELUDE_DEPENDENCIES.get(sample.prelude, ()))

    target_dir = cache_dir or (root / "target" / "book-samples-target")
    target_dir.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="native-gui-book-samples-") as directory:
        project = Path(directory)
        (project / "src" / "bin").mkdir(parents=True)
        manifest = (
            "[package]\n"
            'name = "native-gui-book-samples"\n'
            'version = "0.0.0"\n'
            'edition = "2021"\n'
            "publish = false\n"
            "\n[workspace]\n"
            "\n[dependencies]\n"
            + "\n".join(dependencies)
            + "\n"
        )
        (project / "Cargo.toml").write_text(manifest, encoding="utf-8")

        rendered: dict[str, tuple[Sample, int]] = {}
        for number, sample in enumerate(crate_samples):
            bin_name = f"sample_{number:03}"
            source, offset = _sample_program(sample, root)
            (project / "src" / "bin" / f"{bin_name}.rs").write_text(
                source, encoding="utf-8"
            )
            rendered[bin_name] = (sample, offset)

        result = subprocess.run(
            ["cargo", "check", "--bins", "--message-format=short", "--quiet"],
            cwd=project,
            text=True,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            env={
                **os.environ,
                "CARGO_TARGET_DIR": str(target_dir),
                "CARGO_TERM_COLOR": "never",
            },
            check=False,
        )

    if result.returncode:
        errors: dict[str, list[str]] = {}
        for line in (result.stdout + result.stderr).splitlines():
            match = re.match(
                r"(?:src[/\\]bin[/\\])?(sample_\d+)\.rs:(\d+):(\d+): error(?:\[[^\]]+\])?: (.*)",
                line,
            )
            if match:
                bin_name, line_number, _column, message = match.groups()
                errors.setdefault(bin_name, []).append(f"line {int(line_number)}: {message}")
        for bin_name, (sample, offset) in rendered.items():
            messages = errors.get(bin_name)
            if not messages:
                continue
            adjusted = []
            for message in messages:
                match = re.match(r"line (\d+): (.*)", message)
                assert match is not None
                line_number = int(match.group(1)) - offset
                adjusted.append(f"line {sample.line + line_number - 1}: {match.group(2)}")
            failures.append(f"{sample.path}:{sample.line}: {'; '.join(adjusted[:3])}")
        if not errors:
            combined = (result.stdout + result.stderr).strip()
            failures.append(f"cargo check failed without a located error: {combined[-2000:]}")
    return failures


def compile_standalone(
    samples: list[Sample],
    root: Path | None = None,
    cache_dir: Path | None = None,
) -> list[str]:
    """Compile opt-in standalone blocks; plain blocks use rustc, crate blocks cargo."""
    root = root or Path(__file__).resolve().parent.parent
    failures: list[str] = []
    for sample in samples:
        if sample.classification != "standalone" or sample.crate:
            continue
        failure = compile_plain(sample)
        if failure:
            failures.append(failure)
    failures.extend(compile_crate_samples(samples, root, cache_dir))
    return failures


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Audit Rust fences in the book")
    parser.add_argument("--root", type=Path, default=Path(__file__).parent.parent / "book")
    parser.add_argument("--json", action="store_true", dest="as_json")
    parser.add_argument("--compile", action="store_true", help="compile explicit standalone samples")
    args = parser.parse_args(argv)

    samples = extract_samples(args.root)
    failures = compile_standalone(samples) if args.compile else []
    standalone = sum(item.classification == "standalone" for item in samples)
    if args.compile and standalone == 0:
        failures.append(
            "no standalone samples marked: add `<!-- sample: standalone crate=native-gui -->`"
        )
    summary = {
        "samples": len(samples),
        "standalone": standalone,
        "fragments": sum(item.classification == "fragment" for item in samples),
        "crate_samples": sum(
            item.classification == "standalone" and item.crate is not None for item in samples
        ),
        "compile_failures": failures,
    }
    if args.as_json:
        print(json.dumps({"summary": summary, "samples": [asdict(item) for item in samples]}, indent=2))
    else:
        print(
            "book samples: {samples} total, {standalone} standalone "
            "({crate_samples} crate-backed), {fragments} fragments".format(**summary)
        )
        for failure in failures:
            print(f"FAIL: {failure}")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))