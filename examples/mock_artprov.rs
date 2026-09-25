//! Headless walkthrough for the stock-art/icon-provider model (default
//! features, CI-runnable).
//!
//! Drives `examples/common/artprov_core.rs` through the CAP-004d contract:
//! every role resolves both DPI variants for both themes, the renderer is
//! deterministic, theme changes move the ink without moving the geometry,
//! the BMP bridge produces the files the `Image` widgets consume, idle
//! renders are no-ops, and the native tier reports the typed capability
//! error on a lane without OS art instead of fabricating an icon.

#[path = "common/artprov_core.rs"]
mod artprov_core;

use artprov_core::{ArtprovDemo, NATIVE_ROLES, PREVIEW_ROLES, PREVIEW_SCALE};
use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{
    ArtCapabilities, GuiError, IconRole, IconSize, IconSource, ThemeMode, Ui, UiEvent, WidgetId,
};

struct Harness {
    scenarios: usize,
    failures: usize,
}

impl Harness {
    fn check(&mut self, condition: bool, label: &str) {
        self.scenarios += 1;
        if condition {
            println!("  [pass] {label}");
        } else {
            println!("  [fail] {label}");
            self.failures += 1;
        }
    }
}

fn label_text(ui: &Ui<MockBackend>, widget_id: WidgetId) -> Option<String> {
    ui.widget(widget_id).and_then(|spec| spec.text.clone())
}

/// Parses `(width, height)` out of a 24-bit BMP header.
fn bmp_dimensions(bytes: &[u8]) -> Option<(i32, i32)> {
    if bytes.len() < 54 || &bytes[0..2] != b"BM" {
        return None;
    }
    let width = i32::from_le_bytes(bytes[18..22].try_into().ok()?);
    let height = i32::from_le_bytes(bytes[22..26].try_into().ok()?);
    let bits = u16::from_le_bytes(bytes[28..30].try_into().ok()?);
    if bits != 24 {
        return None;
    }
    Some((width, height))
}

/// Whether a written BMP contains at least one pixel that differs from the
/// 24-bit BGR value passed in (i.e. actual icon ink made it into the file).
fn bmp_has_ink(bytes: &[u8], background: (u8, u8, u8)) -> bool {
    if bytes.len() <= 54 {
        return false;
    }
    bytes[54..]
        .as_chunks::<3>()
        .0
        .iter()
        .any(|px| (px[2], px[1], px[0]) != background)
}

fn main() {
    let mut harness = Harness {
        scenarios: 0,
        failures: 0,
    };
    let mut ui = Ui::new(MockBackend::default());
    let mut demo = ArtprovDemo::build(&mut ui).expect("artprov demo should build");
    let widgets = demo.widgets.clone();

    // 1. Build shape.
    harness.check(
        widgets.previews.len() == PREVIEW_ROLES.len() && widgets.native.len() == NATIVE_ROLES.len(),
        "demo builds one preview row per curated role and one probe per native role",
    );
    harness.check(
        label_text(&ui, widgets.heading)
            .is_some_and(|text| text.contains(&format!("{} roles", IconRole::ALL.len()))),
        "heading states the portable role coverage",
    );
    harness.check(
        ui.widget(widgets.previews[0].small)
            .and_then(|spec| spec.size)
            .map(|(w, h)| (w, h) == (32, 32))
            .unwrap_or(false),
        "preview widgets are sized for the 2x rasters they display",
    );

    // 2. Portable provider covers every role, size, and mode.
    let mut coverage = true;
    let mut deterministic = true;
    for role in IconRole::ALL {
        for size in IconSize::ALL {
            for mode in [ThemeMode::Light, ThemeMode::Dark] {
                let first =
                    native_gui_rs::artprov::render_stock_icon(role, size, mode, PREVIEW_SCALE);
                let second =
                    native_gui_rs::artprov::render_stock_icon(role, size, mode, PREVIEW_SCALE);
                coverage &= first.width == size.pixels() * PREVIEW_SCALE
                    && first.height == size.pixels() * PREVIEW_SCALE
                    && first.has_visible_pixels()
                    && first.source == IconSource::Portable;
                deterministic &= first == second;
            }
        }
    }
    harness.check(
        coverage,
        "every role resolves both DPI variants for both themes with visible pixels",
    );
    harness.check(deterministic, "portable rendering is deterministic");

    // 3. The Ui-level provider follows the active theme mode.
    let light = ui.stock_icon(IconRole::Warning, IconSize::Large);
    demo.set_mode(&mut ui, ThemeMode::Dark)
        .expect("theme switch should apply");
    let dark = ui.stock_icon(IconRole::Warning, IconSize::Large);
    harness.check(
        light.mode == ThemeMode::Light
            && dark.mode == ThemeMode::Dark
            && dark.pixels != light.pixels
            && dark.width == light.width
            && dark.height == light.height,
        "theme mode changes the resolved ink but not the raster geometry",
    );
    demo.set_mode(&mut ui, ThemeMode::Light)
        .expect("theme switch should apply");

    // 4. First render writes the BMP bridge and updates the widgets.
    let updates = demo.render(&mut ui).expect("first render should succeed");
    harness.check(
        updates > 0 && demo.written.len() == PREVIEW_ROLES.len() * 2,
        "first render writes one BMP per preview variant",
    );
    harness.check(
        demo.written.iter().all(|path| {
            std::fs::read(path)
                .ok()
                .and_then(|bytes| bmp_dimensions(&bytes))
                .is_some_and(|(w, h)| w == h && (w == 32 || w == 64))
        }),
        "every written BMP is a valid 24-bit raster at the 2x variant size",
    );
    harness.check(
        demo.resolved.len() == PREVIEW_ROLES.len() * 2
            && demo
                .resolved
                .iter()
                .filter(|icon| icon.size == IconSize::Small)
                .count()
                == PREVIEW_ROLES.len(),
        "resolved metadata covers small and large for every preview row",
    );
    let sources_ok = widgets.previews.iter().all(|row| {
        ui.widget(row.small)
            .and_then(|spec| spec.image_source.clone())
            .is_some_and(|source| std::path::Path::new(&source).exists())
            && ui
                .widget(row.large)
                .and_then(|spec| spec.image_source.clone())
                .is_some_and(|source| std::path::Path::new(&source).exists())
    });
    harness.check(
        sources_ok,
        "Image widgets point at the BMP files the provider wrote",
    );

    // 5. Idle renders are no-ops (mutation-driven rendering contract).
    let before_files = demo.written.clone();
    let before_bytes: Vec<Vec<u8>> = before_files
        .iter()
        .map(|path| std::fs::read(path).unwrap_or_default())
        .collect();
    let idle = demo.render(&mut ui).expect("idle render should succeed");
    let after_bytes: Vec<Vec<u8>> = before_files
        .iter()
        .map(|path| std::fs::read(path).unwrap_or_default())
        .collect();
    harness.check(
        idle == 0 && demo.written == before_files && after_bytes == before_bytes,
        "an idle render writes nothing, touches nothing, and reports zero updates",
    );

    // 6. The light/dark buttons drive re-resolution through the event path.
    let handled = demo
        .on_event(
            &mut ui,
            &UiEvent::Clicked {
                widget_id: widgets.dark_button,
            },
        )
        .expect("event handling should succeed");
    let dark_updates = demo.render(&mut ui).expect("dark render should succeed");
    harness.check(
        handled && ui.theme_mode() == ThemeMode::Dark && dark_updates > 0,
        "Dark theme button switches the mode and re-renders",
    );
    let dark_written = demo.written.clone();
    harness.check(
        dark_written.len() == PREVIEW_ROLES.len() * 2
            && dark_written.iter().all(|path| {
                path.file_name()
                    .map(|name| name.to_string_lossy().contains("_dark_"))
                    .unwrap_or(false)
            }),
        "dark render writes a fresh dark-mode raster per variant",
    );
    let light_reference = before_files
        .first()
        .and_then(|path| std::fs::read(path).ok());
    let dark_reference = dark_written
        .first()
        .and_then(|path| std::fs::read(path).ok());
    harness.check(
        match (&light_reference, &dark_reference) {
            (Some(light), Some(dark)) => light != dark,
            _ => false,
        },
        "the same role/DPI variant resolves to different pixels per theme",
    );

    // 7. BMP export composites over the theme surface instead of leaving
    //    transparent holes.
    let background = ui.theme().colors.surface;
    let ink_ok = before_files.iter().all(|path| {
        std::fs::read(path)
            .map(|bytes| bmp_has_ink(&bytes, (background.r, background.g, background.b)))
            .unwrap_or(false)
    });
    harness.check(
        ink_ok,
        "exported rasters composite visible ink over the theme surface",
    );

    // 8. Native tier: Mock has no OS art and must say so with a typed error.
    harness.check(
        ui.art_capabilities() == ArtCapabilities::none(),
        "mock advertises no native stock-art capabilities",
    );
    let native = ui.native_stock_icon(IconRole::Information, IconSize::Large);
    harness.check(
        matches!(native, Err(GuiError::UnsupportedCapability(_))),
        "mock native lookup returns the typed capability error",
    );
    harness.check(
        demo.native_lines.len() == NATIVE_ROLES.len()
            && demo
                .native_lines
                .iter()
                .all(|line| line.starts_with("UnsupportedCapability:")),
        "every native probe row reports the typed capability error verbatim",
    );
    harness.check(
        ui.backend()
            .shown
            .iter()
            .all(|shown| !widgets.native.iter().any(|row| row.image == *shown)),
        "native probe images stay hidden when the lane has no system art",
    );

    // 9. Status lines summarize coverage and capability flags.
    harness.check(
        label_text(&ui, widgets.status).is_some_and(|text| {
            text.contains(&format!("{} roles", IconRole::ALL.len()))
                && text.contains("native: icons=false")
        }),
        "status line summarizes coverage and capability flags",
    );
    harness.check(
        label_text(&ui, widgets.previews[0].caption)
            .is_some_and(|text| text.contains("small 32 px / large 64 px")),
        "preview captions report the resolved DPI variant sizes",
    );

    if harness.failures == 0 {
        println!(
            "mock_artprov PASS — {} scenarios, {} portable rasters across {} roles and {} DPI variants",
            harness.scenarios,
            demo.resolved.len(),
            IconRole::ALL.len(),
            IconSize::ALL.len(),
        );
    } else {
        eprintln!(
            "mock_artprov FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
