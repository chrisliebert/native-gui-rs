//! Native, backend-independent local assistant panel and Preferences window.
//! The examples and Mock walkthrough use this same controller and event path.
use std::{path::PathBuf, sync::Arc};

use native_gui::{
    Backend, ContainerDirection, GuiResult, IconRole, MenuId, MenuItemId, Ui, UiEvent, WidgetId,
    WidgetKind,
};

use super::{
    ai_chat::{ChatSession, ChatSettings, HttpTransport, Provider, Transport},
    shell::EditorShell,
};

pub const PANEL_HEIGHT: i32 = 238;

pub struct Preferences {
    pub window: WidgetId,
    pub enable: WidgetId,
    pub provider: WidgetId,
    pub base_url: WidgetId,
    pub model: WidgetId,
    pub api_key: WidgetId,
    pub status: WidgetId,
    pub ok: WidgetId,
    pub cancel: WidgetId,
    draft: ChatSettings,
}

pub struct AssistantUi {
    pub panel: WidgetId,
    pub transcript: WidgetId,
    pub prompt: WidgetId,
    pub send: WidgetId,
    pub stop: WidgetId,
    pub configure: WidgetId,
    pub status: WidgetId,
    pub preferences: Option<Preferences>,
    pub session: ChatSession,
    settings_path: PathBuf,
    prompt_text: String,
}

fn control<B: Backend>(
    ui: &mut Ui<B>,
    parent: WidgetId,
    kind: WidgetKind,
    text: &str,
    height: i32,
) -> GuiResult<WidgetId> {
    let id = ui.create(kind, Some(text))?;
    ui.attach(parent, id)?;
    ui.set_size(id, 460, height)?;
    let mut style = ui.layout_style(id)?;
    if kind != WidgetKind::Button {
        style.size.width = native_gui::layout::Dimension::percent(1.0);
    }
    style.flex_shrink = 0.0;
    ui.set_layout_style(id, style)?;
    Ok(id)
}

impl AssistantUi {
    pub fn new<B: Backend>(
        ui: &mut Ui<B>,
        parent: WidgetId,
        settings_path: PathBuf,
    ) -> GuiResult<Self> {
        Self::with_transport(ui, parent, settings_path, Arc::new(HttpTransport))
    }

    pub fn with_transport<B: Backend>(
        ui: &mut Ui<B>,
        parent: WidgetId,
        settings_path: PathBuf,
        transport: Arc<dyn Transport>,
    ) -> GuiResult<Self> {
        let panel = control(ui, parent, WidgetKind::Container, "", PANEL_HEIGHT)?;
        ui.set_container_direction(panel, ContainerDirection::Vertical)?;
        ui.set_container_gap(panel, 4)?;
        ui.set_container_scroll(panel, true, false)?;
        control(
            ui,
            panel,
            WidgetKind::Label,
            "Local AI assistant — edits are undoable",
            22,
        )?;
        let transcript = control(ui, panel, WidgetKind::DataList, "", 88)?;
        let prompt = control(ui, panel, WidgetKind::TextInput, "", 28)?;
        let actions = control(ui, panel, WidgetKind::Container, "", 28)?;
        ui.set_container_direction(actions, ContainerDirection::Horizontal)?;
        let send = control(ui, actions, WidgetKind::Button, "Send", 28)?;
        let stop = control(ui, actions, WidgetKind::Button, "Stop", 28)?;
        let configure = control(ui, actions, WidgetKind::Button, "Configure…", 28)?;
        for id in [send, stop] {
            ui.set_size(id, 110, 28)?;
        }
        ui.set_size(configure, 124, 28)?;
        let _ = ui.set_icon(send, Some(IconRole::Play));
        let _ = ui.set_icon(stop, Some(IconRole::Stop));
        let _ = ui.set_icon(configure, Some(IconRole::Preferences));
        let status = control(ui, panel, WidgetKind::Label, "", 24)?;
        // A proxy command wakes the platform event loop. This unattached label
        // is not presentation state: the UI thread owns all streamed content.
        let wake_target = ui.create(WidgetKind::Label, None)?;
        // Win32 creates an unattached label as a 640x480 child of the window;
        // once labels paint an opaque background it blanked the editor's left
        // column and canvas (B-1566). Keep it hidden: set_text still wakes.
        ui.hide(wake_target)?;
        let proxy = ui.task_proxy();
        let wake = Arc::new(move || {
            let _ = proxy.set_text(wake_target, "");
        });
        let session = ChatSession::new(ChatSettings::load(&settings_path), transport, Some(wake));
        let this = Self {
            panel,
            transcript,
            prompt,
            send,
            stop,
            configure,
            status,
            preferences: None,
            session,
            settings_path,
            prompt_text: String::new(),
        };
        this.refresh(ui)?;
        Ok(this)
    }

    /// Edit menu entry shared by the desktop shell and Mock walkthrough.
    pub fn add_preferences_menu<B: Backend>(ui: &mut Ui<B>, edit: MenuId) -> GuiResult<MenuItemId> {
        ui.add_menu_item(edit, "Preferences…")
    }

    pub fn panel_layout(&self) -> Option<(WidgetId, i32)> {
        self.session
            .settings
            .enabled
            .then_some((self.panel, PANEL_HEIGHT))
    }

    pub fn open_preferences<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        if let Some(p) = &self.preferences {
            return ui.show(p.window);
        }
        let draft = self.session.settings.clone();
        let window = ui.create(WidgetKind::Window, Some("Preferences"))?;
        let column = control(ui, window, WidgetKind::Container, "", 470)?;
        ui.set_container_direction(column, ContainerDirection::Vertical)?;
        ui.set_container_gap(column, 6)?;
        ui.set_container_padding(column, 12)?;
        #[cfg(feature = "tls")]
        let assistant_label = "AI assistant (HTTP or HTTPS)";
        #[cfg(not(feature = "tls"))]
        let assistant_label = "AI assistant (local HTTP only)";
        control(ui, column, WidgetKind::Label, assistant_label, 24)?;
        let enable = control(ui, column, WidgetKind::Checkbox, "Enable AI assistant", 28)?;
        ui.set_checked(enable, draft.enabled)?;
        control(ui, column, WidgetKind::Label, "Provider", 20)?;
        let provider = control(ui, column, WidgetKind::ComboBox, "Ollama|vLLM|Custom", 28)?;
        ui.set_selected_index(provider, draft.provider.index())?;
        #[cfg(feature = "tls")]
        let base_url_label = "Base URL (http:// or https://)";
        #[cfg(not(feature = "tls"))]
        let base_url_label = "Base URL (http://)";
        control(ui, column, WidgetKind::Label, base_url_label, 20)?;
        let base_url = control(ui, column, WidgetKind::TextInput, &draft.base_url, 28)?;
        control(ui, column, WidgetKind::Label, "Model name", 20)?;
        let model = control(ui, column, WidgetKind::TextInput, &draft.model, 28)?;
        control(
            ui,
            column,
            WidgetKind::Label,
            "API key (optional; stored locally as plain text)",
            20,
        )?;
        let api_key = control(
            ui,
            column,
            WidgetKind::TextInput,
            draft.api_key.as_deref().unwrap_or(""),
            28,
        )?;
        let status = control(ui, column, WidgetKind::Label, "", 64)?;
        ui.set_label_wrap(status, native_gui::LabelWrap::WordChar)?;
        let buttons = control(ui, column, WidgetKind::Container, "", 32)?;
        ui.set_container_direction(buttons, ContainerDirection::Horizontal)?;
        let ok = control(ui, buttons, WidgetKind::Button, "OK", 32)?;
        let cancel = control(ui, buttons, WidgetKind::Button, "Cancel", 32)?;
        ui.set_size(ok, 110, 32)?;
        ui.set_size(cancel, 110, 32)?;
        let _ = ui.set_icon(cancel, Some(IconRole::Close));
        ui.set_size(window, 510, 510)?;
        ui.compute_layout(window, 510.0, 510.0)?;
        ui.show(window)?;
        self.preferences = Some(Preferences {
            window,
            enable,
            provider,
            base_url,
            model,
            api_key,
            status,
            ok,
            cancel,
            draft,
        });
        Ok(())
    }

    /// Returns true after successful OK so the caller can reflow its panel.
    pub fn handle_event<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        event: &UiEvent,
        shell: &EditorShell,
    ) -> GuiResult<bool> {
        if let UiEvent::TextChanged { widget_id, text } = event {
            if *widget_id == self.prompt {
                self.prompt_text = text.clone();
            }
        }
        if matches!(event, UiEvent::Clicked { widget_id } if *widget_id == self.configure) {
            self.open_preferences(ui)?;
        }
        let submit = matches!(event, UiEvent::Clicked { widget_id } if *widget_id == self.send)
            || matches!(event, UiEvent::TextSubmitted { widget_id, .. } if *widget_id == self.prompt);
        if submit && self.session.settings.enabled && !self.session.busy() {
            if let UiEvent::TextSubmitted { text, .. } = event {
                self.prompt_text = text.clone();
            }
            if let Err(error) = self.session.send(&self.prompt_text, shell) {
                self.session.status = super::ai_chat::ChatStatus::Error(error.to_string());
            } else {
                self.prompt_text.clear();
                ui.set_text(self.prompt, "")?;
            }
        }
        if matches!(event, UiEvent::Clicked { widget_id } if *widget_id == self.stop) {
            self.session.stop();
        }
        let mut saved = false;
        let mut close = false;
        if let Some(p) = &mut self.preferences {
            match event {
                UiEvent::WindowClosed { widget_id } if *widget_id == p.window => close = true,
                UiEvent::Toggled { widget_id, checked } if *widget_id == p.enable => {
                    p.draft.enabled = *checked
                }
                UiEvent::SelectionChanged {
                    widget_id,
                    index: Some(index),
                    ..
                } if *widget_id == p.provider => {
                    p.draft.set_provider(Provider::from_index(*index));
                    ui.set_text(p.base_url, &p.draft.base_url)?;
                }
                UiEvent::TextChanged { widget_id, text } if *widget_id == p.base_url => {
                    p.draft.base_url = text.clone()
                }
                UiEvent::TextChanged { widget_id, text } if *widget_id == p.model => {
                    p.draft.model = text.clone()
                }
                UiEvent::TextChanged { widget_id, text } if *widget_id == p.api_key => {
                    p.draft.api_key = (!text.is_empty()).then(|| text.clone())
                }
                UiEvent::Clicked { widget_id } if *widget_id == p.cancel => {
                    ui.hide(p.window)?;
                    close = true;
                }
                UiEvent::Clicked { widget_id } if *widget_id == p.ok => {
                    let validation = p
                        .draft
                        .endpoint()
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                        .and_then(|()| {
                            if p.draft.enabled && p.draft.model.trim().is_empty() {
                                Err("Enter a model name to enable the AI assistant".to_owned())
                            } else {
                                Ok(())
                            }
                        });
                    match validation.and_then(|()| p.draft.save(&self.settings_path)) {
                        Ok(()) => {
                            self.session.update_settings(p.draft.clone());
                            ui.hide(p.window)?;
                            saved = true;
                            close = true;
                        }
                        Err(error) => ui.set_text(p.status, &error)?,
                    }
                }
                _ => {}
            }
        }
        if close {
            // Remove the subtree; next opening starts from committed settings.
            if let Some(p) = self.preferences.take() {
                if !matches!(event, UiEvent::WindowClosed { .. }) {
                    ui.remove(p.window)?;
                }
            }
        }
        self.refresh(ui)?;
        Ok(saved)
    }

    pub fn pump<B: Backend>(&mut self, ui: &mut Ui<B>, shell: &mut EditorShell) -> GuiResult<bool> {
        let result = self.session.pump(shell);
        self.refresh(ui)?;
        Ok(result.document_changed)
    }

    fn refresh<B: Backend>(&self, ui: &mut Ui<B>) -> GuiResult<()> {
        if ui.is_visible(self.panel) != self.session.settings.enabled {
            ui.set_visible(self.panel, self.session.settings.enabled)?;
        }
        let rows = self.session.transcript_rows();
        if ui
            .widget(self.transcript)
            .is_some_and(|spec| spec.data_list_items != rows)
        {
            ui.set_data_list_items(self.transcript, &rows)?;
        }
        let status = self.session.status.text();
        if ui.text(self.status)? != status {
            ui.set_text(self.status, &status)?;
        }
        ui.set_enabled(
            self.send,
            self.session.settings.enabled && !self.session.busy(),
        )?;
        ui.set_enabled(self.stop, self.session.busy())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::ai_chat::{ScriptedTransport, OLLAMA_BASE_URL, VLLM_BASE_URL};
    use super::*;
    use native_gui::backend::mock::MockBackend;

    fn event_batch(
        ui: &mut Ui<MockBackend>,
        assistant: &mut AssistantUi,
        shell: &EditorShell,
        batch: impl IntoIterator<Item = UiEvent>,
    ) -> bool {
        for event in batch {
            ui.backend_mut().push_event(event);
        }
        let mut events = Vec::new();
        ui.dispatch_events(|event| events.push(event)).unwrap();
        let mut changed = false;
        for event in &events {
            if assistant.handle_event(ui, event, shell).unwrap() {
                changed = true;
            }
        }
        changed
    }

    fn event(
        ui: &mut Ui<MockBackend>,
        assistant: &mut AssistantUi,
        shell: &EditorShell,
        event: UiEvent,
    ) -> bool {
        event_batch(ui, assistant, shell, [event])
    }

    #[test]
    fn preferences_cancel_validate_save_reload_and_disable() {
        let home = std::env::temp_dir().join(format!("ai-preferences-test-{}", std::process::id()));
        let path = ChatSettings::store_path(&home);
        let _ = std::fs::remove_dir_all(&home);
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("Editor")).unwrap();
        let menu = ui.create_menu().unwrap();
        let edit = ui.add_submenu(menu, "Edit").unwrap();
        let item = AssistantUi::add_preferences_menu(&mut ui, edit).unwrap();
        ui.attach_menu_to_window(window, menu).unwrap();
        ui.backend_mut().push_event(UiEvent::MenuItemSelected {
            menu_id: edit,
            item_id: item,
        });
        let mut open = false;
        ui.dispatch_events(|e| {
            if matches!(e, UiEvent::MenuItemSelected { item_id, .. } if item_id == item) {
                open = true;
            }
        })
        .unwrap();
        assert!(open);
        let transport = Arc::new(ScriptedTransport::new(vec![]));
        let mut a =
            AssistantUi::with_transport(&mut ui, window, path.clone(), transport.clone()).unwrap();
        let shell = EditorShell::new("Test");
        assert!(!ui.is_visible(a.panel));
        a.open_preferences(&mut ui).unwrap();
        let p = a.preferences.as_ref().unwrap();
        assert_eq!(ui.text(p.window).unwrap(), "Preferences");
        let (enable, provider, model, base, cancel) =
            (p.enable, p.provider, p.model, p.base_url, p.cancel);
        event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::Toggled {
                widget_id: enable,
                checked: true,
            },
        );
        event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::SelectionChanged {
                widget_id: provider,
                index: Some(1),
                selected: Some("vLLM".into()),
            },
        );
        assert_eq!(ui.text(base).unwrap(), VLLM_BASE_URL);
        event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::TextChanged {
                widget_id: model,
                text: "test-model".into(),
            },
        );
        event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::Clicked { widget_id: cancel },
        );
        assert!(!path.exists());
        assert!(!a.session.settings.enabled);
        assert!(!ui.is_visible(a.panel));
        a.open_preferences(&mut ui).unwrap();
        let p = a.preferences.as_ref().unwrap();
        assert_eq!(ui.text(p.base_url).unwrap(), OLLAMA_BASE_URL);
        let (enable, provider, model, base, key, ok, status) = (
            p.enable, p.provider, p.model, p.base_url, p.api_key, p.ok, p.status,
        );
        event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::Toggled {
                widget_id: enable,
                checked: true,
            },
        );
        event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::TextChanged {
                widget_id: model,
                text: "".into(),
            },
        );
        assert!(!event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::Clicked { widget_id: ok }
        ));
        assert!(ui.text(status).unwrap().contains("model name"));
        event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::TextChanged {
                widget_id: model,
                text: "test-model".into(),
            },
        );
        event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::SelectionChanged {
                widget_id: provider,
                index: Some(2),
                selected: Some("Custom".into()),
            },
        );
        #[cfg(not(feature = "tls"))]
        {
            event(
                &mut ui,
                &mut a,
                &shell,
                UiEvent::TextChanged {
                    widget_id: base,
                    text: "https://localhost/v1".into(),
                },
            );
            assert!(!event(
                &mut ui,
                &mut a,
                &shell,
                UiEvent::Clicked { widget_id: ok }
            ));
            assert!(ui.text(status).unwrap().contains("http://"));
            assert!(!path.exists());
        }
        #[cfg(feature = "tls")]
        {
            event(
                &mut ui,
                &mut a,
                &shell,
                UiEvent::TextChanged {
                    widget_id: base,
                    text: "ftp://localhost/v1".into(),
                },
            );
            assert!(!event(
                &mut ui,
                &mut a,
                &shell,
                UiEvent::Clicked { widget_id: ok }
            ));
            assert!(ui.text(status).unwrap().contains("http:// or https://"));
            assert!(!path.exists());
        }
        event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::TextChanged {
                widget_id: base,
                text: "http://localhost:1234/v1".into(),
            },
        );
        event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::TextChanged {
                widget_id: key,
                text: "test-token".into(),
            },
        );
        assert!(event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::Clicked { widget_id: ok }
        ));
        assert!(ui.is_visible(a.panel));
        assert!(a.panel_layout().is_some());
        assert_eq!(ChatSettings::load(&path), a.session.settings);
        assert!(
            transport.requests.lock().unwrap().is_empty(),
            "saving is not sending"
        );
        let reloaded =
            AssistantUi::with_transport(&mut ui, window, path.clone(), transport.clone()).unwrap();
        assert!(ui.is_visible(reloaded.panel));
        a.open_preferences(&mut ui).unwrap();
        let p = a.preferences.as_ref().unwrap();
        let (enable, ok, key) = (p.enable, p.ok, p.api_key);
        event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::Toggled {
                widget_id: enable,
                checked: false,
            },
        );
        event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::TextChanged {
                widget_id: key,
                text: "".into(),
            },
        );
        assert!(event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::Clicked { widget_id: ok }
        ));
        assert!(!ui.is_visible(a.panel));
        assert!(a.panel_layout().is_none());
        assert!(!ChatSettings::load(&path).enabled);
        assert!(ChatSettings::load(&path).api_key.is_none());
        let prompt = a.prompt;
        event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::TextSubmitted {
                widget_id: prompt,
                text: "do not send".into(),
            },
        );
        assert!(transport.requests.lock().unwrap().is_empty());
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn panel_send_stop_and_busy_guard_use_ui_events() {
        use std::time::{Duration, Instant};
        let home = std::env::temp_dir().join(format!("ai-panel-test-{}", std::process::id()));
        let path = ChatSettings::store_path(&home);
        ChatSettings {
            enabled: true,
            ..ChatSettings::default()
        }
        .save(&path)
        .unwrap();
        let mut transport = ScriptedTransport::new(vec![Ok(ScriptedTransport::text_reply(&[
            "one", "two", "three",
        ]))]);
        transport.line_delay = Duration::from_millis(15);
        let transport = Arc::new(transport);
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("Editor")).unwrap();
        let mut a = AssistantUi::with_transport(&mut ui, window, path, transport.clone()).unwrap();
        let mut shell = EditorShell::new("Test");
        let (prompt, send, stop) = (a.prompt, a.send, a.stop);
        event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::TextChanged {
                widget_id: prompt,
                text: "hello".into(),
            },
        );
        event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::Clicked { widget_id: send },
        );
        assert!(a.session.busy());
        event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::TextSubmitted {
                widget_id: prompt,
                text: "duplicate".into(),
            },
        );
        let deadline = Instant::now() + Duration::from_secs(3);
        while !a
            .session
            .transcript_rows()
            .iter()
            .any(|row| row.contains("one"))
        {
            ui.dispatch_events(|_| {}).unwrap();
            a.pump(&mut ui, &mut shell).unwrap();
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(transport.requests.lock().unwrap().len(), 1);
        event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::Clicked { widget_id: stop },
        );
        assert!(!a.session.busy());
        assert_eq!(ui.text(a.status).unwrap(), a.session.status.text());
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn save_failure_stays_open_and_does_not_enable() {
        let home = std::env::temp_dir().join(format!("ai-preferences-fail-{}", std::process::id()));
        std::fs::write(&home, "not a directory").unwrap();
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("Editor")).unwrap();
        let mut a = AssistantUi::new(&mut ui, window, home.join("settings.json")).unwrap();
        let shell = EditorShell::new("Test");
        a.open_preferences(&mut ui).unwrap();
        let p = a.preferences.as_ref().unwrap();
        let (enable, ok, status) = (p.enable, p.ok, p.status);
        event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::Toggled {
                widget_id: enable,
                checked: true,
            },
        );
        assert!(!event(
            &mut ui,
            &mut a,
            &shell,
            UiEvent::Clicked { widget_id: ok }
        ));
        assert!(a.preferences.is_some());
        assert!(!ui.text(status).unwrap().is_empty());
        assert!(!a.session.settings.enabled);
        std::fs::remove_file(home).unwrap();
    }

    #[test]
    fn dispatch_batch_processes_all_events_after_earlier_event_returns_true() {
        use std::time::{Duration, Instant};

        let home =
            std::env::temp_dir().join(format!("ai-batch-events-test-{}", std::process::id()));
        let path = ChatSettings::store_path(&home);
        let _ = std::fs::remove_dir_all(&home);
        let transport = Arc::new(ScriptedTransport::new(vec![Ok(
            ScriptedTransport::text_reply(&["done"]),
        )]));
        let mut ui = Ui::new(MockBackend::default());
        let window = ui.create(WidgetKind::Window, Some("Editor")).unwrap();
        let mut a = AssistantUi::with_transport(&mut ui, window, path, transport.clone()).unwrap();
        let mut shell = EditorShell::new("Test");
        a.open_preferences(&mut ui).unwrap();
        let p = a.preferences.as_ref().unwrap();
        let (enable, ok) = (p.enable, p.ok);
        let prompt = a.prompt;
        let send = a.send;

        // Saving Preferences (ok) returns true early in the batch; subsequent
        // prompt editing and Send events in the same Ui dispatch must still run.
        let changed = event_batch(
            &mut ui,
            &mut a,
            &shell,
            [
                UiEvent::Toggled {
                    widget_id: enable,
                    checked: true,
                },
                UiEvent::Clicked { widget_id: ok },
                UiEvent::TextChanged {
                    widget_id: prompt,
                    text: "batch follow-up".into(),
                },
                UiEvent::Clicked { widget_id: send },
            ],
        );
        assert!(changed);
        assert!(a.preferences.is_none());
        assert!(a.session.settings.enabled);
        assert!(ui.is_visible(a.panel));
        assert!(a.session.busy());
        assert!(a
            .session
            .transcript_rows()
            .iter()
            .any(|row| row.contains("batch follow-up")));

        let deadline = Instant::now() + Duration::from_secs(3);
        while a.session.busy() {
            ui.dispatch_events(|_| {}).unwrap();
            a.pump(&mut ui, &mut shell).unwrap();
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(transport.requests.lock().unwrap().len(), 1);
        assert!(a
            .session
            .transcript_rows()
            .iter()
            .any(|row| row.contains("done")));
        std::fs::remove_dir_all(home).unwrap();
    }
}
