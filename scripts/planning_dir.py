"""Locate optional local planning docs (backlog, roadmaps, spikes, audits).

Set ``NATIVE_GUI_PLANNING_DIR`` to that folder. When the variable is unset:

- interactive callers (a TTY with ``prompt=True``) ask the user for the path,
  offering ``../native-gui-docs`` as the default when pressing Enter;
- non-interactive callers (CI, piped stdin, ``--no-prompt``) fall back to
  ``../native-gui-docs`` so automated checks skip cleanly when it is absent.
"""

from __future__ import annotations

import argparse
import os
import sys
import tempfile
from pathlib import Path
from typing import Callable

REPO_ROOT = Path(__file__).resolve().parent.parent


def default_sibling_dir(repo_root: Path | None = None) -> Path:
    root = (repo_root or REPO_ROOT).resolve()
    return (root.parent / "native-gui-docs").resolve()


def planning_dir_env(env: dict[str, str] | os._Environ[str] | None = None) -> Path | None:
    """Return the path from ``NATIVE_GUI_PLANNING_DIR``, or ``None`` when unset/blank."""
    source = os.environ if env is None else env
    raw = source.get("NATIVE_GUI_PLANNING_DIR", "").strip()
    if not raw:
        return None
    return Path(raw).expanduser().resolve()


def resolve_planning_dir(
    *,
    prompt: bool = False,
    env: dict[str, str] | os._Environ[str] | None = None,
    repo_root: Path | None = None,
    input_fn: Callable[[str], str] = input,
    is_tty: bool | None = None,
    stderr=None,
) -> Path:
    """Resolve the planning directory, prompting on a TTY when the env var is unset."""
    configured = planning_dir_env(env)
    if configured is not None:
        return configured

    fallback = default_sibling_dir(repo_root)
    interactive = sys.stdin.isatty() if is_tty is None else is_tty
    err = sys.stderr if stderr is None else stderr

    if prompt and interactive:
        print(
            "NATIVE_GUI_PLANNING_DIR is not set. "
            f"Enter planning directory path [Enter for {fallback}]: ",
            end="",
            file=err,
            flush=True,
        )
        try:
            answer = input_fn("").strip()
        except EOFError:
            answer = ""
        if answer:
            chosen = Path(answer).expanduser().resolve()
            if not chosen.is_dir():
                print(
                    f"warning: planning directory does not exist yet: {chosen}",
                    file=err,
                )
            return chosen
        print(
            "tip: set NATIVE_GUI_PLANNING_DIR to skip this prompt in future sessions.",
            file=err,
        )
    return fallback


def planning_dir() -> Path:
    """Non-interactive resolver kept for backward compatibility with importers."""
    return resolve_planning_dir(prompt=False)


def backlog_path() -> Path:
    return planning_dir() / "backlog.md"


def resolve_backlog_path(
    *,
    prompt: bool = False,
    env: dict[str, str] | os._Environ[str] | None = None,
    repo_root: Path | None = None,
    input_fn: Callable[[str], str] = input,
    is_tty: bool | None = None,
    stderr=None,
) -> Path:
    return (
        resolve_planning_dir(
            prompt=prompt,
            env=env,
            repo_root=repo_root,
            input_fn=input_fn,
            is_tty=is_tty,
            stderr=stderr,
        )
        / "backlog.md"
    )


def self_test() -> int:
    import io

    with tempfile.TemporaryDirectory(prefix="planning-dir-") as tmp:
        root = Path(tmp) / "repo"
        custom = Path(tmp) / "custom-docs"
        root.mkdir()
        custom.mkdir()

        # Env var wins without prompting even on a TTY.
        prompted = False

        def fail_if_called(_msg: str) -> str:
            nonlocal prompted
            prompted = True
            return ""

        got = resolve_planning_dir(
            prompt=True,
            env={"NATIVE_GUI_PLANNING_DIR": str(custom)},
            repo_root=root,
            input_fn=fail_if_called,
            is_tty=True,
            stderr=io.StringIO(),
        )
        assert got == custom.resolve(), got
        assert not prompted, "must not prompt when env var is set"

        # Blank/whitespace env var is treated as unset and prompts on a TTY.
        err = io.StringIO()
        got = resolve_planning_dir(
            prompt=True,
            env={"NATIVE_GUI_PLANNING_DIR": "   "},
            repo_root=root,
            input_fn=lambda _msg: str(custom),
            is_tty=True,
            stderr=err,
        )
        assert got == custom.resolve(), got
        assert "NATIVE_GUI_PLANNING_DIR is not set" in err.getvalue()

        # Empty answer on a TTY falls back to sibling native-gui-docs.
        err = io.StringIO()
        got = resolve_planning_dir(
            prompt=True,
            env={},
            repo_root=root,
            input_fn=lambda _msg: "",
            is_tty=True,
            stderr=err,
        )
        assert got == (Path(tmp) / "native-gui-docs").resolve(), got
        assert "tip: set NATIVE_GUI_PLANNING_DIR" in err.getvalue()

        # Non-TTY never prompts and falls back cleanly.
        got = resolve_planning_dir(
            prompt=True,
            env={},
            repo_root=root,
            input_fn=fail_if_called,
            is_tty=False,
            stderr=io.StringIO(),
        )
        assert got == (Path(tmp) / "native-gui-docs").resolve(), got
        assert not prompted, "must not prompt when stdin is not a TTY"

    print("planning_dir self-test: ok")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--no-prompt",
        action="store_true",
        help="do not prompt interactively when NATIVE_GUI_PLANNING_DIR is unset",
    )
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args(argv)
    if args.self_test:
        return self_test()
    print(resolve_planning_dir(prompt=not args.no_prompt))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
