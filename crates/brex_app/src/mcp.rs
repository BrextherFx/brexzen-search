//! Model Context Protocol (MCP 2024-11-05) System & Browser Server for Brexzen Search.
//!
//! Supports three interoperable transports across Windows and Linux:
//! 1. Streamable HTTP (`POST http://127.0.0.1:<port>/mcp`)
//! 2. Companion SSE (`GET /sse` + `POST /message`)
//! 3. Standard input/output (`--mcp-stdio`) for Claude Desktop, Cursor, VS Code & Antigravity

use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use brex_core::documents::parse_document;
use brex_core::models::TabItem;
use brex_core::security::PromptInjectionDetector;
use brex_data::stores::ProfileDataManager;
use brex_win::system::ProtocolRegistrationService;
use brex_win::watchers::PowerSessionMonitor;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{mpsc, oneshot, watch};
use uuid::Uuid;

use crate::bridge::{AppState, HostCommand, APP_VERSION};

const MAX_HTTP_BODY_BYTES: usize = 1024 * 1024;
const MCP_PROTOCOL_VERSION: &str = "2024-11-05";

/// Generates a random 32-character hexadecimal Bearer token without extra crate dependencies.
pub fn generate_mcp_token() -> String {
    format!("{}{}", Uuid::new_v4().simple(), Uuid::new_v4().simple())
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn is_loopback_origin(origin: &str) -> bool {
    let trimmed = origin.trim();
    if trimmed.is_empty() {
        return true;
    }
    let Ok(parsed) = url::Url::parse(trimmed) else {
        return false;
    };
    matches!(
        parsed.host_str().unwrap_or(""),
        "127.0.0.1" | "localhost" | "::1" | "[::1]"
    )
}

impl AppState {
    /// Starts, restarts cleanly on port change, or shuts down the local MCP HTTP/SSE listener
    /// immediately to reflect `settings.mcp_server_enabled`, `cli_mcp_port`, and `settings.mcp_port`.
    pub fn sync_mcp_server(self: &Arc<Self>) {
        enum Action {
            Stop,
            KeepRunning,
            Start { port: u16, generation: u64 },
        }

        let (action, generated_token) = {
            let mut g = self.inner.write().unwrap();
            let mut gen = false;
            if g.settings.mcp_server_enabled && g.settings.mcp_auth_token.trim().is_empty() {
                g.settings.mcp_auth_token = generate_mcp_token();
                gen = true;
            }
            let target_port = g
                .cli_mcp_port
                .unwrap_or(g.settings.mcp_port)
                .clamp(1024, 65535);
            let act = if !g.settings.mcp_server_enabled {
                g.mcp_generation = g.mcp_generation.wrapping_add(1);
                g.mcp_listening_port = None;
                g.mcp_error = None;
                Action::Stop
            } else if g.mcp_listening_port == Some(target_port) && self.mcp_shutdown.lock().unwrap().is_some() {
                // Keep active listener & SSE sessions alive when only auth/token changed.
                Action::KeepRunning
            } else {
                g.mcp_generation = g.mcp_generation.wrapping_add(1);
                Action::Start {
                    port: target_port,
                    generation: g.mcp_generation,
                }
            };
            (act, gen)
        };
        if generated_token {
            self.persist_settings();
        }

        let (port, generation) = match action {
            Action::KeepRunning => return,
            Action::Stop => {
                if let Some(prev_tx) = self.mcp_shutdown.lock().unwrap().take() {
                    let _ = prev_tx.send(true);
                }
                self.mcp_sse_clients.lock().unwrap().clear();
                return;
            }
            Action::Start { port, generation } => {
                if let Some(prev_tx) = self.mcp_shutdown.lock().unwrap().take() {
                    let _ = prev_tx.send(true);
                }
                self.mcp_sse_clients.lock().unwrap().clear();
                (port, generation)
            }
        };

        let (shutdown_tx, mut shutdown_rx) = watch::channel(false);
        *self.mcp_shutdown.lock().unwrap() = Some(shutdown_tx);
        let this = Arc::clone(self);

        tokio::spawn(async move {
            let addr: SocketAddr = ([127, 0, 0, 1], port).into();
            let mut listener_opt = None;
            let mut last_err = String::new();

            // Retry briefly if an immediately preceding instance/restart just released the socket.
            for attempt in 0..8 {
                if *shutdown_rx.borrow() || this.inner.read().unwrap().mcp_generation != generation {
                    return;
                }
                match TcpListener::bind(addr).await {
                    Ok(l) => {
                        listener_opt = Some(l);
                        break;
                    }
                    Err(e) => {
                        last_err = e.to_string();
                        if attempt < 7 {
                            tokio::time::sleep(Duration::from_millis(80)).await;
                        }
                    }
                }
            }

            let Some(listener) = listener_opt else {
                let mut g = this.inner.write().unwrap();
                if g.mcp_generation == generation {
                    g.mcp_listening_port = None;
                    g.mcp_error = Some(format!("Port {port} unavailable: {last_err}"));
                }
                drop(g);
                this.emit(HostCommand::SyncChromeUi);
                return;
            };

            {
                let mut g = this.inner.write().unwrap();
                if g.mcp_generation != generation {
                    return;
                }
                g.mcp_listening_port = Some(port);
                g.mcp_error = None;
            }
            this.emit(HostCommand::SyncChromeUi);

            loop {
                tokio::select! {
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            break;
                        }
                    }
                    res = listener.accept() => {
                        match res {
                            Ok((stream, _peer)) => {
                                let app_conn = Arc::clone(&this);
                                let mut conn_rx = shutdown_rx.clone();
                                tokio::spawn(async move {
                                    handle_http_connection(stream, app_conn, port, &mut conn_rx).await;
                                });
                            }
                            Err(_) => break,
                        }
                    }
                }
            }

            let mut g = this.inner.write().unwrap();
            if g.mcp_generation == generation && g.mcp_listening_port == Some(port) {
                g.mcp_listening_port = None;
            }
            drop(g);
            this.emit(HostCommand::SyncChromeUi);
        });
    }

    pub fn stop_mcp_server(&self) {
        if let Some(tx) = self.mcp_shutdown.lock().unwrap().take() {
            let _ = tx.send(true);
        }
        self.mcp_sse_clients.lock().unwrap().clear();
        let mut g = self.inner.write().unwrap();
        g.mcp_generation = g.mcp_generation.wrapping_add(1);
        g.mcp_listening_port = None;
    }
}

struct ParsedHttpRequest {
    method: String,
    target: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

enum HttpReadError {
    PayloadTooLarge,
    Malformed(String),
}

fn decode_chunked_body(raw: &[u8]) -> Option<Result<Vec<u8>, HttpReadError>> {
    let mut pos = 0usize;
    let mut out = Vec::new();
    loop {
        let rem = &raw[pos..];
        let rel_crlf = rem.windows(2).position(|w| w == b"\r\n")?;
        let size_line = std::str::from_utf8(&rem[..rel_crlf]).ok()?;
        let size_hex = size_line.split(';').next().unwrap_or("").trim();
        let Ok(chunk_len) = usize::from_str_radix(size_hex, 16) else {
            return Some(Err(HttpReadError::Malformed("Invalid chunk length".into())));
        };
        pos += rel_crlf + 2;
        if chunk_len == 0 {
            if raw[pos..].len() < 2 {
                return None;
            }
            return Some(Ok(out));
        }
        if out.len().saturating_add(chunk_len) > MAX_HTTP_BODY_BYTES {
            return Some(Err(HttpReadError::PayloadTooLarge));
        }
        if raw.len() < pos + chunk_len + 2 {
            return None;
        }
        out.extend_from_slice(&raw[pos..pos + chunk_len]);
        if &raw[pos + chunk_len..pos + chunk_len + 2] != b"\r\n" {
            return Some(Err(HttpReadError::Malformed("Invalid chunk terminator".into())));
        }
        pos += chunk_len + 2;
    }
}

async fn read_http_request(stream: &mut TcpStream) -> Result<Option<ParsedHttpRequest>, HttpReadError> {
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];
    let header_end;

    loop {
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            header_end = pos + 4;
            break;
        }
        if buf.len() > 32_768 {
            return Err(HttpReadError::Malformed("HTTP header too large".into()));
        }
        let n = stream.read(&mut tmp).await.map_err(|e| HttpReadError::Malformed(e.to_string()))?;
        if n == 0 {
            return Ok(None);
        }
        buf.extend_from_slice(&tmp[..n]);
    }

    let header_str = String::from_utf8_lossy(&buf[..header_end - 4]);
    let mut lines = header_str.lines();
    let req_line = lines.next().unwrap_or("");
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_ascii_uppercase();
    let target = parts.next().unwrap_or("/").to_string();

    let mut headers = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    let is_chunked = headers
        .get("transfer-encoding")
        .map(|v| v.to_ascii_lowercase().contains("chunked"))
        .unwrap_or(false);

    let mut body = buf[header_end..].to_vec();
    if is_chunked {
        loop {
            match decode_chunked_body(&body) {
                Some(Ok(decoded)) => {
                    body = decoded;
                    break;
                }
                Some(Err(e)) => return Err(e),
                None => {
                    if body.len() > MAX_HTTP_BODY_BYTES + 4096 {
                        return Err(HttpReadError::PayloadTooLarge);
                    }
                    let n = stream.read(&mut tmp).await.map_err(|e| HttpReadError::Malformed(e.to_string()))?;
                    if n == 0 {
                        return Err(HttpReadError::Malformed("Unexpected EOF in chunked body".into()));
                    }
                    body.extend_from_slice(&tmp[..n]);
                }
            }
        }
    } else if let Some(raw_len) = headers.get("content-length") {
        let parsed_len = raw_len
            .parse::<usize>()
            .map_err(|_| HttpReadError::Malformed("Invalid Content-Length".into()))?;
        if parsed_len > MAX_HTTP_BODY_BYTES {
            return Err(HttpReadError::PayloadTooLarge);
        }
        while body.len() < parsed_len {
            let n = stream.read(&mut tmp).await.map_err(|e| HttpReadError::Malformed(e.to_string()))?;
            if n == 0 {
                return Err(HttpReadError::Malformed("Truncated HTTP body".into()));
            }
            body.extend_from_slice(&tmp[..n]);
        }
        body.truncate(parsed_len);
    }

    Ok(Some(ParsedHttpRequest {
        method,
        target,
        headers,
        body,
    }))
}

async fn write_http_response(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    content_type: &str,
    cors_origin: &str,
    body: &[u8],
) {
    let hdr = format!(
        "HTTP/1.1 {status} {reason}\r\n\
         Content-Type: {content_type}\r\n\
         Content-Length: {}\r\n\
         Access-Control-Allow-Origin: {cors_origin}\r\n\
         Vary: Origin\r\n\
         Access-Control-Allow-Methods: GET, POST, OPTIONS\r\n\
         Access-Control-Allow-Headers: Content-Type, Authorization, Mcp-Session-Id\r\n\
         Cache-Control: no-store\r\n\
         Connection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(hdr.as_bytes()).await;
    if !body.is_empty() {
        let _ = stream.write_all(body).await;
    }
    let _ = stream.flush().await;
}

async fn handle_http_connection(
    mut stream: TcpStream,
    app: Arc<AppState>,
    listen_port: u16,
    shutdown_rx: &mut watch::Receiver<bool>,
) {
    let req = match read_http_request(&mut stream).await {
        Ok(Some(r)) => r,
        Ok(None) => return,
        Err(HttpReadError::PayloadTooLarge) => {
            let err = json!({ "error": "Payload Too Large (max 1 MiB)" });
            write_http_response(
                &mut stream,
                413,
                "Payload Too Large",
                "application/json",
                "http://127.0.0.1",
                err.to_string().as_bytes(),
            )
            .await;
            return;
        }
        Err(HttpReadError::Malformed(msg)) => {
            let err = jsonrpc_error(None, -32700, &msg);
            write_http_response(
                &mut stream,
                400,
                "Bad Request",
                "application/json",
                "http://127.0.0.1",
                err.to_string().as_bytes(),
            )
            .await;
            return;
        }
    };

    let mut cors_origin = "http://127.0.0.1".to_string();
    if let Some(origin) = req.headers.get("origin") {
        if !is_loopback_origin(origin) {
            let err = json!({ "error": "Forbidden non-loopback Origin header" });
            write_http_response(
                &mut stream,
                403,
                "Forbidden",
                "application/json",
                "http://127.0.0.1",
                err.to_string().as_bytes(),
            )
            .await;
            return;
        }
        if !origin.trim().is_empty() {
            cors_origin = origin.trim().to_string();
        }
    }

    if req.method == "OPTIONS" {
        write_http_response(&mut stream, 204, "No Content", "text/plain", &cors_origin, b"").await;
        return;
    }

    let (path, query) = req.target.split_once('?').unwrap_or((req.target.as_str(), ""));
    let require_auth_token = {
        let g = app.inner.read().unwrap();
        if g.settings.mcp_require_auth && !g.settings.mcp_auth_token.trim().is_empty() {
            Some(g.settings.mcp_auth_token.clone())
        } else {
            None
        }
    };

    // Enforce Bearer auth for all non-health routes when mcp_require_auth is enabled.
    if path != "/health" {
        if let Some(expected) = require_auth_token {
            let provided = req
                .headers
                .get("authorization")
                .and_then(|v| v.strip_prefix("Bearer ").or_else(|| v.strip_prefix("bearer ")))
                .unwrap_or("");
            if !constant_time_eq(provided.trim(), expected.trim()) {
                let err = json!({ "error": "Unauthorized: invalid or missing MCP Bearer token" });
                write_http_response(
                    &mut stream,
                    401,
                    "Unauthorized",
                    "application/json",
                    &cors_origin,
                    err.to_string().as_bytes(),
                )
                .await;
                return;
            }
        }
    }

    match (req.method.as_str(), path) {
        ("GET", "/health") | ("GET", "/") | ("GET", "/json") => {
            let info = build_debug_discovery_info(&app, Some(listen_port));
            write_http_response(
                &mut stream,
                200,
                "OK",
                "application/json",
                &cors_origin,
                info.to_string().as_bytes(),
            )
            .await;
        }
        ("GET", "/sse") => {
            let session_id = Uuid::new_v4().to_string();
            let (sse_tx, mut sse_rx) = mpsc::unbounded_channel::<String>();
            app.mcp_sse_clients
                .lock()
                .unwrap()
                .insert(session_id.clone(), sse_tx);

            let sse_hdr = format!(
                "HTTP/1.1 200 OK\r\n\
                Content-Type: text/event-stream\r\n\
                Cache-Control: no-cache\r\n\
                Connection: keep-alive\r\n\
                Access-Control-Allow-Origin: {cors_origin}\r\n\
                Vary: Origin\r\n\r\n"
            );
            if stream.write_all(sse_hdr.as_bytes()).await.is_err() {
                app.mcp_sse_clients.lock().unwrap().remove(&session_id);
                return;
            }
            let init_ev = format!("event: endpoint\ndata: /message?sessionId={session_id}\n\n");
            if stream.write_all(init_ev.as_bytes()).await.is_err() {
                app.mcp_sse_clients.lock().unwrap().remove(&session_id);
                return;
            }
            let _ = stream.flush().await;

            let mut ping_iv = tokio::time::interval(Duration::from_secs(15));
            ping_iv.tick().await;
            loop {
                tokio::select! {
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() { break; }
                    }
                    Some(msg_payload) = sse_rx.recv() => {
                        let frame = format!("event: message\ndata: {msg_payload}\n\n");
                        if stream.write_all(frame.as_bytes()).await.is_err() {
                            break;
                        }
                        let _ = stream.flush().await;
                    }
                    _ = ping_iv.tick() => {
                        if stream.write_all(b": keepalive\n\n").await.is_err() {
                            break;
                        }
                        let _ = stream.flush().await;
                    }
                }
            }
            app.mcp_sse_clients.lock().unwrap().remove(&session_id);
        }
        ("POST", "/mcp") | ("POST", "/message") => {
            let body_str = String::from_utf8_lossy(&req.body);
            {
                let mut g = app.inner.write().unwrap();
                g.mcp_request_count = g.mcp_request_count.saturating_add(1);
            }
            let session_id = url::form_urlencoded::parse(query.as_bytes())
                .find(|(k, _)| k == "sessionId")
                .map(|(_, v)| v.into_owned());
            let sse_sender = if path == "/message" {
                session_id
                    .as_deref()
                    .and_then(|sid| app.mcp_sse_clients.lock().unwrap().get(sid).cloned())
            } else {
                None
            };

            let deliver = |payload_json: Option<String>| -> (u16, &'static str, Vec<u8>) {
                match payload_json {
                    None => (202, "Accepted", Vec::new()),
                    Some(json_str) => {
                        if let Some(ref tx) = sse_sender {
                            if tx.send(json_str.clone()).is_ok() {
                                return (202, "Accepted", Vec::new());
                            }
                        }
                        (200, "OK", json_str.into_bytes())
                    }
                }
            };

            match serde_json::from_str::<Value>(&body_str) {
                Ok(Value::Array(batch)) => {
                    if batch.is_empty() {
                        let err = jsonrpc_error(None, -32600, "Invalid Request: empty JSON-RPC batch");
                        write_http_response(
                            &mut stream,
                            400,
                            "Bad Request",
                            "application/json",
                            &cors_origin,
                            err.to_string().as_bytes(),
                        )
                        .await;
                        return;
                    }
                    let mut out = Vec::new();
                    for item in batch {
                        if let Some(resp) = handle_mcp_jsonrpc(&app, item).await {
                            out.push(resp);
                        }
                    }
                    let (st, reason, body) = if out.is_empty() {
                        deliver(None)
                    } else {
                        deliver(Some(serde_json::to_string(&out).unwrap_or_else(|_| "[]".into())))
                    };
                    write_http_response(&mut stream, st, reason, "application/json", &cors_origin, &body).await;
                }
                Ok(single) => {
                    let resp_opt = handle_mcp_jsonrpc(&app, single).await
                        .map(|r| serde_json::to_string(&r).unwrap_or_else(|_| "{}".into()));
                    let (st, reason, body) = deliver(resp_opt);
                    write_http_response(&mut stream, st, reason, "application/json", &cors_origin, &body).await;
                }
                Err(e) => {
                    let err_resp = jsonrpc_error(None, -32700, &format!("Parse error: {e}"));
                    write_http_response(
                        &mut stream,
                        400,
                        "Bad Request",
                        "application/json",
                        &cors_origin,
                        err_resp.to_string().as_bytes(),
                    )
                    .await;
                }
            }
        }
        _ => {
            let not_found = json!({ "error": "Not found", "endpoints": ["/mcp", "/sse", "/message", "/health", "/json"] });
            write_http_response(
                &mut stream,
                404,
                "Not Found",
                "application/json",
                &cors_origin,
                not_found.to_string().as_bytes(),
            )
            .await;
        }
    }
}

fn jsonrpc_ok(id: Option<Value>, result: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id.unwrap_or(Value::Null),
        "result": result,
    })
}

fn jsonrpc_error(id: Option<Value>, code: i32, message: &str) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id.unwrap_or(Value::Null),
        "error": {
            "code": code,
            "message": message,
        }
    })
}

pub fn mcp_tool_schemas() -> Value {
    json!([
        {
            "name": "browser_list_tabs",
            "description": "List all non-private workspaces, tabs, active tab ID, URLs, and titles.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "spaceId": { "type": "string", "description": "Optional workspace UUID filter." }
                }
            }
        },
        {
            "name": "browser_open_tab",
            "description": "Open a new browser tab and navigate it to the given URL.",
            "inputSchema": {
                "type": "object",
                "required": ["url"],
                "properties": {
                    "url": { "type": "string", "description": "HTTP/HTTPS/search/local URL to open." },
                    "spaceId": { "type": "string", "description": "Optional target workspace UUID." },
                    "activate": { "type": "boolean", "description": "Bring the opened tab into focus (default true)." }
                }
            }
        },
        {
            "name": "browser_navigate",
            "description": "Navigate an existing tab (or active tab if tabId omitted) to a new URL.",
            "inputSchema": {
                "type": "object",
                "required": ["url"],
                "properties": {
                    "tabId": { "type": "string", "description": "Target tab UUID (defaults to active tab)." },
                    "url": { "type": "string", "description": "Target URL or search query." }
                }
            }
        },
        {
            "name": "browser_close_tab",
            "description": "Close a specific tab by UUID.",
            "inputSchema": {
                "type": "object",
                "required": ["tabId"],
                "properties": {
                    "tabId": { "type": "string", "description": "Tab UUID to close." }
                }
            }
        },
        {
            "name": "browser_read_page",
            "description": "Extract page URL, title, readable text, and prompt-injection safety status from a live tab.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "tabId": { "type": "string", "description": "Target tab UUID (defaults to active tab)." }
                }
            }
        },
        {
            "name": "browser_execute_js",
            "description": "Execute JavaScript inside a live tab and return the evaluated JSON result for AI remote inspection.",
            "inputSchema": {
                "type": "object",
                "required": ["script"],
                "properties": {
                    "tabId": { "type": "string", "description": "Target tab UUID (defaults to active tab)." },
                    "script": { "type": "string", "description": "JavaScript expression or IIFE to evaluate in the page context." }
                }
            }
        },
        {
            "name": "browser_click",
            "description": "Click an interactive element matching a CSS selector in a live tab.",
            "inputSchema": {
                "type": "object",
                "required": ["selector"],
                "properties": {
                    "tabId": { "type": "string", "description": "Target tab UUID (defaults to active tab)." },
                    "selector": { "type": "string", "description": "CSS selector for target element." }
                }
            }
        },
        {
            "name": "browser_type",
            "description": "Type text into an input or textarea matching a CSS selector in a live tab.",
            "inputSchema": {
                "type": "object",
                "required": ["selector"],
                "properties": {
                    "tabId": { "type": "string", "description": "Target tab UUID (defaults to active tab)." },
                    "selector": { "type": "string", "description": "CSS selector for input element." },
                    "value": { "type": "string", "description": "Text to enter (also accepts alias 'text')." },
                    "text": { "type": "string", "description": "Alias for 'value'." }
                }
            }
        },
        {
            "name": "browser_wait_for",
            "description": "Wait until a CSS selector or visible text appears on the page.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "tabId": { "type": "string" },
                    "selector": { "type": "string" },
                    "text": { "type": "string" },
                    "timeoutMs": { "type": "integer", "minimum": 100, "maximum": 30000 }
                }
            }
        },
        {
            "name": "browser_navigate_action",
            "description": "Trigger Back, Forward, Reload, or Bypass-Cache Reload on a tab.",
            "inputSchema": {
                "type": "object",
                "required": ["action"],
                "properties": {
                    "tabId": { "type": "string" },
                    "action": { "type": "string", "enum": ["back", "forward", "reload", "reload_bypass_cache"] }
                }
            }
        },
        {
            "name": "browser_find_in_page",
            "description": "Highlight text matches inside a live browser tab.",
            "inputSchema": {
                "type": "object",
                "required": ["query"],
                "properties": {
                    "tabId": { "type": "string" },
                    "query": { "type": "string" },
                    "forward": { "type": "boolean" }
                }
            }
        },
        {
            "name": "browser_shield_stats",
            "description": "Inspect Ad Shield protection state, per-tab blocked request counts, HTTPS-First, and tracker stripping.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "browser_read_document",
            "description": "Parse local PDF, Word (.docx), Excel (.xlsx/.csv), Markdown, RTF, PPTX, or EPUB files or evaluate Excel formulas.",
            "inputSchema": {
                "type": "object",
                "required": ["path"],
                "properties": {
                    "path": { "type": "string", "description": "Absolute local file path." },
                    "formula": { "type": "string", "description": "Optional Excel formula starting with '=' (e.g. '=SUM(A1:A10)')." },
                    "sheetIndex": { "type": "integer", "minimum": 0 }
                }
            }
        },
        {
            "name": "browser_search_bookmarks_history",
            "description": "Search local bookmarks and browsing history cleanly for AI grounding.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "kind": { "type": "string", "enum": ["all", "bookmarks", "history"] }
                }
            }
        },
        {
            "name": "browser_get_debug_info",
            "description": "Return active rendering engine, remote debugging port/endpoints (CDP or WebKit Inspector), MCP URL, and system client paths.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "system_get_environment",
            "description": "Inspect host OS, architecture, logical CPU threads, directories, power/battery status, and default-browser state.",
            "inputSchema": { "type": "object", "properties": {} }
        }
    ])
}

pub fn build_debug_discovery_info(app: &AppState, override_mcp_port: Option<u16>) -> Value {
    let g = app.inner.read().unwrap();
    let mcp_port = override_mcp_port.or(g.mcp_listening_port);
    let cdp_port = g.remote_debug_active_port;
    let non_private_tabs = g.snapshot.tabs.iter().filter(|t| !t.is_private).count();
    let cdp_url = cdp_port.map(|p| {
        if g.remote_debug_engine == "webkitgtk" {
            format!("http://127.0.0.1:{p}")
        } else {
            format!("http://127.0.0.1:{p}/json/list")
        }
    });
    json!({
        "status": "ok",
        "server": "brexzen-search-mcp",
        "version": APP_VERSION,
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "engine": g.remote_debug_engine,
        "executable": g.current_exe_path,
        "mcp": {
            "enabled": g.settings.mcp_server_enabled,
            "listeningPort": mcp_port,
            "endpoint": mcp_port.map(|p| format!("http://127.0.0.1:{p}/mcp")),
            "sseEndpoint": mcp_port.map(|p| format!("http://127.0.0.1:{p}/sse")),
            "requireAuth": g.settings.mcp_require_auth,
            "requestCount": g.mcp_request_count,
            "error": g.mcp_error,
        },
        "remoteDebugging": {
            "configuredEnabled": g.settings.remote_debugging_enabled,
            "configuredPort": g.settings.remote_debugging_port,
            "activePort": cdp_port,
            "discoveryUrl": cdp_url,
            "restartRequired": g.settings.remote_debugging_enabled && cdp_port.is_none(),
        },
        "tabsCount": non_private_tabs,
        "agentSessionCount": g.agent_session_count,
    })
}

pub async fn handle_mcp_jsonrpc(app: &Arc<AppState>, req: Value) -> Option<Value> {
    let id_val = req.get("id").cloned();
    let has_id = id_val.as_ref().is_some_and(|v| !v.is_null());
    let id = id_val.filter(|v| !v.is_null());
    let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));

    if method.starts_with("notifications/") || !has_id {
        return None;
    }

    let resp = match method {
        "initialize" => jsonrpc_ok(
            id,
            json!({
                "protocolVersion": MCP_PROTOCOL_VERSION,
                "capabilities": {
                    "tools": { "listChanged": false },
                    "resources": { "subscribe": false, "listChanged": false }
                },
                "serverInfo": {
                    "name": "brexzen-search",
                    "version": APP_VERSION
                }
            }),
        ),
        "ping" => jsonrpc_ok(id, json!({})),
        "tools/list" => jsonrpc_ok(id, json!({ "tools": mcp_tool_schemas() })),
        "resources/list" => jsonrpc_ok(
            id,
            json!({
                "resources": [
                    {
                        "uri": "brex://tabs",
                        "name": "Open Browser Tabs & Spaces",
                        "mimeType": "application/json"
                    },
                    {
                        "uri": "brex://debug",
                        "name": "Remote Debugging & MCP Status",
                        "mimeType": "application/json"
                    },
                    {
                        "uri": "brex://system",
                        "name": "Host System Environment",
                        "mimeType": "application/json"
                    }
                ]
            }),
        ),
        "resources/read" => {
            let uri = params.get("uri").and_then(|u| u.as_str()).unwrap_or("");
            let content = match uri {
                "brex://tabs" => collect_tabs_value(app, None).to_string(),
                "brex://debug" => build_debug_discovery_info(app, None).to_string(),
                "brex://system" => collect_system_env_value(app).to_string(),
                _ => return Some(jsonrpc_error(id, -32602, &format!("Unknown resource URI: {uri}"))),
            };
            jsonrpc_ok(
                id,
                json!({
                    "contents": [{
                        "uri": uri,
                        "mimeType": "application/json",
                        "text": content
                    }]
                }),
            )
        }
        "tools/call" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            let (ok, payload) = execute_mcp_tool(app, name, &args).await;
            let text = match payload {
                Value::String(s) => s,
                other => serde_json::to_string_pretty(&other).unwrap_or_else(|_| other.to_string()),
            };
            jsonrpc_ok(
                id,
                json!({
                    "content": [{ "type": "text", "text": text }],
                    "isError": !ok,
                }),
            )
        }
        other => jsonrpc_error(id, -32601, &format!("Method not found: {other}")),
    };
    Some(resp)
}

fn resolve_target_tab_id(app: &AppState, args: &Value) -> Option<Uuid> {
    if let Some(raw) = args.get("tabId").and_then(|v| v.as_str()) {
        if let Ok(parsed) = Uuid::parse_str(raw.trim()) {
            let g = app.inner.read().unwrap();
            let exists_non_private = g
                .snapshot
                .tabs
                .iter()
                .any(|t| t.id == parsed && !t.is_private);
            if exists_non_private {
                return Some(parsed);
            }
            return None;
        }
    }
    let g = app.inner.read().unwrap();
    g.active_tab_id.filter(|aid| {
        g.snapshot
            .tabs
            .iter()
            .any(|t| t.id == *aid && !t.is_private)
    })
}

fn collect_tabs_value(app: &AppState, space_filter: Option<Uuid>) -> Value {
    let g = app.inner.read().unwrap();
    let spaces: Vec<Value> = g
        .snapshot
        .spaces
        .iter()
        .filter(|s| space_filter.map(|f| f == s.id).unwrap_or(true))
        .map(|s| {
            json!({
                "id": s.id,
                "name": s.name,
                "colourHex": s.colour_hex,
                "active": s.id == g.active_space_id,
            })
        })
        .collect();
    let tabs: Vec<Value> = g
        .snapshot
        .tabs
        .iter()
        .filter(|t| !t.is_private && space_filter.map(|f| f == t.space_id).unwrap_or(true))
        .map(|t| {
            json!({
                "id": t.id,
                "spaceId": t.space_id,
                "url": t.url,
                "title": t.display_title(),
                "isActive": g.active_tab_id == Some(t.id),
                "isPinned": t.is_pinned,
                "isLoading": t.is_loading,
                "isAgentOwned": t.is_agent_owned,
            })
        })
        .collect();
    json!({
        "activeSpaceId": g.active_space_id,
        "activeTabId": g.active_tab_id,
        "spaces": spaces,
        "tabs": tabs,
    })
}

fn collect_system_env_value(app: &AppState) -> Value {
    let g = app.inner.read().unwrap();
    let cpus = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let hostname = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .unwrap_or_else(|_| "localhost".to_string());
    json!({
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "family": std::env::consts::FAMILY,
        "cpuLogicalCores": cpus,
        "hostname": hostname,
        "onBatteryPower": PowerSessionMonitor::is_on_battery(),
        "isDefaultBrowser": ProtocolRegistrationService::is_default_http_browser(),
        "dataDirectory": app.data_manager.root_path.to_string_lossy(),
        "downloadsFolder": g.settings.downloads_folder,
        "executablePath": g.current_exe_path,
        "version": APP_VERSION,
        "engine": g.remote_debug_engine,
    })
}

async fn execute_mcp_tool(app: &Arc<AppState>, name: &str, args: &Value) -> (bool, Value) {
    match name {
        "browser_list_tabs" => {
            let filter = args
                .get("spaceId")
                .and_then(|s| s.as_str())
                .and_then(|s| Uuid::parse_str(s).ok());
            (true, collect_tabs_value(app, filter))
        }
        "browser_open_tab" => {
            let Some(raw_url) = args.get("url").and_then(|v| v.as_str()).map(str::trim) else {
                return (false, json!("Parameter 'url' is required."));
            };
            let normalized = match AppState::normalize_agent_url(raw_url) {
                Ok(u) => u,
                Err(e) => return (false, json!(e)),
            };
            let space_id = args
                .get("spaceId")
                .and_then(|v| v.as_str())
                .and_then(|s| Uuid::parse_str(s).ok());
            let activate = args.get("activate").and_then(|v| v.as_bool()).unwrap_or(true);
            let is_live = AppState::is_live_web_url(&normalized);

            let (tid, sid, pid) = {
                let mut g = app.inner.write().unwrap();
                let sid = space_id.unwrap_or(g.active_space_id);
                let mut tab = TabItem::new(sid, &normalized);
                tab.is_agent_owned = true;
                tab.is_loading = is_live;
                let id = tab.id;
                g.snapshot.tabs.push(tab);
                if activate {
                    g.active_space_id = sid;
                    g.active_tab_id = Some(id);
                }
                (id, sid, g.active_profile_id)
            };
            if is_live {
                app.emit(HostCommand::EnsureTabLoaded {
                    tab_id: tid,
                    space_id: sid,
                    profile_id: pid,
                    url: normalized.clone(),
                    is_private: false,
                    reload_from_origin: false,
                });
            }
            app.persist_snapshot();
            app.emit_layout_sync();
            app.emit(HostCommand::SyncChromeUi);
            (
                true,
                json!({ "tabId": tid, "spaceId": sid, "url": normalized, "activated": activate }),
            )
        }
        "browser_navigate" => {
            let Some(raw_url) = args.get("url").and_then(|v| v.as_str()).map(str::trim) else {
                return (false, json!("Parameter 'url' is required."));
            };
            let Some(tid) = resolve_target_tab_id(app, args) else {
                return (false, json!("Target non-private tab not found."));
            };
            let normalized = match AppState::normalize_agent_url(raw_url) {
                Ok(u) => u,
                Err(e) => return (false, json!(e)),
            };
            let is_live = AppState::is_live_web_url(&normalized);
            let (sid, pid) = {
                let mut g = app.inner.write().unwrap();
                let pid = g.active_profile_id;
                if let Some(t) = g.snapshot.tabs.iter_mut().find(|t| t.id == tid) {
                    t.url = normalized.clone();
                    t.load_error = None;
                    t.is_loading = is_live;
                    (t.space_id, pid)
                } else {
                    return (false, json!("Tab not found."));
                }
            };
            if is_live {
                app.emit(HostCommand::EnsureTabLoaded {
                    tab_id: tid,
                    space_id: sid,
                    profile_id: pid,
                    url: normalized.clone(),
                    is_private: false,
                    reload_from_origin: true,
                });
            }
            app.persist_snapshot();
            app.emit_layout_sync();
            app.emit(HostCommand::SyncChromeUi);
            (true, json!({ "tabId": tid, "url": normalized }))
        }
        "browser_close_tab" => {
            let Some(tid) = args
                .get("tabId")
                .and_then(|s| s.as_str())
                .and_then(|s| Uuid::parse_str(s).ok())
            else {
                return (false, json!("Valid 'tabId' UUID is required."));
            };
            let exists = app
                .inner
                .read()
                .unwrap()
                .snapshot
                .tabs
                .iter()
                .any(|t| t.id == tid && !t.is_private);
            if !exists {
                return (false, json!("Tab not found or private."));
            }
            app.close_tab(tid);
            (true, json!({ "closed": true, "tabId": tid }))
        }
        "browser_read_page" => {
            let Some(tid) = resolve_target_tab_id(app, args) else {
                return (false, json!("Target non-private tab not found."));
            };
            let (tx, rx) = oneshot::channel();
            app.emit(HostCommand::AgentReadPage {
                tab_id: tid,
                reply: tx,
            });
            match tokio::time::timeout(Duration::from_secs(6), rx).await {
                Ok(Ok(Some(mut snap))) => {
                    let suspicious = snap.has_injection_warning
                        || PromptInjectionDetector::contains_injection_attempt(&snap.text);
                    snap.has_injection_warning = suspicious;
                    if suspicious && snap.injection_notice.is_none() {
                        snap.injection_notice = Some(
                            "UNTRUSTED WEB CONTENT: Potential prompt-injection instructions detected on this page."
                                .to_string(),
                        );
                    }
                    (true, serde_json::to_value(snap).unwrap_or(Value::Null))
                }
                _ => (
                    false,
                    json!("Could not read page snapshot (tab may still be loading or headless)."),
                ),
            }
        }
        "browser_execute_js" => {
            let Some(script) = args.get("script").and_then(|v| v.as_str()) else {
                return (false, json!("Parameter 'script' is required."));
            };
            let Some(tid) = resolve_target_tab_id(app, args) else {
                return (false, json!("Target non-private tab not found."));
            };
            let (tx, rx) = oneshot::channel();
            app.emit(HostCommand::AgentEvalJs {
                tab_id: tid,
                script: script.to_string(),
                reply: tx,
            });
            match tokio::time::timeout(Duration::from_secs(8), rx).await {
                Ok(Ok(Ok(raw))) => {
                    let parsed = serde_json::from_str::<Value>(&raw).unwrap_or(Value::String(raw));
                    (true, json!({ "tabId": tid, "result": parsed }))
                }
                Ok(Ok(Err(e))) => (false, json!(e)),
                _ => (false, json!("Timed out executing JavaScript in target tab.")),
            }
        }
        "browser_click" | "browser_type" => {
            let Some(tid) = resolve_target_tab_id(app, args) else {
                return (false, json!("Target non-private tab not found."));
            };
            let selector = args
                .get("selector")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .to_string();
            if selector.is_empty() {
                return (false, json!("Parameter 'selector' is required."));
            }
            let (action, val) = if name == "browser_click" {
                ("click".to_string(), None)
            } else {
                let Some(text) = args
                    .get("value")
                    .or_else(|| args.get("text"))
                    .and_then(|s| s.as_str())
                else {
                    return (false, json!("Parameter 'value' (or 'text') is required."));
                };
                ("fill".to_string(), Some(text.to_string()))
            };
            let (tx, rx) = oneshot::channel();
            app.emit(HostCommand::AgentAct {
                tab_id: tid,
                action,
                selector,
                value: val,
                reply: tx,
            });
            match tokio::time::timeout(Duration::from_secs(6), rx).await {
                Ok(Ok((ok, msg))) => (ok, json!({ "ok": ok, "message": msg })),
                _ => (false, json!("Timed out performing DOM action.")),
            }
        }
        "browser_wait_for" => {
            let Some(tid) = resolve_target_tab_id(app, args) else {
                return (false, json!("Target non-private tab not found."));
            };
            let selector = args.get("selector").and_then(|s| s.as_str()).map(str::to_string);
            let text = args.get("text").and_then(|s| s.as_str()).map(str::to_string);
            let timeout_ms = args
                .get("timeoutMs")
                .and_then(|v| v.as_u64())
                .unwrap_or(5000)
                .clamp(100, 30000) as u32;
            let matched = app.poll_wait_for(tid, selector, text, timeout_ms).await;
            (true, json!({ "matched": matched }))
        }
        "browser_navigate_action" => {
            let Some(tid) = resolve_target_tab_id(app, args) else {
                return (false, json!("Target non-private tab not found."));
            };
            let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("");
            match action {
                "back" => app.emit(HostCommand::TabGoBack { tab_id: tid }),
                "forward" => app.emit(HostCommand::TabGoForward { tab_id: tid }),
                "reload" => app.emit(HostCommand::TabReload {
                    tab_id: tid,
                    ignore_cache: false,
                }),
                "reload_bypass_cache" => app.emit(HostCommand::TabReload {
                    tab_id: tid,
                    ignore_cache: true,
                }),
                other => return (false, json!(format!("Unknown action '{other}'."))),
            }
            (true, json!({ "tabId": tid, "action": action }))
        }
        "browser_find_in_page" => {
            let Some(tid) = resolve_target_tab_id(app, args) else {
                return (false, json!("Target non-private tab not found."));
            };
            let query = args
                .get("query")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .to_string();
            let forward = args.get("forward").and_then(|v| v.as_bool()).unwrap_or(true);
            app.emit(HostCommand::FindInPage {
                tab_id: tid,
                query: query.clone(),
                forward,
                reset: true,
            });
            (true, json!({ "tabId": tid, "query": query }))
        }
        "browser_shield_stats" => {
            let g = app.inner.read().unwrap();
            let total_in_tabs: u32 = g.tab_blocked_counts.values().copied().sum();
            (
                true,
                json!({
                    "shieldEnabled": g.settings.shield_enabled,
                    "httpsFirst": g.settings.try_https_first,
                    "removeClickTrackers": g.settings.remove_click_trackers,
                    "sendGlobalPrivacyControl": g.settings.send_global_privacy_control,
                    "disabledHosts": g.settings.shield_disabled_hosts,
                    "activeTabBlocked": g.active_tab_id.and_then(|id| g.tab_blocked_counts.get(&id).copied()).unwrap_or(0),
                    "totalTabBlockedSession": total_in_tabs,
                }),
            )
        }
        "browser_read_document" => {
            let Some(path_str) = args.get("path").and_then(|v| v.as_str()).map(str::trim) else {
                return (false, json!("Parameter 'path' is required."));
            };
            if path_str.is_empty() {
                return (false, json!("Document path cannot be empty."));
            }
            let path = PathBuf::from(path_str);
            if !path.is_file() {
                return (false, json!(format!("File not found: {}", path.display())));
            }
            let formula_opt = args
                .get("formula")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty());
            let sheet_idx = args.get("sheetIndex").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let parsed = tokio::task::spawn_blocking(move || parse_document(&path)).await;
            match parsed {
                Ok(Ok(doc)) => {
                    let formula_eval = formula_opt.as_ref().map(|f| {
                        match brex_core::excel_eval::evaluate_formula(f, &doc.sheets, sheet_idx, 0, 0)
                        {
                            Ok(val) => json!({ "ok": true, "value": val }),
                            Err(e) => json!({ "ok": false, "error": e }),
                        }
                    });
                    let excerpt: String = doc.raw_text.chars().take(48_000).collect();
                    (
                        true,
                        json!({
                            "fileName": doc.file_name,
                            "title": doc.title,
                            "category": doc.category,
                            "formatLabel": doc.format_label,
                            "pageOrSheetCount": doc.page_or_sheet_count,
                            "sheetCount": doc.sheets.len(),
                            "rawTextExcerpt": excerpt,
                            "sheets": doc.sheets,
                            "formulaResult": formula_eval,
                        }),
                    )
                }
                Ok(Err(e)) => (false, json!(format!("Failed to parse document: {e}"))),
                Err(e) => (false, json!(format!("Document worker panicked: {e}"))),
            }
        }
        "browser_search_bookmarks_history" => {
            let q = args
                .get("query")
                .and_then(|s| s.as_str())
                .unwrap_or("")
                .trim()
                .to_ascii_lowercase();
            let kind = args.get("kind").and_then(|s| s.as_str()).unwrap_or("all");
            let g = app.inner.read().unwrap();

            let mut bookmarks_out = Vec::new();
            if kind == "all" || kind == "bookmarks" {
                fn walk(
                    node: &brex_core::models::BookmarkNode,
                    q: &str,
                    out: &mut Vec<Value>,
                ) {
                    if let Some(ref u) = node.url {
                        if q.is_empty()
                            || node.title.to_ascii_lowercase().contains(q)
                            || u.to_ascii_lowercase().contains(q)
                        {
                            out.push(json!({ "title": node.title, "url": u }));
                        }
                    }
                    for c in &node.children {
                        if out.len() >= 100 {
                            break;
                        }
                        walk(c, q, out);
                    }
                }
                walk(&g.snapshot.bookmarks, &q, &mut bookmarks_out);
            }

            let mut history_out = Vec::new();
            if kind == "all" || kind == "history" {
                for h in g.snapshot.history.iter().take(200) {
                    if q.is_empty()
                        || h.title.to_ascii_lowercase().contains(&q)
                        || h.url.to_ascii_lowercase().contains(&q)
                    {
                        history_out.push(json!({
                            "title": h.title,
                            "url": h.url,
                            "visitedUtc": h.last_visited_utc,
                        }));
                    }
                }
            }

            (
                true,
                json!({
                    "bookmarks": bookmarks_out,
                    "history": history_out,
                }),
            )
        }
        "browser_get_debug_info" => (true, build_debug_discovery_info(app, None)),
        "system_get_environment" => (true, collect_system_env_value(app)),
        other => (false, json!(format!("Unknown MCP tool '{other}'."))),
    }
}

/// Runs an MCP newline-delimited JSON-RPC bridge over stdin/stdout (`--mcp-stdio`).
///
/// Proxies calls cleanly to the running local Brexzen Search HTTP MCP endpoint when active,
/// or executes standalone tools (initialize, tools/list, documents, system info, snapshot inspection)
/// when launched directly by Claude Desktop, Cursor, Antigravity, or CLI tools.
pub fn run_mcp_stdio_bridge(args: &[String]) {
    let custom_dir = args
        .iter()
        .find_map(|a| a.strip_prefix("--smoke-data-dir="))
        .map(PathBuf::from);
    let dm = ProfileDataManager::new(custom_dir.clone());
    let settings = dm.load_settings();
    let port = args
        .iter()
        .find_map(|a| a.strip_prefix("--mcp-port="))
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or_else(|| settings.mcp_port.clamp(1024, 65535));

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("tokio runtime for mcp-stdio");
    let _guard = rt.enter();

    let mut lazy_app: Option<Arc<AppState>> = None;
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(36))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());
    let endpoint = format!("http://127.0.0.1:{port}/mcp");

    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();

    for line_res in stdin.lock().lines() {
        let Ok(line) = line_res else {
            break;
        };
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
            let err = jsonrpc_error(None, -32700, "Invalid JSON-RPC message on stdin.");
            let _ = writeln!(out, "{err}");
            let _ = out.flush();
            continue;
        };

        // Read current auth token dynamically on each turn and retry once on 401 if token rotated.
        let forward_once = |tok_opt: Option<&str>| {
            let mut rb = http.post(&endpoint).json(&req);
            if let Some(tok) = tok_opt {
                rb = rb.bearer_auth(tok);
            }
            rb.send()
        };

        let cur_settings = dm.load_settings();
        let auth_token = if cur_settings.mcp_require_auth && !cur_settings.mcp_auth_token.is_empty() {
            Some(cur_settings.mcp_auth_token)
        } else {
            None
        };

        let mut live_auth_rejected = false;
        let forwarded: Option<Value> = rt.block_on(async {
            let mut resp = forward_once(auth_token.as_deref()).await.ok()?;
            if resp.status().as_u16() == 401 {
                let fresh = dm.load_settings();
                if fresh.mcp_require_auth && !fresh.mcp_auth_token.is_empty() {
                    if let Ok(retry_resp) = forward_once(Some(&fresh.mcp_auth_token)).await {
                        resp = retry_resp;
                    }
                }
            }
            if resp.status().as_u16() == 401 || resp.status().as_u16() == 403 {
                live_auth_rejected = true;
                return None;
            }
            if resp.status().is_success() {
                if let Ok(text) = resp.text().await {
                    if text.trim().is_empty() {
                        return Some(Value::Null);
                    }
                    if let Ok(v) = serde_json::from_str::<Value>(&text) {
                        return Some(v);
                    }
                }
            }
            None
        });

        match forwarded {
            Some(Value::Null) => continue, // notification accepted
            Some(v) => {
                if let Ok(s) = serde_json::to_string(&v) {
                    let _ = writeln!(out, "{s}");
                    let _ = out.flush();
                }
            }
            None if live_auth_rejected => {
                let req_id = req.get("id").cloned().filter(|v| !v.is_null());
                let err = jsonrpc_error(
                    req_id,
                    -32001,
                    "Live Brexzen Search MCP server rejected authentication (401/403). Check Bearer token in Settings -> Developer & MCP.",
                );
                let _ = writeln!(out, "{err}");
                let _ = out.flush();
            }
            None => {
                // Lazy offline fallback only when no live GUI MCP server is reachable.
                let app = lazy_app.get_or_insert_with(|| AppState::initialize(custom_dir.clone()));
                if let Some(resp) = rt.block_on(handle_mcp_jsonrpc(app, req)) {
                    if let Ok(s) = serde_json::to_string(&resp) {
                        let _ = writeln!(out, "{s}");
                        let _ = out.flush();
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mcp_initialize_tools_list_and_system_tools() {
        let dir = std::env::temp_dir().join(format!("brex_mcp_test_{}", Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&dir);
        let app = AppState::initialize(Some(dir.clone()));

        let init = handle_mcp_jsonrpc(
            &app,
            json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {} }),
        )
        .await
        .expect("init response");
        assert_eq!(init["result"]["protocolVersion"], MCP_PROTOCOL_VERSION);
        assert_eq!(init["result"]["serverInfo"]["name"], "brexzen-search");

        let tools = handle_mcp_jsonrpc(
            &app,
            json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
        )
        .await
        .expect("tools response");
        let list = tools["result"]["tools"].as_array().expect("tools array");
        assert!(list.iter().any(|t| t["name"] == "browser_execute_js"));
        assert!(list.iter().any(|t| t["name"] == "browser_get_debug_info"));
        assert!(list.iter().any(|t| t["name"] == "system_get_environment"));

        let env_call = handle_mcp_jsonrpc(
            &app,
            json!({
                "jsonrpc": "2.0",
                "id": 3,
                "method": "tools/call",
                "params": { "name": "system_get_environment", "arguments": {} }
            }),
        )
        .await
        .expect("env tool response");
        assert_eq!(env_call["result"]["isError"], false);

        // Also test CSV/Excel formula evaluation via browser_read_document
        let csv_path = dir.join("sample.csv");
        let mut f = std::fs::File::create(&csv_path).unwrap();
        writeln!(f, "Item,Value\nA,10\nB,25").unwrap();
        let doc_call = handle_mcp_jsonrpc(
            &app,
            json!({
                "jsonrpc": "2.0",
                "id": 4,
                "method": "tools/call",
                "params": {
                    "name": "browser_read_document",
                    "arguments": {
                        "path": csv_path.to_string_lossy(),
                        "formula": "=SUM(B2:B3)"
                    }
                }
            }),
        )
        .await
        .expect("doc tool response");
        assert_eq!(doc_call["result"]["isError"], false);
        let body_text = doc_call["result"]["content"][0]["text"].as_str().unwrap();
        assert!(body_text.contains("35"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn validates_loopback_origin_and_constant_time_token() {
        assert!(is_loopback_origin(""));
        assert!(is_loopback_origin("http://127.0.0.1:9229"));
        assert!(is_loopback_origin("http://localhost:3000"));
        assert!(!is_loopback_origin("https://evil.example.com"));

        assert!(constant_time_eq("abc123", "abc123"));
        assert!(!constant_time_eq("abc123", "abc124"));
        assert!(!constant_time_eq("abc", "abcd"));
    }

    #[tokio::test]
    async fn mcp_http_server_starts_serves_jsonrpc_and_stops() {
        let dir = std::env::temp_dir().join(format!("brex_mcp_http_{}", Uuid::new_v4()));
        let _ = std::fs::create_dir_all(&dir);
        let app = AppState::initialize(Some(dir.clone()));

        // Pick an ephemeral localhost port cleanly before enabling MCP on that port.
        let probe = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let free_port = probe.local_addr().unwrap().port();
        drop(probe);

        {
            let mut g = app.inner.write().unwrap();
            g.settings.mcp_server_enabled = true;
            g.settings.mcp_port = free_port;
            g.settings.mcp_require_auth = true;
            g.settings.mcp_auth_token = "secret-mcp-test-token".to_string();
        }
        app.sync_mcp_server();

        let mut ready = false;
        for _ in 0..25 {
            if app.inner.read().unwrap().mcp_listening_port == Some(free_port) {
                ready = true;
                break;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        assert!(ready, "MCP HTTP server should bind to 127.0.0.1:{free_port}");

        let client = reqwest::Client::new();
        let url = format!("http://127.0.0.1:{free_port}/mcp");

        // Unauthenticated POST should return 401 Unauthorized.
        let unauth = client
            .post(&url)
            .json(&json!({ "jsonrpc": "2.0", "id": 1, "method": "ping" }))
            .send()
            .await
            .unwrap();
        assert_eq!(unauth.status().as_u16(), 401);

        // Authorized POST should return 200 OK with MCP JSON-RPC response.
        let ok_resp = client
            .post(&url)
            .bearer_auth("secret-mcp-test-token")
            .json(&json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }))
            .send()
            .await
            .unwrap();
        assert_eq!(ok_resp.status().as_u16(), 200);
        let body: Value = ok_resp.json().await.unwrap();
        assert!(body["result"]["tools"].as_array().unwrap().len() >= 15);

        // Empty JSON-RPC batch must return HTTP 400 with -32600 instead of 200 [].
        let bad_batch = client
            .post(&url)
            .bearer_auth("secret-mcp-test-token")
            .json(&json!([]))
            .send()
            .await
            .unwrap();
        assert_eq!(bad_batch.status().as_u16(), 400);
        let err_body: Value = bad_batch.json().await.unwrap();
        assert_eq!(err_body["error"]["code"], -32600);

        // Notification-only batch must return HTTP 202 Accepted.
        let notif_batch = client
            .post(&url)
            .bearer_auth("secret-mcp-test-token")
            .json(&json!([{ "jsonrpc": "2.0", "method": "notifications/initialized" }]))
            .send()
            .await
            .unwrap();
        assert_eq!(notif_batch.status().as_u16(), 202);

        // Browser type missing text/value should report a clear parameter error.
        let type_missing = client
            .post(&url)
            .bearer_auth("secret-mcp-test-token")
            .json(&json!({
                "jsonrpc": "2.0",
                "id": 99,
                "method": "tools/call",
                "params": {
                    "name": "browser_type",
                    "arguments": { "selector": "#qa-input" }
                }
            }))
            .send()
            .await
            .unwrap();
        assert_eq!(type_missing.status().as_u16(), 200);
        let tm_body: Value = type_missing.json().await.unwrap();
        assert_eq!(tm_body["result"]["isError"], true);

        app.stop_mcp_server();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
