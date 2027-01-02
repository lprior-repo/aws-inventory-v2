#[cfg(test)]
use super::MAX_RESPONSE_BYTES;
use super::{
    MAX_REQUEST_FRAME_BYTES, ToolBudget, ToolMethod, ToolReject, ToolRequest, authorize_tool_call,
    check_request_frame_length,
};
use serde_json::{Value, json};
use std::{future::Future, io::Write, pin::Pin};
#[cfg(test)]
use tokio::io::AsyncReadExt;
use tokio::{
    io::{
        AsyncBufRead, AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader, stdin,
        stdout,
    },
    sync::mpsc,
    task::JoinHandle,
    time::Duration,
};
use tokio_util::sync::CancellationToken;

const JSONRPC_VERSION: &str = "2.0";
const MCP_VERSION: &str = "2025-03-26";
const MAX_REQUEST_ID_BYTES: usize = 256;
const CALL_CLEANUP_GRACE: Duration = Duration::from_millis(50);
const MAX_BUFFERED_FRAME_BYTES: usize = MAX_REQUEST_FRAME_BYTES + 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum McpFrameError {
    #[error("MCP request frame is empty")]
    Empty,
    #[error("MCP request frame exceeds its byte limit")]
    TooLarge,
    #[error("MCP request frame is malformed JSON")]
    Malformed,
}

#[derive(Debug, thiserror::Error)]
pub enum McpError {
    #[error("MCP stdio read or write failed")]
    Io(#[from] std::io::Error),
    #[error("MCP response serialization failed")]
    Serialize(#[from] serde_json::Error),
    #[error("MCP input reader stopped unexpectedly")]
    ReaderStopped,
}

enum InputFrame {
    Json(Value),
    Error(&'static str),
    Eof,
}

pub async fn serve_stdio<F, Fut>(shutdown: &CancellationToken, dispatch: F) -> Result<(), McpError>
where
    F: FnMut(ToolMethod, Value, ToolBudget, CancellationToken) -> Fut,
    Fut: Future<Output = Result<Value, String>>,
{
    serve_io(shutdown, stdin(), stdout(), dispatch).await
}

pub async fn serve_io<R, W, F, Fut>(
    shutdown: &CancellationToken,
    input: R,
    mut output: W,
    mut dispatch: F,
) -> Result<(), McpError>
where
    R: AsyncRead + Unpin + Send + 'static,
    W: AsyncWrite + Unpin,
    F: FnMut(ToolMethod, Value, ToolBudget, CancellationToken) -> Fut,
    Fut: Future<Output = Result<Value, String>>,
{
    let (sender, mut receiver) = mpsc::channel(1);
    let mut reader_task = tokio::spawn(read_input(input, sender));
    let result = serve_frames(
        &mut CallContext {
            receiver: &mut receiver,
            output: &mut output,
            shutdown,
        },
        &mut dispatch,
    )
    .await;
    if !receiver.is_closed() {
        reader_task.abort();
    }
    let joined = reader_result(&mut reader_task).await;
    result?;
    joined
}

async fn serve_frames<F, Fut>(
    context: &mut CallContext<'_, impl AsyncWrite + Unpin>,
    dispatch: &mut F,
) -> Result<(), McpError>
where
    F: FnMut(ToolMethod, Value, ToolBudget, CancellationToken) -> Fut,
    Fut: Future<Output = Result<Value, String>>,
{
    loop {
        let frame = tokio::select! {
            biased;
            () = context.shutdown.cancelled() => return Ok(()),
            frame = context.receiver.recv() => frame,
        };
        let Some(frame) = frame else {
            return Ok(());
        };
        match frame {
            InputFrame::Eof => return Ok(()),
            InputFrame::Error(message) => {
                write_error(&mut *context.output, Value::Null, -32700, message).await?;
            }
            InputFrame::Json(request) if invalid_envelope(&request) => {
                write_invalid_request(&mut *context.output, &request).await?;
            }
            InputFrame::Json(mut request) if is_tool_call(&request) => {
                run_call(&mut request, context, dispatch).await?;
            }
            InputFrame::Json(request) => {
                process_non_call(&request, &mut *context.output).await?;
            }
        }
    }
}

async fn run_call<F, Fut>(
    request: &mut Value,
    context: &mut CallContext<'_, impl AsyncWrite + Unpin>,
    dispatch: &mut F,
) -> Result<(), McpError>
where
    F: FnMut(ToolMethod, Value, ToolBudget, CancellationToken) -> Fut,
    Fut: Future<Output = Result<Value, String>>,
{
    let Some(id) = take_request_id(request) else {
        return write_error(context.output, Value::Null, -32600, "Invalid Request").await;
    };
    let Some(name) = request
        .get("params")
        .and_then(Value::as_object)
        .and_then(|params| params.get("name"))
        .and_then(Value::as_str)
    else {
        return write_error(context.output, id, -32600, "Invalid Request").await;
    };
    let Some(method) = ToolMethod::parse(name) else {
        return write_error(context.output, id, -32602, "Method not allowed").await;
    };
    let mut arguments = take_arguments(request);
    let Some(argument_map) = arguments.as_object() else {
        return write_error(
            context.output,
            id,
            -32602,
            "Tool arguments must be an object",
        )
        .await;
    };
    if !valid_arguments(method, argument_map) {
        return write_error(
            context.output,
            id.clone(),
            -32602,
            "Tool arguments are invalid",
        )
        .await;
    }
    let authorized = match authorize_request(method, argument_map) {
        Ok(authorized) => authorized,
        Err(AuthorizationError::InvalidBudget) => {
            return write_error(
                context.output,
                id,
                -32602,
                "Tool budget is outside its limits",
            )
            .await;
        }
        Err(AuthorizationError::Rejected(reject)) => {
            return write_tool_reject(context.output, id, reject).await;
        }
    };
    dispatch_call(&authorized, id, &mut arguments, context, dispatch).await
}

enum AuthorizationError {
    InvalidBudget,
    Rejected(ToolReject),
}

struct AuthorizedRequest {
    method: ToolMethod,
    budget: ToolBudget,
}

fn authorize_request(
    method: ToolMethod,
    arguments: &serde_json::Map<String, Value>,
) -> Result<AuthorizedRequest, AuthorizationError> {
    let budget =
        requested_budget(method, arguments).map_err(|_| AuthorizationError::InvalidBudget)?;
    let request = ToolRequest {
        method: method.as_str(),
    };
    authorize_tool_call(&request, &ToolMethod::ALL, budget)
        .map_err(AuthorizationError::Rejected)?;
    Ok(AuthorizedRequest { method, budget })
}

fn take_request_id(request: &mut Value) -> Option<Value> {
    request
        .as_object_mut()
        .and_then(|object| object.remove("id"))
}

fn take_arguments(request: &mut Value) -> Value {
    request
        .as_object_mut()
        .and_then(|object| object.get_mut("params"))
        .and_then(Value::as_object_mut)
        .and_then(|params| params.remove("arguments"))
        .unwrap_or_else(|| json!({}))
}

struct CallContext<'a, W: ?Sized> {
    receiver: &'a mut mpsc::Receiver<InputFrame>,
    output: &'a mut W,
    shutdown: &'a CancellationToken,
}

async fn dispatch_call<F, Fut>(
    authorized: &AuthorizedRequest,
    id: Value,
    arguments: &mut Value,
    context: &mut CallContext<'_, impl AsyncWrite + Unpin>,
    dispatch: &mut F,
) -> Result<(), McpError>
where
    F: FnMut(ToolMethod, Value, ToolBudget, CancellationToken) -> Fut,
    Fut: Future<Output = Result<Value, String>>,
{
    let call_cancel = context.shutdown.child_token();
    let future = dispatch(
        authorized.method,
        std::mem::take(arguments),
        authorized.budget,
        call_cancel.clone(),
    );
    tokio::pin!(future);
    let deadline = tokio::time::sleep(Duration::from_millis(authorized.budget.deadline_ms));
    tokio::pin!(deadline);
    loop {
        match tokio::select! {
            biased;
            () = context.shutdown.cancelled() => DispatchEvent::Shutdown,
            result = &mut future => DispatchEvent::Finished(result),
            () = &mut deadline => DispatchEvent::Deadline,
            frame = context.receiver.recv() => DispatchEvent::Frame(frame),
        } {
            DispatchEvent::Shutdown => {
                call_cancel.cancel();
                settle_cancelled(future.as_mut()).await;
                return Ok(());
            }
            DispatchEvent::Finished(result) => {
                return finish_call(result, id, &mut *context.output, &call_cancel).await;
            }
            DispatchEvent::Deadline => {
                call_cancel.cancel();
                let reply =
                    write_error(&mut *context.output, id, -32000, "Tool deadline exceeded").await;
                settle_cancelled(future.as_mut()).await;
                return reply;
            }
            DispatchEvent::Frame(frame) => {
                if let Some(result) = handle_busy_frame(
                    frame,
                    &id,
                    &mut *context.output,
                    &call_cancel,
                    future.as_mut(),
                )
                .await?
                {
                    return result;
                }
            }
        }
    }
}

enum DispatchEvent {
    Shutdown,
    Finished(Result<Value, String>),
    Deadline,
    Frame(Option<InputFrame>),
}

async fn finish_call(
    result: Result<Value, String>,
    id: Value,
    output: &mut (impl AsyncWrite + Unpin),
    call_cancel: &CancellationToken,
) -> Result<(), McpError> {
    if call_cancel.is_cancelled() {
        return write_error(output, id, -32800, "Request cancelled").await;
    }
    match result {
        Ok(content) => {
            write_result(
                output,
                id,
                json!({"content":[{"type":"text","text":content.to_string()}]}),
            )
            .await
        }
        Err(message) => write_error(output, id, -32000, &message).await,
    }
}

async fn handle_busy_frame(
    frame: Option<InputFrame>,
    id: &Value,
    output: &mut (impl AsyncWrite + Unpin),
    call_cancel: &CancellationToken,
    future: Pin<&mut impl Future<Output = Result<Value, String>>>,
) -> Result<Option<Result<(), McpError>>, McpError> {
    match frame {
        Some(InputFrame::Json(incoming)) => {
            if cancellation_matches(&incoming, id) {
                call_cancel.cancel();
                let reply = write_error(output, id.clone(), -32800, "Request cancelled").await;
                settle_cancelled(future).await;
                return Ok(Some(reply));
            }
            process_busy_frame(&incoming, output).await?;
        }
        Some(InputFrame::Error(message)) => {
            write_error(output, Value::Null, -32700, message).await?;
        }
        Some(InputFrame::Eof) | None => {
            call_cancel.cancel();
            let reply =
                write_error(output, id.clone(), -32800, "Input closed during request").await;
            settle_cancelled(future).await;
            return Ok(Some(reply));
        }
    }
    Ok(None)
}

async fn settle_cancelled(future: Pin<&mut impl Future>) {
    tokio::time::timeout(CALL_CLEANUP_GRACE, future).await.ok();
}

async fn process_non_call(
    request: &Value,
    output: &mut (impl AsyncWrite + Unpin),
) -> Result<(), McpError> {
    let Some(id) = request.get("id").cloned() else {
        return Ok(());
    };
    let method = request
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match method {
        "initialize" => write_result(
            output,
            id,
            json!({
                "protocolVersion": MCP_VERSION,
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "aws-inventory-local", "version": env!("CARGO_PKG_VERSION")}
            }),
        )
        .await,
        "ping" => write_result(output, id, json!({})).await,
        "tools/list" => write_result(output, id, tool_catalog()).await,
        _ => write_error(output, id, -32601, "Method not found").await,
    }
}

async fn process_busy_frame(
    request: &Value,
    output: &mut (impl AsyncWrite + Unpin),
) -> Result<(), McpError> {
    if invalid_envelope(request) {
        return write_invalid_request(output, request).await;
    }
    if let Some(id) = request.get("id").filter(|_| is_tool_call(request)) {
        return write_error(
            output,
            id.clone(),
            -32002,
            "A tool request is already active",
        )
        .await;
    }
    process_non_call(request, output).await
}

fn cancellation_matches(request: &Value, active_id: &Value) -> bool {
    request.get("jsonrpc").and_then(Value::as_str) == Some(JSONRPC_VERSION)
        && request.get("method").and_then(Value::as_str) == Some("notifications/cancelled")
        && request
            .get("params")
            .and_then(|params| params.get("requestId"))
            == Some(active_id)
}

fn valid_jsonrpc_request(request: &Value) -> bool {
    request.as_object().is_some_and(|object| {
        object.get("jsonrpc").and_then(Value::as_str) == Some(JSONRPC_VERSION)
            && object.get("method").and_then(Value::as_str).is_some()
    })
}

fn valid_request_id(id: &Value) -> bool {
    match id {
        Value::String(value) => !value.is_empty() && value.len() <= MAX_REQUEST_ID_BYTES,
        Value::Number(_) => true,
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => false,
    }
}

fn invalid_envelope(request: &Value) -> bool {
    !valid_jsonrpc_request(request) || request.get("id").is_some_and(|id| !valid_request_id(id))
}

fn is_tool_call(request: &Value) -> bool {
    request.get("id").is_some()
        && request.get("method").and_then(Value::as_str) == Some("tools/call")
}

async fn write_invalid_request(
    output: &mut (impl AsyncWrite + Unpin),
    request: &Value,
) -> Result<(), McpError> {
    let id = request
        .get("id")
        .filter(|id| valid_request_id(id))
        .cloned()
        .unwrap_or(Value::Null);
    write_error(output, id, -32600, "Invalid Request").await
}

fn valid_arguments(method: ToolMethod, args: &serde_json::Map<String, Value>) -> bool {
    let allowed: &[&str] = match method {
        ToolMethod::Search => &[
            "account",
            "region",
            "kind",
            "text",
            "tag_key",
            "tag_value",
            "next",
            "as_of_ms",
            "limit",
            "max_bytes",
            "deadline_ms",
        ],
        ToolMethod::Path => &[
            "from",
            "to",
            "as_of_ms",
            "limit",
            "max_bytes",
            "deadline_ms",
        ],
        ToolMethod::History => &["search", "as_of_ms", "limit", "max_bytes", "deadline_ms"],
        ToolMethod::NamedQuery => &[
            "query_id",
            "account_id",
            "region",
            "limit",
            "max_bytes",
            "deadline_ms",
        ],
    };
    args.keys().all(|key| allowed.contains(&key.as_str()))
        && args.iter().all(|(key, value)| {
            if matches!(
                key.as_str(),
                "limit" | "max_bytes" | "deadline_ms" | "as_of_ms"
            ) {
                value.as_u64().is_some()
            } else if key == "from" || key == "to" {
                valid_resource_key(value)
            } else {
                value.as_str().is_some_and(|text| {
                    let maximum = match (method, key.as_str()) {
                        (ToolMethod::Search, "tag_key") => 512,
                        (ToolMethod::Search, "tag_value") => 1_024,
                        (ToolMethod::Search, "next") => 32_768,
                        (ToolMethod::Search, "text") | (ToolMethod::History, "search") => 256,
                        _ => 256,
                    };
                    valid_text(text, maximum)
                })
            }
        })
        && match method {
            ToolMethod::Search => args.contains_key("tag_key") || !args.contains_key("tag_value"),
            ToolMethod::Path => args.contains_key("from") && args.contains_key("to"),
            ToolMethod::NamedQuery => args.get("query_id").and_then(Value::as_str).is_some(),
            _ => true,
        }
}

fn valid_text(text: &str, maximum: usize) -> bool {
    text.len() <= maximum && !text.contains('\0')
}

fn valid_resource_key(value: &Value) -> bool {
    let Some(object) = value.as_object() else {
        return false;
    };
    ["account", "region", "kind", "id"].iter().all(|field| {
        object
            .get(*field)
            .and_then(Value::as_str)
            .is_some_and(|text| valid_text(text, 256))
    }) && object
        .keys()
        .all(|key| ["account", "region", "kind", "id"].contains(&key.as_str()))
}

fn requested_budget(
    method: ToolMethod,
    arguments: &serde_json::Map<String, Value>,
) -> Result<ToolBudget, ToolReject> {
    let defaults = match method {
        ToolMethod::Search => ToolBudget::search_default(),
        ToolMethod::Path => ToolBudget::path_default(),
        ToolMethod::History => ToolBudget::history_default(),
        ToolMethod::NamedQuery => ToolBudget::named_query_default(),
    };
    Ok(ToolBudget::new(
        number(arguments, "limit", defaults.max_rows)?,
        number(arguments, "max_bytes", defaults.max_bytes)?,
        number(arguments, "deadline_ms", defaults.deadline_ms)?,
    ))
}

fn number<T>(
    arguments: &serde_json::Map<String, Value>,
    key: &str,
    default: T,
) -> Result<T, ToolReject>
where
    T: TryFrom<u64>,
{
    let Some(value) = arguments.get(key) else {
        return Ok(default);
    };
    value
        .as_u64()
        .and_then(|item_value| T::try_from(item_value).ok())
        .ok_or(ToolReject::InvalidBudget)
}

fn tool_catalog() -> Value {
    json!({"tools":[
        {"name":"inventory_search","description":"Search the configured local inventory using typed filters. Historical as_of_ms is unavailable in the current inventory snapshot.","inputSchema":{"type":"object","properties":{"account":{"type":"string","description":"At most 256 bytes; no NUL bytes.","x-maxBytes":256},"region":{"type":"string","description":"At most 256 bytes; no NUL bytes.","x-maxBytes":256},"kind":{"type":"string","description":"At most 256 bytes; no NUL bytes.","x-maxBytes":256},"text":{"type":"string","description":"At most 256 bytes; no NUL bytes.","x-maxBytes":256},"tag_key":{"type":"string","description":"At most 512 bytes; no NUL bytes. Required when tag_value is present.","x-maxBytes":512},"tag_value":{"type":"string","description":"At most 1024 bytes; no NUL bytes. Requires tag_key.","x-maxBytes":1024},"next":{"type":"string","description":"Opaque continuation token from a previous response; at most 32768 bytes; no NUL bytes.","x-maxBytes":32768},"as_of_ms":{"type":"integer","minimum":0},"limit":{"type":"integer","minimum":1,"maximum":1000},"max_bytes":{"type":"integer","minimum":1024,"maximum":1048576},"deadline_ms":{"type":"integer","minimum":1,"maximum":5000}},"dependentRequired":{"tag_value":["tag_key"]},"additionalProperties":false}},
        {"name":"inventory_path","description":"Find a bounded local relationship path between two exact resource keys. Historical as_of_ms is unavailable; results use the current read snapshot.","inputSchema":{"type":"object","properties":{"from":{"$ref":"#/$defs/resourceKey"},"to":{"$ref":"#/$defs/resourceKey"},"as_of_ms":{"type":"integer","minimum":0},"limit":{"type":"integer","minimum":1,"maximum":256},"max_bytes":{"type":"integer","minimum":1024,"maximum":1048576},"deadline_ms":{"type":"integer","minimum":1,"maximum":5000}},"required":["from","to"],"additionalProperties":false,"$defs":{"resourceKey":{"type":"object","properties":{"account":{"type":"string","description":"At most 256 bytes; no NUL bytes.","x-maxBytes":256},"region":{"type":"string","description":"At most 256 bytes; no NUL bytes.","x-maxBytes":256},"kind":{"type":"string","description":"At most 256 bytes; no NUL bytes.","x-maxBytes":256},"id":{"type":"string","description":"At most 256 bytes; no NUL bytes.","x-maxBytes":256}},"required":["account","region","kind","id"],"additionalProperties":false}}}},
        {"name":"inventory_history","description":"Read bounded current inventory scope history; a historical as_of_ms is unavailable because history is from the current read snapshot.","inputSchema":{"type":"object","properties":{"search":{"type":"string","description":"At most 256 bytes; no NUL bytes.","x-maxBytes":256},"as_of_ms":{"type":"integer","minimum":0},"limit":{"type":"integer","minimum":1,"maximum":1000},"max_bytes":{"type":"integer","minimum":1024,"maximum":1048576},"deadline_ms":{"type":"integer","minimum":1,"maximum":5000}},"additionalProperties":false}},
        {"name":"named_query","description":"Run a read-only named query: a bundled sample (Q1, Q2) against the local offline sample snapshot, or an inventory library question (Q11..Q205) against the configured stored inventory, optionally for one account_id and region. A library answer is complete over the scopes it lists or refused, never truncated.","inputSchema":{"type":"object","properties":{"query_id":{"type":"string","pattern":"^Q[1-9][0-9]*$"},"account_id":{"type":"string","description":"At most 256 bytes; no NUL bytes.","x-maxBytes":256},"region":{"type":"string","description":"At most 256 bytes; no NUL bytes.","x-maxBytes":256},"limit":{"type":"integer","minimum":1,"maximum":10000},"max_bytes":{"type":"integer","minimum":1024,"maximum":8388608},"deadline_ms":{"type":"integer","minimum":1,"maximum":60000}},"required":["query_id"],"additionalProperties":false}}
    ]})
}

async fn write_tool_reject(
    output: &mut (impl AsyncWrite + Unpin),
    id: Value,
    reject: ToolReject,
) -> Result<(), McpError> {
    let message = match reject {
        ToolReject::MethodNotAllowed => "Method not allowed",
        ToolReject::InvalidBudget => "Tool budget is outside its limits",
        ToolReject::FrameTooLarge => "Request frame exceeds its byte limit",
    };
    write_error(output, id, -32602, message).await
}

async fn write_result(
    output: &mut (impl AsyncWrite + Unpin),
    id: Value,
    result: Value,
) -> Result<(), McpError> {
    write_json_line(
        output,
        json!({"jsonrpc":JSONRPC_VERSION,"id":id,"result":result}),
    )
    .await
}

async fn write_error(
    output: &mut (impl AsyncWrite + Unpin),
    id: Value,
    code: i32,
    message: &str,
) -> Result<(), McpError> {
    write_json_line(
        output,
        json!({"jsonrpc":JSONRPC_VERSION,"id":id,"error":{"code":code,"message":message}}),
    )
    .await
}

async fn write_json_line(
    output: &mut (impl AsyncWrite + Unpin),
    value: Value,
) -> Result<(), McpError> {
    let mut encoder = LimitedEncoder::new();
    match serde_json::to_writer(&mut encoder, &value) {
        Ok(()) => {}
        Err(_) if encoder.exceeded => {
            let response_id = match value.get("id") {
                Some(id) => id.clone(),
                None => Value::Null,
            };
            let fallback = json!({"jsonrpc":JSONRPC_VERSION,"id":response_id,"error":{"code":-32001,"message":"Response exceeds its byte limit"}});
            encoder = LimitedEncoder::new();
            serde_json::to_writer(&mut encoder, &fallback)?;
        }
        Err(error) => return Err(McpError::Serialize(error)),
    }
    output.write_all(&encoder.bytes).await?;
    output.write_all(b"\n").await?;
    output.flush().await?;
    Ok(())
}

struct LimitedEncoder {
    bytes: Vec<u8>,
    exceeded: bool,
}

impl LimitedEncoder {
    fn new() -> Self {
        Self {
            bytes: Vec::new(),
            exceeded: false,
        }
    }
}

impl Write for LimitedEncoder {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let Some(end) = self.bytes.len().checked_add(bytes.len()) else {
            self.exceeded = true;
            return Err(std::io::Error::other("response size overflow"));
        };
        let Some(wire_bytes) = end.checked_add(1) else {
            self.exceeded = true;
            return Err(std::io::Error::other("response size overflow"));
        };
        if !super::decision::response_size_is_bounded(wire_bytes) {
            self.exceeded = true;
            return Err(std::io::Error::other(
                "response exceeds its configured limit",
            ));
        }
        self.bytes
            .try_reserve(bytes.len())
            .map_err(std::io::Error::other)?;
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

async fn read_input(reader: impl AsyncRead + Unpin, sender: mpsc::Sender<InputFrame>) {
    let mut inner_reader = BufReader::new(reader);
    loop {
        let (frame, terminal) = match read_frame(&mut inner_reader).await {
            Ok(Some(bytes)) => {
                let frame = match decode_request_frame(&bytes) {
                    Ok(value) => InputFrame::Json(value),
                    Err(McpFrameError::TooLarge) => {
                        InputFrame::Error("Request frame exceeds its byte limit")
                    }
                    Err(McpFrameError::Empty) => InputFrame::Error("Empty MCP request frame"),
                    Err(McpFrameError::Malformed) => InputFrame::Error("Malformed JSON request"),
                };
                (frame, false)
            }
            Ok(None) => (InputFrame::Eof, true),
            Err(FrameError::TooLarge) => (
                InputFrame::Error("Request frame exceeds its byte limit"),
                false,
            ),
            Err(FrameError::Io) => (InputFrame::Error("Could not read MCP request frame"), true),
        };
        if sender.send(frame).await.is_err() || terminal {
            return;
        }
    }
}

#[derive(Debug, thiserror::Error)]
enum FrameError {
    #[error("request frame exceeds its byte limit")]
    TooLarge,
    #[error("stdio frame read failed")]
    Io,
}

pub fn decode_request_frame(bytes: &[u8]) -> Result<Value, McpFrameError> {
    if check_request_frame_length(bytes.len()).is_err() {
        return Err(if bytes.is_empty() {
            McpFrameError::Empty
        } else {
            McpFrameError::TooLarge
        });
    }
    serde_json::from_slice(bytes).map_err(|_| McpFrameError::Malformed)
}

async fn read_frame(
    reader: &mut (impl AsyncBufRead + Unpin),
) -> Result<Option<Vec<u8>>, FrameError> {
    let mut frame = Vec::new();
    for _ in 0..=MAX_BUFFERED_FRAME_BYTES {
        let (count, end_of_frame) = {
            let available = reader.fill_buf().await.map_err(|_| FrameError::Io)?;
            if available.is_empty() && frame.is_empty() {
                return Ok(None);
            }
            if available.is_empty() {
                break;
            }
            let end = available.iter().position(|byte| *byte == b'\n');
            let count = match end {
                Some(index) => index,
                None => available.len(),
            };
            let Some(total) = frame.len().checked_add(count) else {
                discard_oversized_frame(reader, end).await?;
                return Err(FrameError::TooLarge);
            };
            if total > MAX_BUFFERED_FRAME_BYTES {
                discard_oversized_frame(reader, end).await?;
                return Err(FrameError::TooLarge);
            }
            frame.try_reserve(count).map_err(|_| FrameError::Io)?;
            let chunk = available.get(..count).ok_or(FrameError::Io)?;
            frame.extend_from_slice(chunk);
            (count, end.is_some())
        };
        reader.consume(count.saturating_add(usize::from(end_of_frame)));
        if end_of_frame {
            break;
        }
    }
    if frame.last() == Some(&b'\r') {
        frame.pop();
    }
    if frame.len() > MAX_REQUEST_FRAME_BYTES {
        return Err(FrameError::TooLarge);
    }
    Ok(Some(frame))
}

async fn discard_oversized_frame(
    reader: &mut (impl AsyncBufRead + Unpin),
    end: Option<usize>,
) -> Result<(), FrameError> {
    let has_delimiter = end.is_some();
    let count = {
        let available = reader.fill_buf().await.map_err(|_| FrameError::Io)?;
        end.map_or(available.len(), |index| index.saturating_add(1))
    };
    reader.consume(count);
    if !has_delimiter {
        discard_frame_remainder(reader).await?;
    }
    Ok(())
}

async fn discard_frame_remainder(
    reader: &mut (impl AsyncBufRead + Unpin),
) -> Result<(), FrameError> {
    loop {
        let (count, complete) = {
            let available = reader.fill_buf().await.map_err(|_| FrameError::Io)?;
            if available.is_empty() {
                return Ok(());
            }
            match available.iter().position(|byte| *byte == b'\n') {
                Some(index) => (index.saturating_add(1), true),
                None => (available.len(), false),
            }
        };
        reader.consume(count);
        if complete {
            return Ok(());
        }
    }
}

async fn reader_result(task: &mut JoinHandle<()>) -> Result<(), McpError> {
    match task.await {
        Ok(()) => Ok(()),
        Err(error) if error.is_cancelled() => Ok(()),
        Err(_) => Err(McpError::ReaderStopped),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[tokio::test(start_paused = true)]
    async fn output_failure_cancels_and_joins_blocked_input_reader()
    -> Result<(), Box<dyn std::error::Error>> {
        let (mut input_tx, input) = tokio::io::duplex(4_096);
        input_tx.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":9,\"method\":\"tools/call\",\"params\":{\"name\":\"inventory_search\",\"arguments\":{}}}\n").await?;
        let (output, output_rx) = tokio::io::duplex(4_096);
        drop(output_rx);
        let result = tokio::time::timeout(
            Duration::from_secs(1),
            serve_io(
                &CancellationToken::new(),
                input,
                output,
                |_, _, _, _| async { Ok(json!({"status":"complete"})) },
            ),
        )
        .await;
        assert!(matches!(result, Ok(Err(McpError::Io(_)))));
        drop(input_tx);
        Ok(())
    }

    #[tokio::test]
    async fn frame_decoder_accepts_exact_limit_and_rejects_one_over()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut exact = Cursor::new(vec![b'a'; MAX_REQUEST_FRAME_BYTES]);
        assert_eq!(
            read_frame(&mut exact).await?.map(|frame| frame.len()),
            Some(MAX_REQUEST_FRAME_BYTES)
        );
        let mut large = Cursor::new(vec![b'a'; MAX_REQUEST_FRAME_BYTES + 1]);
        assert!(matches!(
            read_frame(&mut large).await,
            Err(FrameError::TooLarge)
        ));
        Ok(())
    }

    #[tokio::test]
    async fn stdio_reports_oversized_frame_and_continues_to_ping()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut bytes = vec![b'x'; MAX_REQUEST_FRAME_BYTES + 1];
        bytes.extend_from_slice(b"\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\n");
        let (output, mut output_rx) = tokio::io::duplex(4_096);
        let server = tokio::spawn(async move {
            serve_io(
                &CancellationToken::new(),
                Cursor::new(bytes),
                output,
                |_, _, _, _| async { Ok(json!({"status":"complete"})) },
            )
            .await
        });
        let mut response = Vec::new();
        output_rx.read_to_end(&mut response).await?;
        server.await??;
        let responses = response
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(serde_json::from_slice)
            .collect::<Result<Vec<Value>, _>>()?;
        assert_eq!(responses.len(), 2);
        assert_eq!(
            responses
                .first()
                .and_then(|value| value.pointer("/error/message"))
                .and_then(Value::as_str),
            Some("Request frame exceeds its byte limit")
        );
        assert_eq!(
            responses.get(1).and_then(|value| value.get("id")),
            Some(&json!(2))
        );
        assert_eq!(
            responses.get(1).and_then(|value| value.pointer("/result")),
            Some(&json!({}))
        );
        Ok(())
    }

    #[tokio::test]
    async fn empty_frame_is_rejected_and_reader_continues() -> Result<(), Box<dyn std::error::Error>>
    {
        let bytes = b"\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\n";
        let (output, mut output_rx) = tokio::io::duplex(4_096);
        let server = tokio::spawn(async move {
            serve_io(
                &CancellationToken::new(),
                Cursor::new(bytes),
                output,
                |_, _, _, _| async { Ok(json!({"status":"complete"})) },
            )
            .await
        });
        let mut response = Vec::new();
        output_rx.read_to_end(&mut response).await?;
        server.await??;
        let responses = response
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(serde_json::from_slice)
            .collect::<Result<Vec<Value>, _>>()?;
        assert_eq!(responses.len(), 2);
        assert_eq!(
            responses
                .first()
                .and_then(|value| value.pointer("/error/message"))
                .and_then(Value::as_str),
            Some("Empty MCP request frame")
        );
        assert_eq!(
            responses.get(1).and_then(|value| value.get("id")),
            Some(&json!(2))
        );
        Ok(())
    }

    #[tokio::test]
    async fn oversized_frame_is_drained_before_next_request()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut bytes = vec![b'x'; MAX_REQUEST_FRAME_BYTES + 1];
        bytes.extend_from_slice(b"\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\n");
        let mut input = Cursor::new(bytes);
        assert!(matches!(
            read_frame(&mut input).await,
            Err(FrameError::TooLarge)
        ));
        let frame = read_frame(&mut input)
            .await?
            .ok_or("missing request after oversized frame")?;
        assert_eq!(decode_request_frame(&frame)?.get("id"), Some(&json!(2)));
        Ok(())
    }

    #[tokio::test]
    async fn oversized_stdio_frame_is_rejected_without_dispatch()
    -> Result<(), Box<dyn std::error::Error>> {
        let bytes = vec![b'a'; MAX_REQUEST_FRAME_BYTES + 1];
        let (output, mut output_rx) = tokio::io::duplex(4_096);
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let observed = calls.clone();
        let server = tokio::spawn(async move {
            serve_io(
                &CancellationToken::new(),
                Cursor::new(bytes),
                output,
                move |_, _, _, _| {
                    observed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    async { Ok(json!({"status":"complete"})) }
                },
            )
            .await
        });
        let mut response = Vec::new();
        output_rx.read_to_end(&mut response).await?;
        server.await??;
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let resolved_response = std::str::from_utf8(&response)?;
        assert!(resolved_response.contains("Request frame exceeds its byte limit"));
        assert!(!resolved_response.contains("complete"));
        Ok(())
    }

    #[test]
    fn unrecognized_methods_and_unlisted_arguments_never_authorize() {
        assert_eq!(ToolMethod::parse("delete_resource"), None);
        let mut arguments = serde_json::Map::new();
        arguments.insert("sql".to_owned(), json!("DELETE FROM resources"));
        assert!(!valid_arguments(ToolMethod::NamedQuery, &arguments));
        assert!(check_request_frame_length(MAX_REQUEST_FRAME_BYTES).is_ok());
        let catalog = tool_catalog();
        assert!(
            catalog
                .pointer("/tools/1/description")
                .and_then(Value::as_str)
                .is_some_and(|description| description
                    .contains("Historical as_of_ms is unavailable")
                    && description.contains("current read snapshot"))
        );
        assert!(
            catalog
                .pointer("/tools/2/description")
                .and_then(Value::as_str)
                .is_some_and(
                    |description| description.contains("historical as_of_ms is unavailable")
                )
        );
        assert_eq!(MAX_RESPONSE_BYTES, 8_388_608);
    }

    #[tokio::test]
    async fn stdio_dispatch_rejects_unapproved_method_without_invocation()
    -> Result<(), Box<dyn std::error::Error>> {
        let (mut input_tx, input) = tokio::io::duplex(4_096);
        let (output, mut output_rx) = tokio::io::duplex(4_096);
        input_tx.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"tools/call\",\"params\":{\"name\":\"delete_resource\",\"arguments\":{}}}\n").await?;
        drop(input_tx);
        let calls = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let observed = calls.clone();
        let server = tokio::spawn(async move {
            serve_io(
                &CancellationToken::new(),
                input,
                output,
                move |_, _, _, _| {
                    observed.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    async { Ok(json!({"status":"complete"})) }
                },
            )
            .await
        });
        let mut response = Vec::new();
        output_rx.read_to_end(&mut response).await?;
        server.await??;
        assert_eq!(calls.load(std::sync::atomic::Ordering::SeqCst), 0);
        let resolved_response = std::str::from_utf8(&response)?;
        assert!(resolved_response.contains("Method not allowed"));
        assert!(!resolved_response.contains("complete"));
        Ok(())
    }

    #[tokio::test]
    async fn stdio_cancellation_drains_dispatch_and_fresh_call_has_no_stale_success()
    -> Result<(), Box<dyn std::error::Error>> {
        let (mut input_tx, input) = tokio::io::duplex(4_096);
        let (output, mut output_rx) = tokio::io::duplex(4_096);
        input_tx.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"tools/call\",\"params\":{\"name\":\"inventory_search\",\"arguments\":{\"region\":\"cancel-me\"}}}\n{\"jsonrpc\":\"2.0\",\"method\":\"notifications/cancelled\",\"params\":{\"requestId\":7}}\n{\"jsonrpc\":\"2.0\",\"id\":8,\"method\":\"tools/call\",\"params\":{\"name\":\"inventory_search\",\"arguments\":{\"region\":\"fresh\"}}}\n").await?;
        drop(input_tx);
        let server = tokio::spawn(async move {
            serve_io(
                &CancellationToken::new(),
                input,
                output,
                |_, args, _, cancel| async move {
                    if args.get("region").and_then(Value::as_str) == Some("cancel-me") {
                        cancel.cancelled().await;
                        Ok(json!({"status":"complete","evidence_ids":["stale"]}))
                    } else {
                        Ok(json!({"status":"complete","evidence_ids":["fresh"]}))
                    }
                },
            )
            .await
        });
        let mut response = Vec::new();
        output_rx.read_to_end(&mut response).await?;
        server.await??;
        let responses = response
            .split(|byte| *byte == b'\n')
            .filter(|line| !line.is_empty())
            .map(serde_json::from_slice)
            .collect::<Result<Vec<Value>, _>>()?;
        assert_eq!(responses.len(), 2);
        assert_eq!(
            responses.first().and_then(|value| value.get("id")),
            Some(&json!(7))
        );
        assert_eq!(
            responses.get(1).and_then(|value| value.get("id")),
            Some(&json!(8))
        );
        assert_eq!(
            responses
                .first()
                .and_then(|value| value.pointer("/error/message"))
                .and_then(Value::as_str),
            Some("Request cancelled")
        );
        assert!(
            responses
                .first()
                .is_some_and(|value| value.get("result").is_none())
        );
        let fresh_text = responses
            .get(1)
            .and_then(|value| value.pointer("/result/content/0/text"))
            .and_then(Value::as_str)
            .ok_or("missing fresh response payload")?;
        let fresh: Value = serde_json::from_str(fresh_text)?;
        assert_eq!(fresh.get("evidence_ids"), Some(&json!(["fresh"])));
        assert!(
            !response
                .windows(b"stale".len())
                .any(|window| window == b"stale")
        );
        Ok(())
    }

    fn call(id: u64, arguments: Value) -> String {
        format!(
            "{}\n",
            json!({"jsonrpc":"2.0","id":id,"method":"tools/call","params":{"name":"inventory_search","arguments":arguments}})
        )
    }

    async fn serve_once(bytes: Vec<u8>) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let (output, mut output_rx) = tokio::io::duplex(4_096);
        let server = tokio::spawn(async move {
            serve_io(
                &CancellationToken::new(),
                Cursor::new(bytes),
                output,
                |_, _, _, _| async { Ok(json!({"status":"complete"})) },
            )
            .await
        });
        let mut response = Vec::new();
        output_rx.read_to_end(&mut response).await?;
        server.await??;
        Ok(response)
    }

    #[tokio::test(start_paused = true)]
    async fn deadline_reply_is_sent_at_budget_not_after_handler_finishes()
    -> Result<(), Box<dyn std::error::Error>> {
        let (mut input_tx, input) = tokio::io::duplex(4_096);
        let (output, output_rx) = tokio::io::duplex(4_096);
        let mut lines = BufReader::new(output_rx).lines();
        input_tx
            .write_all(call(1, json!({"deadline_ms":10})).as_bytes())
            .await?;
        let server = tokio::spawn(async move {
            serve_io(
                &CancellationToken::new(),
                input,
                output,
                |_, _, _, _| async {
                    tokio::time::sleep(Duration::from_millis(150)).await;
                    Ok(json!({"status":"complete"}))
                },
            )
            .await
        });
        let started = tokio::time::Instant::now();
        let reply = lines.next_line().await?.ok_or("missing deadline reply")?;
        assert!(started.elapsed() < Duration::from_millis(150));
        let resolved_reply: Value = serde_json::from_str(&reply)?;
        assert_eq!(resolved_reply.get("id"), Some(&json!(1)));
        assert_eq!(
            resolved_reply
                .pointer("/error/message")
                .and_then(Value::as_str),
            Some("Tool deadline exceeded")
        );
        drop(input_tx);
        server.await??;
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn handler_that_never_finishes_releases_the_call_slot()
    -> Result<(), Box<dyn std::error::Error>> {
        let (mut input_tx, input) = tokio::io::duplex(4_096);
        let (output, output_rx) = tokio::io::duplex(4_096);
        let mut lines = BufReader::new(output_rx).lines();
        let server = tokio::spawn(async move {
            serve_io(
                &CancellationToken::new(),
                input,
                output,
                |_, args, _, _| async move {
                    if args.get("region").and_then(Value::as_str) == Some("hang") {
                        std::future::pending::<()>().await;
                    }
                    Ok(json!({"status":"complete"}))
                },
            )
            .await
        });
        input_tx
            .write_all(call(1, json!({"region":"hang","deadline_ms":10})).as_bytes())
            .await?;
        let first: Value = serde_json::from_str(&lines.next_line().await?.ok_or("missing reply")?)?;
        assert_eq!(
            first.pointer("/error/message").and_then(Value::as_str),
            Some("Tool deadline exceeded")
        );
        input_tx
            .write_all(call(2, json!({"region":"fresh"})).as_bytes())
            .await?;
        let second: Value =
            serde_json::from_str(&lines.next_line().await?.ok_or("missing reply")?)?;
        assert_eq!(second.get("id"), Some(&json!(2)));
        assert!(second.get("result").is_some());
        drop(input_tx);
        server.await??;
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn cancelled_handler_gets_grace_to_finish_cleanup()
    -> Result<(), Box<dyn std::error::Error>> {
        let (mut input_tx, input) = tokio::io::duplex(4_096);
        let (output, output_rx) = tokio::io::duplex(4_096);
        let mut lines = BufReader::new(output_rx).lines();
        let cleaned = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let observed = cleaned.clone();
        let server = tokio::spawn(async move {
            serve_io(
                &CancellationToken::new(),
                input,
                output,
                move |_, _, _, cancel| {
                    let observed_copy = observed.clone();
                    async move {
                        cancel.cancelled().await;
                        observed_copy.store(true, std::sync::atomic::Ordering::SeqCst);
                        Ok(json!({"status":"complete"}))
                    }
                },
            )
            .await
        });
        input_tx
            .write_all(call(1, json!({"deadline_ms":10})).as_bytes())
            .await?;
        let reply: Value = serde_json::from_str(&lines.next_line().await?.ok_or("missing reply")?)?;
        assert_eq!(
            reply.pointer("/error/message").and_then(Value::as_str),
            Some("Tool deadline exceeded")
        );
        drop(input_tx);
        server.await??;
        assert!(cleaned.load(std::sync::atomic::Ordering::SeqCst));
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn control_requests_are_answered_while_a_tool_call_is_active()
    -> Result<(), Box<dyn std::error::Error>> {
        let (mut input_tx, input) = tokio::io::duplex(4_096);
        let (output, output_rx) = tokio::io::duplex(4_096);
        let mut lines = BufReader::new(output_rx).lines();
        let server = tokio::spawn(async move {
            serve_io(
                &CancellationToken::new(),
                input,
                output,
                |_, _, _, _| async {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    Ok(json!({"status":"complete"}))
                },
            )
            .await
        });
        input_tx.write_all(call(1, json!({})).as_bytes()).await?;
        input_tx
            .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"ping\"}\n{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/list\"}\n")
            .await?;
        let mut replies = Vec::new();
        for _ in 0..3 {
            let line = lines.next_line().await?.ok_or("missing reply")?;
            replies.push(serde_json::from_str::<Value>(&line)?);
        }
        let ids: Vec<Value> = replies
            .iter()
            .filter_map(|reply| reply.get("id").cloned())
            .collect();
        assert_eq!(ids, vec![json!(2), json!(3), json!(1)]);
        assert_eq!(
            replies.first().and_then(|r| r.get("result")),
            Some(&json!({}))
        );
        assert!(
            replies
                .get(1)
                .and_then(|r| r.pointer("/result/tools"))
                .is_some()
        );
        assert!(replies.get(2).and_then(|r| r.get("error")).is_none());
        drop(input_tx);
        server.await??;
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn invalid_request_ids_are_rejected_on_idle_and_busy_paths()
    -> Result<(), Box<dyn std::error::Error>> {
        let (mut input_tx, input) = tokio::io::duplex(4_096);
        let (output, output_rx) = tokio::io::duplex(4_096);
        let mut lines = BufReader::new(output_rx).lines();
        let server = tokio::spawn(async move {
            serve_io(
                &CancellationToken::new(),
                input,
                output,
                |_, _, _, _| async {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    Ok(json!({"status":"complete"}))
                },
            )
            .await
        });
        input_tx.write_all(call(1, json!({})).as_bytes()).await?;
        input_tx
            .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":true,\"method\":\"ping\"}\n")
            .await?;
        let busy: Value = serde_json::from_str(&lines.next_line().await?.ok_or("missing reply")?)?;
        assert_eq!(busy.get("id"), Some(&Value::Null));
        assert_eq!(
            busy.pointer("/error/code").and_then(Value::as_i64),
            Some(-32600)
        );
        let finished: Value =
            serde_json::from_str(&lines.next_line().await?.ok_or("missing reply")?)?;
        assert_eq!(finished.get("id"), Some(&json!(1)));
        input_tx
            .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":\"\",\"method\":\"ping\"}\n")
            .await?;
        let idle: Value = serde_json::from_str(&lines.next_line().await?.ok_or("missing reply")?)?;
        assert_eq!(idle.get("id"), Some(&Value::Null));
        assert_eq!(
            idle.pointer("/error/code").and_then(Value::as_i64),
            Some(-32600)
        );
        drop(input_tx);
        server.await??;
        Ok(())
    }

    #[tokio::test]
    async fn frame_cap_counts_payload_not_crlf_delimiter() -> Result<(), Box<dyn std::error::Error>>
    {
        for delimiter in [&b"\n"[..], b"\r\n"] {
            let mut exact = vec![b'a'; MAX_REQUEST_FRAME_BYTES];
            exact.extend_from_slice(delimiter);
            assert_eq!(
                read_frame(&mut Cursor::new(exact))
                    .await?
                    .map(|frame| frame.len()),
                Some(MAX_REQUEST_FRAME_BYTES)
            );
            let mut over = vec![b'a'; MAX_REQUEST_FRAME_BYTES + 1];
            over.extend_from_slice(delimiter);
            assert!(matches!(
                read_frame(&mut Cursor::new(over)).await,
                Err(FrameError::TooLarge)
            ));
        }
        Ok(())
    }

    #[tokio::test]
    async fn cr_and_lf_split_across_reads_still_form_one_delimiter()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut bytes = vec![b'a'; MAX_REQUEST_FRAME_BYTES];
        bytes.extend_from_slice(b"\r\n");
        let mut reader = BufReader::with_capacity(MAX_BUFFERED_FRAME_BYTES, Cursor::new(bytes));
        assert_eq!(
            read_frame(&mut reader).await?.map(|frame| frame.len()),
            Some(MAX_REQUEST_FRAME_BYTES)
        );
        Ok(())
    }

    #[tokio::test]
    async fn payload_at_cap_with_trailing_spaces_is_accepted_with_lf_or_crlf()
    -> Result<(), Box<dyn std::error::Error>> {
        let base = br#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;
        for delimiter in [&b"\n"[..], b"\r\n"] {
            let mut bytes = base.to_vec();
            bytes.resize(MAX_REQUEST_FRAME_BYTES, b' ');
            bytes.extend_from_slice(delimiter);
            let response = serve_once(bytes).await?;
            let inner_response: Value = serde_json::from_slice(
                response
                    .strip_suffix(b"\n")
                    .ok_or("missing response terminator")?,
            )?;
            assert_eq!(inner_response.get("id"), Some(&json!(1)));
            assert_eq!(inner_response.get("result"), Some(&json!({})));
        }
        Ok(())
    }

    fn resource_key() -> Value {
        json!({"account":"a","region":"r","kind":"k","id":"i"})
    }

    fn base_arguments(method: ToolMethod) -> serde_json::Map<String, Value> {
        let mut arguments = serde_json::Map::new();
        match method {
            ToolMethod::Search => {
                arguments.insert("tag_key".to_owned(), json!("env"));
            }
            ToolMethod::Path => {
                arguments.insert("from".to_owned(), resource_key());
                arguments.insert("to".to_owned(), resource_key());
            }
            ToolMethod::NamedQuery => {
                arguments.insert("query_id".to_owned(), json!("Q1"));
            }
            ToolMethod::History => {}
        }
        arguments
    }

    #[test]
    fn published_string_limits_match_runtime() -> Result<(), Box<dyn std::error::Error>> {
        let catalog = tool_catalog();
        for tool in catalog
            .get("tools")
            .and_then(Value::as_array)
            .ok_or("missing tools")?
        {
            let name = tool
                .get("name")
                .and_then(Value::as_str)
                .ok_or("missing tool name")?;
            let method = ToolMethod::parse(name).ok_or("catalog lists an unknown tool")?;
            let schema = tool.get("inputSchema").ok_or("missing input schema")?;
            let properties = schema
                .get("properties")
                .and_then(Value::as_object)
                .ok_or("missing properties")?;
            for (key, property) in properties {
                let Some(limit) = property.get("x-maxBytes").and_then(Value::as_u64) else {
                    continue;
                };
                let converted_limit = usize::try_from(limit)?;
                for (length, accepted) in [(converted_limit, true), (converted_limit + 1, false)] {
                    let mut arguments = base_arguments(method);
                    arguments.insert(key.clone(), json!("a".repeat(length)));
                    assert_eq!(
                        valid_arguments(method, &arguments),
                        accepted,
                        "{name}.{key} at {length} bytes"
                    );
                }
            }
            if let Some(fields) = schema
                .pointer("/$defs/resourceKey/properties")
                .and_then(Value::as_object)
            {
                for (field, property) in fields {
                    let Some(limit) = property.get("x-maxBytes").and_then(Value::as_u64) else {
                        continue;
                    };
                    let converted_limit = usize::try_from(limit)?;
                    for (length, accepted) in
                        [(converted_limit, true), (converted_limit + 1, false)]
                    {
                        let mut key = resource_key();
                        key[field] = json!("a".repeat(length));
                        let mut arguments = base_arguments(method);
                        arguments.insert("from".to_owned(), key);
                        assert_eq!(
                            valid_arguments(method, &arguments),
                            accepted,
                            "{name}.resourceKey.{field} at {length} bytes"
                        );
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn published_tag_dependency_matches_runtime() -> Result<(), Box<dyn std::error::Error>> {
        let catalog = tool_catalog();
        let search = catalog
            .pointer("/tools/0/inputSchema")
            .ok_or("missing search schema")?;
        assert_eq!(
            search.pointer("/dependentRequired/tag_value"),
            Some(&json!(["tag_key"]))
        );
        let mut arguments = serde_json::Map::new();
        arguments.insert("tag_value".to_owned(), json!("prod"));
        assert!(!valid_arguments(ToolMethod::Search, &arguments));
        arguments.insert("tag_key".to_owned(), json!("env"));
        assert!(valid_arguments(ToolMethod::Search, &arguments));
        Ok(())
    }

    #[tokio::test]
    async fn successful_call_uses_public_result_envelope() -> Result<(), Box<dyn std::error::Error>>
    {
        let (mut input_tx, input) = tokio::io::duplex(4_096);
        let (output, mut output_rx) = tokio::io::duplex(4_096);
        input_tx.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\",\"params\":{\"name\":\"named_query\",\"arguments\":{\"query_id\":\"Q1\",\"limit\":2}}}\n").await?;
        drop(input_tx);
        let server = tokio::spawn(async move {
            serve_io(&CancellationToken::new(), input, output, |method, args, budget, _| async move {
                Ok(json!({"method":method.as_str(),"arguments":args,"limit":budget.max_rows,"evidence_ids":["i-1","i-2"]}))
            }).await
        });
        let mut response = Vec::new();
        output_rx.read_to_end(&mut response).await?;
        server.await??;
        let inner_response: Value = serde_json::from_slice(
            response
                .strip_suffix(b"\n")
                .ok_or("missing response terminator")?,
        )?;
        assert_eq!(inner_response.get("id"), Some(&json!(4)));
        let text = inner_response
            .pointer("/result/content/0/text")
            .and_then(Value::as_str)
            .ok_or("missing content text")?;
        let payload: Value = serde_json::from_str(text)?;
        assert_eq!(payload.get("method"), Some(&json!("named_query")));
        assert_eq!(payload.get("evidence_ids"), Some(&json!(["i-1", "i-2"])));
        assert_eq!(payload.get("limit"), Some(&json!(2)));
        Ok(())
    }
}
