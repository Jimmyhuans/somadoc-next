//! The MCP server (official `rmcp` SDK). Tool names use `snake_case`.
//!
//! Tools: `command_list`, `command_run`, `command_batch`, `doc_open`,
//! `doc_inspect`, `doc_render`, `doc_save`, `doc_close`. Resources:
//! `soma://document` and `soma://commands` (live JSON).
//!
//! Strictness follows the control protocol: unknown tool arguments return
//! JSON-RPC `-32602` naming the key before execution; tool failures return
//! `isError:true`; malformed JSON lines get `-32700` with `id:null` and the
//! next line is still served; replies are bounded.

use std::sync::{Arc, Mutex, PoisonError};

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::*;
use rmcp::service::RequestContext;
use rmcp::RoleServer;
use rmcp::{tool, tool_router, ErrorData as McpError, ServerHandler, ServiceExt};
use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::automation::budgets::{json_bytes, BatchReplyBudget, MAX_BATCH_STEPS};
use crate::automation::commands;
use crate::automation::headless::Headless;
use crate::automation::params::{
    BatchParams, ListParams, OpenParams, RenderParams, RunParams, SaveParams,
};
use crate::automation::security::MAX_REQUEST_BYTES;
use crate::automation::workspace::AuthorizedWorkspace;
use crate::automation::{AutomationError, Result as AutoResult};

const DOCUMENT: &str = "soma://document";
const COMMANDS: &str = "soma://commands";
const INSTRUCTIONS: &str = "soma-typeset: deterministic Chinese-first typesetting. Open a document with doc_open (a path beneath the read root, or inline source with from), discover commands with command_list, and render with doc_render or command_run (doc.check, doc.render, doc.pages, doc.outline, text.extract, diagram.tikz). File paths are relative (forward slashes) to the read/write roots granted at launch, or absolute beneath them; without a root that authority is absent. Read soma://document and soma://commands for live JSON state.";

#[derive(Clone)]
pub struct SomaMcp {
    headless: Arc<Mutex<Headless>>,
    tool_router: ToolRouter<Self>,
}

impl SomaMcp {
    pub fn headless() -> Self {
        Self::headless_with_workspace(AuthorizedWorkspace::trusted_local())
    }

    pub fn headless_with_workspace(workspace: AuthorizedWorkspace) -> Self {
        let headless = Arc::new(Mutex::new(Headless::with_workspace(workspace)));
        let mut tool_router = Self::tool_router();
        for route in tool_router.map.values_mut() {
            let mut schema = (*route.attr.input_schema).clone();
            strict_schema(&mut schema);
            route.attr.input_schema = Arc::new(schema);
        }
        Self {
            headless,
            tool_router,
        }
    }

    /// Run `f` on the session on a blocking thread. A panic in a command
    /// poisons the lock, but no partial edit state exists, so the session stays
    /// consistent and keeps serving.
    async fn op<T: Send + 'static>(
        &self,
        f: impl FnOnce(&mut Headless) -> AutoResult<T> + Send + 'static,
    ) -> AutoResult<T> {
        let headless = Arc::clone(&self.headless);
        tokio::task::spawn_blocking(move || {
            let mut guard = headless.lock().unwrap_or_else(PoisonError::into_inner);
            f(&mut guard)
        })
        .await
        .unwrap_or_else(|error| Err(AutomationError::Other(format!("task failed: {error}"))))
    }
}

// ---------------------------------------------------------------------------
// Strict JSON Schema rewriting
// ---------------------------------------------------------------------------

/// Rewrites a tool's input schema into the subset strict tool-schema
/// validators accept: `$ref`s into `$defs` are inlined and `$defs` dropped,
/// and a `true` schema (any value, as schemars writes for `Value`) becomes `{}`.
fn strict_schema(schema: &mut serde_json::Map<String, Value>) {
    let defs = schema
        .remove("$defs")
        .and_then(|defs| defs.as_object().cloned())
        .unwrap_or_default();
    let mut root = Value::Object(std::mem::take(schema));
    strict_node(&mut root, &defs, 0, true);
    if let Value::Object(map) = root {
        *schema = map;
    }
}

fn strict_node(
    v: &mut Value,
    defs: &serde_json::Map<String, Value>,
    depth: usize,
    is_schema: bool,
) {
    const MAX_DEPTH: usize = 32;
    if is_schema && *v == Value::Bool(true) {
        *v = json!({});
        return;
    }
    let Value::Object(map) = v else {
        if let Value::Array(items) = v {
            for item in items {
                strict_node(item, defs, depth, is_schema);
            }
        }
        return;
    };
    let inlined_definition = map
        .get("$ref")
        .and_then(Value::as_str)
        .and_then(|reference| reference.strip_prefix("#/$defs/"))
        .and_then(|name| defs.get(name));
    if let Some(definition) = inlined_definition {
        if depth < MAX_DEPTH {
            let mut inlined = definition.clone();
            if let Value::Object(inlined_map) = &mut inlined {
                for (key, value) in map.iter().filter(|(key, _)| key.as_str() != "$ref") {
                    inlined_map.insert(key.clone(), value.clone());
                }
            }
            *v = inlined;
            strict_node(v, defs, depth + 1, true);
            return;
        }
    }
    for (key, value) in map.iter_mut() {
        match key.as_str() {
            "properties" | "patternProperties" => {
                if let Value::Object(properties) = value {
                    for property in properties.values_mut() {
                        strict_node(property, defs, depth, true);
                    }
                }
            }
            "items"
            | "additionalProperties"
            | "not"
            | "anyOf"
            | "oneOf"
            | "allOf"
            | "prefixItems" => strict_node(value, defs, depth, true),
            _ => {}
        }
    }
}

/// Inline `$ref`s nested in property schemas (schemars emits them for `Value`).
fn inline_refs(schema: &mut Value) {
    let defs = schema
        .get("$defs")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    if let Value::Object(map) = schema {
        map.remove("$defs");
    }
    strict_node(schema, &defs, 0, true);
}

// ---------------------------------------------------------------------------
// Result helpers
// ---------------------------------------------------------------------------

fn ok_json(value: &Value) -> CallToolResult {
    let text = match json_bytes(value).and_then(|bytes| {
        String::from_utf8(bytes).map_err(|error| AutomationError::Other(error.to_string()))
    }) {
        Ok(text) => text,
        Err(error) => return fail(format!("{error}; operation may have completed")),
    };
    bounded_tool_result(CallToolResult::success(vec![ContentBlock::text(text)]))
}

fn bounded_tool_result(result: CallToolResult) -> CallToolResult {
    match json_bytes(&result) {
        Ok(_) => result,
        Err(error) => fail(format!("{error}; operation may have completed")),
    }
}

fn fail(error: impl std::fmt::Display) -> CallToolResult {
    let result = CallToolResult::error(vec![ContentBlock::text(error.to_string())]);
    if json_bytes(&result).is_err() {
        return CallToolResult::error(vec![ContentBlock::text(
            "response budget exceeded; operation may have completed",
        )]);
    }
    result
}

fn to_result(result: AutoResult<Value>) -> Result<CallToolResult, McpError> {
    Ok(match result {
        Ok(value) => ok_json(&value),
        Err(error) => fail(error),
    })
}

// ---------------------------------------------------------------------------
// Server handler
// ---------------------------------------------------------------------------

fn annotated(mut tool: Tool) -> Tool {
    let words = tool.name.replace('_', " ");
    let mut chars = words.chars();
    let title = chars
        .next()
        .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
        .unwrap_or_default();
    let read = matches!(tool.name.as_ref(), "command_list" | "doc_inspect");
    let additive = matches!(tool.name.as_ref(), "doc_open");
    tool.title = Some(title.clone());
    tool.annotations = Some(ToolAnnotations::from_raw(
        Some(title),
        Some(read),
        Some(!read && !additive),
        Some(read),
        Some(false),
    ));
    Arc::make_mut(&mut tool.input_schema).insert("additionalProperties".into(), json!(false));
    tool
}

impl ServerHandler for SomaMcp {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .build(),
        )
        .with_server_info(Implementation::new("soma", env!("CARGO_PKG_VERSION")))
        .with_instructions(INSTRUCTIONS)
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, McpError> {
        let tools: Vec<_> = self
            .tool_router
            .list_all()
            .into_iter()
            .map(annotated)
            .collect();
        serde_json::from_value(json!({
            "resultType": "complete",
            "ttlMs": 600000,
            "cacheScope": "private",
            "tools": tools,
        }))
        .map_err(|error| McpError::internal_error(error.to_string(), None))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, McpError> {
        if let Some(tool) = self.tool_router.get(&request.name) {
            let properties = tool
                .input_schema
                .get("properties")
                .and_then(Value::as_object);
            if let Some(arguments) = &request.arguments {
                if let Some(key) = arguments
                    .keys()
                    .find(|key| properties.is_none_or(|properties| !properties.contains_key(*key)))
                {
                    return Err(McpError::invalid_params(
                        format!("unknown argument `{key}` for {}", request.name),
                        None,
                    ));
                }
            }
        }
        let tool_call = rmcp::handler::server::tool::ToolCallContext::new(self, request, context);
        self.tool_router.call(tool_call).await
    }

    async fn list_resources(
        &self,
        _: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, McpError> {
        serde_json::from_value(json!({
            "resultType": "complete",
            "ttlMs": 600000,
            "cacheScope": "private",
            "resources": [
                {"uri": DOCUMENT, "name": "document", "title": "Open document", "mimeType": "application/json", "description": "Live doc_inspect state, or an empty session."},
                {"uri": COMMANDS, "name": "commands", "title": "Command catalog", "mimeType": "application/json", "description": "Live command_list including enabled state."},
            ],
        }))
        .map_err(|error| McpError::internal_error(error.to_string(), None))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, McpError> {
        let result = match request.uri.as_str() {
            DOCUMENT => self.doc_inspect().await?,
            COMMANDS => self.command_list(Parameters(ListParams::default())).await?,
            uri => {
                return Err(McpError::resource_not_found(
                    format!("unknown resource `{uri}`"),
                    None,
                ));
            }
        };
        let text = result
            .content
            .iter()
            .filter_map(|content| content.as_text())
            .map(|text| text.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if result.is_error == Some(true) {
            return Err(McpError::internal_error(text, None));
        }
        let response: ReadResourceResult = serde_json::from_value(json!({
            "resultType": "complete",
            "ttlMs": 0,
            "cacheScope": "private",
            "contents": [{"uri": request.uri, "mimeType": "application/json", "text": text}],
        }))
        .map_err(|error| McpError::internal_error(error.to_string(), None))?;
        Ok(response.into())
    }
}

// ---------------------------------------------------------------------------
// Tools
// ---------------------------------------------------------------------------

#[tool_router]
impl SomaMcp {
    #[tool(
        description = "List the automation command registry as a JSON array of {id, label, summary, params, paramSpecs, needsDocument, readOnly, enabled, disabledReason}. `filter` matches id, label or summary (case-insensitive); `enabled_only` hides commands that need an open document when none is open."
    )]
    async fn command_list(
        &self,
        Parameters(p): Parameters<ListParams>,
    ) -> Result<CallToolResult, McpError> {
        let filter = p.filter.map(|filter| filter.to_lowercase());
        let enabled_only = p.enabled_only.unwrap_or(false);
        let result = self
            .op(move |headless| {
                let items: Vec<Value> = headless
                    .command_list()
                    .into_iter()
                    .filter(|entry| {
                        let matches = filter
                            .as_ref()
                            .is_none_or(|needle| commands::entry_matches(entry, needle));
                        let enabled = entry
                            .get("enabled")
                            .and_then(Value::as_bool)
                            .unwrap_or(true);
                        matches && (!enabled_only || enabled)
                    })
                    .collect();
                Ok(Value::Array(items))
            })
            .await;
        to_result(result)
    }

    #[tool(
        description = "Run one automation command by id with JSON object params (see command_list). Returns the command's JSON result. Unknown params are errors naming the key before anything runs."
    )]
    async fn command_run(
        &self,
        Parameters(p): Parameters<RunParams>,
    ) -> Result<CallToolResult, McpError> {
        let result = self
            .op(move |headless| headless.command_run(&p.id, p.params.unwrap_or(Value::Null)))
            .await;
        to_result(result)
    }

    #[tool(
        description = "Run several commands in one call, in order (fewer round trips). Returns {completed, failed, results:[{ok, result|error}]}; stops at the first error unless stop_on_error is false. Not an atomic transaction: earlier successful steps stay applied (no rollback)."
    )]
    async fn command_batch(
        &self,
        Parameters(p): Parameters<BatchParams>,
    ) -> Result<CallToolResult, McpError> {
        if p.steps.len() > MAX_BATCH_STEPS {
            return Ok(fail(format!(
                "batch contains {} steps; maximum is {MAX_BATCH_STEPS}",
                p.steps.len()
            )));
        }
        let stop = p.stop_on_error.unwrap_or(true);
        let steps: Vec<Value> = p
            .steps
            .into_iter()
            .map(|step| json!({"command": step.id, "params": step.params.unwrap_or_else(|| json!({}))}))
            .collect();
        let args = json!({"steps": steps, "stop_on_error": stop});
        let result = self
            .op(move |headless| headless.batch(&args, BatchReplyBudget::escaped()))
            .await;
        to_result(result)
    }

    #[tool(
        description = "Open a document for typesetting: `path` beneath the read root, or inline `source` with `from` (md|html|tex|pandoc-json). Optional `template`/`template_path`, `engine`/`engine_path`, `metrics`, `hyphenation`, and PDF font paths. Replaces the open session; returns the session summary including the layout facts."
    )]
    async fn doc_open(
        &self,
        Parameters(p): Parameters<OpenParams>,
    ) -> Result<CallToolResult, McpError> {
        let result = self.op(move |headless| headless.open(p)).await;
        to_result(result)
    }

    #[tool(
        description = "Session and document state as JSON: source kind, format, template/engine selection, metrics and the layout summary (title, language, blocks, pages, lines, overflow pages, non-normal blocks, canonical hash). An empty session returns {open:false, document:null}."
    )]
    async fn doc_inspect(&self) -> Result<CallToolResult, McpError> {
        let result = self.op(|headless| headless.inspect()).await;
        to_result(result)
    }

    #[tool(
        description = "Render the open document. format: html (default), svg, json (canonical page result) or pdf. With `out`, writes beneath the write root and returns {path, format, mime, bytes, pages, canonical_hash}; without it returns the output in `content` (encoding `utf8` text, or `base64` for pdf), limited to 5 MiB — use `out` for larger output."
    )]
    async fn doc_render(
        &self,
        Parameters(p): Parameters<RenderParams>,
    ) -> Result<CallToolResult, McpError> {
        let result = self
            .op(move |headless| headless.render(p.format.as_deref(), p.out.as_deref()))
            .await;
        to_result(result)
    }

    #[tool(
        description = "Render the open document and write it beneath the write root. `path` is required; `format` defaults to the path extension when it is html, svg, json or pdf, otherwise html."
    )]
    async fn doc_save(
        &self,
        Parameters(p): Parameters<SaveParams>,
    ) -> Result<CallToolResult, McpError> {
        let result = self
            .op(move |headless| headless.save(&p.path, p.format.as_deref()))
            .await;
        to_result(result)
    }

    #[tool(
        description = "Close the open session without writing anything. Returns {closed: bool}."
    )]
    async fn doc_close(&self) -> Result<CallToolResult, McpError> {
        let result = self.op(|headless| headless.close()).await;
        to_result(result)
    }
}

// ---------------------------------------------------------------------------
// Transport
// ---------------------------------------------------------------------------

/// Read a complete request before allowing any of its bytes to reach rmcp.
async fn bounded_line<R: tokio::io::AsyncRead + Unpin>(
    source: &mut BufReader<R>,
    maximum: usize,
) -> std::io::Result<Option<String>> {
    let mut bytes = Vec::new();
    loop {
        let available = source.fill_buf().await?;
        if available.is_empty() {
            return if bytes.is_empty() {
                Ok(None)
            } else {
                String::from_utf8(bytes)
                    .map(Some)
                    .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))
            };
        }
        let newline = available.iter().position(|&byte| byte == b'\n');
        let length = newline.map_or(available.len(), |at| at + 1);
        if length > maximum.saturating_sub(bytes.len()) {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("request exceeds {maximum} bytes"),
            ));
        }
        bytes.extend_from_slice(&available[..length]);
        source.consume(length);
        if newline.is_some() {
            bytes.pop();
            if bytes.last() == Some(&b'\r') {
                bytes.pop();
            }
            return String::from_utf8(bytes)
                .map(Some)
                .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error));
        }
    }
}

impl SomaMcp {
    /// Serve a JSON-lines stream. A malformed line receives -32700 / id:null and
    /// the next line is still handled. A single writer serializes parse errors
    /// and SDK responses.
    pub async fn serve_io(
        self,
        input: impl tokio::io::AsyncRead + Unpin + Send + 'static,
        output: impl tokio::io::AsyncWrite + Unpin + Send + 'static,
    ) -> AutoResult<()> {
        let (mut to_service, service_in) = tokio::io::duplex(1 << 20);
        let (service_out, from_service) = tokio::io::duplex(1 << 20);
        let (errors, mut error_rx) = tokio::sync::mpsc::channel::<String>(16);
        let reader = tokio::spawn(async move {
            let mut lines = BufReader::new(input);
            while let Some(line) = bounded_line(&mut lines, MAX_REQUEST_BYTES).await? {
                if line.trim().is_empty() {
                    continue;
                }
                match serde_json::from_str::<Value>(&line) {
                    Ok(_) => to_service.write_all(format!("{line}\n").as_bytes()).await?,
                    Err(error) => {
                        let reply = json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":format!("parse error: {error}")}});
                        if errors.send(reply.to_string()).await.is_err() {
                            break;
                        }
                    }
                }
            }
            to_service.shutdown().await
        });
        let writer = tokio::spawn(async move {
            let mut output = output;
            let mut replies = BufReader::new(from_service).lines();
            loop {
                let line = tokio::select! {
                    biased;
                    Some(error) = error_rx.recv() => error,
                    reply = replies.next_line() => match reply? { Some(line) => line, None => break },
                };
                output.write_all(format!("{line}\n").as_bytes()).await?;
                output.flush().await?;
            }
            Ok::<_, std::io::Error>(())
        });
        let result = match self.serve((service_in, service_out)).await {
            Ok(running) => running
                .waiting()
                .await
                .map(|_| ())
                .map_err(|error| AutomationError::Other(error.to_string())),
            Err(error) => Err(AutomationError::Other(format!("MCP init: {error}"))),
        };
        reader.abort();
        match reader.await {
            Ok(result) => result.map_err(|error| AutomationError::Io(error.to_string()))?,
            Err(error) if !error.is_cancelled() => {
                return Err(AutomationError::Other(error.to_string()));
            }
            Err(_) => {}
        }
        writer
            .await
            .map_err(|error| AutomationError::Other(error.to_string()))?
            .map_err(|error| AutomationError::Io(error.to_string()))?;
        result
    }

    /// Serve MCP over stdin/stdout until the client disconnects.
    pub async fn serve_stdio(self) -> AutoResult<()> {
        self.serve_io(tokio::io::stdin(), tokio::io::stdout()).await
    }
}

/// Kept public for callers that want the same schema cleanup on their own tool
/// JSON.
pub fn clean_schema(schema: &mut Value) {
    inline_refs(schema);
}
