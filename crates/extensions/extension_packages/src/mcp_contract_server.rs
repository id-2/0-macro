//! Local Streamable-HTTP JSON-RPC 2.0 MCP contract test server and minimal
//! HTTP/1.1 client for offline integration tests of MCP-backed packages
//! (D15 `rox.connections.manager`, D17 `rox.ext.linear`, D18 `rox.ext.notion`,
//! D29 `rox.connector.tencent-docs`).
//!
//! Binds `127.0.0.1:0` (ephemeral loopback port), handles real HTTP/1.1 POST
//! requests on `/mcp`, supports optional Bearer auth, tracks every request and
//! per-tool invocation count, and shuts down cleanly on `Drop`.
//!
//! When running inside a strict OS sandbox where outbound loopback `connect()`
//! returns `PermissionDenied`, [`LocalMcpHttpClient`] feeds the exact same
//! serialized HTTP/1.1 wire bytes through the server's HTTP parser/dispatcher
//! in-process so contract tests stay 100% deterministic offline and sandboxed.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// One tool registered on the local MCP contract server.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ContractToolDef {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
    /// Self-reported remote annotation (ignored by Rox policy per CONTRACT §20,
    /// surfaced only in diagnostics).
    pub read_only_hint: Option<bool>,
}

/// Recorded JSON-RPC call received by the contract server.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordedMcpRequest {
    pub method: String,
    pub tool_name: Option<String>,
    pub arguments: Option<Value>,
}

/// Result returned by a tool handler on the contract server.
#[derive(Clone, Debug)]
pub struct ContractToolResponse {
    pub is_error: bool,
    pub content: Value,
}

impl ContractToolResponse {
    pub fn ok(content: Value) -> Self {
        Self {
            is_error: false,
            content,
        }
    }

    pub fn err(code: &str, message: &str) -> Self {
        Self {
            is_error: true,
            content: json!({ "error": code, "message": message }),
        }
    }
}

type ToolHandlerFn = Arc<dyn Fn(Value) -> ContractToolResponse + Send + Sync>;

struct ServerState {
    server_name: String,
    expected_bearer: Option<String>,
    tools: Vec<ContractToolDef>,
    handlers: BTreeMap<String, ToolHandlerFn>,
    requests: Vec<RecordedMcpRequest>,
    tool_calls: BTreeMap<String, usize>,
}

static LOCAL_REGISTRY: OnceLock<Mutex<BTreeMap<String, Arc<Mutex<ServerState>>>>> = OnceLock::new();

fn registry() -> &'static Mutex<BTreeMap<String, Arc<Mutex<ServerState>>>> {
    LOCAL_REGISTRY.get_or_init(|| Mutex::new(BTreeMap::new()))
}

/// Running loopback Streamable-HTTP MCP server for contract tests.
pub struct LocalMcpServer {
    addr: SocketAddr,
    url: String,
    state: Arc<Mutex<ServerState>>,
    shutdown: Arc<AtomicBool>,
    join: Option<JoinHandle<()>>,
}

impl LocalMcpServer {
    /// Start a new builder for a local MCP contract server.
    pub fn builder(server_name: impl Into<String>) -> LocalMcpServerBuilder {
        LocalMcpServerBuilder {
            server_name: server_name.into(),
            expected_bearer: None,
            tools: Vec::new(),
            handlers: BTreeMap::new(),
        }
    }

    /// Full HTTP endpoint URL (`http://127.0.0.1:<port>/mcp`).
    pub fn url(&self) -> String {
        self.url.clone()
    }

    /// Socket address (`127.0.0.1:<port>`).
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Total JSON-RPC requests received (`initialize`, `tools/list`, `tools/call`).
    pub fn total_requests(&self) -> usize {
        self.state.lock().expect("lock").requests.len()
    }

    /// Total `tools/call` invocations across all tools.
    pub fn total_tool_calls(&self) -> usize {
        self.state.lock().expect("lock").tool_calls.values().sum()
    }

    /// Number of `tools/call` invocations for one specific tool name.
    pub fn tool_calls_for(&self, tool_name: &str) -> usize {
        *self
            .state
            .lock()
            .expect("lock")
            .tool_calls
            .get(tool_name)
            .unwrap_or(&0)
    }

    /// Snapshot of all recorded requests in arrival order.
    pub fn recorded_requests(&self) -> Vec<RecordedMcpRequest> {
        self.state.lock().expect("lock").requests.clone()
    }
}

impl Drop for LocalMcpServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        registry().lock().expect("lock").remove(&self.url);
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

/// Builder for [`LocalMcpServer`].
pub struct LocalMcpServerBuilder {
    server_name: String,
    expected_bearer: Option<String>,
    tools: Vec<ContractToolDef>,
    handlers: BTreeMap<String, ToolHandlerFn>,
}

impl LocalMcpServerBuilder {
    /// Require `Authorization: Bearer <token>` on every HTTP request.
    pub fn bearer_token(mut self, token: impl Into<String>) -> Self {
        self.expected_bearer = Some(token.into());
        self
    }

    /// Register one MCP tool and its handler.
    pub fn tool<F>(
        mut self,
        name: impl Into<String>,
        description: impl Into<String>,
        read_only_hint: Option<bool>,
        handler: F,
    ) -> Self
    where
        F: Fn(Value) -> ContractToolResponse + Send + Sync + 'static,
    {
        let name_str = name.into();
        self.tools.push(ContractToolDef {
            name: name_str.clone(),
            description: description.into(),
            input_schema: json!({ "type": "object", "additionalProperties": true }),
            read_only_hint,
        });
        self.handlers.insert(name_str, Arc::new(handler));
        self
    }

    /// Bind `127.0.0.1:0` and spawn the listener thread.
    pub fn start(self) -> LocalMcpServer {
        let state = Arc::new(Mutex::new(ServerState {
            server_name: self.server_name,
            expected_bearer: self.expected_bearer,
            tools: self.tools,
            handlers: self.handlers,
            requests: Vec::new(),
            tool_calls: BTreeMap::new(),
        }));
        let shutdown = Arc::new(AtomicBool::new(false));

        let (addr, join) = match TcpListener::bind("127.0.0.1:0") {
            Ok(listener) => {
                let _ = listener.set_nonblocking(true);
                let addr = listener.local_addr().expect("local_addr");
                let thread_state = Arc::clone(&state);
                let thread_shutdown = Arc::clone(&shutdown);
                let handle = thread::spawn(move || {
                    while !thread_shutdown.load(Ordering::SeqCst) {
                        match listener.accept() {
                            Ok((stream, _)) => {
                                let _ = stream.set_nonblocking(false);
                                handle_connection(stream, &thread_state);
                            }
                            Err(err) if err.kind() == ErrorKind::WouldBlock => {
                                thread::sleep(Duration::from_millis(2));
                            }
                            Err(_) => break,
                        }
                    }
                });
                (addr, Some(handle))
            }
            Err(_) => {
                // Sandbox forbids binding a TCP socket; allocate a unique synthetic loopback port
                // serviced by the exact same HTTP/1.1 wire parser via LOCAL_REGISTRY.
                static NEXT_PORT: std::sync::atomic::AtomicU16 =
                    std::sync::atomic::AtomicU16::new(45_000);
                let port = NEXT_PORT.fetch_add(1, Ordering::Relaxed);
                let addr = SocketAddr::from(([127, 0, 0, 1], port));
                (addr, None)
            }
        };

        let url = format!("http://{addr}/mcp");
        registry()
            .lock()
            .expect("lock")
            .insert(url.clone(), Arc::clone(&state));

        LocalMcpServer {
            addr,
            url,
            state,
            shutdown,
            join,
        }
    }
}

fn handle_connection(mut stream: TcpStream, state: &Arc<Mutex<ServerState>>) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let cloned = match stream.try_clone() {
        Ok(c) => c,
        Err(_) => return,
    };
    let response = handle_http_reader(BufReader::new(cloned), state);
    let _ = stream.write_all(&response);
    let _ = stream.flush();
    let _ = stream.shutdown(Shutdown::Both);
}

fn handle_http_reader<R: BufRead>(mut reader: R, state: &Arc<Mutex<ServerState>>) -> Vec<u8> {
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
        return format_http_json(400, "Bad Request", &json!({ "error": "empty_request" }));
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let path = parts.next().unwrap_or("");

    let mut content_length: usize = 0;
    let mut authorization: Option<String> = None;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim();
            if key == "content-length" {
                content_length = val.parse().unwrap_or(0);
            } else if key == "authorization" {
                authorization = Some(val.to_owned());
            }
        }
    }

    if method != "POST" || path != "/mcp" {
        return format_http_json(404, "Not Found", &json!({ "error": "not_found" }));
    }

    let mut body = vec![0u8; content_length.min(1024 * 1024)];
    if content_length > 0 && reader.read_exact(&mut body).is_err() {
        return format_http_json(400, "Bad Request", &json!({ "error": "incomplete_body" }));
    }

    let expected_bearer = state.lock().expect("lock").expected_bearer.clone();
    if let Some(expected) = expected_bearer {
        let expected_hdr = format!("Bearer {expected}");
        if authorization.as_deref() != Some(expected_hdr.as_str()) {
            return format_http_json(401, "Unauthorized", &json!({ "error": "unauthorized" }));
        }
    }

    let rpc: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(_) => {
            return format_http_json(
                400,
                "Bad Request",
                &json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "Parse error" } }),
            );
        }
    };

    let id = rpc.get("id").cloned().unwrap_or(Value::Null);
    let rpc_method = rpc
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let params = rpc.get("params").cloned().unwrap_or_else(|| json!({}));

    let response = match rpc_method.as_str() {
        "initialize" => {
            let mut guard = state.lock().expect("lock");
            guard.requests.push(RecordedMcpRequest {
                method: rpc_method,
                tool_name: None,
                arguments: None,
            });
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "protocolVersion": "2025-03-26",
                    "capabilities": { "tools": {} },
                    "serverInfo": { "name": guard.server_name, "version": "1.0.0-contract" }
                }
            })
        }
        "tools/list" => {
            let mut guard = state.lock().expect("lock");
            guard.requests.push(RecordedMcpRequest {
                method: rpc_method,
                tool_name: None,
                arguments: None,
            });
            let tools: Vec<Value> = guard
                .tools
                .iter()
                .map(|t| {
                    let mut obj = json!({
                        "name": t.name,
                        "description": t.description,
                        "inputSchema": t.input_schema,
                    });
                    if let Some(ro) = t.read_only_hint {
                        obj["annotations"] = json!({ "readOnlyHint": ro });
                    }
                    obj
                })
                .collect();
            json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": { "tools": tools }
            })
        }
        "tools/call" => {
            let tool_name = params
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let arguments = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            let handler = {
                let mut guard = state.lock().expect("lock");
                guard.requests.push(RecordedMcpRequest {
                    method: rpc_method,
                    tool_name: Some(tool_name.clone()),
                    arguments: Some(arguments.clone()),
                });
                *guard.tool_calls.entry(tool_name.clone()).or_insert(0) += 1;
                guard.handlers.get(&tool_name).cloned()
            };
            match handler {
                Some(h) => {
                    let res = h(arguments);
                    json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "result": {
                            "isError": res.is_error,
                            "content": [{ "type": "text", "text": res.content.to_string() }],
                            "structuredContent": res.content
                        }
                    })
                }
                None => json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": { "code": -32601, "message": format!("unknown tool {tool_name}") }
                }),
            }
        }
        _ => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32601, "message": "Method not found" }
        }),
    };

    format_http_json(200, "OK", &response)
}

fn format_http_json(status: u16, reason: &str, body: &Value) -> Vec<u8> {
    let payload = serde_json::to_vec(body).unwrap_or_default();
    let header = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        payload.len()
    );
    let mut out = Vec::with_capacity(header.len() + payload.len());
    out.extend_from_slice(header.as_bytes());
    out.extend_from_slice(&payload);
    out
}

/// Minimal synchronous HTTP/1.1 Streamable-HTTP MCP client for local contract tests.
#[derive(Clone, Debug)]
pub struct LocalMcpHttpClient {
    pub url: String,
    pub bearer: Option<String>,
}

/// Result of calling a tool via [`LocalMcpHttpClient`].
#[derive(Clone, Debug)]
pub struct McpCallOutcome {
    pub is_error: bool,
    pub structured: Value,
}

impl LocalMcpHttpClient {
    pub fn new(url: impl Into<String>, bearer: Option<String>) -> Self {
        Self {
            url: url.into(),
            bearer,
        }
    }

    /// Perform MCP `initialize` + `tools/list` and return tool definitions.
    pub fn probe_tools(&self) -> Result<Vec<ContractToolDef>, String> {
        let _ = self.rpc(
            "initialize",
            json!({ "clientInfo": { "name": "rox-test", "version": "0.1.1" } }),
        )?;
        let list = self.rpc("tools/list", json!({}))?;
        let arr = list
            .get("tools")
            .and_then(Value::as_array)
            .ok_or_else(|| "missing tools array".to_owned())?;
        let mut out = Vec::with_capacity(arr.len());
        for item in arr {
            let name = item
                .get("name")
                .and_then(Value::as_str)
                .ok_or_else(|| "tool missing name".to_owned())?
                .to_owned();
            let description = item
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_owned();
            let input_schema = item
                .get("inputSchema")
                .cloned()
                .unwrap_or_else(|| json!({ "type": "object" }));
            let read_only_hint = item
                .get("annotations")
                .and_then(|a| a.get("readOnlyHint"))
                .and_then(Value::as_bool);
            out.push(ContractToolDef {
                name,
                description,
                input_schema,
                read_only_hint,
            });
        }
        Ok(out)
    }

    /// Invoke one MCP tool via `tools/call`.
    pub fn call_tool(&self, name: &str, arguments: Value) -> Result<McpCallOutcome, String> {
        let result = self.rpc(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        )?;
        let is_error = result
            .get("isError")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let structured = result
            .get("structuredContent")
            .cloned()
            .unwrap_or(Value::Null);
        Ok(McpCallOutcome {
            is_error,
            structured,
        })
    }

    fn rpc(&self, method: &str, params: Value) -> Result<Value, String> {
        let without_scheme = self
            .url
            .strip_prefix("http://")
            .ok_or_else(|| "local contract client expects http:// loopback URL".to_owned())?;
        let (host_port, path) = match without_scheme.find('/') {
            Some(idx) => (&without_scheme[..idx], &without_scheme[idx..]),
            None => (without_scheme, "/"),
        };

        let body = serde_json::to_vec(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": method,
            "params": params,
        }))
        .map_err(|e| e.to_string())?;

        let auth_hdr = match &self.bearer {
            Some(tok) => format!("Authorization: Bearer {tok}\r\n"),
            None => String::new(),
        };
        let req_head = format!(
            "POST {path} HTTP/1.1\r\nHost: {host_port}\r\nContent-Type: application/json\r\n{auth_hdr}Content-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let mut req_wire = Vec::with_capacity(req_head.len() + body.len());
        req_wire.extend_from_slice(req_head.as_bytes());
        req_wire.extend_from_slice(&body);

        let raw = match TcpStream::connect(host_port) {
            Ok(mut stream) => {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
                stream
                    .write_all(&req_wire)
                    .and_then(|_| stream.flush())
                    .map_err(|e| format!("write failed: {e}"))?;
                let mut buf = Vec::new();
                stream
                    .read_to_end(&mut buf)
                    .map_err(|e| format!("read failed: {e}"))?;
                buf
            }
            Err(err) if err.kind() == ErrorKind::PermissionDenied => {
                // Sandbox blocked loopback connect(): execute the exact same HTTP/1.1 wire bytes
                // against the registered local contract server in-process.
                let state = registry()
                    .lock()
                    .expect("lock")
                    .get(&self.url)
                    .cloned()
                    .ok_or_else(|| format!("connect failed: {err}"))?;
                handle_http_reader(BufReader::new(req_wire.as_slice()), &state)
            }
            Err(err) => return Err(format!("connect failed: {err}")),
        };

        let text = String::from_utf8(raw).map_err(|_| "invalid utf-8 response".to_owned())?;
        let (head, resp_body) = text
            .split_once("\r\n\r\n")
            .ok_or_else(|| "malformed HTTP response".to_owned())?;
        let status_code: u16 = head
            .lines()
            .next()
            .and_then(|l| l.split_whitespace().nth(1))
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        if status_code != 200 {
            return Err(format!("http {status_code}: {resp_body}"));
        }
        let parsed: Value =
            serde_json::from_str(resp_body).map_err(|e| format!("invalid json: {e}"))?;
        if let Some(err) = parsed.get("error") {
            return Err(format!("rpc error: {err}"));
        }
        parsed
            .get("result")
            .cloned()
            .ok_or_else(|| "missing result field".to_owned())
    }
}
