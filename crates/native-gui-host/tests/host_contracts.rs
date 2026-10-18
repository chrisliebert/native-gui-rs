//! Contract tests for the application host seam.

use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll};

use native_gui_core::{LoopFlow, Ui, UiEvent, WidgetId, WidgetKind};
use native_gui_host::{
    apply_host_commands, AppHost, HostCall, HostCapabilities, HostCommand, HostContext, HostError,
    HostFuture, HostMode, HostQueue, HostResponse, HostRunner, LocalHost, MockHost,
};
use native_gui_mock::MockBackend;

fn run_ready(mut future: HostFuture) -> HostResponse {
    let waker = std::task::Waker::noop();
    let mut context = Context::from_waker(waker);
    match future.as_mut().poll(&mut context) {
        Poll::Ready(response) => response,
        Poll::Pending => panic!("test host future must be ready"),
    }
}

#[test]
fn local_host_reports_operations_and_invokes() {
    let host = LocalHost::new().with_operation("demo.double", |args| {
        let value: i64 = args
            .trim()
            .parse()
            .map_err(|_| HostError::invalid("expected an integer argument"))?;
        Ok((value * 2).to_string())
    });

    let capabilities = host.capabilities();
    assert_eq!(capabilities.mode, HostMode::Standalone);
    assert!(capabilities.supports("demo.double"));
    assert!(!capabilities.supports("demo.missing"));
    assert!(!capabilities.is_fullstack());

    let response = run_ready(host.invoke(HostCall::with_args("demo.double", "21")));
    assert_eq!(response.unwrap(), "42");
}

#[test]
fn local_host_rejects_unknown_operations() {
    let host = LocalHost::new();
    let response = run_ready(host.invoke(HostCall::new("demo.missing")));
    let error = response.expect_err("unknown operation must fail");
    assert_eq!(error.code, "host.unsupported");
}

#[test]
fn mock_host_scripts_responses_and_records_calls() {
    let host = MockHost::fullstack()
        .with_label("orders-mcp")
        .script_json("orders.list", r#"[{"id":1}]"#)
        .script_error("orders.delete", "orders.forbidden", "not allowed");

    let capabilities = host.capabilities();
    assert!(capabilities.is_fullstack());
    assert_eq!(capabilities.label.as_deref(), Some("orders-mcp"));
    assert!(capabilities.supports("orders.list"));
    assert!(capabilities.supports("orders.delete"));

    let listed = run_ready(host.invoke(HostCall::new("orders.list")));
    assert_eq!(listed.unwrap(), r#"[{"id":1}]"#);

    let denied = run_ready(host.invoke(HostCall::with_args("orders.delete", "1")));
    let error = denied.expect_err("scripted error must be returned");
    assert_eq!(error.code, "orders.forbidden");

    let calls = host.calls();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[0], HostCall::new("orders.list"));
    assert_eq!(calls[1], HostCall::with_args("orders.delete", "1"));
}

#[test]
fn context_maps_host_responses_to_ui_commands() {
    let mut ui = Ui::new(MockBackend::default());
    let label = ui
        .create(WidgetKind::Label, Some("0"))
        .expect("create label");

    let host = Rc::new(MockHost::standalone().script_json("demo.double", "42"));
    let queue = HostQueue::new();
    let context = HostContext::inline(host, queue.clone());

    context.invoke(HostCall::new("demo.double"), move |response| {
        vec![HostCommand::SetText {
            widget: label,
            text: response.unwrap_or_else(|error| format!("error: {error}")),
        }]
    });

    assert_eq!(queue.len(), 1);
    let applied = apply_host_commands(&mut ui, queue.drain()).expect("apply command");
    assert_eq!(applied, 1);
    assert_eq!(
        ui.widget(label).and_then(|spec| spec.text.as_deref()),
        Some("42")
    );
}

#[test]
fn capabilities_gate_remote_only_operations() {
    let standalone = HostCapabilities::standalone();
    assert!(!standalone.is_fullstack());
    assert!(!standalone.supports("orders.approve"));

    let fullstack =
        HostCapabilities::with_operations(HostMode::FullStack, ["orders.list", "orders.approve"])
            .with_label("orders-mcp");
    assert!(fullstack.is_fullstack());
    assert!(fullstack.supports("orders.approve"));
    assert!(!fullstack.supports("orders.delete"));
}

#[test]
fn queue_applies_commands_in_order() {
    let mut ui = Ui::new(MockBackend::default());
    let label = ui
        .create(WidgetKind::Label, Some("before"))
        .expect("create label");

    let queue = HostQueue::new();
    queue.push(HostCommand::SetText {
        widget: label,
        text: "first".to_owned(),
    });
    queue.push(HostCommand::SetText {
        widget: label,
        text: "second".to_owned(),
    });

    let applied = apply_host_commands(&mut ui, queue.drain()).expect("apply");
    assert_eq!(applied, 2);
    assert!(queue.is_empty());
    assert_eq!(
        ui.widget(label).and_then(|spec| spec.text.as_deref()),
        Some("second")
    );
}

#[test]
fn inline_spawn_rejects_pending_futures() {
    let pending: Pin<Box<dyn Future<Output = ()> + 'static>> = Box::pin(std::future::pending());
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        native_gui_host::inline_spawn(pending)
    }));
    assert!(result.is_err(), "pending future must not hang silently");
}

#[test]
fn runner_dispatches_events_then_applies_host_commands() {
    let mut ui = Ui::new(MockBackend::default());
    let label = ui
        .create(WidgetKind::Label, Some("0"))
        .expect("create label");
    let button = ui
        .create(WidgetKind::Button, Some("Double"))
        .expect("create button");

    ui.backend_mut()
        .push_event(UiEvent::Clicked { widget_id: button });

    let host = Rc::new(MockHost::standalone().script_json("demo.double", "42"));
    let mut runner = HostRunner::new(ui, host, move |_ui, event, context| {
        if matches!(event, UiEvent::Clicked { widget_id } if widget_id == button) {
            context.invoke(HostCall::new("demo.double"), move |response| {
                vec![HostCommand::SetText {
                    widget: label,
                    text: response.unwrap_or_else(|error| format!("error: {error}")),
                }]
            });
        }
        LoopFlow::Continue
    });

    let outcome = runner.tick().expect("tick");
    assert_eq!(outcome.dispatched, 1);
    assert_eq!(outcome.applied, 1);
    assert!(!outcome.exited);
    assert_eq!(
        runner
            .ui()
            .widget(label)
            .and_then(|spec| spec.text.as_deref()),
        Some("42")
    );
}

#[test]
fn runner_stops_on_loop_exit() {
    let mut ui = Ui::new(MockBackend::default());
    ui.backend_mut().push_event(UiEvent::Clicked {
        widget_id: WidgetId(1),
    });
    let host = Rc::new(MockHost::standalone());
    let mut runner = HostRunner::new(ui, host, |_ui, _event, _context| LoopFlow::Exit);

    let outcome = runner.tick().expect("tick");
    assert!(outcome.exited);
    assert!(runner.exited());
}

#[test]
fn scalar_call_round_trips() {
    let call = HostCall::with_value("demo.double", 21);
    assert_eq!(call.args, r#"{"value":21}"#);
    assert_eq!(call.value(), Some(21));
    assert_eq!(HostCall::value_from_args(r#"{ "value" : 7 }"#), Some(7));
    assert_eq!(HostCall::value_from_args(r#"{"other":7}"#), None);
}
