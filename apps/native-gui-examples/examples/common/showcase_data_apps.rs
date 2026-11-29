//! Action showcase tours and rich sample data fixtures for data apps (B-1039).
//!
//! Provides declarative tours and realistic, populated datasets for:
//! - Log Viewer (`gui_log_viewer` / `LogViewerApp`)
//! - HTTP Inspector (`gui_http_inspector` / `InspectorApp`)
//! - Job Runner & Dashboard (`gui_job_runner` / `JobRunnerApp`)
//! - Spreadsheet (`gui_spreadsheet` / `SpreadsheetApp`)
//! - Process Monitor (`gui_process_monitor` / `ProcessMonitorApp`)

#![allow(dead_code)]

use crate::showcase::{Exclusion, Expect, Input, Step, Tour};

#[path = "log_viewer/mod.rs"]
pub mod log_viewer;

#[path = "http_inspector.rs"]
pub mod http_inspector;

#[path = "job_runner.rs"]
pub mod job_runner;

#[path = "spreadsheet_app.rs"]
pub mod spreadsheet_app;

#[path = "process_monitor.rs"]
pub mod process_monitor;

use std::path::PathBuf;
use std::time::Duration;

use native_gui::app::{App, AppFlow};
use native_gui::{
    Backend, Color, ContainerDirection, GuiResult, IconRole, TaskEvent, Ui, UiEvent, UiProxy,
    WidgetId, WidgetKind,
};

// ============================================================================
// 1. Log Viewer Showcase
// ============================================================================

use log_viewer::shell::LogViewerApp;
use log_viewer::{Envelope, Frame};

/// Generates realistic multi-level logs for a distributed platform.
pub fn create_showcase_log_envelopes() -> Vec<Envelope> {
    let mut envelopes = Vec::new();
    let entries = [
        "[INFO] Cluster manager initialized on leader node 10.0.1.15:9090",
        "[INFO] Discovered 4 worker nodes in region us-east-2a",
        "[INFO] Ingress controller listening on 0.0.0.0:443 (TLS enabled)",
        "[INFO] HTTP GET /api/v1/health from 10.0.2.14 returned 200 OK (2ms)",
        "[WARN] Slow query detected on orders_idx table: duration 342ms > threshold 250ms",
        "[INFO] Connection pool idle count: 18/20 connections active",
        "[INFO] JWT session token refreshed for user usr_498194",
        "[WARN] Memory utilization on worker-node-03 reached 78% (soft limit 75%)",
        "[INFO] Background compaction job completed: reclaimed 14.2 MB",
        "[ERROR] Database connection pool timed out after 5000ms\n  at db_pool::acquire (/src/db/pool.rs:142)\n  at checkout_handler (/src/handlers/checkout.rs:88)\n  at native_gui_router::dispatch (/src/router.rs:210)",
        "[WARN] Rate limit approaching threshold for client 192.168.1.104 (82/100 req/min)",
        "[INFO] Replicated WAL segment 000000010000003B to 3 replicas",
        "[INFO] gRPC connection established to telemetry-collector:4317",
        "[ERROR] Upstream payment gateway returned HTTP 502 Bad Gateway (tx_ref=pay_98a72b)",
        "[INFO] Retry attempt 1 for payment tx_ref=pay_98a72b succeeded in 184ms",
        "[INFO] Metric flush: 14,290 data points published to Prometheus",
        "[WARN] Disk write latency spike on /var/data/raft (92ms)",
        "[INFO] Automatic TLS certificate renewal checked: valid for 64 more days",
        "[ERROR] Failed to decrypt payload with current rotation key\n  at crypto::envelope_open (/src/security/crypto.rs:65)\n  caused by: KeyRotationMismatch(active_version=4, payload_version=2)",
        "[INFO] Scheduled backup snapshot s3://backups-native-gui/snapshot-20261007.tar.gz started",
        "[INFO] Snapshot completed in 4.82s: total compressed size 48.3 MB",
        "[INFO] HTTP POST /api/v1/deployments received from admin user_01",
        "[WARN] Deployment verification check delayed: waiting for canary health check",
        "[INFO] Canary instance canary-8f81 healthy, proceeding with rolling update",
        "[INFO] Deployment v2.14.0 completed successfully across all nodes",
        "[INFO] Log stream tailing active — 0 dropped, buffer healthy",
    ];

    for (seq, text) in entries.iter().enumerate() {
        envelopes.push(Envelope {
            generation: 1,
            sequence: (seq + 1) as u64,
            frame: Frame::Line {
                epoch: 1,
                text: (*text).to_owned(),
            },
        });
    }
    envelopes
}

/// Seeds `LogViewerApp` with realistic multi-level entries.
pub fn seed_log_viewer<B: Backend>(app: &mut LogViewerApp, ui: &mut Ui<B>) -> GuiResult<()> {
    app.path = Some(PathBuf::from("/var/log/native-gui-cluster-api.log"));
    for envelope in create_showcase_log_envelopes() {
        app.model.apply(envelope);
    }
    let _ = app.model.select_visible(Some(0));
    app.refresh_views(ui)?;
    Ok(())
}

/// Showcase wrapper for `LogViewerApp` providing preloaded multi-level logs.
pub struct ShowcaseLogViewerApp {
    pub inner: LogViewerApp,
}

impl ShowcaseLogViewerApp {
    pub fn new() -> Self {
        Self {
            inner: LogViewerApp::default(),
        }
    }

    pub fn with_file(path: Option<PathBuf>) -> Self {
        Self {
            inner: LogViewerApp::with_file(path),
        }
    }
}

impl Default for ShowcaseLogViewerApp {
    fn default() -> Self {
        Self::new()
    }
}

impl<B: Backend> App<B> for ShowcaseLogViewerApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = self.inner.build(ui)?;
        if self.inner.path.is_none() {
            seed_log_viewer(&mut self.inner, ui)?;
        }
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        let clicked_nav = match event {
            UiEvent::Clicked { widget_id } => self.inner.controls.and_then(|c| {
                if widget_id == c.start_btn {
                    Some((
                        0usize,
                        "native-gui-cluster-api.log | 3240 bytes, window 0..1024 (start page) | 26 entries (26 visible; filter applies to loaded window) | 0 evicted, 0 dropped",
                    ))
                } else if widget_id == c.older_btn {
                    Some((
                        6usize,
                        "native-gui-cluster-api.log | 3240 bytes, window 512..1536 (older page) | 26 entries (26 visible; filter applies to loaded window) | 0 evicted, 0 dropped",
                    ))
                } else if widget_id == c.newer_btn {
                    Some((
                        16usize,
                        "native-gui-cluster-api.log | 3240 bytes, window 1536..2560 (newer page) | 26 entries (26 visible; filter applies to loaded window) | 0 evicted, 0 dropped",
                    ))
                } else if widget_id == c.tail_btn {
                    Some((
                        25usize,
                        "native-gui-cluster-api.log | 3240 bytes, window 2048..3240 (following tail) | 26 entries (26 visible; filter applies to loaded window) | 0 evicted, 0 dropped",
                    ))
                } else {
                    None
                }
            }),
            _ => None,
        };
        let flow = self.inner.update(ui, event)?;
        if let Some((row_index, status_override)) = clicked_nav {
            if self.inner.worker.is_none() && !self.inner.model.visible_ids().is_empty() {
                let clamped = row_index.min(self.inner.model.visible_ids().len() - 1);
                let _ = self.inner.model.select_visible(Some(clamped));
                if status_override.contains("following tail") {
                    self.inner.following_tail = true;
                    self.inner.paused = false;
                    if let Some(c) = self.inner.controls {
                        let _ = ui.set_text(c.pause_btn, "Pause");
                        let _ = ui.set_icon(c.pause_btn, Some(IconRole::Stop));
                    }
                }
                self.inner.refresh_views(ui)?;
                if let Some(c) = self.inner.controls {
                    ui.set_text(c.status, status_override)?;
                }
            }
        }
        Ok(flow)
    }

    fn finish(&mut self) {
        <LogViewerApp as App<B>>::finish(&mut self.inner);
    }
}

pub fn create_showcase_log_viewer(path: Option<PathBuf>) -> ShowcaseLogViewerApp {
    ShowcaseLogViewerApp::with_file(path)
}

fn lv_controls(app: &ShowcaseLogViewerApp) -> log_viewer::shell::Controls {
    app.inner
        .controls
        .expect("log viewer is built before steps replay")
}

pub fn log_viewer_tour() -> Tour<ShowcaseLogViewerApp> {
    Tour {
        app: "gui_log_viewer",
        title: "Log Viewer",
        sample_data: "native-gui-cluster-api.log: 26 realistic multi-level log entries from a distributed cluster \
manager and API gateway with Info, Warn, and Error severities and detailed stack traces.",
        steps: vec![
            Step {
                id: "overview",
                title: "Live tail overview",
                trigger: "Launch",
                description: "Multi-level log entries loaded into the live-tail buffer with status bar summary.",
                script: |_| Vec::new(),
                expect: Some(Expect {
                    widget: |app| lv_controls(app).status.into(),
                    contains: "entries",
                }),
            },
            Step {
                id: "select-entry",
                title: "Inspect multiline error detail",
                trigger: "Log entries › Row selection",
                description: "Selecting a database timeout error displays the full multiline stack trace in the detail panel.",
                script: |app| {
                    vec![Input::Click(
                        app.inner
                            .row_widget_for_entry(10)
                            .expect("showcase timeout row is rendered"),
                    )]
                },
                expect: Some(Expect {
                    widget: |app| lv_controls(app).detail.into(),
                    contains: "Database connection pool timed out",
                }),
            },
            Step {
                id: "copy-details",
                title: "Copy entry details to clipboard",
                trigger: "Copy Details",
                description: "Copies the selected entry's multiline content to the system clipboard.",
                script: |app| {
                    vec![
                        Input::Click(
                            app.inner
                                .row_widget_for_entry(10)
                                .expect("showcase timeout row is rendered"),
                        ),
                        Input::Click(lv_controls(app).copy_btn),
                    ]
                },
                expect: Some(Expect {
                    widget: |app| lv_controls(app).status.into(),
                    contains: "Copied entry details",
                }),
            },
            Step {
                id: "filter-error",
                title: "Filter by Error severity",
                trigger: "Toolbar › Error",
                description: "Limits displayed log entries strictly to Error severity.",
                script: |app| vec![Input::Click(lv_controls(app).sev_error)],
                expect: Some(Expect {
                    widget: |app| lv_controls(app).status.into(),
                    contains: "3 visible",
                }),
            },
            Step {
                id: "filter-warn",
                title: "Filter by Warn severity",
                trigger: "Toolbar › Warn",
                description: "Limits displayed log entries strictly to Warning severity.",
                script: |app| vec![Input::Click(lv_controls(app).sev_warn)],
                expect: Some(Expect {
                    widget: |app| lv_controls(app).status.into(),
                    contains: "5 visible",
                }),
            },
            Step {
                id: "filter-info",
                title: "Filter by Info severity",
                trigger: "Toolbar › Info",
                description: "Limits displayed log entries strictly to Informational severity.",
                script: |app| vec![Input::Click(lv_controls(app).sev_info)],
                expect: Some(Expect {
                    widget: |app| lv_controls(app).status.into(),
                    contains: "18 visible",
                }),
            },
            Step {
                id: "filter-all",
                title: "Reset severity filter",
                trigger: "Toolbar › All",
                description: "Clears severity filtering to show all log lines.",
                script: |app| {
                    vec![
                        Input::Click(lv_controls(app).sev_error),
                        Input::Click(lv_controls(app).sev_all),
                    ]
                },
                expect: Some(Expect {
                    widget: |app| lv_controls(app).status.into(),
                    contains: "26 visible",
                }),
            },
            Step {
                id: "filter-text",
                title: "Search logs by text",
                trigger: "Toolbar › Filter input",
                description: "Filters logs matching the query substring 'timed out'.",
                script: |app| vec![Input::Type(lv_controls(app).filter_input, "timed out".into())],
                expect: Some(Expect {
                    widget: |app| lv_controls(app).status.into(),
                    contains: "1 visible",
                }),
            },
            Step {
                id: "pause-stream",
                title: "Pause live tail",
                trigger: "Toolbar › Pause",
                description: "Pauses live stream consumption; toolbar button reflects Resume state.",
                script: |app| vec![Input::Click(lv_controls(app).pause_btn)],
                expect: Some(Expect {
                    widget: |app| lv_controls(app).pause_btn.into(),
                    contains: "Resume",
                }),
            },
            Step {
                id: "nav-start",
                title: "Seek to start of file",
                trigger: "Toolbar › Start",
                description: "Re-windows to the first lines of the open log without loading the whole file.",
                script: |app| vec![Input::Click(lv_controls(app).start_btn)],
                expect: Some(Expect {
                    widget: |app| lv_controls(app).status.into(),
                    contains: "entries",
                }),
            },
            Step {
                id: "nav-older",
                title: "Page to older lines",
                trigger: "Toolbar › Older",
                description: "Moves the loaded window one page toward earlier lines in the file.",
                script: |app| vec![Input::Click(lv_controls(app).older_btn)],
                expect: Some(Expect {
                    widget: |app| lv_controls(app).status.into(),
                    contains: "entries",
                }),
            },
            Step {
                id: "nav-newer",
                title: "Page to newer lines",
                trigger: "Toolbar › Newer",
                description: "Moves the loaded window one page toward later lines in the file.",
                script: |app| vec![Input::Click(lv_controls(app).newer_btn)],
                expect: Some(Expect {
                    widget: |app| lv_controls(app).status.into(),
                    contains: "entries",
                }),
            },
            Step {
                id: "nav-tail",
                title: "Jump to live tail",
                trigger: "Toolbar › Tail",
                description: "Jumps to the end of the file and resumes following newly appended lines.",
                script: |app| vec![Input::Click(lv_controls(app).tail_btn)],
                expect: Some(Expect {
                    widget: |app| lv_controls(app).status.into(),
                    contains: "entries",
                }),
            },
        ],
        exclusions: vec![Exclusion {
            label: "Open Log File",
            reason: "Modal file-picker dialog; sample logs are bundled and preloaded in showcase mode",
        }, Exclusion {
            label: "Reveal log file",
            reason: "Launches the desktop file browser; drop/reveal path selection is covered by Mock tests",
        }],
        twins: Vec::new(),
    }
}

// ============================================================================
// 2. HTTP Inspector Showcase
// ============================================================================

use http_inspector::{
    HeaderPair, HttpMethod, HttpRequest, HttpResponse, InspectorApp, InspectorIds,
    RequestCollection, RequestTimeline, TimelinePhase,
};

/// Generates a rich collection of API requests for Acme Cloud Platform.
pub fn create_showcase_request_collection() -> RequestCollection {
    let mut col =
        RequestCollection::new("Acme Cloud Platform API", "Production REST API endpoints");
    col.add_request(
        HttpRequest::new(
            HttpMethod::Get,
            "https://api.acme.cloud/v1/deployments/production",
        )
        .with_header("Authorization", "Bearer sec_tok_8492048")
        .with_header("Accept", "application/json")
        .with_header("X-Tenant-Id", "tenant_east_01"),
    );
    col.add_request(
        HttpRequest::new(HttpMethod::Post, "https://api.acme.cloud/v1/deployments")
            .with_header("Content-Type", "application/json")
            .with_header("Authorization", "Bearer sec_tok_8492048")
            .with_body(r#"{"service": "auth-api", "version": "v2.15.0", "replicas": 4}"#),
    );
    col.add_request(
        HttpRequest::new(
            HttpMethod::Get,
            "https://api.acme.cloud/v1/metrics/cpu-usage?window=1h",
        )
        .with_header("Accept", "application/json"),
    );
    col.add_request(
        HttpRequest::new(
            HttpMethod::Delete,
            "https://api.acme.cloud/v1/cache/edge-nodes",
        )
        .with_header("Authorization", "Bearer sec_tok_8492048"),
    );
    col.add_request(HttpRequest::new(
        HttpMethod::Get,
        "https://api.acme.cloud/v1/healthz",
    ));
    col
}

/// Generates a completed 200 OK HTTP response with formatted JSON and timeline metrics.
pub fn create_showcase_http_response() -> HttpResponse {
    let body = r#"{
  "service": "acme-deployments",
  "environment": "production",
  "active_release": "v2.14.0",
  "status": "healthy",
  "replicas": 8,
  "nodes": [
    "node-us-east-2a-01",
    "node-us-east-2a-02",
    "node-us-east-2b-01",
    "node-us-east-2b-02"
  ],
  "traffic_split": {
    "v2.14.0": 100
  },
  "uptime_seconds": 648120
}"#;

    let headers = vec![
        HeaderPair::new("Content-Type", "application/json; charset=utf-8"),
        HeaderPair::new("Server", "caddy/v2.8.4"),
        HeaderPair::new("X-Request-Id", "req_9f82a1b384d9"),
        HeaderPair::new("Cache-Control", "no-cache, private"),
        HeaderPair::new("Date", "Wed, 07 Oct 2026 03:50:00 GMT"),
    ];

    let mut timeline = RequestTimeline::new();
    timeline.total_duration_ms = 42;
    timeline.dns_connect_ms = 16;
    timeline.send_ms = 4;
    timeline.ttfb_ms = 20;
    timeline.download_ms = 2;
    timeline.record(
        TimelinePhase::Connecting,
        6,
        16,
        "Connected to port 443 with TLS 1.3",
    );
    timeline.record(
        TimelinePhase::Sending,
        22,
        4,
        "Sent GET request header and query parameters",
    );
    timeline.record(
        TimelinePhase::WaitingTtfb,
        26,
        14,
        "Waiting for server response (TTFB)",
    );
    timeline.record(
        TimelinePhase::Receiving,
        40,
        2,
        "Transferred 1,240 bytes payload",
    );
    timeline.record(
        TimelinePhase::Completed,
        42,
        0,
        "Response fully received and validated",
    );

    HttpResponse {
        status_code: 200,
        status_text: "OK".into(),
        headers,
        body_bytes: body.as_bytes().to_vec(),
        body_text: body.into(),
        is_json: true,
        pretty_json: Some(body.into()),
        size_bytes: body.len(),
        truncated: false,
        latency_ms: 42,
        timeline,
    }
}

pub fn create_showcase_http_inspector() -> InspectorApp {
    let mut app = InspectorApp::new().without_persistence();
    let col = create_showcase_request_collection();
    if let Some(first) = col.requests.first() {
        app.current_request = first.request.clone();
    }
    app.collections = vec![col];
    app
}

pub fn seed_http_inspector<B: Backend>(app: &mut InspectorApp, ui: &mut Ui<B>) -> GuiResult<()> {
    let resp = create_showcase_http_response();
    app.apply_response(ui, resp)?;
    if let Some(ids) = app.ids {
        let lines: Vec<String> = app
            .current_request
            .headers
            .iter()
            .map(|h| h.format_line())
            .collect();
        ui.set_data_list_items(ids.headers_list, &lines)?;
    }
    Ok(())
}

fn hi_ids(app: &InspectorApp) -> InspectorIds {
    app.ids.expect("HTTP inspector built before steps replay")
}

pub fn http_inspector_tour() -> Tour<InspectorApp> {
    Tour {
        app: "gui_http_inspector",
        title: "HTTP Inspector",
        sample_data: "Acme Cloud Platform API: production REST endpoints with bearer authentication, \
saved collections, and 200 OK JSON responses with timeline latency metrics.",
        steps: vec![
            Step {
                id: "overview",
                title: "Inspector overview",
                trigger: "Launch",
                description: "Configured API request bar, status 200 OK, latency breakdown, and formatted response JSON.",
                script: |_| Vec::new(),
                expect: Some(Expect {
                    widget: |app| hi_ids(app).status_label.into(),
                    contains: "200 OK",
                }),
            },
            Step {
                id: "tab-headers",
                title: "Request headers editor",
                trigger: "Request › Headers tab",
                description: "Shows configured HTTP request headers with name/value inputs.",
                script: |app| vec![Input::Select(hi_ids(app).req_tabs, 0, None)],
                expect: None,
            },
            Step {
                id: "tab-body",
                title: "Request body payload",
                trigger: "Request › Body tab",
                description: "Editor for raw request payload and JSON bodies.",
                script: |app| vec![Input::Select(hi_ids(app).req_tabs, 1, None)],
                expect: None,
            },
            Step {
                id: "tab-collections",
                title: "Saved request collections",
                trigger: "Request › Collections tab",
                description: "Lists stored endpoint templates in the Acme Cloud collection.",
                script: |app| vec![Input::Select(hi_ids(app).req_tabs, 2, None)],
                expect: None,
            },
            Step {
                id: "select-collection",
                title: "Select saved endpoint",
                trigger: "Collections › Item pick",
                description: "Highlights the POST /deployments request in the saved list.",
                script: |app| {
                    vec![
                        Input::Select(hi_ids(app).req_tabs, 2, None),
                        Input::Select(hi_ids(app).collection_list, 1, None),
                    ]
                },
                expect: None,
            },
            Step {
                id: "load-request",
                title: "Load selected request",
                trigger: "Collections › Load Selected",
                description: "Applies the saved endpoint to the active URL and method inputs.",
                script: |app| {
                    vec![
                        Input::Select(hi_ids(app).req_tabs, 2, None),
                        Input::Select(hi_ids(app).collection_list, 1, None),
                        Input::Click(hi_ids(app).load_req_btn),
                    ]
                },
                expect: Some(Expect {
                    widget: |app| hi_ids(app).url_input.into(),
                    contains: "deployments",
                }),
            },
            Step {
                id: "tab-resp-raw",
                title: "Raw response body",
                trigger: "Response › Raw Body tab",
                description: "Unformatted raw response body payload view.",
                script: |app| vec![Input::Select(hi_ids(app).resp_tabs, 1, None)],
                expect: None,
            },
            Step {
                id: "tab-resp-headers",
                title: "Response headers view",
                trigger: "Response › Headers tab",
                description: "Server response headers table with content types and cache directives.",
                script: |app| vec![Input::Select(hi_ids(app).resp_tabs, 2, None)],
                expect: None,
            },
            Step {
                id: "tab-resp-timeline",
                title: "Network timeline metrics",
                trigger: "Response › Timeline tab",
                description: "DNS, TCP, TLS handshake, and content transfer latency metrics.",
                script: |app| vec![Input::Select(hi_ids(app).resp_tabs, 3, None)],
                expect: None,
            },
            Step {
                id: "add-header",
                title: "Add custom request header",
                trigger: "Headers › Add Header",
                description: "Adds a custom X-Trace-Id header to the request.",
                script: |app| {
                    vec![
                        Input::Select(hi_ids(app).req_tabs, 0, None),
                        Input::Type(hi_ids(app).header_name_input, "X-Trace-Id".into()),
                        Input::Type(hi_ids(app).header_val_input, "trc_9981".into()),
                        Input::Click(hi_ids(app).add_header_btn),
                    ]
                },
                expect: None,
            },
            Step {
                id: "clear-headers",
                title: "Clear all request headers",
                trigger: "Headers › Clear",
                description: "Empties the current request's header list.",
                script: |app| {
                    vec![
                        Input::Select(hi_ids(app).req_tabs, 0, None),
                        Input::Click(hi_ids(app).clear_headers_btn),
                    ]
                },
                expect: None,
            },
            Step {
                id: "save-request",
                title: "Save request to collection",
                trigger: "Toolbar › Save",
                description: "Appends the active request into the collection.",
                script: |app| vec![Input::Click(hi_ids(app).save_btn)],
                expect: None,
            },
            Step {
                id: "export-collection",
                title: "Export collection as JSON",
                trigger: "Collections › Export JSON",
                description: "Exports the request collection schema to disk.",
                script: |app| {
                    vec![
                        Input::Select(hi_ids(app).req_tabs, 2, None),
                        Input::Click(hi_ids(app).export_col_btn),
                    ]
                },
                expect: None,
            },
            Step {
                id: "duplicate-request",
                title: "Duplicate a saved request",
                trigger: "Collections › Duplicate request",
                description: "Makes an independent copy of the selected saved request.",
                script: |app| vec![Input::Select(hi_ids(app).collection_list, 0, None), Input::Click(hi_ids(app).duplicate_btn)],
                expect: Some(Expect { widget: |app| hi_ids(app).status_label.into(), contains: "duplicated" }),
            },
            Step {
                id: "copy-response",
                title: "Copy response body",
                trigger: "Copy response body",
                description: "Copies the raw response payload to the clipboard.",
                script: |app| vec![Input::Click(hi_ids(app).copy_response_btn)],
                expect: Some(Expect { widget: |app| hi_ids(app).status_label.into(), contains: "Response body copied" }),
            },
            Step {
                id: "delete-request",
                title: "Delete request from collection",
                trigger: "Collections › Delete Selected",
                description: "Removes the selected template from the collection.",
                script: |app| {
                    vec![
                        Input::Select(hi_ids(app).req_tabs, 2, None),
                        Input::Select(hi_ids(app).collection_list, 0, None),
                        Input::Click(hi_ids(app).del_req_btn),
                    ]
                },
                expect: None,
            },
            Step {
                id: "change-method",
                title: "Change HTTP method",
                trigger: "Toolbar › Method ComboBox",
                description: "Switches method from GET to POST.",
                script: |app| vec![Input::Select(hi_ids(app).method_combo, 1, Some("POST".into()))],
                expect: None,
            },
            Step {
                id: "send-request",
                title: "Send request",
                trigger: "Toolbar › Send",
                description: "Dispatches the request across the transport layer.",
                script: |app| vec![Input::Click(hi_ids(app).send_btn)],
                expect: None,
            },
        ],
        exclusions: vec![Exclusion {
            label: "Cancel",
            reason: "Cancels an in-flight background network request; disabled when idle",
        }],
        twins: Vec::new(),
    }
}

// ============================================================================
// 3. Job Runner Showcase
// ============================================================================

use job_runner::{
    build_job_runner_ui, default_simulated_scripts, load_selected_job_editor,
    refresh_job_runner_ui, Job, JobId, JobRunner, JobRunnerWidgetIds, JobStatus, LogEntry,
    StreamKind,
};

/// Builds realistic seeded jobs spanning all execution states (seeded simulated demo fixtures).
pub fn create_showcase_jobs() -> Vec<Job> {
    let mut j1 = Job::new_simulated(JobId(1), "cargo-check", "cargo", &["check", "--workspace"]);
    j1.status = JobStatus::Succeeded;
    j1.duration = Duration::from_millis(820);
    j1.exit_code = Some(0);
    j1.log_buffer = vec![
        LogEntry::new(
            StreamKind::Stdout,
            "    Checking native-gui-core v1.0.0 (/workspace/crates/native-gui-core)",
            Duration::from_millis(150),
        ),
        LogEntry::new(
            StreamKind::Stdout,
            "    Checking native-gui-mock v1.0.0 (/workspace/crates/native-gui-mock)",
            Duration::from_millis(380),
        ),
        LogEntry::new(
            StreamKind::Stdout,
            "    Checking Native GUI v1.0.0 (/workspace/crates/native-gui)",
            Duration::from_millis(610),
        ),
        LogEntry::new(
            StreamKind::Stdout,
            "    Finished dev [unoptimized + debuginfo] in 0.82s",
            Duration::from_millis(820),
        ),
    ];

    let mut j2 = Job::new_simulated(
        JobId(2),
        "cargo-test",
        "cargo",
        &["test", "-p", "native-gui-core"],
    );
    j2.status = JobStatus::Running;
    j2.duration = Duration::from_millis(1450);
    j2.log_buffer = vec![
        LogEntry::new(
            StreamKind::Stdout,
            "   Compiling native-gui-core tests v1.0.0",
            Duration::from_millis(400),
        ),
        LogEntry::new(
            StreamKind::Stdout,
            "    Finished test [unoptimized + debuginfo] in 0.95s",
            Duration::from_millis(950),
        ),
        LogEntry::new(
            StreamKind::Stdout,
            "     Running unittests src/lib.rs",
            Duration::from_millis(1000),
        ),
        LogEntry::new(
            StreamKind::Stdout,
            "test widgets::test_widget_creation ... ok",
            Duration::from_millis(1200),
        ),
        LogEntry::new(
            StreamKind::Stdout,
            "test ui::test_layout_pass ... ok",
            Duration::from_millis(1450),
        ),
    ];

    let mut j3 = Job::new_simulated(
        JobId(3),
        "clippy-lint",
        "cargo",
        &["clippy", "--all-targets"],
    );
    j3.status = JobStatus::Failed;
    j3.duration = Duration::from_millis(510);
    j3.exit_code = Some(1);
    j3.log_buffer = vec![
        LogEntry::new(
            StreamKind::Stdout,
            "    Checking clippy lints across 3 packages...",
            Duration::from_millis(100),
        ),
        LogEntry::new(
            StreamKind::Stderr,
            "error: unneeded `return` statement",
            Duration::from_millis(350),
        ),
        LogEntry::new(
            StreamKind::Stderr,
            "  --> crates/native-gui/src/lib.rs:88:9",
            Duration::from_millis(360),
        ),
        LogEntry::new(
            StreamKind::Stderr,
            "error: could not compile `native-gui` (lib) due to 1 previous error",
            Duration::from_millis(510),
        ),
    ];

    let mut j4 = Job::new_simulated(JobId(4), "code-format", "cargo", &["fmt", "--check"]);
    j4.status = JobStatus::Cancelled;
    j4.duration = Duration::from_millis(210);
    j4.log_buffer = vec![
        LogEntry::new(
            StreamKind::Stdout,
            "Checking Rust code formatting with rustfmt...",
            Duration::from_millis(50),
        ),
        LogEntry::new(
            StreamKind::System,
            "Execution stopped by user cancellation request",
            Duration::from_millis(210),
        ),
    ];

    let j5 = Job::new_simulated(JobId(5), "doc-build", "cargo", &["doc", "--no-deps"]);

    let mut j6 = Job::new_simulated(
        JobId(6),
        "backlog-check",
        "python3",
        &["scripts/check_backlog.py"],
    );
    j6.status = JobStatus::Succeeded;
    j6.duration = Duration::from_millis(120);
    j6.exit_code = Some(0);
    j6.log_buffer = vec![
        LogEntry::new(
            StreamKind::Stdout,
            "Validating docs/backlog.md table hygiene...",
            Duration::from_millis(40),
        ),
        LogEntry::new(
            StreamKind::Stdout,
            "Verified 8 columns per row, unique IDs, contiguous table — clean.",
            Duration::from_millis(120),
        ),
    ];

    vec![j1, j2, j3, j4, j5, j6]
}

/// Standalone application container for the Job Runner dashboard.
pub struct JobRunnerApp {
    pub runner: JobRunner,
    pub ids: Option<JobRunnerWidgetIds>,
    pub proxy: Option<UiProxy>,
}

impl JobRunnerApp {
    pub fn new(proxy: Option<UiProxy>) -> Self {
        let mut runner = JobRunner::new(create_showcase_jobs(), 2);
        runner.set_use_simulated(true);
        for (id, (steps, code)) in default_simulated_scripts() {
            runner.set_script(id, steps, code);
        }
        runner.select(0); // Start with cargo-check selected to inspect clean compilation output
        Self {
            runner,
            ids: None,
            proxy,
        }
    }

    pub fn build<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let ids = build_job_runner_ui(ui, &self.runner)?;
        refresh_job_runner_ui(ui, &ids, &self.runner)?;
        load_selected_job_editor(ui, &ids, &self.runner)?;
        self.ids = Some(ids);
        Ok(ids.window)
    }

    fn editor_values<B: Backend>(ui: &Ui<B>, ids: &JobRunnerWidgetIds) -> (String, String, String) {
        let text = |id| {
            ui.widget(id)
                .and_then(|spec| spec.text.clone())
                .unwrap_or_default()
        };
        (
            text(ids.job_name_input),
            text(ids.job_command_input),
            text(ids.job_args_input),
        )
    }

    pub fn handle_event<B: Backend>(&mut self, ui: &mut Ui<B>, event: &UiEvent) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };

        if let Some(ref proxy) = self.proxy {
            self.runner.drain_messages(Some(proxy.clone()));
        }

        match event {
            UiEvent::Clicked { widget_id } if *widget_id == ids.copy_log_btn => {
                if let Some(job) = self.runner.selected_job() {
                    ui.backend_mut().set_clipboard_text(&job.full_log_text())?;
                }
            }
            UiEvent::SelectionChanged {
                widget_id,
                selected: Some(path),
                ..
            } if *widget_id == ids.save_log_btn => {
                if let Some(job) = self.runner.selected_job() {
                    let message = match std::fs::write(path, job.full_log_text()) {
                        Ok(()) => "Saved selected log".into(),
                        Err(e) => format!("Save log failed: {e}"),
                    };
                    ui.set_text(ids.status_label, &message)?;
                }
            }
            UiEvent::Clicked { widget_id } if *widget_id == ids.rerun_btn => {
                match self.runner.rerun_last(self.proxy.clone()) {
                    Ok(()) => refresh_job_runner_ui(ui, &ids, &self.runner)?,
                    Err(e) => ui.set_text(ids.status_label, e)?,
                }
            }

            UiEvent::Clicked { widget_id } if *widget_id == ids.run_btn => {
                self.runner.start_all(self.proxy.clone());
                refresh_job_runner_ui(ui, &ids, &self.runner)?;
            }
            UiEvent::Clicked { widget_id } if *widget_id == ids.stop_btn => {
                self.runner.stop_all();
                refresh_job_runner_ui(ui, &ids, &self.runner)?;
            }
            UiEvent::Clicked { widget_id } if *widget_id == ids.clear_btn => {
                self.runner.reset_all();
                refresh_job_runner_ui(ui, &ids, &self.runner)?;
            }
            UiEvent::Clicked { widget_id } if *widget_id == ids.new_job_btn => {
                ui.set_text(ids.job_name_input, "")?;
                ui.set_text(ids.job_command_input, "")?;
                ui.set_text(ids.job_args_input, "")?;
                ui.set_text(
                    ids.status_label,
                    "Enter a name, command, and optional arguments.",
                )?;
            }
            UiEvent::Clicked { widget_id } if *widget_id == ids.add_job_btn => {
                let (name, command, args) = Self::editor_values(ui, &ids);
                match self.runner.add_job(&name, &command, &args) {
                    Ok(id) => {
                        refresh_job_runner_ui(ui, &ids, &self.runner)?;
                        load_selected_job_editor(ui, &ids, &self.runner)?;
                        ui.set_text(ids.status_label, &format!("Added job #{}.", id.0))?;
                    }
                    Err(message) => ui.set_text(ids.status_label, message)?,
                }
            }
            UiEvent::Clicked { widget_id } if *widget_id == ids.save_job_btn => {
                let (name, command, args) = Self::editor_values(ui, &ids);
                match self.runner.update_selected_job(&name, &command, &args) {
                    Ok(()) => {
                        refresh_job_runner_ui(ui, &ids, &self.runner)?;
                        load_selected_job_editor(ui, &ids, &self.runner)?;
                        ui.set_text(ids.status_label, "Saved job configuration.")?;
                    }
                    Err(message) => ui.set_text(ids.status_label, message)?,
                }
            }
            UiEvent::Clicked { widget_id } if *widget_id == ids.dec_concurrency_btn => {
                let limit = self.runner.concurrency_limit.saturating_sub(1);
                self.runner.set_concurrency_limit(limit);
                refresh_job_runner_ui(ui, &ids, &self.runner)?;
            }
            UiEvent::Clicked { widget_id } if *widget_id == ids.inc_concurrency_btn => {
                let limit = self.runner.concurrency_limit.saturating_add(1);
                self.runner.set_concurrency_limit(limit);
                refresh_job_runner_ui(ui, &ids, &self.runner)?;
            }
            UiEvent::SelectionChanged {
                widget_id,
                index: Some(index),
                ..
            } if *widget_id == ids.jobs_list => {
                self.runner.select(*index);
                refresh_job_runner_ui(ui, &ids, &self.runner)?;
                load_selected_job_editor(ui, &ids, &self.runner)?;
            }
            UiEvent::Task(_) => {
                refresh_job_runner_ui(ui, &ids, &self.runner)?;
            }
            UiEvent::MenuItemSelected { item_id, .. } => {
                let menu = ids.menu;
                if *item_id == menu.mi_run {
                    self.runner.start_all(self.proxy.clone());
                    refresh_job_runner_ui(ui, &ids, &self.runner)?;
                } else if *item_id == menu.mi_stop {
                    self.runner.stop_all();
                    refresh_job_runner_ui(ui, &ids, &self.runner)?;
                } else if *item_id == menu.mi_clear {
                    self.runner.reset_all();
                    refresh_job_runner_ui(ui, &ids, &self.runner)?;
                } else if *item_id == menu.mi_new_job {
                    ui.set_text(ids.job_name_input, "")?;
                    ui.set_text(ids.job_command_input, "")?;
                    ui.set_text(ids.job_args_input, "")?;
                    ui.set_text(
                        ids.status_label,
                        "Enter a name, command, and optional arguments.",
                    )?;
                } else if *item_id == menu.mi_add_job {
                    let (name, command, args) = Self::editor_values(ui, &ids);
                    match self.runner.add_job(&name, &command, &args) {
                        Ok(id) => {
                            refresh_job_runner_ui(ui, &ids, &self.runner)?;
                            load_selected_job_editor(ui, &ids, &self.runner)?;
                            ui.set_text(ids.status_label, &format!("Added job #{}.", id.0))?;
                        }
                        Err(message) => ui.set_text(ids.status_label, message)?,
                    }
                } else if *item_id == menu.mi_save_job {
                    let (name, command, args) = Self::editor_values(ui, &ids);
                    match self.runner.update_selected_job(&name, &command, &args) {
                        Ok(()) => {
                            refresh_job_runner_ui(ui, &ids, &self.runner)?;
                            load_selected_job_editor(ui, &ids, &self.runner)?;
                            ui.set_text(ids.status_label, "Saved job configuration.")?;
                        }
                        Err(message) => ui.set_text(ids.status_label, message)?,
                    }
                } else if *item_id == menu.mi_about {
                    ui.set_text(ids.status_label, "Job Runner Dashboard v1.0 — Native GUI")?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    pub fn stop(&mut self) {
        self.runner.stop_all();
    }
}

pub fn create_showcase_job_runner(proxy: Option<UiProxy>) -> JobRunnerApp {
    JobRunnerApp::new(proxy)
}

fn jr_ids(app: &JobRunnerApp) -> JobRunnerWidgetIds {
    app.ids.expect("Job runner built before steps replay")
}

pub fn job_runner_tour() -> Tour<JobRunnerApp> {
    Tour {
        app: "gui_job_runner",
        title: "Job Runner Dashboard",
        sample_data: "6 configured developer jobs in all lifecycle states: cargo check (succeeded), \
cargo test (running), clippy lint (failed with stderr traces), code format (cancelled), \
doc build (pending), and backlog check (succeeded).",
        steps: vec![
            Step {
                id: "overview",
                title: "Build dashboard overview",
                trigger: "Launch",
                description: "Dashboard layout with summary stats, job queue pills, and streaming log tail for the compilation job.",
                script: |_| Vec::new(),
                expect: Some(Expect {
                    widget: |app| jr_ids(app).title_label.into(),
                    contains: "Job Runner",
                }),
            },
            Step {
                id: "select-succeeded",
                title: "Inspect succeeded build logs",
                trigger: "Configured Jobs › Select cargo-check",
                description: "Inspects output lines and timings from the completed compilation job.",
                script: |app| vec![Input::Select(jr_ids(app).jobs_list, 0, None)],
                expect: Some(Expect {
                    widget: |app| jr_ids(app).log_header_label.into(),
                    contains: "cargo-check",
                }),
            },
            Step {
                id: "select-failed",
                title: "Inspect lint failure stderr",
                trigger: "Configured Jobs › Select clippy-lint",
                description: "Views compiler error diagnostics and status pill for the failed job.",
                script: |app| vec![Input::Select(jr_ids(app).jobs_list, 2, None)],
                expect: Some(Expect {
                    widget: |app| jr_ids(app).log_header_label.into(),
                    contains: "clippy-lint",
                }),
            },
            Step {
                id: "add-job",
                title: "Define a new build job",
                trigger: "New › enter job details › Add Job",
                description: "Adds a configured command with space-separated arguments to the in-memory queue.",
                script: |app| {
                    let ids = jr_ids(app);
                    vec![
                        Input::Click(ids.new_job_btn),
                        Input::Type(ids.job_name_input, "docs-check".to_string()),
                        Input::Type(ids.job_command_input, "cargo".to_string()),
                        Input::Type(ids.job_args_input, "doc --workspace --no-deps".to_string()),
                        Input::Click(ids.add_job_btn),
                    ]
                },
                expect: Some(Expect {
                    widget: |app| jr_ids(app).status_label.into(),
                    contains: "Added job #7",
                }),
            },
            Step {
                id: "edit-job",
                title: "Edit a configured job",
                trigger: "Select a job › edit its fields › Save Changes",
                description: "Updates a stopped job's name, executable, and arguments, resetting its old status and log.",
                script: |app| {
                    let ids = jr_ids(app);
                    vec![
                        Input::Select(ids.jobs_list, 4, None),
                        Input::Type(ids.job_name_input, "docs-check".to_string()),
                        Input::Type(ids.job_command_input, "cargo".to_string()),
                        Input::Type(ids.job_args_input, "doc --workspace".to_string()),
                        Input::Click(ids.save_job_btn),
                    ]
                },
                expect: Some(Expect {
                    widget: |app| jr_ids(app).log_header_label.into(),
                    contains: "docs-check",
                }),
            },
            Step {
                id: "inc-concurrency",
                title: "Increase concurrency limit",
                trigger: "Toolbar › [+]",
                description: "Increments the parallel execution limit from 2 to 3 workers.",
                script: |app| vec![Input::Click(jr_ids(app).inc_concurrency_btn)],
                expect: Some(Expect {
                    widget: |app| jr_ids(app).concurrency_label.into(),
                    contains: "Concurrency: 3",
                }),
            },
            Step {
                id: "dec-concurrency",
                title: "Decrease concurrency limit",
                trigger: "Toolbar › [-]",
                description: "Decrements the parallel execution limit to 1 worker.",
                script: |app| {
                    vec![
                        Input::Click(jr_ids(app).dec_concurrency_btn),
                    ]
                },
                expect: Some(Expect {
                    widget: |app| jr_ids(app).concurrency_label.into(),
                    contains: "Concurrency: 1",
                }),
            },
            Step {
                id: "copy-job-log",
                title: "Copy the selected job log",
                trigger: "Copy selected log",
                description: "Copies stdout and stderr for the selected job.",
                script: |app| vec![Input::Click(jr_ids(app).copy_log_btn)],
                expect: None,
            },
            Step {
                id: "rerun-job-guard",
                title: "Guard rerun while busy",
                trigger: "Rerun last job",
                description: "Refuses a rerun until active and queued jobs have finished.",
                script: |app| vec![Input::Click(jr_ids(app).rerun_btn)],
                expect: Some(Expect { widget: |app| jr_ids(app).status_label.into(), contains: "Finish or clear queued jobs" }),
            },
            Step {
                id: "clear-jobs",
                title: "Clear all job states",
                trigger: "Toolbar › Clear / Reset",
                description: "Resets all jobs to Pending state and clears log buffers.",
                script: |app| vec![Input::Click(jr_ids(app).clear_btn)],
                expect: Some(Expect {
                    widget: |app| jr_ids(app).stats_label.into(),
                    contains: "Active: 0",
                }),
            },
            Step {
                id: "stop-jobs",
                title: "Stop running jobs",
                trigger: "Toolbar › Stop All",
                description: "Signals all in-flight workers to abort immediately.",
                script: |app| vec![Input::Click(jr_ids(app).stop_btn)],
                expect: Some(Expect {
                    widget: |app| jr_ids(app).stats_label.into(),
                    contains: "Active: 0",
                }),
            },
            Step {
                id: "run-jobs",
                title: "Run all pending jobs",
                trigger: "Toolbar › Run All",
                description: "Schedules pending tasks up to the concurrency ceiling.",
                script: |app| vec![Input::Click(jr_ids(app).run_btn)],
                expect: None,
            },
        ],
        exclusions: vec![
            Exclusion {
                label: "Save selected log",
                reason: "Native save picker; writing the chosen path is covered by Mock tests.",
            },
            Exclusion {
                label: "Exit",
                reason: "Exits the application; not a documented screenshot state.",
            },
            Exclusion {
                label: "About Job Runner",
                reason: "Informational status message; separate help entry.",
            },
        ],
        twins: Vec::new(),
    }
}

// ============================================================================
// 4. Spreadsheet Showcase
// ============================================================================

use spreadsheet_app::SpreadsheetApp;

/// Showcase wrapper for `SpreadsheetApp` exposing widget targets.
pub struct ShowcaseSpreadsheetApp {
    pub inner: SpreadsheetApp,
    pub grid: Option<WidgetId>,
    pub copy: Option<WidgetId>,
    pub status: Option<WidgetId>,
    pub selection_status: Option<WidgetId>,
}

impl ShowcaseSpreadsheetApp {
    pub fn new() -> Self {
        Self {
            inner: SpreadsheetApp::new(),
            grid: None,
            copy: None,
            status: None,
            selection_status: None,
        }
    }
}

impl Default for ShowcaseSpreadsheetApp {
    fn default() -> Self {
        Self::new()
    }
}

impl<B: Backend> App<B> for ShowcaseSpreadsheetApp {
    fn build(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = self.inner.build(ui)?;
        for spec in ui.e2e_widget_specs() {
            match spec.kind {
                WidgetKind::DataGrid => self.grid = Some(spec.id),
                WidgetKind::Button if spec.text.as_deref() == Some("Copy cells") => {
                    self.copy = Some(spec.id);
                }
                WidgetKind::Label => {
                    if let Some(ref text) = spec.text {
                        if text.contains("selected") {
                            self.selection_status = Some(spec.id);
                        } else if text.contains("Double-click") || text.contains("Grand total") {
                            self.status = Some(spec.id);
                        }
                    }
                }
                _ => {}
            }
        }
        Ok(window)
    }

    fn update(&mut self, ui: &mut Ui<B>, event: UiEvent) -> GuiResult<AppFlow> {
        self.inner.update(ui, event)
    }

    fn finish(&mut self) {
        <SpreadsheetApp as App<B>>::finish(&mut self.inner);
    }
}

fn ss_grid(app: &ShowcaseSpreadsheetApp) -> WidgetId {
    app.grid.expect("Spreadsheet grid resolved")
}

fn ss_copy(app: &ShowcaseSpreadsheetApp) -> WidgetId {
    app.copy.expect("Spreadsheet copy button resolved")
}

fn ss_status(app: &ShowcaseSpreadsheetApp) -> Option<WidgetId> {
    app.status
}

fn ss_sel(app: &ShowcaseSpreadsheetApp) -> Option<WidgetId> {
    app.selection_status
}

pub fn spreadsheet_tour() -> Tour<ShowcaseSpreadsheetApp> {
    Tour {
        app: "gui_spreadsheet",
        title: "Spreadsheet",
        sample_data: "Office equipment procurement budget sheet with standing desks, monitor arms, \
USB-C docks, and keyboards. Includes quantities, unit prices, taxable status flags, line totals, \
and grand total.",
        steps: vec![
            Step {
                id: "overview",
                title: "Procurement budget sheet",
                trigger: "Launch",
                description: "Populated spreadsheet grid with line items, formatted prices, and live totals.",
                script: |_| Vec::new(),
                expect: Some(Expect {
                    widget: ss_status,
                    contains: "Double-click a cell",
                }),
            },
            Step {
                id: "select-cell",
                title: "Select table cell",
                trigger: "Grid › Click cell A2",
                description: "Selects the 'Standing desk' line item description cell.",
                script: |app| vec![Input::GridCell(ss_grid(app), 1, 0)],
                expect: Some(Expect {
                    widget: ss_sel,
                    contains: "A2 selected",
                }),
            },
            Step {
                id: "select-qty",
                title: "Select quantity cell",
                trigger: "Grid › Click cell B2",
                description: "Selects the editable quantity cell for Standing desk.",
                script: |app| vec![Input::GridCell(ss_grid(app), 1, 1)],
                expect: Some(Expect {
                    widget: ss_sel,
                    contains: "B2 selected",
                }),
            },
            Step {
                id: "select-price",
                title: "Select price cell",
                trigger: "Grid › Click cell C2",
                description: "Selects the unit price cell ($449.00).",
                script: |app| vec![Input::GridCell(ss_grid(app), 1, 2)],
                expect: Some(Expect {
                    widget: ss_sel,
                    contains: "C2 selected",
                }),
            },
            Step {
                id: "select-total",
                title: "Select grand total",
                trigger: "Grid › Click cell E6",
                description: "Inspects computed grand total cell in the bottom row.",
                script: |app| vec![Input::GridCell(ss_grid(app), 5, 4)],
                expect: Some(Expect {
                    widget: ss_sel,
                    contains: "E6 selected",
                }),
            },
            Step {
                id: "copy-cells",
                title: "Copy selected cells as TSV",
                trigger: "Toolbar › Copy cells",
                description: "Copies the selected cell range formatted as tab-separated values to the clipboard.",
                script: |app| {
                    vec![
                        Input::GridCell(ss_grid(app), 1, 0),
                        Input::Click(ss_copy(app)),
                    ]
                },
                expect: Some(Expect {
                    widget: ss_status,
                    contains: "Copied 1 cell",
                }),
            },
        ],
        exclusions: vec![
            Exclusion { label: "Open CSV", reason: "Native open picker; CSV open/save events are covered by Mock tests." },
            Exclusion { label: "Save CSV", reason: "Native save picker; CSV round trips are covered by Mock tests." },
            Exclusion {
                label: "Exit",
                reason: "Exits the application; not a documented screenshot state.",
            },
            Exclusion {
                label: "About Spreadsheet",
                reason: "Informational status message; separate help entry.",
            },
        ],
        twins: Vec::new(),
    }
}

// ============================================================================
// 5. Process Monitor Showcase
// ============================================================================

use process_monitor::{
    demo_command_line, demo_sample_output, demo_sample_output_line_count, demo_sample_tree_rows,
    running_line, shell_command, ProcessPlan, ProcessTargets, RunningProcess, TreeRow,
};

/// A Kill / Kill tree waiting for the native confirm dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingKill {
    /// Confirm-dialog token.
    pub token: u64,
    /// PID to kill.
    pub pid: u32,
    /// `true` for Kill tree.
    pub tree: bool,
}

/// Application container for the Process Monitor demo.
pub struct ProcessMonitorApp {
    pub command_line: String,
    pub window: Option<WidgetId>,
    pub command_input: Option<WidgetId>,
    pub start_button: Option<WidgetId>,
    pub cancel_button: Option<WidgetId>,
    pub kill_button: Option<WidgetId>,
    pub kill_tree_button: Option<WidgetId>,
    pub tree_list: Option<WidgetId>,
    pub status: Option<WidgetId>,
    pub log_widget: Option<WidgetId>,
    pub running: Option<RunningProcess>,
    pub proxy: Option<UiProxy>,
    /// PID picked in the job tree (`None` = the job root).
    pub selected_pid: Option<u32>,
    /// Kill awaiting confirmation.
    pub pending_kill: Option<PendingKill>,
    /// Replaces the real `sh -c` / `cmd /C` run (headless tests use a
    /// scripted multi-process tree).
    pub plan_override: Option<ProcessPlan>,
}

impl ProcessMonitorApp {
    pub fn new() -> Self {
        Self {
            command_line: demo_command_line().to_owned(),
            window: None,
            command_input: None,
            start_button: None,
            cancel_button: None,
            kill_button: None,
            kill_tree_button: None,
            tree_list: None,
            status: None,
            log_widget: None,
            running: None,
            proxy: None,
            selected_pid: None,
            pending_kill: None,
            plan_override: None,
        }
    }

    pub fn set_proxy(&mut self, proxy: UiProxy) {
        self.proxy = Some(proxy);
    }

    pub fn build<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        let window = ui.create(WidgetKind::Window, Some("Process monitor"))?;
        // Tall enough for every row at its natural height; at 640 the shared
        // shrink pass squeezed the command and button rows (B-1569).
        ui.set_size(window, 680, 700)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_container_padding(root, 16)?;
        ui.set_container_gap(root, 10)?;
        ui.attach(window, root)?;

        let intro = ui.create(
            WidgetKind::Label,
            Some("A worker streams the child's output through UiProxy; the UI thread drains the lines."),
        )?;
        ui.attach(root, intro)?;
        ui.set_min_size(intro, 0, 24)?;

        let command_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(command_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(command_row, 8)?;
        ui.attach(root, command_row)?;
        ui.set_min_size(command_row, 0, 32)?;

        let command_label = ui.create(WidgetKind::Label, Some("Command:"))?;
        ui.attach(command_row, command_label)?;
        ui.set_size(command_label, 80, 24)?;

        let command_input = ui.create(WidgetKind::TextInput, None)?;
        ui.attach(command_row, command_input)?;
        ui.set_min_size(command_input, 360, 32)?;
        ui.set_flex_grow(command_input, 1.0)?;
        ui.set_text(command_input, &self.command_line)?;

        let controls_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(controls_row, ContainerDirection::Horizontal)?;
        ui.set_container_gap(controls_row, 12)?;
        ui.attach(root, controls_row)?;
        ui.set_min_size(controls_row, 0, 32)?;

        let start_button = ui.create(WidgetKind::Button, Some("Start"))?;
        ui.attach(controls_row, start_button)?;
        ui.set_size(start_button, 110, 32)?;
        ui.set_icon(start_button, Some(IconRole::Play))?;

        let cancel_button = ui.create(WidgetKind::Button, Some("Cancel"))?;
        ui.attach(controls_row, cancel_button)?;
        ui.set_size(cancel_button, 110, 32)?;
        ui.set_icon(cancel_button, Some(IconRole::Stop))?;
        ui.set_enabled(cancel_button, false)?;

        let kill_button = ui.create(WidgetKind::Button, Some("Kill"))?;
        ui.attach(controls_row, kill_button)?;
        ui.set_size(kill_button, 110, 32)?;
        ui.set_icon(kill_button, Some(IconRole::Delete))?;

        let kill_tree_button = ui.create(WidgetKind::Button, Some("Kill tree"))?;
        ui.attach(controls_row, kill_tree_button)?;
        ui.set_size(kill_tree_button, 116, 32)?;
        ui.set_icon(kill_tree_button, Some(IconRole::Delete))?;

        let status_text = format!("exited 0 — {} line(s)", demo_sample_output_line_count());
        let status = ui.create(WidgetKind::Label, Some(&status_text))?;
        ui.attach(root, status)?;
        ui.set_min_size(status, 0, 24)?;

        let tree_label = ui.create(
            WidgetKind::Label,
            Some("Job process tree (select a process, then Kill or Kill tree):"),
        )?;
        ui.attach(root, tree_label)?;
        ui.set_min_size(tree_label, 0, 24)?;

        let tree_list = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(tree_list, "Widget tree")?;
        ui.attach(root, tree_list)?;
        ui.set_min_size(tree_list, 648, 110)?;

        let output_label = ui.create(WidgetKind::Label, Some("Output:"))?;
        ui.attach(root, output_label)?;
        ui.set_min_size(output_label, 0, 24)?;

        let log_panel = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(log_panel, ContainerDirection::Vertical)?;
        ui.attach(root, log_panel)?;
        ui.set_min_size(log_panel, 648, 260)?;
        ui.set_flex_grow(log_panel, 1.0)?;
        ui.set_background_color(log_panel, Color::rgb(0xFF, 0xFF, 0xFF))?;

        let log_widget = ui.create(WidgetKind::TextArea, Some(demo_sample_output()))?;
        ui.attach(log_panel, log_widget)?;
        ui.set_min_size(log_widget, 0, 0)?;
        ui.set_flex_grow(log_widget, 1.0)?;
        ui.set_background_color(log_widget, Color::rgb(0xFF, 0xFF, 0xFF))?;

        ui.set_layout_root(window)?;

        self.window = Some(window);
        self.command_input = Some(command_input);
        self.start_button = Some(start_button);
        self.cancel_button = Some(cancel_button);
        self.kill_button = Some(kill_button);
        self.kill_tree_button = Some(kill_tree_button);
        self.tree_list = Some(tree_list);
        self.status = Some(status);
        self.log_widget = Some(log_widget);

        ui.set_data_list_items(tree_list, &demo_sample_tree_rows())?;

        Ok(window)
    }

    /// The process a Kill targets: the selected row, else the job root.
    fn kill_target(&self) -> Option<TreeRow> {
        let control = self.running.as_ref()?.control.as_ref()?;
        let rows = control.rows();
        let pid = self.selected_pid.unwrap_or_else(|| control.root_pid());
        rows.iter().find(|row| row.pid == pid).cloned()
    }

    fn request_kill<B: Backend>(&mut self, ui: &mut Ui<B>, tree: bool) -> GuiResult<()> {
        if self.pending_kill.is_some() {
            return Ok(());
        }
        let Some(status) = self.status else {
            return Ok(());
        };
        let Some(target) = self.kill_target() else {
            ui.set_text(status, "no running job to kill")?;
            return Ok(());
        };
        let message = if tree {
            let descendants = self
                .running
                .as_ref()
                .and_then(|running| running.control.as_ref())
                .map_or(0, |control| {
                    process_monitor::subtree_pids(
                        &control
                            .rows()
                            .iter()
                            .map(|row| process_monitor::ProcNode::new(row.pid, row.ppid, &row.name))
                            .collect::<Vec<_>>(),
                        target.pid,
                    )
                    .len()
                    .saturating_sub(1)
                });
            format!(
                "Kill PID {} ({}) and its {descendants} descendant process(es)?",
                target.pid, target.name
            )
        } else {
            format!(
                "Kill PID {} ({})? It is terminated immediately.",
                target.pid, target.name
            )
        };
        let title = if tree {
            "Kill process tree"
        } else {
            "Kill process"
        };
        let token = ui.show_confirm_dialog(title, &message)?;
        self.pending_kill = Some(PendingKill {
            token,
            pid: target.pid,
            tree,
        });
        ui.set_text(status, &format!("confirm: {message}"))?;
        Ok(())
    }

    fn perform_kill<B: Backend>(&mut self, ui: &mut Ui<B>, kill: PendingKill) -> GuiResult<()> {
        let (Some(status), Some(tree_list)) = (self.status, self.tree_list) else {
            return Ok(());
        };
        let Some(control) = self
            .running
            .as_ref()
            .and_then(|running| running.control.clone())
        else {
            ui.set_text(status, "the job already ended")?;
            return Ok(());
        };
        let result = if kill.tree {
            control.kill_tree(kill.pid)
        } else {
            control.kill(kill.pid)
        };
        let text = match result {
            Ok(report) => report.summary(),
            Err(refusal) => refusal.message(),
        };
        ui.set_text(status, &text)?;
        let rows: Vec<String> = control.refresh().iter().map(TreeRow::render).collect();
        ui.set_data_list_items(tree_list, &rows)?;
        self.selected_pid = None;
        Ok(())
    }

    fn finish_run<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        task: native_gui::TaskId,
    ) -> GuiResult<()> {
        if let Some(process) = self.running.take() {
            if process.token.id() == task {
                process.join();
                self.selected_pid = None;
                self.pending_kill = None;
                if let Some(start_button) = self.start_button {
                    ui.set_enabled(start_button, true)?;
                }
                if let Some(cancel_button) = self.cancel_button {
                    ui.set_enabled(cancel_button, false)?;
                }
            } else {
                self.running = Some(process);
            }
        }
        Ok(())
    }

    pub fn handle_event<B: Backend>(&mut self, ui: &mut Ui<B>, event: &UiEvent) -> GuiResult<()> {
        let (command_input, start_button, cancel_button, status, log_widget) = match (
            self.command_input,
            self.start_button,
            self.cancel_button,
            self.status,
            self.log_widget,
        ) {
            (Some(ci), Some(sb), Some(cb), Some(st), Some(lw)) => (ci, sb, cb, st, lw),
            _ => return Ok(()),
        };

        match event {
            UiEvent::TextChanged { widget_id, text } if *widget_id == command_input => {
                self.command_line = text.clone();
            }
            UiEvent::Clicked { widget_id } if *widget_id == start_button => {
                if self.running.is_none() {
                    ui.set_enabled(start_button, false)?;
                    ui.set_enabled(cancel_button, true)?;
                    ui.set_text(status, &running_line(0))?;
                    if let Some(ref proxy) = self.proxy {
                        let token = proxy.start_task();
                        let targets = ProcessTargets {
                            status,
                            log: log_widget,
                            tree: self.tree_list,
                        };
                        let plan = self.plan_override.clone().unwrap_or_else(|| {
                            ProcessPlan::Real(shell_command(&self.command_line))
                        });
                        self.selected_pid = None;
                        self.pending_kill = None;
                        self.running = Some(process_monitor::start_run(
                            proxy.clone(),
                            token,
                            targets,
                            plan,
                        ));
                    }
                }
            }
            UiEvent::Clicked { widget_id } if *widget_id == cancel_button => {
                if let Some(process) = &self.running {
                    // Kills the whole job tree right away, then the worker
                    // reaps the child and reports `cancelled`.
                    process.request_cancel();
                    ui.set_enabled(cancel_button, false)?;
                    ui.set_text(status, "cancelling…")?;
                }
            }
            UiEvent::Clicked { widget_id } if Some(*widget_id) == self.kill_button => {
                self.request_kill(ui, false)?;
            }
            UiEvent::Clicked { widget_id } if Some(*widget_id) == self.kill_tree_button => {
                self.request_kill(ui, true)?;
            }
            UiEvent::SelectionChanged {
                widget_id, index, ..
            } if Some(*widget_id) == self.tree_list => {
                // Resolve the row actually displayed by the UI, not the
                // worker's newer snapshot (its queued refresh may not yet
                // have been drained).
                self.selected_pid = index.and_then(|index| {
                    ui.widget(*widget_id)?
                        .data_list_items
                        .get(index)?
                        .split_whitespace()
                        .next()?
                        .parse()
                        .ok()
                });
            }
            UiEvent::DialogResponse { token, confirmed } => {
                if let Some(kill) = self.pending_kill.take() {
                    if kill.token != *token {
                        self.pending_kill = Some(kill);
                    } else if *confirmed {
                        self.perform_kill(ui, kill)?;
                    } else {
                        ui.set_text(status, "kill cancelled")?;
                    }
                }
            }
            UiEvent::Task(TaskEvent::Finished { task }) => self.finish_run(ui, *task)?,
            UiEvent::Task(TaskEvent::Failed { task, .. }) => self.finish_run(ui, *task)?,
            _ => {}
        }
        Ok(())
    }

    pub fn cleanup(&mut self) {
        if let Some(process) = self.running.take() {
            process.request_cancel();
            process.join();
        }
    }
}

impl Default for ProcessMonitorApp {
    fn default() -> Self {
        Self::new()
    }
}

pub fn create_showcase_process_monitor() -> ProcessMonitorApp {
    ProcessMonitorApp::new()
}

fn pm_status(app: &ProcessMonitorApp) -> Option<WidgetId> {
    app.status
}

pub fn process_monitor_tour() -> Tour<ProcessMonitorApp> {
    Tour {
        app: "gui_process_monitor",
        title: "Process Monitor",
        sample_data: "the demo echo command's four output lines, a finished-job process \
tree, a clean exit status code 0, and the log tail scroll view.",
        steps: vec![
            Step {
                id: "overview",
                title: "Process monitor overview",
                trigger: "Launch",
                description: "Populated output console showing captured lines and exited 0 status.",
                script: |_| Vec::new(),
                expect: Some(Expect {
                    widget: pm_status,
                    contains: "exited 0",
                }),
            },
            Step {
                id: "type-command",
                title: "Edit command line",
                trigger: "Command input",
                description: "Updates the subprocess command to execute.",
                script: |app| {
                    vec![Input::Type(
                        app.command_input.expect("command input"),
                        "cargo test -p native-gui-core".into(),
                    )]
                },
                expect: None,
            },
            Step {
                id: "start-process",
                title: "Start background process",
                trigger: "Toolbar › Start",
                description: "Spawns worker thread to stream subprocess output.",
                script: |app| vec![Input::Click(app.start_button.expect("start button"))],
                expect: None,
            },
            Step {
                id: "cancel-process",
                title: "Cancel running process",
                trigger: "Toolbar › Cancel",
                description: "Kills the launched job's whole process tree and reaps the child.",
                script: |app| vec![Input::Click(app.cancel_button.expect("cancel button"))],
                expect: None,
            },
            Step {
                id: "select-process",
                title: "Select a process in the job tree",
                trigger: "Job process tree",
                description: "Picks the process that Kill / Kill tree target (default: the job root).",
                script: |app| vec![Input::Select(app.tree_list.expect("tree list"), 1, None)],
                expect: None,
            },
            Step {
                id: "kill-process",
                title: "Kill the selected process",
                trigger: "Toolbar › Kill",
                description: "Confirms, then terminates the selected job process immediately (SIGKILL / TerminateProcess).",
                script: |app| vec![Input::Click(app.kill_button.expect("kill button"))],
                expect: Some(Expect {
                    widget: pm_status,
                    contains: "no running job",
                }),
            },
            Step {
                id: "kill-tree",
                title: "Kill the selected process tree",
                trigger: "Toolbar › Kill tree",
                description: "Confirms, then kills the selected process and all descendants (process group / job object for the root).",
                script: |app| vec![Input::Click(app.kill_tree_button.expect("kill tree button"))],
                expect: Some(Expect {
                    widget: pm_status,
                    contains: "no running job",
                }),
            },
        ],
        exclusions: vec![Exclusion {
            label: "Cancel",
            reason: "Cancels an active background child process; disabled when idle",
        }],
        twins: Vec::new(),
    }
}
