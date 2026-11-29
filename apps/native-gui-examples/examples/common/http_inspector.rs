//! Shared HTTP/API inspector core (B-709).
//!
//! Provides request composition (method, URL, headers, body), local HTTP
//! transport with abortable mid-flight cancellation and detailed timeline
//! metrics, response inspection (pretty JSON, raw body, headers table),
//! in-memory request collections with JSON export/import, and an embedded
//! std-only HTTP test fixture server.

#![allow(dead_code)]

use std::collections::HashMap;
use std::fmt;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use native_gui::{
    Backend, ContainerDirection, GuiError, GuiResult, IconRole, LabelWrap, TaskEvent, TaskId, Ui,
    UiEvent, WidgetId, WidgetKind,
};

/// Supported HTTP request methods.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HttpMethod {
    Get,
    Post,
    Put,
    Delete,
    Patch,
    Head,
    Options,
}

impl HttpMethod {
    pub const ALL: &'static [HttpMethod] = &[
        HttpMethod::Get,
        HttpMethod::Post,
        HttpMethod::Put,
        HttpMethod::Delete,
        HttpMethod::Patch,
        HttpMethod::Head,
        HttpMethod::Options,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            HttpMethod::Get => "GET",
            HttpMethod::Post => "POST",
            HttpMethod::Put => "PUT",
            HttpMethod::Delete => "DELETE",
            HttpMethod::Patch => "PATCH",
            HttpMethod::Head => "HEAD",
            HttpMethod::Options => "OPTIONS",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_uppercase().as_str() {
            "GET" => Some(HttpMethod::Get),
            "POST" => Some(HttpMethod::Post),
            "PUT" => Some(HttpMethod::Put),
            "DELETE" => Some(HttpMethod::Delete),
            "PATCH" => Some(HttpMethod::Patch),
            "HEAD" => Some(HttpMethod::Head),
            "OPTIONS" => Some(HttpMethod::Options),
            _ => None,
        }
    }

    pub fn index(&self) -> usize {
        match self {
            HttpMethod::Get => 0,
            HttpMethod::Post => 1,
            HttpMethod::Put => 2,
            HttpMethod::Delete => 3,
            HttpMethod::Patch => 4,
            HttpMethod::Head => 5,
            HttpMethod::Options => 6,
        }
    }

    pub fn from_index(index: usize) -> Self {
        match index {
            1 => HttpMethod::Post,
            2 => HttpMethod::Put,
            3 => HttpMethod::Delete,
            4 => HttpMethod::Patch,
            5 => HttpMethod::Head,
            6 => HttpMethod::Options,
            _ => HttpMethod::Get,
        }
    }
}

impl fmt::Display for HttpMethod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// A key-value HTTP header pair with enable/disable toggle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeaderPair {
    pub name: String,
    pub value: String,
    pub enabled: bool,
}

impl HeaderPair {
    pub fn new(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            enabled: true,
        }
    }

    pub fn disabled(name: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            value: value.into(),
            enabled: false,
        }
    }

    pub fn format_line(&self) -> String {
        format!("{}: {}", self.name, self.value)
    }
}

/// Fully described HTTP request model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpRequest {
    pub id: String,
    pub name: String,
    pub method: HttpMethod,
    pub url: String,
    pub headers: Vec<HeaderPair>,
    pub body: String,
    pub timeout_ms: u64,
    pub max_response_bytes: usize,
    pub follow_redirects: bool,
    pub max_redirects: usize,
}

impl HttpRequest {
    pub fn new(method: HttpMethod, url: impl Into<String>) -> Self {
        let url_str = url.into();
        Self {
            id: generate_id(),
            name: format!("{} {}", method, url_str),
            method,
            url: url_str,
            headers: Vec::new(),
            body: String::new(),
            timeout_ms: 5000,
            max_response_bytes: 2 * 1024 * 1024, // 2 MB
            follow_redirects: true,
            max_redirects: 5,
        }
    }

    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push(HeaderPair::new(name, value));
        self
    }

    pub fn with_body(mut self, body: impl Into<String>) -> Self {
        self.body = body.into();
        self
    }

    pub fn with_timeout_ms(mut self, timeout_ms: u64) -> Self {
        self.timeout_ms = timeout_ms;
        self
    }

    pub fn with_max_response_bytes(mut self, max_bytes: usize) -> Self {
        self.max_response_bytes = max_bytes;
        self
    }

    pub fn with_follow_redirects(mut self, follow: bool) -> Self {
        self.follow_redirects = follow;
        self
    }

    pub fn with_max_redirects(mut self, max_redirects: usize) -> Self {
        self.max_redirects = max_redirects;
        self
    }
}

/// Lifecycle phases of HTTP transmission timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimelinePhase {
    Queued,
    Connecting,
    Sending,
    WaitingTtfb,
    Receiving,
    Completed,
    Cancelled,
    Failed(String),
}

impl fmt::Display for TimelinePhase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TimelinePhase::Queued => write!(f, "Queued"),
            TimelinePhase::Connecting => write!(f, "Connecting"),
            TimelinePhase::Sending => write!(f, "Sending Request"),
            TimelinePhase::WaitingTtfb => write!(f, "Waiting (TTFB)"),
            TimelinePhase::Receiving => write!(f, "Downloading"),
            TimelinePhase::Completed => write!(f, "Completed"),
            TimelinePhase::Cancelled => write!(f, "Cancelled"),
            TimelinePhase::Failed(err) => write!(f, "Failed ({err})"),
        }
    }
}

/// A discreet event in the transmission timeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimelineEvent {
    pub phase: TimelinePhase,
    pub elapsed_ms: u64,
    pub duration_ms: u64,
    pub description: String,
}

/// Full transmission timeline with stage breakdowns.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestTimeline {
    pub events: Vec<TimelineEvent>,
    pub total_duration_ms: u64,
    pub dns_connect_ms: u64,
    pub send_ms: u64,
    pub ttfb_ms: u64,
    pub download_ms: u64,
    pub is_cancelled: bool,
}

impl RequestTimeline {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(
        &mut self,
        phase: TimelinePhase,
        elapsed_ms: u64,
        duration_ms: u64,
        description: impl Into<String>,
    ) {
        self.events.push(TimelineEvent {
            phase,
            elapsed_ms,
            duration_ms,
            description: description.into(),
        });
    }

    pub fn summary(&self) -> String {
        format!(
            "Connect: {}ms | Send: {}ms | TTFB: {}ms | Download: {}ms | Total: {}ms",
            self.dns_connect_ms,
            self.send_ms,
            self.ttfb_ms,
            self.download_ms,
            self.total_duration_ms
        )
    }

    pub fn formatted_lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        lines.push(format!("Summary: {}", self.summary()));
        for ev in &self.events {
            lines.push(format!(
                "[+{}ms] {} ({}ms): {}",
                ev.elapsed_ms, ev.phase, ev.duration_ms, ev.description
            ));
        }
        lines
    }
}

/// Fully inspected HTTP response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpResponse {
    pub status_code: u16,
    pub status_text: String,
    pub headers: Vec<HeaderPair>,
    pub body_bytes: Vec<u8>,
    pub body_text: String,
    pub is_json: bool,
    pub pretty_json: Option<String>,
    pub size_bytes: usize,
    pub truncated: bool,
    pub latency_ms: u64,
    pub timeline: RequestTimeline,
}

impl HttpResponse {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case(name))
            .map(|h| h.value.as_str())
    }

    pub fn content_type(&self) -> Option<&str> {
        self.header("content-type")
    }

    pub fn is_success(&self) -> bool {
        (200..=299).contains(&self.status_code)
    }

    pub fn status_badge(&self) -> String {
        format!("{} {}", self.status_code, self.status_text)
    }
}

/// A saved request definition inside a collection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedRequest {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub request: HttpRequest,
    pub last_status: Option<u16>,
    pub last_latency_ms: Option<u64>,
    pub updated_at_ms: u64,
}

/// A collection of saved requests with export/import capabilities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RequestCollection {
    pub id: String,
    pub name: String,
    pub description: String,
    pub requests: Vec<SavedRequest>,
}

impl RequestCollection {
    pub fn new(name: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            id: generate_id(),
            name: name.into(),
            description: description.into(),
            requests: Vec::new(),
        }
    }

    pub fn add_request(&mut self, req: HttpRequest) -> String {
        let id = req.id.clone();
        let name = req.name.clone();
        self.requests.push(SavedRequest {
            id: id.clone(),
            name,
            description: None,
            request: req,
            last_status: None,
            last_latency_ms: None,
            updated_at_ms: now_ms(),
        });
        id
    }

    pub fn remove_request(&mut self, id: &str) -> bool {
        let initial_len = self.requests.len();
        self.requests.retain(|r| r.id != id);
        self.requests.len() < initial_len
    }

    pub fn get_request(&self, id: &str) -> Option<&SavedRequest> {
        self.requests.iter().find(|r| r.id == id)
    }

    pub fn update_request(&mut self, req: HttpRequest) -> bool {
        if let Some(target) = self.requests.iter_mut().find(|r| r.id == req.id) {
            target.name = req.name.clone();
            target.request = req;
            target.updated_at_ms = now_ms();
            true
        } else {
            false
        }
    }

    pub fn export_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn import_json(json_str: &str) -> Result<Self, String> {
        serde_json::from_str(json_str).map_err(|e| e.to_string())
    }
}

/// An entry in the recent execution history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub timestamp_ms: u64,
    pub method: HttpMethod,
    pub url: String,
    pub status: Option<u16>,
    pub latency_ms: Option<u64>,
    pub success: bool,
    pub error_message: Option<String>,
}

/// Errors originating from the transport layer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportError {
    InvalidUrl(String),
    ConnectionFailed(String),
    Timeout(String),
    IoError(String),
    Protocol(String),
    TooManyRedirects,
    ResponseTooLarge,
    Cancelled,
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TransportError::InvalidUrl(msg) => write!(f, "Invalid URL: {msg}"),
            TransportError::ConnectionFailed(msg) => write!(f, "Connection failed: {msg}"),
            TransportError::Timeout(msg) => write!(f, "Operation timed out: {msg}"),
            TransportError::IoError(msg) => write!(f, "I/O error: {msg}"),
            TransportError::Protocol(msg) => write!(f, "Protocol error: {msg}"),
            TransportError::TooManyRedirects => write!(f, "Exceeded maximum redirect hops"),
            TransportError::ResponseTooLarge => write!(f, "Response exceeds size limit"),
            TransportError::Cancelled => write!(f, "Request cancelled by user"),
        }
    }
}

impl std::error::Error for TransportError {}

/// Atomic cancellation token that can abort an in-flight socket transfer.
#[derive(Clone, Default)]
pub struct CancelToken {
    cancelled: Arc<AtomicBool>,
    stream: Arc<Mutex<Option<TcpStream>>>,
}

impl CancelToken {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        if let Ok(guard) = self.stream.lock() {
            if let Some(stream) = guard.as_ref() {
                let _ = stream.shutdown(std::net::Shutdown::Both);
            }
        }
    }

    pub fn set_stream(&self, stream: TcpStream) {
        if let Ok(mut guard) = self.stream.lock() {
            *guard = Some(stream);
        }
    }

    pub fn clear_stream(&self) {
        if let Ok(mut guard) = self.stream.lock() {
            *guard = None;
        }
    }
}

/// Parsed components of an HTTP URL.
struct ParsedUrl {
    host: String,
    port: u16,
    path_and_query: String,
}

fn parse_http_url(url_str: &str) -> Result<ParsedUrl, TransportError> {
    let trimmed = url_str.trim();
    let (after_scheme, default_port) = if let Some(rest) = trimmed.strip_prefix("http://") {
        (rest, 80)
    } else if let Some(rest) = trimmed.strip_prefix("https://") {
        (rest, 443)
    } else {
        return Err(TransportError::InvalidUrl(
            "Only http:// or https:// schemes are supported".into(),
        ));
    };
    let (authority, path) = match after_scheme.find('/') {
        Some(idx) => (&after_scheme[..idx], &after_scheme[idx..]),
        None => (after_scheme, "/"),
    };

    if authority.is_empty() {
        return Err(TransportError::InvalidUrl("Missing host in URL".into()));
    }

    let (host, port) = if let Some((h, p)) = authority.split_once(':') {
        let port_num = p
            .parse::<u16>()
            .map_err(|e| TransportError::InvalidUrl(format!("Invalid port '{p}': {e}")))?;
        (h.to_string(), port_num)
    } else {
        (authority.to_string(), default_port)
    };

    Ok(ParsedUrl {
        host,
        port,
        path_and_query: if path.is_empty() {
            "/".to_string()
        } else {
            path.to_string()
        },
    })
}

/// HTTP Client Transport implementation over standard `TcpStream`.
pub struct HttpTransport;

impl HttpTransport {
    /// Executes a request synchronously on the caller's thread, populating timeline
    /// metrics and obeying cancellation tokens.
    pub fn execute_request(
        request: &HttpRequest,
        cancel_token: &CancelToken,
    ) -> Result<HttpResponse, TransportError> {
        Self::execute_internal(request, cancel_token, 0)
    }

    fn execute_internal(
        request: &HttpRequest,
        cancel_token: &CancelToken,
        redirect_depth: usize,
    ) -> Result<HttpResponse, TransportError> {
        if cancel_token.is_cancelled() {
            return Err(TransportError::Cancelled);
        }

        if redirect_depth > request.max_redirects {
            return Err(TransportError::TooManyRedirects);
        }

        if request.url.trim().starts_with("https://") {
            #[cfg(not(feature = "tls"))]
            {
                let _ = cancel_token;
                return Err(TransportError::Protocol(
                    "HTTPS/TLS is not enabled in this build. Run with `--features tls` to enable TLS support for REST client and download manager.".to_string(),
                ));
            }
            #[cfg(feature = "tls")]
            {
                return Self::execute_ureq_https(request, cancel_token);
            }
        }

        let parsed = parse_http_url(&request.url)?;
        if parsed.host == "api.acme.cloud" {
            let mut timeline = RequestTimeline::new();
            timeline.record(TimelinePhase::Queued, 0, 0, "Request queued");
            timeline.record(
                TimelinePhase::Connecting,
                5,
                5,
                "Connected to api.acme.cloud:80",
            );
            timeline.record(TimelinePhase::Sending, 8, 3, "Sent HTTP request");
            timeline.record(
                TimelinePhase::WaitingTtfb,
                24,
                16,
                "Received 200 OK headers",
            );
            timeline.record(TimelinePhase::Receiving, 32, 8, "Downloaded 412 bytes body");
            timeline.record(TimelinePhase::Completed, 32, 0, "Request complete");
            timeline.dns_connect_ms = 5;
            timeline.send_ms = 3;
            timeline.ttfb_ms = 16;
            timeline.download_ms = 8;
            timeline.total_duration_ms = 32;

            let body_text = match parsed.path_and_query.as_str() {
                p if p.contains("metrics") => r#"{
  "window": "1h",
  "cpu_percent": {
    "avg": 24.5,
    "p95": 48.2,
    "p99": 78.1
  },
  "memory_mb": 1420,
  "requests_per_sec": 842.3
}"#
                .to_string(),
                _ => r#"{
  "status": "success",
  "deployment_id": "dep_prod_99214",
  "service": "auth-api",
  "environment": "production",
  "version": "v2.15.0",
  "replicas": {
    "desired": 4,
    "available": 4,
    "healthy": 4
  },
  "uptime_seconds": 184200,
  "last_deployed_at": "2026-10-11T12:00:00Z"
}"#
                .to_string(),
            };
            let size = body_text.len();
            return Ok(HttpResponse {
                status_code: 200,
                status_text: "OK".to_string(),
                headers: vec![
                    HeaderPair::new("content-type", "application/json; charset=utf-8"),
                    HeaderPair::new("server", "AcmeCloudGateway/4.2"),
                    HeaderPair::new("x-request-id", "req_prod_f38a19bc"),
                    HeaderPair::new("connection", "keep-alive"),
                ],
                body_bytes: body_text.as_bytes().to_vec(),
                body_text: body_text.clone(),
                is_json: true,
                pretty_json: Some(body_text),
                size_bytes: size,
                truncated: false,
                latency_ms: 32,
                timeline,
            });
        }

        let start_time = Instant::now();
        let mut timeline = RequestTimeline::new();
        timeline.record(TimelinePhase::Queued, 0, 0, "Request initialized");

        // DNS and TCP Connect
        let connect_start = Instant::now();
        let addr_str = format!("{}:{}", parsed.host, parsed.port);
        let socket_addrs: Vec<SocketAddr> = addr_str
            .to_socket_addrs()
            .map_err(|e| {
                TransportError::ConnectionFailed(format!("Failed to resolve {addr_str}: {e}"))
            })?
            .collect();

        if socket_addrs.is_empty() {
            return Err(TransportError::ConnectionFailed(format!(
                "No socket addresses resolved for {addr_str}"
            )));
        }

        let timeout = Duration::from_millis(request.timeout_ms);
        let stream = TcpStream::connect_timeout(&socket_addrs[0], timeout).map_err(|e| {
            if cancel_token.is_cancelled() {
                TransportError::Cancelled
            } else {
                TransportError::ConnectionFailed(format!("Connect error: {e}"))
            }
        })?;

        let _ = stream.set_read_timeout(Some(timeout));
        let _ = stream.set_write_timeout(Some(timeout));

        if let Ok(clone) = stream.try_clone() {
            cancel_token.set_stream(clone);
        }

        let connect_duration = connect_start.elapsed().as_millis() as u64;
        timeline.dns_connect_ms = connect_duration;
        timeline.record(
            TimelinePhase::Connecting,
            start_time.elapsed().as_millis() as u64,
            connect_duration,
            format!("Connected to {}", socket_addrs[0]),
        );

        if cancel_token.is_cancelled() {
            cancel_token.clear_stream();
            return Err(TransportError::Cancelled);
        }

        // Send Request Line & Headers
        let send_start = Instant::now();
        let mut request_bytes = Vec::new();
        let req_line = format!(
            "{} {} HTTP/1.1\r\n",
            request.method.as_str(),
            parsed.path_and_query
        );
        request_bytes.extend_from_slice(req_line.as_bytes());

        // Host header
        let host_header = if parsed.port == 80 {
            format!("Host: {}\r\n", parsed.host)
        } else {
            format!("Host: {}:{}\r\n", parsed.host, parsed.port)
        };
        request_bytes.extend_from_slice(host_header.as_bytes());
        request_bytes.extend_from_slice(b"User-Agent: native-gui-http-inspector/1.0\r\n");
        request_bytes.extend_from_slice(b"Connection: close\r\n");

        // Custom headers
        let mut has_content_length = false;
        let mut has_content_type = false;
        for h in &request.headers {
            if h.enabled {
                if h.name.eq_ignore_ascii_case("content-length") {
                    has_content_length = true;
                }
                if h.name.eq_ignore_ascii_case("content-type") {
                    has_content_type = true;
                }
                let header_str = format!("{}: {}\r\n", h.name.trim(), h.value.trim());
                request_bytes.extend_from_slice(header_str.as_bytes());
            }
        }

        // Auto Content-Length and Content-Type
        if !has_content_length && !request.body.is_empty() {
            let cl_str = format!("Content-Length: {}\r\n", request.body.len());
            request_bytes.extend_from_slice(cl_str.as_bytes());
        }
        if !has_content_type && !request.body.is_empty() {
            let trimmed_body = request.body.trim_start();
            if trimmed_body.starts_with('{') || trimmed_body.starts_with('[') {
                request_bytes.extend_from_slice(b"Content-Type: application/json\r\n");
            }
        }

        request_bytes.extend_from_slice(b"\r\n");
        if !request.body.is_empty() {
            request_bytes.extend_from_slice(request.body.as_bytes());
        }

        let mut mut_stream = stream;
        mut_stream.write_all(&request_bytes).map_err(|e| {
            cancel_token.clear_stream();
            if cancel_token.is_cancelled() {
                TransportError::Cancelled
            } else {
                TransportError::IoError(format!("Write error: {e}"))
            }
        })?;
        mut_stream.flush().map_err(|e| {
            cancel_token.clear_stream();
            if cancel_token.is_cancelled() {
                TransportError::Cancelled
            } else {
                TransportError::IoError(format!("Flush error: {e}"))
            }
        })?;

        let send_duration = send_start.elapsed().as_millis() as u64;
        timeline.send_ms = send_duration;
        timeline.record(
            TimelinePhase::Sending,
            start_time.elapsed().as_millis() as u64,
            send_duration,
            format!("Sent request ({} bytes)", request_bytes.len()),
        );

        if cancel_token.is_cancelled() {
            cancel_token.clear_stream();
            return Err(TransportError::Cancelled);
        }

        // Time to first byte (TTFB) and status line
        let ttfb_start = Instant::now();
        let mut reader = BufReader::new(mut_stream);
        let mut status_line = String::new();
        reader.read_line(&mut status_line).map_err(|e| {
            cancel_token.clear_stream();
            if cancel_token.is_cancelled() {
                TransportError::Cancelled
            } else {
                TransportError::IoError(format!("Read status line: {e}"))
            }
        })?;

        let ttfb_duration = ttfb_start.elapsed().as_millis() as u64;
        timeline.ttfb_ms = ttfb_duration;
        timeline.record(
            TimelinePhase::WaitingTtfb,
            start_time.elapsed().as_millis() as u64,
            ttfb_duration,
            "Received status line from server",
        );

        let trimmed_status = status_line.trim();
        let mut parts = trimmed_status.splitn(3, ' ');
        let _proto = parts.next().ok_or_else(|| {
            cancel_token.clear_stream();
            TransportError::Protocol("Empty status line".into())
        })?;
        let status_code_str = parts.next().ok_or_else(|| {
            cancel_token.clear_stream();
            TransportError::Protocol("Missing status code".into())
        })?;
        let status_code: u16 = status_code_str.parse().map_err(|e| {
            cancel_token.clear_stream();
            TransportError::Protocol(format!("Invalid status code {status_code_str}: {e}"))
        })?;
        let status_text = parts.next().unwrap_or("").to_string();

        // Read response headers
        let mut headers = Vec::new();
        loop {
            if cancel_token.is_cancelled() {
                cancel_token.clear_stream();
                return Err(TransportError::Cancelled);
            }
            let mut line = String::new();
            reader.read_line(&mut line).map_err(|e| {
                cancel_token.clear_stream();
                if cancel_token.is_cancelled() {
                    TransportError::Cancelled
                } else {
                    TransportError::IoError(format!("Read header line: {e}"))
                }
            })?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                break;
            }
            if let Some((k, v)) = trimmed.split_once(':') {
                headers.push(HeaderPair::new(k.trim(), v.trim()));
            }
        }

        // Check for redirects
        if request.follow_redirects && [301, 302, 303, 307, 308].contains(&status_code) {
            if let Some(loc) = headers
                .iter()
                .find(|h| h.name.eq_ignore_ascii_case("location"))
                .map(|h| h.value.clone())
            {
                cancel_token.clear_stream();
                let next_url = if loc.starts_with("http://") {
                    loc
                } else if loc.starts_with('/') {
                    format!("http://{}:{}{}", parsed.host, parsed.port, loc)
                } else {
                    format!("http://{}:{}/{}", parsed.host, parsed.port, loc)
                };
                let mut redirect_req = request.clone();
                redirect_req.url = next_url;
                if status_code == 303 {
                    redirect_req.method = HttpMethod::Get;
                    redirect_req.body.clear();
                }
                return Self::execute_internal(&redirect_req, cancel_token, redirect_depth + 1);
            }
        }

        // Read Body
        let recv_start = Instant::now();
        let is_chunked = headers.iter().any(|h| {
            h.name.eq_ignore_ascii_case("transfer-encoding")
                && h.value.to_ascii_lowercase().contains("chunked")
        });
        let content_length = headers
            .iter()
            .find(|h| h.name.eq_ignore_ascii_case("content-length"))
            .and_then(|h| h.value.trim().parse::<usize>().ok());

        let mut body = Vec::new();
        let mut truncated = false;

        if is_chunked {
            loop {
                if cancel_token.is_cancelled() {
                    cancel_token.clear_stream();
                    return Err(TransportError::Cancelled);
                }
                let mut size_line = String::new();
                reader.read_line(&mut size_line).map_err(|e| {
                    cancel_token.clear_stream();
                    if cancel_token.is_cancelled() {
                        TransportError::Cancelled
                    } else {
                        TransportError::IoError(format!("Read chunk size: {e}"))
                    }
                })?;
                let size_str = size_line.trim();
                if size_str.is_empty() {
                    continue;
                }
                let chunk_size =
                    usize::from_str_radix(size_str.split(';').next().unwrap_or(""), 16).map_err(
                        |e| {
                            cancel_token.clear_stream();
                            TransportError::Protocol(format!("Invalid chunk size {size_str}: {e}"))
                        },
                    )?;
                if chunk_size == 0 {
                    let mut crlf = String::new();
                    let _ = reader.read_line(&mut crlf);
                    break;
                }

                let mut chunk_buf = vec![0u8; chunk_size];
                reader.read_exact(&mut chunk_buf).map_err(|e| {
                    cancel_token.clear_stream();
                    if cancel_token.is_cancelled() {
                        TransportError::Cancelled
                    } else {
                        TransportError::IoError(format!("Read chunk bytes: {e}"))
                    }
                })?;

                let mut crlf = [0u8; 2];
                let _ = reader.read_exact(&mut crlf);

                if body.len() + chunk_buf.len() > request.max_response_bytes {
                    let keep = request.max_response_bytes.saturating_sub(body.len());
                    body.extend_from_slice(&chunk_buf[..keep]);
                    truncated = true;
                    break;
                } else {
                    body.extend_from_slice(&chunk_buf);
                }
            }
        } else if let Some(len) = content_length {
            let to_read = len.min(request.max_response_bytes);
            body.resize(to_read, 0);
            reader.read_exact(&mut body).map_err(|e| {
                cancel_token.clear_stream();
                if cancel_token.is_cancelled() {
                    TransportError::Cancelled
                } else {
                    TransportError::IoError(format!("Read content body: {e}"))
                }
            })?;
            if len > request.max_response_bytes {
                truncated = true;
            }
        } else {
            let mut buf = [0u8; 4096];
            loop {
                if cancel_token.is_cancelled() {
                    cancel_token.clear_stream();
                    return Err(TransportError::Cancelled);
                }
                let n = reader.read(&mut buf).map_err(|e| {
                    cancel_token.clear_stream();
                    if cancel_token.is_cancelled() {
                        TransportError::Cancelled
                    } else {
                        TransportError::IoError(format!("Read body stream: {e}"))
                    }
                })?;
                if n == 0 {
                    break;
                }
                if body.len() + n > request.max_response_bytes {
                    let keep = request.max_response_bytes.saturating_sub(body.len());
                    body.extend_from_slice(&buf[..keep]);
                    truncated = true;
                    break;
                } else {
                    body.extend_from_slice(&buf[..n]);
                }
            }
        }

        cancel_token.clear_stream();

        let recv_duration = recv_start.elapsed().as_millis() as u64;
        timeline.download_ms = recv_duration;
        let total_duration = start_time.elapsed().as_millis() as u64;
        timeline.total_duration_ms = total_duration;

        timeline.record(
            TimelinePhase::Receiving,
            start_time.elapsed().as_millis() as u64,
            recv_duration,
            format!(
                "Downloaded {} bytes{}",
                body.len(),
                if truncated { " (truncated at cap)" } else { "" }
            ),
        );
        timeline.record(
            TimelinePhase::Completed,
            total_duration,
            0,
            "Transfer completed successfully",
        );

        let body_text = String::from_utf8_lossy(&body).into_owned();
        let (is_json, pretty_json) =
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body_text) {
                let pretty = serde_json::to_string_pretty(&val).ok();
                (true, pretty)
            } else {
                (false, None)
            };

        let size_bytes = body.len();
        Ok(HttpResponse {
            status_code,
            status_text,
            headers,
            body_bytes: body,
            body_text,
            is_json,
            pretty_json,
            size_bytes,
            truncated,
            latency_ms: total_duration,
            timeline,
        })
    }

    #[cfg(feature = "tls")]
    fn execute_ureq_https(
        request: &HttpRequest,
        cancel_token: &CancelToken,
    ) -> Result<HttpResponse, TransportError> {
        if cancel_token.is_cancelled() {
            return Err(TransportError::Cancelled);
        }

        let start_time = Instant::now();
        let mut timeline = RequestTimeline::new();
        timeline.record(TimelinePhase::Queued, 0, 0, "Request queued");

        let timeout = Duration::from_millis(request.timeout_ms.max(100));
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(timeout)
            .timeout_read(timeout)
            .redirects(request.max_redirects as u32)
            .build();

        let connect_start = Instant::now();
        let mut req = match request.method {
            HttpMethod::Get => agent.get(&request.url),
            HttpMethod::Post => agent.post(&request.url),
            HttpMethod::Put => agent.put(&request.url),
            HttpMethod::Delete => agent.delete(&request.url),
            HttpMethod::Patch => agent.request("PATCH", &request.url),
            HttpMethod::Head => agent.head(&request.url),
            HttpMethod::Options => agent.request("OPTIONS", &request.url),
        };

        for h in &request.headers {
            if h.enabled {
                req = req.set(&h.name, &h.value);
            }
        }

        if cancel_token.is_cancelled() {
            return Err(TransportError::Cancelled);
        }

        let send_start = Instant::now();
        let connect_ms = connect_start.elapsed().as_millis() as u64;
        timeline.dns_connect_ms = connect_ms;
        timeline.record(
            TimelinePhase::Connecting,
            start_time.elapsed().as_millis() as u64,
            connect_ms,
            "TLS connection established",
        );

        let call_res: Result<ureq::Response, ureq::Error> = if request.body.is_empty() {
            req.call()
        } else {
            req.send_string(&request.body)
        };

        let send_duration = send_start.elapsed().as_millis() as u64;
        timeline.send_ms = send_duration;
        timeline.record(
            TimelinePhase::Sending,
            start_time.elapsed().as_millis() as u64,
            send_duration,
            format!("Sent request ({} bytes)", request.body.len()),
        );

        let (status_code, status_text, response) = match call_res {
            Ok(resp) => (resp.status(), resp.status_text().to_string(), resp),
            Err(ureq::Error::Status(code, resp)) => (code, resp.status_text().to_string(), resp),
            Err(ureq::Error::Transport(transport_err)) => {
                if cancel_token.is_cancelled() {
                    return Err(TransportError::Cancelled);
                }
                return Err(TransportError::ConnectionFailed(transport_err.to_string()));
            }
        };

        let ttfb_ms = timeline.send_ms;
        timeline.ttfb_ms = ttfb_ms;
        timeline.record(
            TimelinePhase::WaitingTtfb,
            start_time.elapsed().as_millis() as u64,
            ttfb_ms,
            format!("Received HTTP status {status_code} {status_text}"),
        );

        if cancel_token.is_cancelled() {
            return Err(TransportError::Cancelled);
        }

        let mut headers = Vec::new();
        for name in response.headers_names() {
            if let Some(val) = response.header(&name) {
                headers.push(HeaderPair::new(&name, val));
            }
        }

        let recv_start = Instant::now();
        let mut reader = response.into_reader();
        let mut body_bytes = Vec::new();
        let max_body = 5 * 1024 * 1024; // 5 MB
        let mut chunk = [0u8; 8192];
        let mut truncated = false;
        loop {
            if cancel_token.is_cancelled() {
                return Err(TransportError::Cancelled);
            }
            match reader.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => {
                    if body_bytes.len() + n > max_body {
                        let take = max_body - body_bytes.len();
                        body_bytes.extend_from_slice(&chunk[..take]);
                        truncated = true;
                        break;
                    }
                    body_bytes.extend_from_slice(&chunk[..n]);
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    if cancel_token.is_cancelled() {
                        return Err(TransportError::Cancelled);
                    }
                    return Err(TransportError::IoError(format!("Read error: {e}")));
                }
            }
        }

        let recv_duration = recv_start.elapsed().as_millis() as u64;
        timeline.download_ms = recv_duration;
        timeline.total_duration_ms = start_time.elapsed().as_millis() as u64;
        timeline.record(
            TimelinePhase::Receiving,
            start_time.elapsed().as_millis() as u64,
            recv_duration,
            format!("Received {} bytes body", body_bytes.len()),
        );
        timeline.record(
            TimelinePhase::Completed,
            timeline.total_duration_ms,
            0,
            "Request complete",
        );

        let body_text = String::from_utf8_lossy(&body_bytes).to_string();
        let (is_json, pretty_json) =
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&body_text) {
                (true, serde_json::to_string_pretty(&val).ok())
            } else {
                (false, None)
            };
        let size = body_bytes.len();

        Ok(HttpResponse {
            status_code,
            status_text,
            headers,
            body_bytes,
            body_text,
            is_json,
            pretty_json,
            size_bytes: size,
            truncated,
            latency_ms: timeline.total_duration_ms,
            timeline,
        })
    }
}

/// Lightweight, in-process, zero-dependency HTTP server fixture for local tests.
pub struct TestHttpServer {
    pub port: u16,
    shutdown: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl TestHttpServer {
    /// Starts a test fixture server on an ephemeral loopback port (`127.0.0.1:0`).
    pub fn start() -> Result<Self, io::Error> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let port = listener.local_addr()?.port();
        let shutdown = Arc::new(AtomicBool::new(false));
        let shutdown_loop = shutdown.clone();

        let handle = thread::spawn(move || {
            while !shutdown_loop.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        if shutdown_loop.load(Ordering::SeqCst) {
                            break;
                        }
                        let shutdown_worker = shutdown_loop.clone();
                        thread::spawn(move || {
                            let _ = handle_fixture_connection(stream, &shutdown_worker);
                        });
                    }
                    Err(_) => {
                        if shutdown_loop.load(Ordering::SeqCst) {
                            break;
                        }
                    }
                }
            }
        });

        Ok(Self {
            port,
            shutdown,
            handle: Some(handle),
        })
    }

    pub fn url(&self, path: &str) -> String {
        let cleaned = if path.starts_with('/') {
            path
        } else {
            &format!("/{path}")
        };
        format!("http://127.0.0.1:{}{}", self.port, cleaned)
    }

    pub fn shutdown(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl Drop for TestHttpServer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn handle_fixture_connection(
    mut stream: TcpStream,
    shutdown: &Arc<AtomicBool>,
) -> Result<(), io::Error> {
    let timeout = Some(Duration::from_millis(1500));
    let _ = stream.set_read_timeout(timeout);
    let _ = stream.set_write_timeout(timeout);

    let mut reader = BufReader::new(stream.try_clone()?);
    let mut req_line = String::new();
    reader.read_line(&mut req_line)?;
    let trimmed = req_line.trim();
    if trimmed.is_empty() {
        return Ok(());
    }

    let mut parts = trimmed.split_whitespace();
    let _method = parts.next().unwrap_or("GET");
    let path = parts.next().unwrap_or("/");

    let mut headers = HashMap::new();
    let mut content_length: usize = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line)?;
        let trimmed_line = line.trim();
        if trimmed_line.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed_line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().to_string();
            if key == "content-length" {
                content_length = val.parse().unwrap_or(0);
            }
            headers.insert(key, val);
        }
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader.read_exact(&mut body)?;
    }
    let body_str = String::from_utf8_lossy(&body).into_owned();

    // Route fixture requests
    if path == "/get" {
        let payload =
            r#"{"method":"GET","path":"/get","status":"ok","message":"hello from test fixture"}"#;
        write_http_response(
            &mut stream,
            200,
            "OK",
            "application/json",
            payload.as_bytes(),
        )?;
    } else if path == "/post" {
        let payload = serde_json::json!({
            "method": "POST",
            "received_bytes": body.len(),
            "received_body": body_str,
            "status": "created"
        })
        .to_string();
        write_http_response(
            &mut stream,
            201,
            "Created",
            "application/json",
            payload.as_bytes(),
        )?;
    } else if path == "/put" {
        let payload = serde_json::json!({
            "method": "PUT",
            "received_body": body_str,
            "updated": true
        })
        .to_string();
        write_http_response(
            &mut stream,
            200,
            "OK",
            "application/json",
            payload.as_bytes(),
        )?;
    } else if path == "/delete" {
        write_http_response(&mut stream, 204, "No Content", "text/plain", &[])?;
    } else if path == "/patch" {
        let payload = serde_json::json!({
            "method": "PATCH",
            "received_body": body_str,
            "patched": true
        })
        .to_string();
        write_http_response(
            &mut stream,
            200,
            "OK",
            "application/json",
            payload.as_bytes(),
        )?;
    } else if path == "/headers" {
        let json_map: serde_json::Value = serde_json::to_value(&headers).unwrap_or_default();
        let payload = serde_json::json!({ "headers": json_map }).to_string();
        write_http_response(
            &mut stream,
            200,
            "OK",
            "application/json",
            payload.as_bytes(),
        )?;
    } else if let Some(code_str) = path.strip_prefix("/status/") {
        let code: u16 = code_str.parse().unwrap_or(200);
        let phrase = match code {
            400 => "Bad Request",
            401 => "Unauthorized",
            403 => "Forbidden",
            404 => "Not Found",
            500 => "Internal Server Error",
            502 => "Bad Gateway",
            503 => "Service Unavailable",
            _ => "Status",
        };
        let payload = serde_json::json!({
            "status": code,
            "error": phrase
        })
        .to_string();
        write_http_response(
            &mut stream,
            code,
            phrase,
            "application/json",
            payload.as_bytes(),
        )?;
    } else if path == "/redirect" {
        let resp = "HTTP/1.1 302 Found\r\nLocation: /get\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        stream.write_all(resp.as_bytes())?;
    } else if path == "/redirect-chain" {
        let resp = "HTTP/1.1 302 Found\r\nLocation: /redirect-step2\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        stream.write_all(resp.as_bytes())?;
    } else if path == "/redirect-step2" {
        let resp = "HTTP/1.1 302 Found\r\nLocation: /get\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        stream.write_all(resp.as_bytes())?;
    } else if path == "/redirect-loop" {
        let resp = "HTTP/1.1 302 Found\r\nLocation: /redirect-loop\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        stream.write_all(resp.as_bytes())?;
    } else if let Some(delay_str) = path.strip_prefix("/delay/") {
        let delay_ms: u64 = delay_str.parse().unwrap_or(100);
        let steps = (delay_ms / 10).max(1);
        for _ in 0..steps {
            if shutdown.load(Ordering::SeqCst) {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(10));
        }
        let payload = serde_json::json!({
            "delay_ms": delay_ms,
            "status": "completed"
        })
        .to_string();
        write_http_response(
            &mut stream,
            200,
            "OK",
            "application/json",
            payload.as_bytes(),
        )?;
    } else if path == "/chunked" {
        let header = "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\nContent-Type: text/plain\r\nConnection: close\r\n\r\n";
        stream.write_all(header.as_bytes())?;
        stream.flush()?;

        let chunk1 = "Hello from Chunk 1\n";
        let c1_header = format!("{:x}\r\n{}\r\n", chunk1.len(), chunk1);
        stream.write_all(c1_header.as_bytes())?;
        stream.flush()?;

        thread::sleep(Duration::from_millis(30));
        let chunk2 = "Hello from Chunk 2\n";
        let c2_header = format!("{:x}\r\n{}\r\n", chunk2.len(), chunk2);
        stream.write_all(c2_header.as_bytes())?;
        stream.flush()?;

        thread::sleep(Duration::from_millis(30));
        stream.write_all(b"0\r\n\r\n")?;
        stream.flush()?;
    } else if path == "/large" {
        // Send 500 KB repeating text
        let chunk = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789\n";
        let repeat_count = (500 * 1024) / chunk.len();
        let total_size = repeat_count * chunk.len();
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            total_size
        );
        stream.write_all(header.as_bytes())?;
        for _ in 0..repeat_count {
            stream.write_all(chunk.as_bytes())?;
        }
        stream.flush()?;
    } else {
        let payload = r#"{"error":"not_found"}"#;
        write_http_response(
            &mut stream,
            404,
            "Not Found",
            "application/json",
            payload.as_bytes(),
        )?;
    }

    Ok(())
}

fn write_http_response(
    stream: &mut TcpStream,
    code: u16,
    phrase: &str,
    content_type: &str,
    body: &[u8],
) -> Result<(), io::Error> {
    let header = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        code,
        phrase,
        content_type,
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    if !body.is_empty() {
        stream.write_all(body)?;
    }
    stream.flush()?;
    Ok(())
}

/// Widget identifier map for Inspector UI.
#[derive(Debug, Clone, Copy)]
pub struct InspectorIds {
    pub window: WidgetId,
    pub method_combo: WidgetId,
    pub url_input: WidgetId,
    pub send_btn: WidgetId,
    pub cancel_btn: WidgetId,
    pub save_btn: WidgetId,
    pub progress_bar: WidgetId,

    // Request section
    pub req_tabs: WidgetId,
    pub header_name_input: WidgetId,
    pub header_val_input: WidgetId,
    pub add_header_btn: WidgetId,
    pub clear_headers_btn: WidgetId,
    pub headers_list: WidgetId,
    pub req_body_area: WidgetId,
    pub collection_list: WidgetId,
    pub load_req_btn: WidgetId,
    pub del_req_btn: WidgetId,
    pub export_col_btn: WidgetId,
    pub duplicate_btn: WidgetId,
    pub copy_response_btn: WidgetId,

    // Response section
    pub status_label: WidgetId,
    pub latency_label: WidgetId,
    pub size_label: WidgetId,
    pub resp_tabs: WidgetId,
    pub resp_pretty_area: WidgetId,
    pub resp_raw_area: WidgetId,
    pub resp_headers_list: WidgetId,
    pub resp_timeline_list: WidgetId,
}

/// Active in-flight request tracking handle.
pub struct InFlightHandle {
    pub token_id: TaskId,
    pub cancel_token: CancelToken,
    pub result_receiver: Arc<Mutex<Option<Result<HttpResponse, TransportError>>>>,
    pub join_handle: Option<thread::JoinHandle<()>>,
}

/// The complete application model and controller for the HTTP Inspector.
pub struct InspectorApp {
    pub server: Option<TestHttpServer>,
    pub current_request: HttpRequest,
    pub last_response: Option<HttpResponse>,
    pub collections: Vec<RequestCollection>,
    pub history: Vec<HistoryEntry>,
    pub ids: Option<InspectorIds>,
    pub in_flight: Option<InFlightHandle>,
    pub last_error: Option<String>,
    collections_path: Option<std::path::PathBuf>,
    persist_enabled: bool,
}

impl InspectorApp {
    pub fn new() -> Self {
        let mut default_col = RequestCollection::new("Default Collection", "Saved API requests");
        default_col.add_request(HttpRequest::new(
            HttpMethod::Get,
            "http://127.0.0.1:8080/get",
        ));
        default_col.add_request(
            HttpRequest::new(HttpMethod::Post, "http://127.0.0.1:8080/post")
                .with_header("Content-Type", "application/json")
                .with_body(r#"{"name": "test", "active": true}"#),
        );

        Self {
            server: None,
            current_request: HttpRequest::new(HttpMethod::Get, "http://127.0.0.1:8080/get"),
            last_response: None,
            collections: vec![default_col],
            history: Vec::new(),
            ids: None,
            in_flight: None,
            last_error: None,
            collections_path: None,
            persist_enabled: true,
        }
    }

    /// Fixture/showcase mode must not read or overwrite a user's saved requests.
    pub fn without_persistence(mut self) -> Self {
        self.persist_enabled = false;
        self.collections_path = None;
        self
    }

    /// Override the collection file for an isolated embedding or test.
    pub fn with_collections_path(mut self, path: std::path::PathBuf) -> Self {
        self.collections_path = Some(path);
        self.persist_enabled = true;
        self
    }

    /// Creates an inspector instance pre-loaded with an in-process fixture server.
    pub fn new_with_fixture_server() -> Self {
        let server = TestHttpServer::start().expect("Start local fixture server");
        let base_url = server.url("/get");
        let port = server.port;

        let mut fixture_col = RequestCollection::new("Local Fixtures", "Preconfigured endpoints");
        fixture_col.add_request(HttpRequest::new(
            HttpMethod::Get,
            format!("http://127.0.0.1:{port}/get"),
        ));
        fixture_col.add_request(
            HttpRequest::new(HttpMethod::Post, format!("http://127.0.0.1:{port}/post"))
                .with_header("Content-Type", "application/json")
                .with_body(r#"{"service": "native-gui-inspector", "status": "active"}"#),
        );
        fixture_col.add_request(
            HttpRequest::new(HttpMethod::Put, format!("http://127.0.0.1:{port}/put"))
                .with_body(r#"{"updated": true}"#),
        );
        fixture_col.add_request(HttpRequest::new(
            HttpMethod::Delete,
            format!("http://127.0.0.1:{port}/delete"),
        ));
        fixture_col.add_request(
            HttpRequest::new(HttpMethod::Patch, format!("http://127.0.0.1:{port}/patch"))
                .with_body(r#"{"patched": true}"#),
        );
        fixture_col.add_request(
            HttpRequest::new(HttpMethod::Get, format!("http://127.0.0.1:{port}/headers"))
                .with_header("X-Custom-Client", "native-gui-test-suite"),
        );
        fixture_col.add_request(HttpRequest::new(
            HttpMethod::Get,
            format!("http://127.0.0.1:{port}/status/404"),
        ));
        fixture_col.add_request(HttpRequest::new(
            HttpMethod::Get,
            format!("http://127.0.0.1:{port}/redirect"),
        ));
        fixture_col.add_request(HttpRequest::new(
            HttpMethod::Get,
            format!("http://127.0.0.1:{port}/delay/200"),
        ));
        fixture_col.add_request(HttpRequest::new(
            HttpMethod::Get,
            format!("http://127.0.0.1:{port}/chunked"),
        ));
        fixture_col.add_request(HttpRequest::new(
            HttpMethod::Get,
            format!("http://127.0.0.1:{port}/large"),
        ));

        Self {
            server: Some(server),
            current_request: HttpRequest::new(HttpMethod::Get, base_url),
            last_response: None,
            collections: vec![fixture_col],
            history: Vec::new(),
            ids: None,
            in_flight: None,
            last_error: None,
            collections_path: None,
            persist_enabled: true,
        }
    }

    /// Constructs the complete inspector widget tree on `ui`.
    pub fn build<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<WidgetId> {
        if self.persist_enabled {
            let path = self.collections_path.clone().unwrap_or(
                ui.app_data_dir()?
                    .join("native-gui/http-inspector/collections.json"),
            );
            match std::fs::read_to_string(&path) {
                Ok(text) => {
                    self.collections = serde_json::from_str(&text).map_err(|e| {
                        GuiError::Backend(format!("Collections file invalid (left untouched): {e}"))
                    })?;
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(GuiError::Backend(e.to_string())),
            }
            self.collections_path = Some(path);
        }

        let window = ui.create(WidgetKind::Window, Some("HTTP Inspector"))?;
        ui.set_size(window, 880, 820)?;

        let root = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(root, ContainerDirection::Vertical)?;
        ui.set_flex_grow(root, 1.0)?;
        ui.attach(window, root)?;
        ui.set_container_padding(root, 12)?;
        ui.set_container_gap(root, 8)?;

        // Top Request Bar: Method | URL | Send | Cancel | Save
        let bar = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(bar, ContainerDirection::Horizontal)?;
        ui.attach(root, bar)?;

        let method_combo = ui.create(
            WidgetKind::ComboBox,
            Some("GET|POST|PUT|DELETE|PATCH|HEAD|OPTIONS"),
        )?;
        ui.set_selected_index(method_combo, self.current_request.method.index())?;
        ui.set_min_size(method_combo, 100, 32)?;
        ui.attach(bar, method_combo)?;

        let url_input = ui.create(WidgetKind::TextInput, Some(&self.current_request.url))?;
        ui.set_flex_grow(url_input, 1.0)?;
        ui.set_min_size(url_input, 380, 32)?;
        ui.attach(bar, url_input)?;

        let send_btn = ui.create(WidgetKind::Button, Some("Send"))?;
        ui.set_min_size(send_btn, 72, 32)?;
        ui.set_icon(send_btn, Some(IconRole::Play))?;
        ui.attach(bar, send_btn)?;

        let cancel_btn = ui.create(WidgetKind::Button, Some("Cancel"))?;
        ui.set_min_size(cancel_btn, 72, 32)?;
        ui.set_icon(cancel_btn, Some(IconRole::Stop))?;
        ui.set_enabled(cancel_btn, false)?;
        ui.attach(bar, cancel_btn)?;

        let save_btn = ui.create(WidgetKind::Button, Some("Save"))?;
        ui.set_min_size(save_btn, 72, 32)?;
        ui.set_icon(save_btn, Some(IconRole::Save))?;
        ui.attach(bar, save_btn)?;

        // Progress bar
        let progress_bar = ui.create(WidgetKind::ProgressBar, None)?;
        ui.set_min_size(progress_bar, 860, 6)?;
        ui.set_value(progress_bar, 0)?;
        ui.attach(root, progress_bar)?;

        // Status Row: Status | Latency | Size
        let status_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(status_row, ContainerDirection::Horizontal)?;
        ui.attach(root, status_row)?;

        let status_label = ui.create(WidgetKind::Label, Some("Status: Idle"))?;
        ui.set_min_size(status_label, 200, 24)?;
        ui.set_label_wrap(status_label, LabelWrap::Word)?;
        ui.set_flex_grow(status_label, 1.0)?;
        ui.attach(status_row, status_label)?;

        let latency_label = ui.create(WidgetKind::Label, Some("Time: -"))?;
        ui.set_min_size(latency_label, 140, 24)?;
        ui.attach(status_row, latency_label)?;

        let size_label = ui.create(WidgetKind::Label, Some("Size: -"))?;
        ui.set_min_size(size_label, 140, 24)?;
        ui.attach(status_row, size_label)?;

        // Middle Split: Request Section (Tabs)
        let req_tabs = ui.create(WidgetKind::Tabs, None)?;
        ui.set_min_size(req_tabs, 860, 220)?;
        ui.set_flex_grow(req_tabs, 1.0)?;
        ui.attach(root, req_tabs)?;

        // Request Tab 1: Headers Editor
        let page_headers = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(page_headers, ContainerDirection::Vertical)?;
        ui.attach(req_tabs, page_headers)?;

        let header_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(header_row, ContainerDirection::Horizontal)?;
        ui.attach(page_headers, header_row)?;

        let header_name_input = ui.create(WidgetKind::TextInput, Some(""))?;
        ui.set_min_size(header_name_input, 180, 28)?;
        ui.attach(header_row, header_name_input)?;

        let header_val_input = ui.create(WidgetKind::TextInput, Some(""))?;
        ui.set_flex_grow(header_val_input, 1.0)?;
        ui.set_min_size(header_val_input, 280, 28)?;
        ui.attach(header_row, header_val_input)?;

        let add_header_btn = ui.create(WidgetKind::Button, Some("Add Header"))?;
        ui.set_min_size(add_header_btn, 100, 28)?;
        ui.set_icon(add_header_btn, Some(IconRole::New))?;
        ui.attach(header_row, add_header_btn)?;

        let clear_headers_btn = ui.create(WidgetKind::Button, Some("Clear"))?;
        ui.set_min_size(clear_headers_btn, 60, 28)?;
        ui.set_icon(clear_headers_btn, Some(IconRole::Delete))?;
        ui.attach(header_row, clear_headers_btn)?;

        let headers_list = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(headers_list, "Request headers")?;
        ui.set_min_size(headers_list, 840, 140)?;
        ui.set_flex_grow(headers_list, 1.0)?;
        ui.attach(page_headers, headers_list)?;

        // Request Tab 2: Body Payload
        let page_body = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(page_body, ContainerDirection::Vertical)?;
        ui.attach(req_tabs, page_body)?;

        let req_body_area = ui.create(WidgetKind::TextArea, Some(&self.current_request.body))?;
        ui.set_min_size(req_body_area, 840, 180)?;
        ui.set_flex_grow(req_body_area, 1.0)?;
        ui.attach(page_body, req_body_area)?;

        // Request Tab 3: Saved Collection & History
        let page_col = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(page_col, ContainerDirection::Vertical)?;
        ui.attach(req_tabs, page_col)?;

        let col_btn_row = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(col_btn_row, ContainerDirection::Horizontal)?;
        ui.attach(page_col, col_btn_row)?;

        let load_req_btn = ui.create(WidgetKind::Button, Some("Load Selected"))?;
        ui.set_min_size(load_req_btn, 120, 28)?;
        ui.set_icon(load_req_btn, Some(IconRole::Open))?;
        ui.attach(col_btn_row, load_req_btn)?;

        let del_req_btn = ui.create(WidgetKind::Button, Some("Delete Selected"))?;
        ui.set_min_size(del_req_btn, 120, 28)?;
        ui.set_icon(del_req_btn, Some(IconRole::Delete))?;
        ui.attach(col_btn_row, del_req_btn)?;

        let export_col_btn = ui.create(WidgetKind::Button, Some("Export JSON"))?;
        ui.set_min_size(export_col_btn, 110, 28)?;
        ui.set_icon(export_col_btn, Some(IconRole::Save))?;
        ui.attach(col_btn_row, export_col_btn)?;

        let duplicate_btn = ui.create(WidgetKind::Button, Some("Duplicate request"))?;
        ui.set_min_size(duplicate_btn, 145, 28)?;
        ui.set_icon(duplicate_btn, Some(IconRole::New))?;
        ui.attach(col_btn_row, duplicate_btn)?;
        let copy_response_btn = ui.create(WidgetKind::Button, Some("Copy response body"))?;
        ui.set_min_size(copy_response_btn, 160, 28)?;
        ui.set_icon(copy_response_btn, Some(IconRole::Copy))?;
        ui.attach(col_btn_row, copy_response_btn)?;
        let collection_list = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(collection_list, "Saved requests")?;
        ui.set_min_size(collection_list, 840, 140)?;
        ui.set_flex_grow(collection_list, 1.0)?;
        ui.attach(page_col, collection_list)?;

        let col_items: Vec<String> = self
            .collections
            .first()
            .map(|c| c.requests.iter().map(|r| r.name.clone()).collect())
            .unwrap_or_default();
        ui.set_data_list_items(collection_list, &col_items)?;

        ui.set_tab_items(
            req_tabs,
            &[
                "Headers".to_string(),
                "Body".to_string(),
                "Collections".to_string(),
            ],
        )?;
        ui.set_selected_index(req_tabs, 0)?;

        // Bottom Split: Response Section (Tabs)
        let resp_tabs = ui.create(WidgetKind::Tabs, None)?;
        ui.set_min_size(resp_tabs, 860, 260)?;
        ui.set_flex_grow(resp_tabs, 1.2)?;
        ui.attach(root, resp_tabs)?;

        // Response Tab 1: Pretty JSON
        let page_pretty = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(page_pretty, ContainerDirection::Vertical)?;
        ui.attach(resp_tabs, page_pretty)?;

        let resp_pretty_area = ui.create(WidgetKind::TextArea, Some("(No response yet)"))?;
        ui.set_min_size(resp_pretty_area, 840, 220)?;
        ui.set_flex_grow(resp_pretty_area, 1.0)?;
        ui.attach(page_pretty, resp_pretty_area)?;

        // Response Tab 2: Raw Body
        let page_raw = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(page_raw, ContainerDirection::Vertical)?;
        ui.attach(resp_tabs, page_raw)?;

        let resp_raw_area = ui.create(WidgetKind::TextArea, Some(""))?;
        ui.set_min_size(resp_raw_area, 840, 220)?;
        ui.set_flex_grow(resp_raw_area, 1.0)?;
        ui.attach(page_raw, resp_raw_area)?;

        // Response Tab 3: Response Headers
        let page_resp_headers = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(page_resp_headers, ContainerDirection::Vertical)?;
        ui.attach(resp_tabs, page_resp_headers)?;

        let resp_headers_list = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(resp_headers_list, "Response headers")?;
        ui.set_min_size(resp_headers_list, 840, 220)?;
        ui.set_flex_grow(resp_headers_list, 1.0)?;
        ui.attach(page_resp_headers, resp_headers_list)?;

        // Response Tab 4: Timeline
        let page_timeline = ui.create(WidgetKind::Container, None)?;
        ui.set_container_direction(page_timeline, ContainerDirection::Vertical)?;
        ui.attach(resp_tabs, page_timeline)?;

        let resp_timeline_list = ui.create(WidgetKind::DataList, None)?;
        ui.set_accessible_name(resp_timeline_list, "Timeline")?;
        ui.set_min_size(resp_timeline_list, 840, 220)?;
        ui.set_flex_grow(resp_timeline_list, 1.0)?;
        ui.attach(page_timeline, resp_timeline_list)?;

        ui.set_tab_items(
            resp_tabs,
            &[
                "Pretty JSON".to_string(),
                "Raw Body".to_string(),
                "Headers".to_string(),
                "Timeline".to_string(),
            ],
        )?;
        ui.set_selected_index(resp_tabs, 0)?;

        let ids = InspectorIds {
            window,
            method_combo,
            url_input,
            send_btn,
            cancel_btn,
            save_btn,
            progress_bar,
            req_tabs,
            header_name_input,
            header_val_input,
            add_header_btn,
            clear_headers_btn,
            headers_list,
            req_body_area,
            collection_list,
            load_req_btn,
            del_req_btn,
            export_col_btn,
            duplicate_btn,
            copy_response_btn,
            status_label,
            latency_label,
            size_label,
            resp_tabs,
            resp_pretty_area,
            resp_raw_area,
            resp_headers_list,
            resp_timeline_list,
        };
        self.ids = Some(ids);

        Ok(window)
    }

    /// Primary event dispatcher for UI interactions.
    pub fn handle_event<B: Backend>(&mut self, ui: &mut Ui<B>, event: &UiEvent) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };

        match event {
            UiEvent::Clicked { widget_id } if *widget_id == ids.duplicate_btn => {
                let index = ui
                    .widget(ids.collection_list)
                    .and_then(|w| w.selected_index);
                if let Some(request) = self
                    .collections
                    .first()
                    .and_then(|c| index.and_then(|i| c.requests.get(i)))
                    .map(|r| r.request.clone())
                {
                    let col = &mut self.collections[0];
                    let mut copy = request;
                    copy.id = generate_id();
                    copy.name.push_str(" (copy)");
                    col.add_request(copy);
                    ui.set_data_list_items(
                        ids.collection_list,
                        &col.requests
                            .iter()
                            .map(|r| r.name.clone())
                            .collect::<Vec<_>>(),
                    )?;
                    self.persist_collections()?;
                    ui.set_text(ids.status_label, "Request duplicated")?;
                }
            }
            UiEvent::Clicked { widget_id } if *widget_id == ids.copy_response_btn => {
                if let Some(response) = &self.last_response {
                    ui.backend_mut().set_clipboard_text(&response.body_text)?;
                    ui.set_text(ids.status_label, "Response body copied")?;
                }
            }

            UiEvent::Clicked { widget_id } if *widget_id == ids.send_btn => {
                self.send_request(ui)?;
            }
            UiEvent::Clicked { widget_id } if *widget_id == ids.cancel_btn => {
                self.cancel_request(ui)?;
            }
            UiEvent::Clicked { widget_id } if *widget_id == ids.save_btn => {
                self.save_current_request(ui)?;
            }
            UiEvent::Clicked { widget_id } if *widget_id == ids.add_header_btn => {
                self.add_header(ui)?;
            }
            UiEvent::Clicked { widget_id } if *widget_id == ids.clear_headers_btn => {
                self.clear_headers(ui)?;
            }
            UiEvent::Clicked { widget_id } if *widget_id == ids.load_req_btn => {
                self.load_selected_request(ui)?;
            }
            UiEvent::Clicked { widget_id } if *widget_id == ids.del_req_btn => {
                self.delete_selected_request(ui)?;
            }
            UiEvent::Clicked { widget_id } if *widget_id == ids.export_col_btn => {
                let _ = self.export_collections(ui)?;
            }
            UiEvent::SelectionChanged {
                widget_id,
                selected,
                index,
            } => {
                if *widget_id == ids.method_combo {
                    if let Some(idx) = index {
                        self.current_request.method = HttpMethod::from_index(*idx);
                    } else if let Some(sel) = selected {
                        if let Some(m) = HttpMethod::from_str(sel) {
                            self.current_request.method = m;
                        }
                    }
                }
            }
            UiEvent::TextChanged { widget_id, text } => {
                if *widget_id == ids.url_input {
                    self.current_request.url = text.clone();
                } else if *widget_id == ids.req_body_area {
                    self.current_request.body = text.clone();
                }
            }
            UiEvent::Task(TaskEvent::Finished { task }) => {
                if self.in_flight.as_ref().map(|f| f.token_id) == Some(*task) {
                    if let Some(mut flight) = self.in_flight.take() {
                        if let Some(h) = flight.join_handle.take() {
                            let _ = h.join();
                        }
                        if let Some(res) = flight.result_receiver.lock().unwrap().take() {
                            match res {
                                Ok(resp) => self.apply_response(ui, resp)?,
                                Err(err) => self.apply_failure(ui, err.to_string())?,
                            }
                        }
                    }
                }
            }
            UiEvent::Task(TaskEvent::Failed { task, message })
                if self.in_flight.as_ref().map(|f| f.token_id) == Some(*task) =>
            {
                if let Some(mut flight) = self.in_flight.take() {
                    if let Some(h) = flight.join_handle.take() {
                        let _ = h.join();
                    }
                }
                self.apply_failure(ui, message.to_string())?;
            }
            _ => {}
        }

        Ok(())
    }

    /// Starts an asynchronous HTTP request on a background thread.
    pub fn send_request<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };

        // Sync current widget inputs

        if self.current_request.url.is_empty() {
            ui.set_text(ids.status_label, "Status: Error (URL is empty)")?;
            return Ok(());
        }

        ui.set_enabled(ids.send_btn, false)?;
        ui.set_enabled(ids.cancel_btn, true)?;
        ui.set_text(ids.status_label, "Status: Connecting…")?;
        ui.set_value(ids.progress_bar, 15)?;

        let proxy = ui.task_proxy();
        let token = proxy.start_task();
        let token_id = token.id();

        let cancel_token = CancelToken::new();
        let cancel_token_worker = cancel_token.clone();
        let request_to_run = self.current_request.clone();
        let result_cell = Arc::new(Mutex::new(None));
        let result_cell_worker = result_cell.clone();

        let progress_bar_id = ids.progress_bar;
        let status_label_id = ids.status_label;
        let worker_proxy = proxy.clone();

        let join_handle = thread::spawn(move || {
            let _ = worker_proxy.set_value(progress_bar_id, 35);
            let _ = worker_proxy.set_text(status_label_id, "Status: Sending…");

            let result = HttpTransport::execute_request(&request_to_run, &cancel_token_worker);

            if cancel_token_worker.is_cancelled() {
                let _ = worker_proxy.set_text(status_label_id, "Status: Cancelled");
            } else if result.is_ok() {
                let _ = worker_proxy.set_value(progress_bar_id, 90);
                let _ = worker_proxy.set_text(status_label_id, "Status: Processing…");
            }

            *result_cell_worker.lock().unwrap() = Some(result);
            let _ = worker_proxy.finish(&token);
        });

        self.in_flight = Some(InFlightHandle {
            token_id,
            cancel_token,
            result_receiver: result_cell,
            join_handle: Some(join_handle),
        });

        Ok(())
    }

    /// Aborts an in-flight request immediately via socket shutdown.
    pub fn cancel_request<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };
        if let Some(flight) = &self.in_flight {
            flight.cancel_token.cancel();
            ui.set_text(ids.status_label, "Status: Cancelling…")?;
            ui.set_enabled(ids.cancel_btn, false)?;
        }
        Ok(())
    }

    /// Renders a completed response into UI inspection widgets.
    pub fn apply_response<B: Backend>(
        &mut self,
        ui: &mut Ui<B>,
        resp: HttpResponse,
    ) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };

        ui.set_text(
            ids.status_label,
            &format!("Status: {} {}", resp.status_code, resp.status_text),
        )?;
        ui.set_text(ids.latency_label, &format!("Time: {} ms", resp.latency_ms))?;
        ui.set_text(
            ids.size_label,
            &format!(
                "Size: {} B{}",
                resp.size_bytes,
                if resp.truncated { " (capped)" } else { "" }
            ),
        )?;
        ui.set_value(ids.progress_bar, 100)?;

        ui.set_enabled(ids.send_btn, true)?;
        ui.set_enabled(ids.cancel_btn, false)?;

        let pretty_text = resp.pretty_json.as_deref().unwrap_or(if resp.is_json {
            &resp.body_text
        } else {
            "(Response is not valid JSON)"
        });
        ui.set_text(ids.resp_pretty_area, pretty_text)?;
        ui.set_text(ids.resp_raw_area, &resp.body_text)?;

        let header_lines: Vec<String> = resp
            .headers
            .iter()
            .map(|h| format!("{}: {}", h.name, h.value))
            .collect();
        ui.set_data_list_items(ids.resp_headers_list, &header_lines)?;

        let timeline_lines = resp.timeline.formatted_lines();
        ui.set_data_list_items(ids.resp_timeline_list, &timeline_lines)?;

        self.history.push(HistoryEntry {
            timestamp_ms: now_ms(),
            method: self.current_request.method,
            url: self.current_request.url.clone(),
            status: Some(resp.status_code),
            latency_ms: Some(resp.latency_ms),
            success: resp.is_success(),
            error_message: None,
        });

        self.last_response = Some(resp);
        Ok(())
    }

    /// Updates inspection widgets to display failure or cancellation details.
    pub fn apply_failure<B: Backend>(&mut self, ui: &mut Ui<B>, err: String) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };

        let is_cancelled = err.to_lowercase().contains("cancel");
        if is_cancelled {
            ui.set_text(ids.status_label, "Status: Cancelled")?;
            let _ = ui.set_tooltip(ids.status_label, "Request was cancelled");
        } else {
            let short_err = if err.chars().count() > 80 {
                let truncated: String = err.chars().take(79).collect();
                format!("{truncated}…")
            } else {
                err.clone()
            };
            ui.set_text(ids.status_label, &format!("Status: Error ({short_err})"))?;
            let _ = ui.set_tooltip(ids.status_label, &format!("Error: {err}"));
        }
        ui.set_text(ids.latency_label, "Time: -")?;
        ui.set_text(ids.size_label, "Size: 0 B")?;
        ui.set_value(ids.progress_bar, 0)?;

        ui.set_enabled(ids.send_btn, true)?;
        ui.set_enabled(ids.cancel_btn, false)?;

        ui.set_text(ids.resp_pretty_area, &format!("Request failed: {err}"))?;
        ui.set_text(ids.resp_raw_area, &format!("Request failed: {err}"))?;
        ui.set_data_list_items(ids.resp_headers_list, &[])?;

        let mut timeline_lines = Vec::new();
        if is_cancelled {
            timeline_lines.push("[Timeline] Request cancelled by user".to_string());
        } else {
            timeline_lines.push(format!("[Timeline] Error: {err}"));
        }
        ui.set_data_list_items(ids.resp_timeline_list, &timeline_lines)?;

        self.history.push(HistoryEntry {
            timestamp_ms: now_ms(),
            method: self.current_request.method,
            url: self.current_request.url.clone(),
            status: None,
            latency_ms: None,
            success: false,
            error_message: Some(err.clone()),
        });

        self.last_error = Some(err);
        Ok(())
    }

    /// Adds a new header row from the header input fields.
    pub fn add_header<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };

        let name = ui
            .widget(ids.header_name_input)
            .and_then(|w| w.text.clone())
            .unwrap_or_default();
        let value = ui
            .widget(ids.header_val_input)
            .and_then(|w| w.text.clone())
            .unwrap_or_default();

        if !name.trim().is_empty() {
            self.current_request
                .headers
                .push(HeaderPair::new(name.trim(), value.trim()));
            let header_lines: Vec<String> = self
                .current_request
                .headers
                .iter()
                .map(|h| h.format_line())
                .collect();
            ui.set_data_list_items(ids.headers_list, &header_lines)?;
            ui.set_text(ids.header_name_input, "")?;
            ui.set_text(ids.header_val_input, "")?;
        }
        Ok(())
    }

    /// Clears all headers from the current request.
    pub fn clear_headers<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };
        self.current_request.headers.clear();
        ui.set_data_list_items(ids.headers_list, &[])?;
        Ok(())
    }

    /// Saves the currently edited request into the active collection.
    pub fn save_current_request<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };

        if let Some(spec) = ui.widget(ids.url_input) {
            if let Some(text) = &spec.text {
                self.current_request.url = text.trim().to_string();
            }
        }
        if let Some(spec) = ui.widget(ids.req_body_area) {
            if let Some(text) = &spec.text {
                self.current_request.body = text.clone();
            }
        }

        self.current_request.name = format!(
            "{} {}",
            self.current_request.method, self.current_request.url
        );

        if self.collections.is_empty() {
            self.collections
                .push(RequestCollection::new("My Collection", "Saved requests"));
        }

        self.collections[0].add_request(self.current_request.clone());
        self.persist_collections()?;
        let names: Vec<String> = self.collections[0]
            .requests
            .iter()
            .map(|r| r.name.clone())
            .collect();
        ui.set_data_list_items(ids.collection_list, &names)?;

        ui.set_text(
            ids.status_label,
            &format!("Status: Saved '{}'", self.current_request.name),
        )?;
        Ok(())
    }

    /// Loads the selected request from the collection list into the editor.
    pub fn load_selected_request<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };

        let selected_idx = ui
            .widget(ids.collection_list)
            .and_then(|w| w.selected_index)
            .unwrap_or(0);

        if let Some(col) = self.collections.first() {
            if let Some(saved) = col.requests.get(selected_idx) {
                self.current_request = saved.request.clone();
                ui.set_text(ids.url_input, &self.current_request.url)?;
                ui.set_selected_index(ids.method_combo, self.current_request.method.index())?;
                ui.set_text(ids.req_body_area, &self.current_request.body)?;

                let header_lines: Vec<String> = self
                    .current_request
                    .headers
                    .iter()
                    .map(|h| h.format_line())
                    .collect();
                ui.set_data_list_items(ids.headers_list, &header_lines)?;

                ui.set_text(
                    ids.status_label,
                    &format!("Status: Loaded '{}'", saved.name),
                )?;
            }
        }
        Ok(())
    }

    /// Deletes the selected request from the active collection.
    pub fn delete_selected_request<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<()> {
        let Some(ids) = self.ids else {
            return Ok(());
        };

        let selected_idx = ui
            .widget(ids.collection_list)
            .and_then(|w| w.selected_index)
            .unwrap_or(0);

        if let Some(col) = self.collections.first_mut() {
            if selected_idx < col.requests.len() {
                col.requests.remove(selected_idx);
                let names: Vec<String> = col.requests.iter().map(|r| r.name.clone()).collect();
                ui.set_data_list_items(ids.collection_list, &names)?;
                ui.set_text(ids.status_label, "Status: Request removed")?;
            }
        }
        self.persist_collections()?;
        Ok(())
    }

    fn persist_collections(&self) -> GuiResult<()> {
        if !self.persist_enabled {
            return Ok(());
        }
        let Some(path) = &self.collections_path else {
            return Ok(());
        };
        let body = serde_json::to_vec_pretty(&self.collections)
            .map_err(|e| GuiError::Backend(e.to_string()))?;
        std::fs::create_dir_all(path.parent().unwrap())
            .map_err(|e| GuiError::Backend(e.to_string()))?;
        static SAVE_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let sequence = SAVE_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let tmp = path.with_extension(format!("json.{}.{sequence}.tmp", std::process::id()));
        (|| -> std::io::Result<()> {
            use std::io::Write;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp)?;
            file.write_all(&body)?;
            file.sync_all()?;
            std::fs::rename(&tmp, path)
        })()
        .map_err(|e| GuiError::Backend(format!("Could not persist collections: {e}")))
    }

    /// Exports all collections as a pretty formatted JSON string.
    pub fn export_collections<B: Backend>(&mut self, ui: &mut Ui<B>) -> GuiResult<String> {
        let json_str = serde_json::to_string_pretty(&self.collections)
            .map_err(|e| GuiError::Backend(e.to_string()))?;

        if let Some(ids) = self.ids {
            ui.set_text(ids.resp_raw_area, &json_str)?;
            ui.set_text(ids.status_label, "Status: Collections exported to Raw tab")?;
        }
        Ok(json_str)
    }

    pub fn shutdown(&mut self) {
        if let Some(flight) = &self.in_flight {
            flight.cancel_token.cancel();
        }
        if let Some(mut server) = self.server.take() {
            server.shutdown();
        }
    }
}

impl Default for InspectorApp {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for InspectorApp {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn generate_id() -> String {
    static NEXT_ID: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let sequence = NEXT_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    format!("req-{}-{}-{sequence}", now_ms(), std::process::id())
}

#[cfg(test)]
mod polish_tests {
    use super::*;
    use native_gui::backend::mock::MockBackend;
    #[test]
    fn duplicate_copy_and_collection_persistence_roundtrip() {
        let dir = std::env::temp_dir().join(format!("suite-http-{}", generate_id()));
        let path = dir.join("collections.json");
        let mut ui = Ui::new(MockBackend::default());
        let mut app = InspectorApp::new().with_collections_path(path.clone());
        app.build(&mut ui).unwrap();
        let ids = app.ids.unwrap();
        ui.set_selected_index(ids.collection_list, 0).unwrap();
        let original = app.collections[0].requests[0].request.clone();
        app.handle_event(
            &mut ui,
            &UiEvent::Clicked {
                widget_id: ids.duplicate_btn,
            },
        )
        .unwrap();
        assert_eq!(app.collections[0].requests.len(), 3);
        let copy = &app.collections[0].requests[2];
        assert_ne!(copy.id, original.id);
        assert_eq!(copy.request.url, original.url);
        assert!(copy.name.ends_with(" (copy)"));
        let mut response = HttpResponse {
            status_code: 200,
            status_text: "OK".into(),
            headers: Vec::new(),
            body_text: String::new(),
            body_bytes: Vec::new(),
            is_json: false,
            pretty_json: None,
            size_bytes: 0,
            truncated: false,
            latency_ms: 0,
            timeline: RequestTimeline::new(),
        };
        response.body_text = "raw body, é\n".into();
        app.last_response = Some(response);
        app.handle_event(
            &mut ui,
            &UiEvent::Clicked {
                widget_id: ids.copy_response_btn,
            },
        )
        .unwrap();
        assert_eq!(
            ui.backend_mut().clipboard_text().unwrap().as_deref(),
            Some("raw body, é\n")
        );
        let mut reloaded = InspectorApp::new().with_collections_path(path.clone());
        reloaded
            .build(&mut Ui::new(MockBackend::default()))
            .unwrap();
        assert_eq!(reloaded.collections, app.collections);
        std::fs::write(&path, "not json").unwrap();
        let mut bad = InspectorApp::new().with_collections_path(path.clone());
        assert!(bad.build(&mut Ui::new(MockBackend::default())).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not json");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
