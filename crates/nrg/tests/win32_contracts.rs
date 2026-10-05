//! Win32 native contract invariants (B-529, B-899).
//!
//! When compiled with `--features windows-backend` on Windows, tests the Win32
//! native refusal taxonomy, hierarchy invariants, and E2E click interactions.
//! When executed without required platform features, emits explicit fallback
//! verification rather than silently reporting 0 tests.

#[cfg(all(target_os = "windows", feature = "windows-backend"))]
mod win32 {
    use nrg::backend::windows_win32::Win32Backend;
    use nrg::{GuiError, Ui, WidgetKind};

    #[cfg(feature = "e2e")]
    #[test]
    fn e2e_win32_button_uses_native_click_and_refuses_unmapped_actions() {
        use nrg::e2e::{Capability, Driver, InputMode, Locator, Operation, WaitOptions};
        use nrg::{Backend, LoopFlow, UiEvent};
        use std::cell::Cell;
        use std::rc::Rc;
        use std::time::Duration;

        let mut ui = Ui::new(Win32Backend::new("nrg.e2e.win32").unwrap());
        let window = ui.create(WidgetKind::Window, Some("Native E2E")).unwrap();
        let button = ui.create(WidgetKind::Button, Some("Click")).unwrap();
        ui.attach(window, button).unwrap();
        ui.set_size(button, 100, 40).unwrap();
        ui.show(window).unwrap();
        let clicks = Rc::new(Cell::new(0));
        let seen = Rc::clone(&clicks);
        let mut driver = Driver::new(ui, move |_ui: &mut Ui<Win32Backend>, event| {
            if matches!(event, UiEvent::Clicked { widget_id } if widget_id == button) {
                seen.set(seen.get() + 1);
            }
            Ok(LoopFlow::Continue)
        });
        let element = driver.expect_one(&Locator::id(button)).unwrap();
        assert_eq!(
            driver.capability(&element, Operation::Click).unwrap(),
            Capability::Supported {
                mode: InputMode::SemanticNative
            }
        );
        assert_eq!(
            driver
                .ui_mut()
                .backend_mut()
                .e2e_type_text(button, "not inserted"),
            Err(GuiError::UnsupportedWidget("e2e.type_text"))
        );
        element.click(&mut driver).unwrap();
        driver
            .wait_until(WaitOptions::new(Duration::from_secs(1)), |_| {
                Ok(clicks.get() == 1)
            })
            .unwrap();
        driver = driver.with_input_mode(InputMode::HardwareNative);
        assert_eq!(
            element.click(&mut driver),
            Err(GuiError::UnsupportedWidget("e2e.click"))
        );
        assert_eq!(clicks.get(), 1);
        driver.ui_mut().remove(window).unwrap();
    }

    #[cfg(not(feature = "e2e"))]
    #[test]
    fn e2e_win32_button_skipped_without_e2e_feature() {
        eprintln!(
            "NOTICE: e2e_win32_button test was skipped because `--features e2e` is not enabled.\n\
             Run with: cargo test -p nrg --test win32_contracts --features windows-backend,e2e"
        );
    }

    /// THEOREM-001b (B-529): Win32 native contract verification.
    ///
    /// Asserts that the Win32 backend honors the refusal taxonomy and tree invariants
    /// without crashing or corrupting the OS native record. Shared logic is exhaustively
    /// tested via MockBackend in `tests/functional_flow.rs`; this suite targets the
    /// native surface only.
    #[test]
    fn win32_native_contract_invariants() {
        let mut ui = Ui::new(
            Win32Backend::new("com.nrg.tests.win32_contracts")
                .expect("initialize Win32 backend"),
        );

        let window = ui
            .create(WidgetKind::Window, Some("Native Contracts"))
            .expect("create window");
        let container = ui
            .create(WidgetKind::Container, None)
            .expect("create container");
        let button = ui
            .create(WidgetKind::Button, Some("Submit"))
            .expect("create button");

        ui.attach(window, container).expect("attach container");
        ui.attach(container, button).expect("attach button");

        // 1. Refusal Taxonomy (transactional no-mutation on the native record)
        // A button rejects value ranges. The native handle and shared spec must remain untouched.
        let refusal = ui.set_range(button, 0, 100);
        assert!(
            matches!(refusal, Err(GuiError::UnsupportedWidget(_))),
            "Win32 must reject invalid properties transactionally"
        );

        // Validated ranges: setting a bad range on a slider.
        let slider = ui.create(WidgetKind::Slider, None).expect("create slider");
        let range_err = ui.set_range(slider, 100, 0); // min > max
        assert!(
            matches!(range_err, Err(GuiError::Backend(_))),
            "Win32 must reject inverted ranges"
        );

        // 2. Tree Invariants (attach/reparent, cycles)
        let cycle_err = ui.attach(button, window);
        assert!(cycle_err.is_err(), "Win32 must reject cycle attachments");

        // 3. Remove Cascade
        // Dropping the root container should cascade through Win32 handles.
        assert_eq!(ui.widget_count(), 4);
        ui.remove(window).expect("remove root window");
        assert_eq!(
            ui.widget_count(),
            1,
            "Remove cascade must leave only the slider in the native record"
        );
    }
}

#[cfg(not(all(target_os = "windows", feature = "windows-backend")))]
#[test]
fn win32_contracts_require_windows_backend_feature() {
    #[cfg(target_os = "windows")]
    eprintln!(
        "NOTICE: `win32_contracts` was executed on Windows without `--features windows-backend`.\n\
         The Win32 contract invariant tests were skipped.\n\
         To execute this suite, run: cargo test -p nrg --test win32_contracts --features windows-backend"
    );
    #[cfg(not(target_os = "windows"))]
    eprintln!(
        "NOTICE: `win32_contracts` was executed on a non-Windows platform ({}).\n\
         Win32 contract verification is platform-gated.",
        std::env::consts::OS
    );
}
