#!/usr/bin/env python3
"""Self-tests for ``scripts/check_dx_metrics.py`` (DX-008 metric checker).

Fixtures are inline strings, so the suite runs from any directory and in the CI
test/hygiene lanes::

    python scripts/check_dx_metrics_test.py
"""

from __future__ import annotations

import importlib.util
import sys
import tempfile
import unittest
from pathlib import Path

# Keep the import from rewriting scripts/__pycache__ (tracked until B-313).
sys.dont_write_bytecode = True

SCRIPT = Path(__file__).resolve().parent / "check_dx_metrics.py"
SPEC = importlib.util.spec_from_file_location("check_dx_metrics", SCRIPT)
check_dx_metrics = importlib.util.module_from_spec(SPEC)
assert SPEC.loader is not None
SPEC.loader.exec_module(check_dx_metrics)

CLEAN_MAIN = """\
use native_gui::prelude::*;

fn main() -> GuiResult<()> {
    app::run("Demo", Demo::default())
}
"""


def tutorial_with_sample(sample: str) -> str:
    return f"# Tutorial\n\nSome prose.\n\n```rust\n{sample}\n```\n\nMore prose.\n"


class EntryPointTests(unittest.TestCase):
    def test_clean_entry_point_passes(self) -> None:
        self.assertEqual(check_dx_metrics.scan_entry_point(CLEAN_MAIN), [])

    def test_cfg_attribute_is_flagged(self) -> None:
        text = CLEAN_MAIN + '#[cfg(feature = "windows-backend")]\nfn win_only() {}\n'
        issues = check_dx_metrics.scan_entry_point(text)
        self.assertTrue(any("#[cfg" in issue for issue in issues), issues)

    def test_core_metric_patterns_are_flagged(self) -> None:
        text = (
            CLEAN_MAIN
            + 'let widget = ui.create(WidgetKind::Label, None).expect("label");\n'
            + "match UiEvent::Clicked { _ => {} }\n"
            + "if widget_id == other {}\n"
        )
        issues = check_dx_metrics.scan_entry_point(text)
        self.assertEqual(len(issues), 3, issues)

    def test_missing_prelude_is_flagged(self) -> None:
        issues = check_dx_metrics.scan_entry_point("fn main() {}\n")
        self.assertTrue(any("prelude" in issue for issue in issues), issues)

    def test_doc_comment_mention_of_cfg_is_not_flagged(self) -> None:
        text = "//! One `main`, no `#[cfg]`, no direct backend setup.\n" + CLEAN_MAIN
        self.assertEqual(check_dx_metrics.scan_entry_point(text), [])


class TutorialTests(unittest.TestCase):
    def test_code_line_count_ignores_blank_separators(self) -> None:
        sample = "use native_gui::prelude::*;\n\n\nfn main() {}\n"
        self.assertEqual(check_dx_metrics.count_code_lines(sample), 2)

    def test_sample_within_budget_passes(self) -> None:
        sample = "\n".join(f"let line_{i} = {i};" for i in range(29))
        self.assertEqual(check_dx_metrics.scan_tutorial(tutorial_with_sample(sample)), [])

    def test_sample_over_budget_is_flagged(self) -> None:
        sample = "\n".join(f"let line_{i} = {i};" for i in range(31))
        issues = check_dx_metrics.scan_tutorial(tutorial_with_sample(sample))
        self.assertTrue(any("code lines" in issue for issue in issues), issues)

    def test_cfg_in_sample_is_flagged(self) -> None:
        sample = '#[cfg(feature = "gtk-backend")]\nfn gtk_only() {}\n'
        issues = check_dx_metrics.scan_tutorial(tutorial_with_sample(sample))
        self.assertTrue(any("#[cfg" in issue for issue in issues), issues)

    def test_missing_fence_is_flagged(self) -> None:
        issues = check_dx_metrics.scan_tutorial("# Tutorial\n\nNo samples here.\n")
        self.assertTrue(any("no ```rust sample" in issue for issue in issues), issues)

    def test_first_sample_accepts_rust_info_string(self) -> None:
        short = "\n".join(f"let line_{i} = {i};" for i in range(29))
        long = "\n".join(f"let other_{i} = {i};" for i in range(31))
        markdown = (
            f"# Tutorial\n\n```rust,no_run\n{short}\n```\n\n"
            f"```rust\n{long}\n```\n"
        )
        self.assertEqual(check_dx_metrics.scan_tutorial(markdown), [])

    def test_rust_no_run_sample_over_budget_is_flagged(self) -> None:
        sample = "\n".join(f"let line_{i} = {i};" for i in range(31))
        markdown = f"# Tutorial\n\n```rust,no_run\n{sample}\n```\n"
        issues = check_dx_metrics.scan_tutorial(markdown)
        self.assertTrue(any("code lines" in issue for issue in issues), issues)


class SurfaceTests(unittest.TestCase):
    def test_complete_surfaces_pass(self) -> None:
        cookbook = "\n".join(check_dx_metrics.COOKBOOK_SECTIONS)
        examples_index = check_dx_metrics.EXAMPLES_INDEX_SECTION
        self.assertEqual(check_dx_metrics.scan_surfaces(cookbook, examples_index), [])

    def test_missing_cookbook_section_is_flagged(self) -> None:
        cookbook = "\n".join(check_dx_metrics.COOKBOOK_SECTIONS[:-1])
        issues = check_dx_metrics.scan_surfaces(
            cookbook, check_dx_metrics.EXAMPLES_INDEX_SECTION
        )
        self.assertEqual(len(issues), 1, issues)
        self.assertIn("Theming", issues[0])

    def test_missing_examples_index_section_is_flagged(self) -> None:
        cookbook = "\n".join(check_dx_metrics.COOKBOOK_SECTIONS)
        issues = check_dx_metrics.scan_surfaces(cookbook, "# Not the examples index\n")
        self.assertEqual(len(issues), 1, issues)
        self.assertIn("before and after", issues[0])


class RenderTests(unittest.TestCase):
    def test_real_template_explicitly_selects_consumed_modules(self) -> None:
        repo = Path(__file__).resolve().parents[1]
        manifest = (repo / check_dx_metrics.MANIFEST).read_text(encoding="utf-8")
        rendered = check_dx_metrics.render_manifest(manifest, repo)
        original_dep = check_dx_metrics.tomllib.loads(manifest)["dependencies"]["native-gui"]
        rendered_dep = check_dx_metrics.tomllib.loads(rendered)["dependencies"]["native-gui"]
        self.assertIs(original_dep["default-features"], False)
        self.assertTrue({"mock", "routes"} <= set(original_dep["features"]))
        self.assertEqual(rendered_dep["features"], original_dep["features"])

    def test_manifest_renders_canonical_native_gui_dependency(self) -> None:
        manifest = (
            '[package]\nname = "{{project-name}}"\n\n'
            '[dependencies]\n'
            f'native-gui = {{ git = "{check_dx_metrics.NATIVE_GUI_GIT_URL}", default-features = false }}\n'
        )
        repo = Path("/tmp/fake-repo")
        rendered = check_dx_metrics.render_manifest(manifest, repo)
        expected_path = (repo / "crates" / "native-gui").resolve().as_posix()
        self.assertIn('name = "starter-check"', rendered)
        self.assertIn(
            f'native-gui = {{ path = "{expected_path}", default-features = false }}',
            rendered,
        )
        self.assertNotIn("{{project-name}}", rendered)
        self.assertNotIn("git =", rendered)

    def test_manifest_renders_placeholder_and_path_dependency(self) -> None:
        manifest = (
            '[package]\nname = "{{project-name}}"\n\n'
            '[dependencies]\n'
            f'native-gui = {{ git = "{check_dx_metrics.NATIVE_GUI_GIT_URL}", '
            'default-features = false }\n'
        )
        repo = Path("/tmp/fake-repo")
        rendered = check_dx_metrics.render_manifest(manifest, repo)
        expected_path = (repo / "crates" / "native-gui").resolve().as_posix()
        self.assertIn('name = "starter-check"', rendered)
        self.assertIn(f'path = "{expected_path}"', rendered)
        self.assertNotIn("{{project-name}}", rendered)
        self.assertNotIn("git =", rendered)

    def test_manifest_renders_facade_in_workspace(self) -> None:
        manifest = (
            '[package]\nname = "{{project-name}}"\n\n'
            '[dependencies]\n'
            f'native-gui = {{ git = "{check_dx_metrics.NATIVE_GUI_GIT_URL}", '
            'default-features = false }\n'
        )
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            facade = repo / "crates" / "native-gui"
            facade.mkdir(parents=True)
            rendered = check_dx_metrics.render_manifest(manifest, repo)
            expected_path = facade.resolve().as_posix()
            self.assertIn(
                f'native-gui = {{ path = "{expected_path}", default-features = false }}',
                rendered,
            )

    def test_manifest_preserves_unrelated_dependencies(self) -> None:
        manifest = (
            '[package]\nname = "{{project-name}}"\n\n'
            '[dependencies]\n'
            f'native-gui = {{ git = "{check_dx_metrics.NATIVE_GUI_GIT_URL}", default-features = false }}\n'
            'serde = { version = "1", features = ["derive"] }\n'
        )
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            rendered = check_dx_metrics.render_manifest(manifest, repo)
            expected_path = (repo / "crates" / "native-gui").resolve().as_posix()
            self.assertIn(
                f'native-gui = {{ path = "{expected_path}", default-features = false }}',
                rendered,
            )
            self.assertEqual(
                check_dx_metrics.tomllib.loads(rendered)["dependencies"]["serde"],
                {"version": "1", "features": ["derive"]},
            )

    def test_manifest_renders_facade_dependency_table(self) -> None:
        manifest = (
            '[dependencies.native-gui]\n'
            f'git = "{check_dx_metrics.NATIVE_GUI_GIT_URL}"\n'
            'default-features = false\n'
        )
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            rendered = check_dx_metrics.render_manifest(manifest, repo)
            parsed = check_dx_metrics.tomllib.loads(rendered)
            expected_path = (repo / "crates" / "native-gui").resolve().as_posix()
            self.assertEqual(
                parsed["dependencies"]["native-gui"],
                {"path": expected_path, "default-features": False},
            )

    def test_manifest_preserves_features_and_removes_git_revision(self) -> None:
        manifest = (
            '[dependencies]\n'
            f'native-gui = {{ rev = "abc123", git = "{check_dx_metrics.NATIVE_GUI_GIT_URL}", '
            'features = ["cocoa-backend"], default-features = false }\n'
        )
        rendered = check_dx_metrics.render_manifest(manifest, Path("/tmp/repo"))
        dep = check_dx_metrics.tomllib.loads(rendered)["dependencies"]["native-gui"]
        self.assertEqual(dep["features"], ["cocoa-backend"])
        self.assertIs(dep["default-features"], False)
        self.assertNotIn("git", dep)
        self.assertNotIn("rev", dep)

    def test_manifest_renders_dependency_table(self) -> None:
        manifest = (
            '[dependencies.native-gui]\n'
            f'git = "{check_dx_metrics.NATIVE_GUI_GIT_URL}"\n'
            'default-features = false\nfeatures = ["property-grid"]\n'
            '[features]\ndefault = []\n'
        )
        self.assertEqual(check_dx_metrics.scan_manifest(manifest), [])
        repo = Path("/tmp/repo")
        rendered = check_dx_metrics.render_manifest(manifest, repo)
        parsed = check_dx_metrics.tomllib.loads(rendered)
        expected_path = (repo / "crates" / "native-gui").resolve().as_posix()
        self.assertEqual(parsed["dependencies"]["native-gui"]["path"], expected_path)
        self.assertEqual(parsed["dependencies"]["native-gui"]["features"], ["property-grid"])
        self.assertEqual(parsed["features"]["default"], [])

    def test_registry_requirement_cannot_be_masked_by_rendering(self) -> None:
        manifest = '[dependencies]\nnative-gui = { version = "1.0", default-features = false }\n'
        with self.assertRaisesRegex(ValueError, "unpublished"):
            check_dx_metrics.render_manifest(manifest, Path("/tmp/repo"))

    def test_missing_dependency_cannot_be_masked_by_rendering(self) -> None:
        with self.assertRaisesRegex(ValueError, "native-gui must use"):
            check_dx_metrics.render_manifest("[dependencies]\n", Path("/tmp/repo"))


class ManifestTests(unittest.TestCase):
    def test_git_dependency_passes(self) -> None:
        manifest = (
            '[dependencies]\n'
            f'native-gui = {{ default-features = false, git = "{check_dx_metrics.NATIVE_GUI_GIT_URL}" }}\n'
        )
        self.assertEqual(check_dx_metrics.scan_manifest(manifest), [])

    def test_crates_io_requirements_are_flagged(self) -> None:
        for dep in ('"1.0"', '{ version = "1.0", default-features = false }'):
            with self.subTest(dep=dep):
                issues = check_dx_metrics.scan_manifest(f"[dependencies]\nnative-gui = {dep}\n")
                self.assertTrue(any("crates.io" in issue for issue in issues), issues)

    def test_git_with_version_requirement_is_flagged(self) -> None:
        manifest = (
            '[dependencies]\n'
            f'native-gui = {{ git = "{check_dx_metrics.NATIVE_GUI_GIT_URL}", '
            'version = "1.0", default-features = false }\n'
        )
        self.assertTrue(any("unpublished" in issue for issue in check_dx_metrics.scan_manifest(manifest)))

    def test_wrong_source_and_enabled_defaults_are_flagged(self) -> None:
        for dep in (
            '{ path = "..", default-features = false }',
            '{ git = "https://example.com/other", default-features = false }',
            f'{{ git = "{check_dx_metrics.NATIVE_GUI_GIT_URL}" }}',
            f'{{ git = "{check_dx_metrics.NATIVE_GUI_GIT_URL}", default-features = true }}',
        ):
            with self.subTest(dep=dep):
                self.assertTrue(check_dx_metrics.scan_manifest(f"[dependencies]\nnative-gui = {dep}\n"))

    def test_invalid_toml_is_reported(self) -> None:
        self.assertTrue(any("invalid TOML" in issue for issue in check_dx_metrics.scan_manifest("[dependencies")))

    def test_static_check_includes_manifest(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            files = {
                check_dx_metrics.MAIN_RS: CLEAN_MAIN,
                check_dx_metrics.MANIFEST: '[dependencies]\nnative-gui = "1.0"\n',
                check_dx_metrics.TUTORIAL: tutorial_with_sample("fn main() {}"),
                check_dx_metrics.COOKBOOK: "\n".join(check_dx_metrics.COOKBOOK_SECTIONS),
                check_dx_metrics.EXAMPLES_INDEX: check_dx_metrics.EXAMPLES_INDEX_SECTION,
            }
            for path, text in files.items():
                full_path = repo / path
                full_path.parent.mkdir(parents=True, exist_ok=True)
                full_path.write_text(text, encoding="utf-8")
            issues, _ = check_dx_metrics.check_static(repo)
            self.assertTrue(any("crates.io" in issue for issue in issues), issues)

    def test_cargo_check_rejects_registry_before_rendering(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp)
            path = repo / check_dx_metrics.MANIFEST
            path.parent.mkdir(parents=True)
            path.write_text('[dependencies]\nnative-gui = "1.0"\n', encoding="utf-8")
            issues, _ = check_dx_metrics.check_cargo(repo, run=True)
            self.assertTrue(any("crates.io" in issue for issue in issues), issues)


if __name__ == "__main__":
    unittest.main()
