//! E2E screenshot gallery scenarios integration test (B-764).

#![cfg(feature = "e2e")]

use nrg::e2e::gallery::{capture_scenario_by_id, run_all_gallery_captures};

#[test]
fn test_all_gallery_scenarios_execute_and_produce_valid_images() {
    let temp_dir = std::env::temp_dir().join("nrg_e2e_gallery_test");
    let results = run_all_gallery_captures(&temp_dir).expect("all gallery captures should succeed");

    assert_eq!(results.len(), 7);
    for res in &results {
        assert!(
            res.width > 0,
            "width should be non-zero for {}",
            res.spec.id
        );
        assert!(
            res.height > 0,
            "height should be non-zero for {}",
            res.spec.id
        );
        assert!(
            res.size_bytes > 100,
            "PNG file should be > 100 bytes for {}",
            res.spec.id
        );
        let path = res.output_path.as_ref().expect("output path should exist");
        assert!(path.is_file(), "file should exist on disk: {:?}", path);

        // Verify PNG magic header
        let bytes = std::fs::read(path).expect("read captured PNG");
        assert_eq!(
            &bytes[0..8],
            &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]
        );
    }

    // Clean up temporary files
    let _ = std::fs::remove_dir_all(&temp_dir);
}

#[test]
fn test_individual_scenarios() {
    let scenarios = [
        "gui_widget_alert_dialog",
        "gui_dialog_confirm",
        "gui_widget_file_chooser_dialog",
        "gui_widget_color_dialog",
        "gui_widget_font_dialog",
        "gui_form_validation",
        "gui_multi_state_tabs",
    ];

    for id in &scenarios {
        let img =
            capture_scenario_by_id(id).unwrap_or_else(|e| panic!("scenario {} failed: {}", id, e));
        assert!(img.width > 0);
        assert!(img.height > 0);
        assert_eq!(
            img.data.len(),
            (img.width as usize) * (img.height as usize) * 4
        );
    }
}

#[test]
fn test_seed_windows_gallery_captures() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .unwrap_or(manifest_dir);
    // All five seeded scenarios are widget-lane gallery entries: the canonical
    // asset for each lives (and is listed by docs/screenshots/manifest.json)
    // under windows/widgets/. The lane root is written by nothing (B-977).
    let win_widgets = repo_root.join("docs/screenshots/windows/widgets");

    let scenarios = [
        "gui_dialog_confirm",
        "gui_widget_color_dialog",
        "gui_widget_font_dialog",
        "gui_form_validation",
        "gui_multi_state_tabs",
    ];

    for id in &scenarios {
        let img = capture_scenario_by_id(id).expect("scenario capture");
        let dest_widget = win_widgets.join(format!("{id}.png"));
        let _ = img.save_png(&dest_widget);
        assert!(dest_widget.is_file());
    }
}
