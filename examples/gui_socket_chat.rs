//! Native socket-chat demo: an event-driven TCP client against an in-process
//! echo server (ASYNC-006).
//!
//! The session worker owns the socket and never touches `Ui`: incoming lines
//! and the UI outbox are drained on one loop and published to the transcript
//! through `UiProxy`. The transcript survives reconnects, so Disconnect and
//! Reconnect both keep the history. Enter (or Send) sends the message field.
//!
//! The shared model lives in `examples/common/socket_chat_core.rs`; the
//! headless counterpart is `examples/mock_socket_chat.rs`.

#[path = "common/socket_chat_core.rs"]
mod socket_chat_core;

use native_gui_rs::app::{self, App, AppFlow};
use native_gui_rs::{Backend, GuiError, GuiResult, TaskEvent, Ui, UiEvent, WidgetId, WidgetKind};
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

        let server_label = ui.create(WidgetKind::Label, Some("Echo server: starting…"))?;
        ui.attach(window, server_label)?;
        ui.set_position(server_label, 16, 12)?;
        ui.set_size(server_label, 688, 22)?;

        let status = ui.create(WidgetKind::Label, Some("Connecting…"))?;
        ui.attach(window, status)?;
        ui.set_position(status, 16, 40)?;
        ui.set_size(status, 688, 22)?;

        let transcript = ui.create(WidgetKind::DataList, None)?;
        ui.attach(window, transcript)?;
        ui.set_position(transcript, 16, 70)?;
        ui.set_size(transcript, 688, 400)?;

        let input = ui.create(WidgetKind::TextInput, Some(""))?;
        ui.attach(window, input)?;
        ui.set_position(input, 16, 486)?;
        ui.set_size(input, 520, 28)?;

        let send = ui.create(WidgetKind::Button, Some("Send"))?;
        ui.attach(window, send)?;
        ui.set_position(send, 546, 486)?;
        ui.set_size(send, 74, 28)?;

        let disconnect = ui.create(WidgetKind::Button, Some("Disconnect"))?;
        ui.attach(window, disconnect)?;
        ui.set_position(disconnect, 16, 526)?;
        ui.set_size(disconnect, 110, 28)?;

        let reconnect = ui.create(WidgetKind::Button, Some("Reconnect"))?;
        ui.attach(window, reconnect)?;
        ui.set_position(reconnect, 136, 526)?;
        ui.set_size(reconnect, 110, 28)?;

        let hint = ui.create(
            WidgetKind::Label,
            Some(
                "Every line is echoed back by an in-process std::net echo server; the transcript survives reconnects. Enter sends.",
            ),
        )?;
        ui.attach(window, hint)?;
        ui.set_position(hint, 16, 562)?;
        ui.set_size(hint, 688, 22)?;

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
            | UiEvent::Task(TaskEvent::Failed { task, .. }) => {
                if self.session.as_ref().map(|session| session.token.id()) == Some(task) {
                    if let Some(mut session) = self.session.take() {
                        let _ = session.join();
                    }
                    ui.set_enabled(ids.disconnect, false)?;
                    ui.set_enabled(ids.reconnect, true)?;
                }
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

fn main() -> GuiResult<()> {
    if !app::has_native_backend() {
        eprintln!("Requires --features gtk-backend or windows-backend");
        return Ok(());
    }
    app::run("Socket chat", SocketChatApp::new())
}
