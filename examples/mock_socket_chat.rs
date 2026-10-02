//! Headless walkthrough for the socket-chat example pair (ASYNC-006).
//!
//! Drives the real session worker (link → transcript → `UiProxy`) against
//! the deterministic [`ScriptedLink`] and the real TCP transport talking to
//! the in-process echo server: greeting, send/receive, reconnect with a
//! shared transcript, peer close, transport failure, and post-session sends.

#[path = "common/socket_chat_core.rs"]
mod socket_chat_core;

use native_gui_rs::backend::mock::MockBackend;
use native_gui_rs::{TaskEvent, Ui, UiEvent, UiProxy, WidgetKind};
use socket_chat_core::{
    cancelled_line, closed_line, connected_line, failed_line, scripted_link, shared_transcript,
    spawn_chat, ChatConfig, ChatHandle, ChatOutcome, ChatTargets, EchoServer, SharedTranscript,
    TcpLink, ECHO_GREETING,
};
use std::time::{Duration, Instant};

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

/// A minimal Mock UI plus the shared transcript used by the scenarios.
struct Fixture {
    ui: Ui<MockBackend>,
    proxy: UiProxy,
    targets: ChatTargets,
    transcript: SharedTranscript,
}

impl Fixture {
    fn new() -> Self {
        let mut ui = Ui::new(MockBackend::default());
        let list = ui
            .create(WidgetKind::DataList, None)
            .expect("transcript list should be created");
        let status = ui
            .create(WidgetKind::Label, Some("idle"))
            .expect("status label should be created");
        let proxy = ui.task_proxy();
        Fixture {
            ui,
            proxy,
            targets: ChatTargets { list, status },
            transcript: shared_transcript(),
        }
    }

    fn config(&self) -> ChatConfig {
        ChatConfig {
            targets: self.targets,
        }
    }

    fn status_text(&self) -> String {
        self.ui
            .widget(self.targets.status)
            .and_then(|spec| spec.text.clone())
            .unwrap_or_default()
    }

    fn rows(&self) -> Vec<String> {
        self.ui
            .widget(self.targets.list)
            .map(|spec| spec.data_list_items.clone())
            .unwrap_or_default()
    }

    fn drain(&mut self) {
        self.ui.drain_task_commands();
    }

    /// Waits (bounded) until the status label contains `needle`.
    fn wait_for_status_contains(&mut self, needle: &str, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            self.drain();
            if self.status_text().contains(needle) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    }

    /// Waits (bounded) until a transcript row contains `needle`.
    fn wait_for_row(&mut self, needle: &str, timeout: Duration) -> bool {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            self.drain();
            if self.rows().iter().any(|row| row.contains(needle)) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        false
    }

    /// Waits for the session's terminal lifecycle event (bounded).
    fn collect_until_finished(&mut self, timeout: Duration) -> Vec<UiEvent> {
        let deadline = Instant::now() + timeout;
        let mut events = Vec::new();
        while Instant::now() < deadline {
            match self.ui.wait_event() {
                Ok(event) => {
                    let finished = matches!(
                        event,
                        UiEvent::Task(TaskEvent::Finished { .. })
                            | UiEvent::Task(TaskEvent::Failed { .. })
                    );
                    events.push(event);
                    if finished {
                        break;
                    }
                }
                Err(_) => break,
            }
        }
        events
    }

    /// Spawns a session over `link` against this fixture's transcript.
    fn spawn(&self, link: Box<dyn socket_chat_core::ChatLink>) -> ChatHandle {
        spawn_chat(
            link,
            self.config(),
            self.transcript.clone(),
            self.proxy.clone(),
        )
    }
}

const WAIT: Duration = Duration::from_secs(5);

fn main() {
    let mut harness = Harness {
        scenarios: 0,
        failures: 0,
    };

    // 1. Happy session: greeting, send, echo, peer close.
    let mut fixture = Fixture::new();
    let (link_handle, link) = scripted_link();
    let mut session = fixture.spawn(Box::new(link));
    harness.check(
        fixture.wait_for_status_contains(&connected_line("scripted link"), WAIT),
        "the session reports the connected status",
    );
    link_handle.deliver(ECHO_GREETING);
    harness.check(
        fixture.wait_for_row("[01] peer: welcome to the local echo server", WAIT),
        "an inbound greeting lands in the transcript",
    );
    harness.check(
        session.send("hello").is_ok(),
        "the UI can queue an outgoing line",
    );
    harness.check(
        fixture.wait_for_row("[02] you: hello", WAIT)
            && link_handle.sent_lines() == vec!["hello".to_owned()],
        "the outgoing line reaches the link and the transcript",
    );
    link_handle.deliver("hello");
    harness.check(
        fixture.wait_for_row("[03] peer: hello", WAIT),
        "the echoed line lands as a peer row",
    );
    link_handle.close();
    let events = fixture.collect_until_finished(WAIT);
    let outcome = session.join().expect("worker should join");
    fixture.drain();
    harness.check(
        outcome == ChatOutcome::Closed { messages: 3 },
        "a peer close ends the session with the message count",
    );
    harness.check(
        matches!(
            events.last(),
            Some(UiEvent::Task(TaskEvent::Finished { .. }))
        ),
        "the closed session reports exactly one Finished token",
    );
    harness.check(
        fixture.status_text() == closed_line(3),
        "the final status names the peer close and the message count",
    );
    harness.check(
        fixture.rows()
            == vec![
                "[01] peer: welcome to the local echo server — every line is echoed back"
                    .to_owned(),
                "[02] you: hello".to_owned(),
                "[03] peer: hello".to_owned(),
            ],
        "the transcript renders numbered, directed rows",
    );
    harness.check(
        session.send("late").is_err(),
        "sends fail once the session has ended",
    );

    // 2. Reconnect shares the transcript and continues the numbering.
    let (link_handle, link) = scripted_link();
    let mut session = fixture.spawn(Box::new(link));
    harness.check(
        fixture.wait_for_status_contains("Connected", WAIT),
        "a reconnect brings the status back to connected",
    );
    link_handle.deliver("still here");
    harness.check(
        fixture.wait_for_row("[04] peer: still here", WAIT),
        "the reconnected session continues the transcript",
    );
    session.send("again").expect("send");
    harness.check(
        fixture.wait_for_row("[05] you: again", WAIT),
        "sends continue after a reconnect",
    );
    session.cancel();
    let outcome = session.join().expect("worker should join");
    fixture.drain();
    harness.check(
        outcome == ChatOutcome::Cancelled { messages: 5 },
        "a local Disconnect cancels the session with the message count",
    );
    harness.check(
        fixture.status_text() == cancelled_line(5),
        "the cancelled status reports the local disconnect",
    );
    harness.check(
        fixture.rows().len() == 5,
        "the transcript survives the disconnect",
    );

    // 3. A pre-cancelled session never reads or writes.
    let mut fixture = Fixture::new();
    let (_link_handle, link) = scripted_link();
    let mut session = fixture.spawn(Box::new(link));
    session.cancel();
    let outcome = session.join().expect("worker should join");
    fixture.drain();
    harness.check(
        outcome == ChatOutcome::Cancelled { messages: 0 },
        "a cancelled-before-start session ends with zero messages",
    );
    harness.check(
        fixture
            .transcript
            .lock()
            .map(|t| t.is_empty())
            .unwrap_or(false),
        "a cancelled session leaves the transcript untouched",
    );

    // 4. Transport failure ends the session with the error.
    let mut fixture = Fixture::new();
    let (link_handle, link) = scripted_link();
    let mut session = fixture.spawn(Box::new(link));
    assert!(fixture.wait_for_status_contains("Connected", WAIT));
    link_handle.deliver("hello");
    assert!(fixture.wait_for_row("[01] peer: hello", WAIT));
    link_handle.fail("connection reset");
    let events = fixture.collect_until_finished(WAIT);
    let outcome = session.join().expect("worker should join");
    fixture.drain();
    harness.check(
        outcome
            == ChatOutcome::Failed {
                message: "connection reset".to_owned(),
                messages: 1,
            },
        "a transport failure reports its detail and the message count",
    );
    harness.check(
        matches!(
            events.last(),
            Some(UiEvent::Task(TaskEvent::Failed { message, .. })) if message == "connection reset"
        ),
        "the failure crosses the proxy as a Failed token",
    );
    harness.check(
        fixture.status_text() == failed_line("connection reset", 1),
        "the failure status names the cause",
    );

    // 5. Real TCP transport against the in-process echo server.
    let mut fixture = Fixture::new();
    let server = EchoServer::start().expect("echo server binds");
    let link = TcpLink::connect(&server.addr()).expect("connect to the echo server");
    let mut session = fixture.spawn(Box::new(link));
    harness.check(
        fixture.wait_for_row("[01] peer: welcome to the local echo server", WAIT),
        "the echo server greets the client over real TCP",
    );
    harness.check(
        fixture.wait_for_status_contains(&format!("Connected — {}", server.addr()), WAIT),
        "the status names the real peer address",
    );
    session.send("ping").expect("send");
    harness.check(
        fixture.wait_for_row("[03] peer: ping", WAIT),
        "the echo server echoes the sent line back",
    );
    harness.check(
        fixture.rows()
            == vec![
                format!("[01] peer: {ECHO_GREETING}"),
                "[02] you: ping".to_owned(),
                "[03] peer: ping".to_owned(),
            ],
        "the real session transcript matches the scripted shape",
    );
    session.cancel();
    let outcome = session.join().expect("worker should join");
    harness.check(
        outcome == ChatOutcome::Cancelled { messages: 3 },
        "the real session ends on a local Disconnect",
    );
    server.shutdown();

    println!();
    if harness.failures == 0 {
        println!("mock_socket_chat PASS — {} scenarios", harness.scenarios);
    } else {
        println!(
            "mock_socket_chat FAIL — {} of {} scenarios failed",
            harness.failures, harness.scenarios
        );
        std::process::exit(1);
    }
}
