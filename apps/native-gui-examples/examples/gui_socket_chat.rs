//! Native socket-chat demo: an event-driven TCP client against an in-process
//! echo server (ASYNC-006).
//!
//! `NATIVE_GUI_SHOWCASE_LIST=1` prints the documented actions;
//! `NATIVE_GUI_SHOWCASE_STEP=<id>` starts in that action's result state (B-1676).
//!
//! The session worker owns the socket and never touches `Ui`: incoming lines
//! and the UI outbox are drained on one loop and published to the transcript
//! through `UiProxy`. The transcript survives reconnects, so Disconnect and
//! Reconnect both keep the history. Enter (or Send) sends the message field.
//!
//! The shared model lives in `examples/common/socket_chat_core.rs`; the
//! headless counterpart is `examples/mock_socket_chat.rs`.

#![cfg_attr(
    not(any(
        all(target_os = "linux", feature = "gtk-backend"),
        all(target_os = "windows", feature = "windows-backend"),
        all(target_os = "macos", feature = "cocoa-backend"),
        all(target_arch = "wasm32", feature = "web-backend"),
        all(not(target_arch = "wasm32"), feature = "tui-backend"),
    )),
    allow(dead_code)
)]

#[path = "common/socket_chat_core.rs"]
mod socket_chat_core;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/platform_backend.rs"]
mod platform_backend;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/showcase.rs"]
#[allow(dead_code)]
mod showcase;

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
#[path = "common/showcase_forms.rs"]
mod showcase_forms;

use native_gui::app::{App, AppFlow};
use native_gui::{
    Backend, ContainerDirection, GuiError, GuiResult, IconRole, LabelWrap, TaskEvent, Ui, UiEvent,
    WidgetId, WidgetKind,
};
use socket_chat_core::{
    shared_transcript, spawn_chat, ChatConfig, ChatHandle, ChatTargets, EchoServer,
    SharedTranscript, TcpLink,
};

#[derive(Clone, Copy)]
struct Ids {
    status: WidgetId,
    transcript: WidgetId,
    input: WidgetId,
    send: WidgetId,
    disconnect: WidgetId,
    reconnect: WidgetId,
}

struct SocketChatApp {
    server: Option<EchoServer>,
    transcript: SharedTranscript,
    session: Option<ChatHandle>,
    ids: Option<Ids>,
}

impl SocketChatApp {
    fn new() -> Self {
        Self {
            server: None,
            transcript: shared_transcript(),
            session: None,
            ids: None,
        }
    }

    /// Opens one fresh connection and starts its session worker.
    fn connect<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };
        let Some(server) = &self.server else {
            return Ok(());
        };
        if let Some(session) = self.session.take() {
            session.stop();
        }
        let link = TcpLink::connect(&server.addr())
            .map_err(|error| GuiError::Backend(format!("connect to {}: {error}", server.addr())))?;
        let proxy = ui.task_proxy();
        let handle = spawn_chat(
            Box::new(link),
            ChatConfig {
                targets: ChatTargets {
                    list: ids.transcript,
                    status: ids.status,
                },
            },
            self.transcript.clone(),
            proxy,
        );
        self.session = Some(handle);
        ui.set_enabled(ids.disconnect, true)?;
        ui.set_enabled(ids.reconnect, false)?;
        Ok(())
    }

    /// Queues the current message field for sending.
    fn send_current<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };
        let text = ui
            .widget(ids.input)
            .and_then(|spec| spec.text.clone())
            .unwrap_or_default();
        let text = text.trim().to_owned();
        if text.is_empty() {
            return Ok(());
        }
        match self.session.as_ref().map(|session| session.send(&text)) {
            Some(Ok(())) => {
                ui.set_text(ids.input, "")?;
            }
            _ => {
                ui.set_text(ids.status, "Not connected — press Reconnect.")?;
            }
        }
        Ok(())
    }
}

impl<B: Backend> App<B> for SocketChatApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Socket chat"))?;
        ui.set_size(window, 720, 600)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.attach(window, root)?;
        ui.set_flex_grow(root, 1.0)?;
        ui.set_container_padding(root, 12)?;
        ui.set_container_gap(root, 8)?;

        let server_label = ui.create(WidgetKind::Label, Some("Echo server: starting…"))?;
        ui.attach(root, server_label)?;

        let status = ui.create(WidgetKind::Label, Some("Connecting…"))?;
        ui.attach(root, status)?;

        let transcript = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(transcript, "Chat transcript")?;
        ui.attach(root, transcript)?;
        ui.set_min_size(transcript, 480, 320)?;
        ui.set_flex_grow(transcript, 1.0)?;

        let input_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(input_row, ContainerDirection::Horizontal)?;
        ui.attach(root, input_row)?;

        let input = ui.create(WidgetKind::TextInput, Some(""))?;
        ui.attach(input_row, input)?;
        ui.set_min_size(input, 320, 28)?;
        ui.set_flex_grow(input, 1.0)?;

        let send = ui.create(WidgetKind::Button, Some("Send"))?;
        ui.attach(input_row, send)?;
        ui.set_size(send, 74, 28)?;
        ui.set_icon(send, Some(IconRole::Play))?;

        let action_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(action_row, ContainerDirection::Horizontal)?;
        ui.attach(root, action_row)?;

        let disconnect = ui.create(WidgetKind::Button, Some("Disconnect"))?;
        ui.attach(action_row, disconnect)?;
        ui.set_size(disconnect, 110, 28)?;
        ui.set_icon(disconnect, Some(IconRole::Stop))?;

        let reconnect = ui.create(WidgetKind::Button, Some("Reconnect"))?;
        ui.attach(action_row, reconnect)?;
        ui.set_size(reconnect, 110, 28)?;
        ui.set_icon(reconnect, Some(IconRole::Refresh))?;

        let hint = ui.create(
            WidgetKind::Label,
            Some(
                "Every line is echoed back by an in-process std::net echo server; the transcript survives reconnects. Enter sends.",
            ),
        )?;
        ui.attach(root, hint)?;
        ui.set_label_wrap(hint, LabelWrap::Word)?;

        let server = EchoServer::start()
            .map_err(|error| GuiError::Backend(format!("echo server: {error}")))?;
        ui.set_text(
            server_label,
            &format!("Echo server: {} (in-process, std-only)", server.addr()),
        )?;
        self.server = Some(server);

        self.ids = Some(Ids {
            status,
            transcript,
            input,
            send,
            disconnect,
            reconnect,
        });
        ui.set_enabled(reconnect, false)?;
        self.connect(ui)?;

        if std::env::var_os("NATIVE_GUI_SCREENSHOT_MODE").is_some() {
            if let Some(session) = &self.session {
                let _ = session.send("Hello from developer console!");
                let _ = session.send("Checking duplex packet echo latency");
                let _ = session.send("Roundtrip confirmed — socket stream healthy");
            }
            let _ = ui.set_text(input, "Ready for next message…");
        }

        ui.set_layout_root(window)?;
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        let Some(ids) = self.ids else {
            return Ok(AppFlow::Continue);
        };
        match event {
            UiEvent::Clicked { widget_id } if widget_id == ids.send => {
                self.send_current(ui)?;
            }
            UiEvent::KeyDown { widget_id, key, .. }
                if widget_id == ids.input && (key == "Enter" || key == "Return") =>
            {
                self.send_current(ui)?;
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.disconnect => {
                if let Some(session) = &self.session {
                    session.cancel();
                    ui.set_text(ids.status, "Disconnecting…")?;
                    ui.set_enabled(ids.disconnect, false)?;
                }
            }
            UiEvent::Clicked { widget_id } if widget_id == ids.reconnect => {
                self.connect(ui)?;
            }
            UiEvent::Task(TaskEvent::Finished { task })
            | UiEvent::Task(TaskEvent::Failed { task, .. })
                if self.session.as_ref().map(|session| session.token.id()) == Some(task) =>
            {
                if let Some(mut session) = self.session.take() {
                    let _ = session.join();
                }
                ui.set_enabled(ids.disconnect, false)?;
                ui.set_enabled(ids.reconnect, true)?;
            }
            _ => {}
        }
        Ok(AppFlow::Continue)
    }

    fn finish(&mut self) {
        if let Some(session) = self.session.take() {
            session.stop();
        }
        if let Some(server) = self.server.take() {
            server.shutdown();
        }
    }
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
))]
fn main() -> GuiResult<()> {
    let tour = showcase_forms::socket_chat_tour();
    if matches!(showcase::mode_from_env(), showcase::Mode::List) {
        showcase::print_step_ids(&tour);
        return Ok(());
    }
    if matches!(showcase::mode_from_env(), showcase::Mode::Step(_)) {
        return platform_backend::run_app(
            "NativeGuiRsSocketChat",
            "Socket chat",
            showcase::Showcased::from_env(showcase_forms::ShowcaseSocketChatApp::new(), tour),
        );
    }
    platform_backend::run_app("NativeGuiRsSocketChat", "Socket chat", SocketChatApp::new())
}

#[cfg(not(any(
    all(target_os = "linux", feature = "gtk-backend"),
    all(target_os = "windows", feature = "windows-backend"),
    all(target_os = "macos", feature = "cocoa-backend"),
    all(target_arch = "wasm32", feature = "web-backend"),
    all(not(target_arch = "wasm32"), feature = "tui-backend"),
)))]
fn main() -> GuiResult<()> {
    eprintln!("Requires --features gtk-backend, windows-backend, cocoa-backend or tui-backend");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;

    #[test]
    fn socket_chat_builds_and_screenshot_mode_seeds_messages() {
        std::env::set_var("NATIVE_GUI_SCREENSHOT_MODE", "1");
        let mut ui = Ui::new(MockBackend::default());
        let mut app = SocketChatApp::new();
        let window = app.build(&mut ui).expect("build succeeds");
        assert!(ui.widget(window).is_some());
        let ids = app.ids.expect("ids populated");
        assert_eq!(
            ui.widget(ids.input).and_then(|w| w.text.clone()),
            Some("Ready for next message…".to_string())
        );

        // Wait briefly for echo worker thread to process queued messages.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while std::time::Instant::now() < deadline {
            let mut events = Vec::new();
            ui.dispatch_events(|e| events.push(e)).unwrap();
            for e in events {
                app.update(&mut ui, e).unwrap();
            }
            if app.transcript.lock().unwrap().messages() >= 6 {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }

        assert!(
            app.transcript.lock().unwrap().messages() >= 6,
            "transcript received echo messages"
        );
        App::<MockBackend>::finish(&mut app);
        std::env::remove_var("NATIVE_GUI_SCREENSHOT_MODE");
    }
}
