#!/usr/bin/env python3
"""Audit Rust fences in *The Native Contract* without guessing their context.

Only fences with an immediately preceding ``<!-- sample: standalone -->`` marker
are compiled. All other Rust fences are reported as fragments, including samples
described in prose as verified fragments. This conservative policy prevents a
teaching excerpt from being misrepresented as a complete program.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
import tempfile
from dataclasses import asdict, dataclass
from pathlib import Path


@dataclass(frozen=True)
class Sample:
    path: str
    line: int
    classification: str
    source: str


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
            classification = (
                "standalone"
                if marker == "<!-- sample: standalone -->"
                else "fragment"
            )
            samples.append(
                Sample(
                    path=path.relative_to(root).as_posix(),
                    line=start,
                    classification=classification,
                    source="\n".join(body),
                )
            )
            index += 1
    return samples


def compile_standalone(samples: list[Sample]) -> list[str]:
    """Compile opt-in standalone blocks as self-contained Rust binaries."""
    failures: list[str] = []
    for sample in samples:
        if sample.classification != "standalone":
            continue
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
            failures.append(f"{sample.path}:{sample.line}: {result.stderr.strip()}")
    return failures


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(description="Audit Rust fences in the book")
    parser.add_argument("--root", type=Path, default=Path(__file__).parent.parent / "book")
    parser.add_argument("--json", action="store_true", dest="as_json")
    parser.add_argument("--compile", action="store_true", help="compile explicit standalone samples")
    args = parser.parse_args(argv)

    samples = extract_samples(args.root)
    failures = compile_standalone(samples) if args.compile else []
    summary = {
        "samples": len(samples),
        "standalone": sum(item.classification == "standalone" for item in samples),
        "fragments": sum(item.classification == "fragment" for item in samples),
        "compile_failures": failures,
    }
    if args.as_json:
        print(json.dumps({"summary": summary, "samples": [asdict(item) for item in samples]}, indent=2))
    else:
        print(
            "book samples: {samples} total, {standalone} standalone, "
            "{fragments} fragments".format(**summary)
        )
        for failure in failures:
            print(f"FAIL: {failure}")
    return 1 if failures else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))