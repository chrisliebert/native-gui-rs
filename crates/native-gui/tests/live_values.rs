//! Live-value getters (found while dogfooding): `Ui::text`, `is_checked`,
//! `selected_index`, `value` report what the *user* last did, not only the
//! last programmatic write.
#![cfg(feature = "mock")]

use native_gui::prelude::*;

fn pump(ui: &mut Ui<MockBackend>) {
    ui.dispatch_events(|_| {}).expect("dispatch");
}

#[test]
fn getters_follow_user_events_and_programmatic_writes() -> GuiResult<()> {
    let mut ui = Ui::new(MockBackend::default());
    let window = ui.create(WidgetKind::Window, Some("Live"))?;
    let input = ui.create(WidgetKind::TextInput, Some("initial"))?;
    let notes = ui.create(WidgetKind::TextArea, None)?;
    let check = ui.create(WidgetKind::Checkbox, Some("Follow up"))?;
    let combo = ui.create(WidgetKind::ComboBox, Some("A|B|C"))?;
    let slider = ui.create(WidgetKind::Slider, None)?;
    for child in [input, notes, check, combo, slider] {
        ui.attach(window, child)?;
    }
    ui.show(window)?;

    // Creation / programmatic values.
    assert_eq!(ui.text(input)?, "initial");
    assert_eq!(ui.text(notes)?, "");
    assert!(!ui.is_checked(check)?);
    assert_eq!(ui.selected_index(combo)?, None);
    ui.set_text(notes, "programmatic")?;
    assert_eq!(ui.text(notes)?, "programmatic");

    // User edits arrive as events and are mirrored during dispatch.
    let backend = ui.backend_mut();
    backend.push_event(UiEvent::TextChanged {
        widget_id: input,
        text: "typed by user".into(),
    });
    backend.push_event(UiEvent::TextChanged {
        widget_id: notes,
        text: "".into(),
    });
    backend.push_event(UiEvent::Toggled {
        widget_id: check,
        checked: true,
    });
    backend.push_event(UiEvent::SelectionChanged {
        widget_id: combo,
        selected: Some("C".into()),
        index: Some(2),
    });
    backend.push_event(UiEvent::ValueChanged {
        widget_id: slider,
        value: 42,
    });
    pump(&mut ui);

    assert_eq!(ui.text(input)?, "typed by user");
    // The stale-text bug from the dogfood app: the user cleared the notes,
    // so the live value is "" even though the last write was "programmatic".
    assert_eq!(ui.text(notes)?, "");
    assert!(ui.is_checked(check)?);
    assert_eq!(ui.selected_index(combo)?, Some(2));
    assert_eq!(ui.value(slider)?, Some(42));

    // Kind checks are typed errors, not silent defaults.
    assert!(ui.is_checked(combo).is_err());
    assert!(ui.text(WidgetId(9999)).is_err());
    Ok(())
}
