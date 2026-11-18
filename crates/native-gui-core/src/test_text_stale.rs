
    #[test]
    fn text_changed_updates_spec_text() {
        let backend = MockBackend::default();
        let mut ui = Ui::new(backend);

        let input = ui
            .create(WidgetKind::TextInput, None)
            .expect("input should be created");

        ui.backend_mut()
            .push_event(UiEvent::TextChanged { widget_id: input, text: "new text".to_string() });

        ui.poll_event().expect("poll should succeed");

        assert_eq!(
            ui.widgets.get(&input).expect("input spec exists").text,
            Some("new text".to_string())
        );
    }
