//! Headless verification tests for the HTTP/API inspector (B-709).

#[path = "common/http_inspector.rs"]
mod http_inspector;

use http_inspector::*;
use native_gui::backend::mock::MockBackend;
use native_gui::{GuiResult, Ui, UiEvent};

fn test_http_method_basics() {
    assert_eq!(HttpMethod::Get.as_str(), "GET");
    assert_eq!(HttpMethod::Post.as_str(), "POST");
    assert_eq!(HttpMethod::from_index(0), HttpMethod::Get);
    assert_eq!(HttpMethod::Get.index(), 0);
    assert_eq!(HttpMethod::from_str("DELETE"), Some(HttpMethod::Delete));
}

fn test_headers_and_formatting() {
    let h1 = HeaderPair::new("Content-Type", "application/json");
    let h2 = HeaderPair::new("Authorization", "Bearer token123");

    assert_eq!(h1.format_line(), "Content-Type: application/json");
    assert_eq!(h2.format_line(), "Authorization: Bearer token123");
    assert!(h1.enabled);
}

fn test_json_pretty_formatting() {
    let raw = r#"{"name":"Alice","age":30,"active":true}"#;
    let val: serde_json::Value = serde_json::from_str(raw).expect("parse JSON");
    let formatted = serde_json::to_string_pretty(&val).expect("pretty print");
    assert!(formatted.contains('\n'));
    assert!(formatted.contains("\"name\": \"Alice\""));
}

fn test_request_collection_roundtrip() {
    let mut collection = RequestCollection::new("API Tests", "Unit test collection");
    let req = HttpRequest::new(HttpMethod::Get, "http://localhost:8080/api/users")
        .with_name("List Users")
        .with_header("Accept", "application/json");
    let req_id = collection.add_request(req);

    assert_eq!(collection.requests.len(), 1);
    assert_eq!(collection.requests[0].id, req_id);
    assert_eq!(collection.requests[0].name, "List Users");

    let json = collection.export_json().expect("serialize collection");
    let deserialized = RequestCollection::import_json(&json).expect("deserialize collection");
    assert_eq!(deserialized.name, "API Tests");
    assert_eq!(deserialized.requests.len(), 1);
    assert_eq!(deserialized.requests[0].name, "List Users");
}

fn test_inspector_ui_creation_and_events() -> GuiResult<()> {
    let mut ui = Ui::new(MockBackend::default());
    let mut app = InspectorApp::new().without_persistence();

    let window = app.build(&mut ui)?;
    assert!(ui.widget_count() >= 15);

    // Initial state check
    let ids = *app.ids.as_ref().expect("widget IDs stored");
    assert_eq!(ids.window, window);

    // Simulate clicking add header
    app.handle_event(
        &mut ui,
        &UiEvent::Clicked {
            widget_id: ids.add_header_btn,
        },
    )?;

    // Simulate selecting a collection item
    app.handle_event(
        &mut ui,
        &UiEvent::SelectionChanged {
            widget_id: ids.collection_list,
            selected: None,
            index: Some(0),
        },
    )?;

    // Export collections
    let exported = app.export_collections(&mut ui)?;
    assert!(exported.contains("Default Collection"));

    app.shutdown();
    Ok(())
}

fn test_tls_optional_feature_handling() {
    let req = HttpRequest::new(HttpMethod::Get, "https://api.github.com/zen");
    let cancel = CancelToken::new();
    let res = HttpTransport::execute_request(&req, &cancel);
    #[cfg(not(feature = "tls"))]
    {
        match res {
            Err(TransportError::Protocol(msg)) => {
                assert!(msg.contains("HTTPS/TLS is not enabled in this build"));
            }
            other => panic!("expected Protocol error without tls feature, got {other:?}"),
        }
    }
    #[cfg(feature = "tls")]
    {
        let _ = res;
    }
}

fn main() -> GuiResult<()> {
    test_http_method_basics();
    test_headers_and_formatting();
    test_json_pretty_formatting();
    test_request_collection_roundtrip();
    test_inspector_ui_creation_and_events()?;
    test_tls_optional_feature_handling();
    println!("mock_http_inspector PASS — 6/6 test scenarios verified");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_all_http_inspector_checks() {
        main().unwrap();
    }
}
