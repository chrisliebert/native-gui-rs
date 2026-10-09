//! Main-thread runtime check for Cocoa tray icon pixel creation and updates.
//!
//! Run on macOS with:
//!
//! ```text
//! cargo run -p native-gui-cocoa --example tray_live_smoke
//! ```

#[cfg(target_os = "macos")]
fn main() {
    use native_gui_cocoa::MacosBackend;
    use native_gui_core::{GuiError, Ui};

    fn raster(side: usize, pixel: [u8; 4]) -> Vec<u8> {
        pixel.into_iter().cycle().take(side * side * 4).collect()
    }

    let mut ui = Ui::new(MacosBackend::new().expect("create Cocoa backend"));

    let default = ui
        .create_tray_icon("Default icon baseline")
        .expect("create baseline tray icon");
    let default_readback = ui
        .backend()
        .tray_icon_native_state(default)
        .expect("read the native default image");

    let tray = ui
        .create_tray_icon_with_icon("Pixel replacement smoke", raster(2, [255, 0, 0, 255]))
        .expect("create tray icon with red pixels");
    let created = ui
        .backend()
        .tray_icon_native_state(tray)
        .expect("read the created image");
    assert_eq!(created.bitmap_size, Some((2, 2)));
    assert_eq!(created.top_left_pixel_rgba, Some([255, 0, 0, 255]));
    println!("PASS create-with-icon installs the shared red pixels");

    let blue = raster(2, [0, 0, 255, 255]);
    ui.set_tray_icon_icon(tray, Some(blue.clone()))
        .expect("replace tray pixels");
    let replaced = ui
        .backend()
        .tray_icon_native_state(tray)
        .expect("read the replacement image");
    assert_eq!(replaced.bitmap_size, Some((2, 2)));
    assert_eq!(replaced.top_left_pixel_rgba, Some([0, 0, 255, 255]));
    assert_eq!(
        ui.tray_icon(tray).expect("shared tray spec").icon_bytes,
        Some(blue.clone())
    );
    println!("PASS set_tray_icon_icon replaces the live image pixels");

    let refused = ui.set_tray_icon_icon(tray, Some(vec![1, 2, 3, 4, 5, 6, 7]));
    assert!(
        matches!(refused, Err(GuiError::Backend(_))),
        "undecodable pixels must be refused, got {refused:?}"
    );
    assert_eq!(
        ui.backend().tray_icon_native_state(tray),
        Some(replaced),
        "a refused update must preserve the live image"
    );
    assert_eq!(
        ui.tray_icon(tray).expect("shared tray spec").icon_bytes,
        Some(blue),
        "a refused update must preserve the shared bytes"
    );
    println!("PASS an invalid payload is refused transactionally");

    ui.set_tray_icon_icon(tray, None)
        .expect("restore platform-default image");
    let restored = ui
        .backend()
        .tray_icon_native_state(tray)
        .expect("read the restored image");
    assert_eq!(restored.image_size, default_readback.image_size);
    assert_eq!(restored.bitmap_size, default_readback.bitmap_size);
    assert_eq!(
        restored.top_left_pixel_rgba,
        default_readback.top_left_pixel_rgba
    );
    assert_eq!(
        ui.tray_icon(tray).expect("shared tray spec").icon_bytes,
        None
    );
    println!("PASS None restores the platform-default image");

    ui.destroy_tray_icon(tray).expect("remove test tray icon");
    ui.destroy_tray_icon(default)
        .expect("remove baseline tray icon");
    println!("PASS Cocoa tray pixel smoke");
}

#[cfg(not(target_os = "macos"))]
fn main() {
    println!("tray_live_smoke only runs on macOS");
}
