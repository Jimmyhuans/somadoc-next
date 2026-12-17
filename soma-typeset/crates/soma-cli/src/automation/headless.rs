//! The synchronous session core shared by the CLI (`run`, `batch`, `serve`)
//! and the MCP server.
//!
//! A [`Headless`] holds the granted workspace and at most one open document
//! session: the source (a file beneath the read root, or inline text), the
//! template and engine (built-in, inline YAML, or a file beneath the read
//! root), the optional metrics table, hyphenation and PDF font paths. Every
//! command builds the document from that state with the same `build` /
//! `render_bytes` pipeline the CLI uses, so `soma run` and an MCP render produce
//! identical bytes.
//!
//! Typesetting is a pure function of the source and configuration: there is no
//! partial edit state to roll back, so a failed command leaves the session
//! untouched.

use std::path::PathBuf;

use base64::Engine as _;
use serde_json::{json, Value};

use crate::automation::budgets::{BatchReplyBudget, MAX_BATCH_STEPS, MAX_INLINE_OUTPUT_BYTES};
use crate::automation::commands;
use crate::automation::params::OpenParams;
use crate::automation::workspace::AuthorizedWorkspace;
use crate::automation::{bad, AutomationError, Result};
use crate::{build, render_bytes, Built, Format, ImageScope, Options, SourceFormat};

/// Where an open document's source lives.
#[derive(Clone, Debug)]
enum Source {
    Inline { text: String, format: SourceFormat },
    File { path: PathBuf, format: SourceFormat },
}

/// A template or engine selection.
#[derive(Clone, Debug)]
enum Choice {
    /// The built-in default (Plex template, `proposal-v2` engine).
    Default,
    /// YAML supplied inline with the request.
    Inline(String),
    /// A file beneath the read root.
    Path(PathBuf),
}

impl Choice {
    fn describe(&self, default: &str) -> Value {
        match self {
            Self::Default => json!(default),
            Self::Inline(_) => json!("inline"),
            Self::Path(path) => json!(path.to_string_lossy()),
        }
    }
}

/// PDF font paths, already resolved against the workspace.
#[derive(Clone, Debug, Default)]
struct Fonts {
    regular: Option<String>,
    bold: Option<String>,
    sans: Option<String>,
    sans_bold: Option<String>,
    mono: Option<String>,
    mono_bold: Option<String>,
    math: Option<String>,
    fallback: Option<String>,
}

#[derive(Clone, Debug)]
struct Session {
    source: Source,
    name: String,
    template: Choice,
    engine: Choice,
    metrics: Option<PathBuf>,
    hyphenation: Option<String>,
    fonts: Fonts,
}

/// One open typesetting session over a granted workspace.
pub struct Headless {
    workspace: AuthorizedWorkspace,
    session: Option<Session>,
}

impl Default for Headless {
    fn default() -> Self {
        Self::new()
    }
}

impl Headless {
    /// A trusted local session with no filesystem scope (the CLI's own use).
    pub fn new() -> Self {
        Self::with_workspace(AuthorizedWorkspace::trusted_local())
    }

    /// A session whose file reads and writes are confined to `workspace`.
    pub fn with_workspace(workspace: AuthorizedWorkspace) -> Self {
        Self {
            workspace,
            session: None,
        }
    }

    pub fn workspace(&self) -> &AuthorizedWorkspace {
        &self.workspace
    }

    pub fn has_session(&self) -> bool {
        self.session.is_some()
    }

    /// Open one document, replacing any previous session. Returns the same
    /// summary as [`Headless::inspect`]. The document is validated here (source
    /// readable, template and engine parse), so a bad open leaves the previous
    /// session untouched.
    pub fn open(&mut self, params: OpenParams) -> Result<Value> {
        match (&params.path, &params.source) {
            (Some(_), Some(_)) => {
                return Err(bad("doc.open takes either `path` or `source`, not both"));
            }
            (None, None) => return Err(bad("doc.open needs `path` or `source`")),
            _ => {}
        }
        let forced = match params.from.as_deref() {
            Some(name) => Some(SourceFormat::from_cli(name).ok_or_else(|| {
                bad(format!(
                    "unknown source format `{name}` (expected md, html, tex, docx, or pandoc-json)"
                ))
            })?),
            None => None,
        };
        let session_source = if let Some(text) = params.source.clone() {
            let format = forced.ok_or_else(|| {
                bad("inline `source` needs `from` (md, html, tex, or pandoc-json)")
            })?;
            if format == SourceFormat::Docx {
                return Err(bad(
                    "inline `source` cannot be docx; open a .docx file with `path`",
                ));
            }
            Source::Inline { text, format }
        } else {
            let raw = params.path.as_deref().unwrap_or("");
            let path = self.workspace.resolve_read(raw)?;
            let name = path.to_string_lossy().into_owned();
            let format = match forced {
                Some(format) => format,
                None => crate::source_format(&name, None).map_err(AutomationError::BadRequest)?,
            };
            Source::File { path, format }
        };
        let template = match (&params.template, &params.template_path) {
            (Some(_), Some(_)) => {
                return Err(bad(
                    "doc.open takes either `template` (YAML) or `template_path`, not both",
                ));
            }
            (Some(yaml), None) => {
                soma_template::parse_template(yaml)
                    .map_err(|error| bad(format!("template: {error}")))?;
                Choice::Inline(yaml.clone())
            }
            (None, Some(raw)) => Choice::Path(self.workspace.resolve_read(raw)?),
            (None, None) => Choice::Default,
        };
        let engine = match (&params.engine, &params.engine_path) {
            (Some(_), Some(_)) => {
                return Err(bad(
                    "doc.open takes either `engine` (YAML) or `engine_path`, not both",
                ));
            }
            (Some(yaml), None) => {
                soma_engine::EngineConfig::parse(yaml)
                    .map_err(|error| bad(format!("engine: {error}")))?;
                Choice::Inline(yaml.clone())
            }
            (None, Some(raw)) => Choice::Path(self.workspace.resolve_read(raw)?),
            (None, None) => Choice::Default,
        };
        let metrics = match params.metrics.as_deref() {
            Some(raw) => {
                let path = self.workspace.resolve_read(raw)?;
                let bytes = std::fs::read(&path)
                    .map_err(|error| AutomationError::Io(format!("{}: {error}", path.display())))?;
                soma_metrics::MetricsTable::parse(&bytes)
                    .map_err(|error| bad(format!("metrics: {error}")))?;
                Some(path)
            }
            None => None,
        };
        let hyphenation = match params.hyphenation.clone() {
            Some(value)
                if matches!(
                    value.as_str(),
                    "auto" | "off" | "none" | "en" | "en-us" | "en_us"
                ) =>
            {
                Some(value)
            }
            Some(raw) => Some(
                self.workspace
                    .resolve_read(&raw)?
                    .to_string_lossy()
                    .into_owned(),
            ),
            None => None,
        };
        let fonts = Fonts {
            regular: self.resolve_font(params.font, "")?,
            bold: self.resolve_font(params.font_bold, "-bold")?,
            sans: self.resolve_font(params.font_sans, "-sans")?,
            sans_bold: self.resolve_font(params.font_sans_bold, "-sans-bold")?,
            mono: self.resolve_font(params.font_mono, "-mono")?,
            mono_bold: self.resolve_font(params.font_mono_bold, "-mono-bold")?,
            math: self.resolve_font(params.font_math, "-math")?,
            fallback: self.resolve_font(params.font_fallback, "-fallback")?,
        };
        let name = match &params.path {
            Some(raw) => raw.clone(),
            None => String::from("<source>"),
        };
        let session = Session {
            source: session_source,
            name,
            template,
            engine,
            metrics,
            hyphenation,
            fonts,
        };
        let previous = self.session.replace(session);
        match self.inspect() {
            Ok(summary) => Ok(summary),
            Err(error) => {
                self.session = previous;
                Err(error)
            }
        }
    }

    /// Resolve a PDF font spec (`path[#index]`) beneath the read root.
    fn resolve_font(&self, spec: Option<String>, label: &str) -> Result<Option<String>> {
        let Some(spec) = spec else {
            return Ok(None);
        };
        let (path, suffix) = match spec.rsplit_once('#') {
            Some((path, index)) => {
                if index.parse::<u32>().is_err() {
                    return Err(bad(format!(
                        "font{label}: `{spec}` face index must be a number"
                    )));
                }
                (path.to_string(), format!("#{index}"))
            }
            None => (spec.clone(), String::new()),
        };
        let resolved = self
            .workspace
            .resolve_read(&path)
            .map_err(|error| bad(format!("font{label}: {error}")))?;
        Ok(Some(format!("{}{suffix}", resolved.to_string_lossy())))
    }

    /// Drop the open session without writing anything.
    pub fn close(&mut self) -> Result<Value> {
        let closed = self.session.take().is_some();
        Ok(json!({"closed": closed}))
    }

    /// A one-line session summary for `session.list`.
    pub fn session_list(&self) -> Result<Value> {
        let Some(session) = &self.session else {
            return Ok(json!({"open": false, "sessions": []}));
        };
        let format = match &session.source {
            Source::Inline { format, .. } | Source::File { format, .. } => format.name(),
        };
        Ok(json!({
            "open": true,
            "sessions": [{
                "index": 0,
                "name": session.name,
                "format": format,
                "template": session.template.describe("default"),
                "engine": session.engine.describe("proposal-v2"),
            }],
        }))
    }

    fn options(&self, format: Format) -> Result<Options> {
        let session = self
            .session
            .as_ref()
            .ok_or_else(|| bad("no document is open: call doc.open first"))?;
        let mut options = Options::empty();
        options.format = format;
        options.image_scope = match self.workspace.read_root() {
            _ if self.workspace.is_trusted() => ImageScope::Trusted,
            Some(root) => ImageScope::Root(root.to_path_buf()),
            None => ImageScope::Deny,
        };
        match &session.source {
            Source::Inline { text, format } => {
                options.input = String::from("<source>");
                options.inline_source = Some(text.clone());
                options.from = Some(*format);
            }
            Source::File { path, format } => {
                options.input = path.to_string_lossy().into_owned();
                options.from = Some(*format);
            }
        }
        match &session.template {
            Choice::Default => {}
            Choice::Inline(yaml) => options.template_inline = Some(yaml.clone()),
            Choice::Path(path) => options.template = Some(path.to_string_lossy().into_owned()),
        }
        match &session.engine {
            Choice::Default => {}
            Choice::Inline(yaml) => options.engine_inline = Some(yaml.clone()),
            Choice::Path(path) => options.engine = Some(path.to_string_lossy().into_owned()),
        }
        options.metrics = session
            .metrics
            .as_ref()
            .map(|path| path.to_string_lossy().into_owned());
        options.hyphenation = session.hyphenation.clone();
        options.font = session.fonts.regular.clone();
        options.font_bold = session.fonts.bold.clone();
        options.font_sans = session.fonts.sans.clone();
        options.font_sans_bold = session.fonts.sans_bold.clone();
        options.font_mono = session.fonts.mono.clone();
        options.font_mono_bold = session.fonts.mono_bold.clone();
        options.font_math = session.fonts.math.clone();
        options.font_fallback = session.fonts.fallback.clone();
        Ok(options)
    }

    fn build(&self, format: Format) -> Result<(Options, Built)> {
        let options = self.options(format)?;
        let built = build(&options).map_err(AutomationError::Other)?;
        Ok((options, built))
    }

    /// Session state and the layout summary, as `doc.inspect` returns it.
    pub fn inspect(&self) -> Result<Value> {
        let Some(session) = &self.session else {
            return Ok(json!({"open": false, "document": null}));
        };
        let (_, built) = self.build(Format::Html)?;
        let (kind, format) = match &session.source {
            Source::Inline { format, .. } => ("inline", format.name()),
            Source::File { format, .. } => ("file", format.name()),
        };
        Ok(json!({
            "open": true,
            "source": {"kind": kind, "name": session.name, "format": format},
            "template": session.template.describe("default"),
            "engine": session.engine.describe("proposal-v2"),
            "metrics": session.metrics.as_ref().map(|path| path.to_string_lossy().into_owned()),
            "hyphenation": session.hyphenation,
            "document": summary(&built),
        }))
    }

    /// The layout facts `doc.check` returns.
    pub fn check_json(&self) -> Result<Value> {
        let (_, built) = self.build(Format::Html)?;
        Ok(summary(&built))
    }

    /// The canonical page result, parsed as JSON.
    pub fn pages_json(&self) -> Result<Value> {
        let (_, built) = self.build(Format::Html)?;
        serde_json::from_str(&built.pages.canonical_json())
            .map_err(|error| AutomationError::Other(format!("canonical page JSON: {error}")))
    }

    /// Headings with level and text, in document order.
    pub fn outline_json(&self) -> Result<Value> {
        let (_, built) = self.build(Format::Html)?;
        let headings: Vec<Value> = built
            .document
            .blocks
            .iter()
            .filter_map(|block| match block {
                soma_doc::Block::Heading(heading) => Some(json!({
                    "level": heading.level,
                    "text": soma_doc::text::inlines_text(&heading.inlines),
                })),
                _ => None,
            })
            .collect();
        Ok(json!({"headings": headings}))
    }

    /// Plain-text projection of the parsed document.
    pub fn text_json(&self) -> Result<Value> {
        let (_, built) = self.build(Format::Html)?;
        let text = built.document.plain_text();
        Ok(json!({
            "characters": text.chars().count(),
            "text": text,
        }))
    }

    /// Render the open document. With `out`, writes beneath the write root;
    /// without it, returns the output inline under the reply budget.
    pub fn render(&self, format: Option<&str>, out: Option<&str>) -> Result<Value> {
        let format = match format {
            Some(name) => Format::from_name(name).ok_or_else(|| {
                bad(format!(
                    "unknown format `{name}` (expected html, svg, json, or pdf)"
                ))
            })?,
            None => Format::Html,
        };
        let (options, built) = self.build(format)?;
        let rendered = render_bytes(&options, &built).map_err(AutomationError::Other)?;
        let pages = built.pages.page_count();
        let hash = format!("{:016x}", built.pages.hash());
        let warnings = rendered.warnings;
        if let Some(out) = out {
            self.workspace.write(out, &rendered.bytes)?;
            let mut reply = json!({
                "path": out,
                "format": format.name(),
                "mime": format.mime(),
                "bytes": rendered.bytes.len(),
                "pages": pages,
                "canonical_hash": hash,
            });
            if !warnings.is_empty() {
                reply["warnings"] = json!(warnings);
            }
            return Ok(reply);
        }
        if rendered.bytes.len() > MAX_INLINE_OUTPUT_BYTES {
            return Err(bad(format!(
                "render output is {} bytes; inline replies are limited to {MAX_INLINE_OUTPUT_BYTES} bytes: pass `out` to write it beneath the write root",
                rendered.bytes.len()
            )));
        }
        let mut reply = json!({
            "format": format.name(),
            "mime": format.mime(),
            "bytes": rendered.bytes.len(),
            "pages": pages,
            "canonical_hash": hash,
        });
        match format {
            Format::Pdf => {
                reply["encoding"] = json!("base64");
                reply["content"] =
                    json!(base64::engine::general_purpose::STANDARD.encode(&rendered.bytes));
            }
            Format::Html | Format::Svg | Format::Json => {
                let text = String::from_utf8(rendered.bytes).map_err(|_| {
                    AutomationError::Other(String::from(
                        "internal error: text renderer returned non-UTF-8",
                    ))
                })?;
                reply["encoding"] = json!("utf8");
                reply["content"] = json!(text);
            }
        }
        if !warnings.is_empty() {
            reply["warnings"] = json!(warnings);
        }
        Ok(reply)
    }

    /// Render and write beneath the write root. The format defaults to the
    /// path extension when it names one of html/svg/json/pdf, otherwise html.
    pub fn save(&self, path: &str, format: Option<&str>) -> Result<Value> {
        let format = match format {
            Some(name) => Some(name),
            None => {
                let extension = std::path::Path::new(path)
                    .extension()
                    .and_then(|value| value.to_str())
                    .unwrap_or("");
                match Format::from_name(&extension.to_ascii_lowercase()) {
                    Some(Format::Html) => Some("html"),
                    Some(Format::Svg) => Some("svg"),
                    Some(Format::Json) => Some("json"),
                    Some(Format::Pdf) => Some("pdf"),
                    None => Some("html"),
                }
            }
        };
        self.render(format, Some(path))
    }

    /// Compile one diagram source to TikZ.
    pub fn diagram(
        &self,
        source: &str,
        dialect: Option<&str>,
        template: Option<&str>,
    ) -> Result<Value> {
        let dialect = match dialect {
            Some(name) => crate::diagram_dialect(name).map_err(AutomationError::BadRequest)?,
            None => soma_doc::DiagramDialect::Mermaid,
        };
        let tikz =
            crate::diagram_tikz(source, dialect, template, None).map_err(AutomationError::Other)?;
        Ok(json!({"tikz": tikz}))
    }

    /// The command registry with live enabled state.
    pub fn command_list(&self) -> Vec<Value> {
        commands::list_entries(Some(self.session.is_some()))
    }

    /// Run one command by id with strict parameter validation.
    pub fn command_run(&mut self, id: &str, params: Value) -> Result<Value> {
        let spec = commands::find(id).ok_or_else(|| {
            bad(format!(
                "unknown command `{id}` (try `commands` or command_list)"
            ))
        })?;
        commands::validate_params(spec, &params)?;
        let params = if params.is_null() { json!({}) } else { params };
        let text = |name: &str| params.get(name).and_then(Value::as_str);
        match spec.id {
            "doc.check" => self.check_json(),
            "doc.render" => self.render(text("format"), text("out")),
            "doc.pages" => self.pages_json(),
            "doc.outline" => self.outline_json(),
            "text.extract" => self.text_json(),
            "diagram.tikz" => self.diagram(
                text("source").unwrap_or(""),
                text("dialect"),
                text("template"),
            ),
            other => Err(AutomationError::Other(format!(
                "internal error: command `{other}` has no handler"
            ))),
        }
    }

    /// Run several steps in order. Each step is `{"command": id, "params": …}`
    /// or `{"method": name, "params": …}`. Stops at the first error unless
    /// `stop_on_error` is false; earlier successful steps stay applied (there
    /// is no rollback). Results accumulate under the reply budget.
    pub fn batch(&mut self, params: &Value, mut budget: BatchReplyBudget) -> Result<Value> {
        let steps = params
            .get("steps")
            .and_then(Value::as_array)
            .ok_or_else(|| bad("batch needs `steps`"))?;
        if steps.len() > MAX_BATCH_STEPS {
            return Err(bad(format!(
                "batch contains {} steps; maximum is {MAX_BATCH_STEPS}",
                steps.len()
            )));
        }
        let stop = params
            .get("stop_on_error")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let mut results = Vec::with_capacity(steps.len());
        let mut failed = 0usize;
        for (index, step) in steps.iter().enumerate() {
            let params = step.get("params").cloned().unwrap_or(Value::Null);
            let result = if let Some(object) = step.as_object() {
                if let Some(key) = object
                    .keys()
                    .find(|key| !matches!(key.as_str(), "command" | "method" | "params"))
                {
                    Err(bad(format!(
                        "step {index}: unknown key `{key}` (expected command, method or params)"
                    )))
                } else if let Some(command) = object.get("command").and_then(Value::as_str) {
                    self.command_run(command, params)
                } else if let Some(method) = object.get("method").and_then(Value::as_str) {
                    if method == "batch" {
                        Err(bad("nested batch"))
                    } else {
                        self.handle_rpc(method, params)
                    }
                } else {
                    Err(bad(format!("step {index} needs `command` or `method`")))
                }
            } else {
                Err(bad(format!("step {index} must be a JSON object")))
            };
            let was_error = result.is_err();
            let entry = match result {
                Ok(value) => json!({"ok": true, "result": value}),
                Err(error) => json!({"ok": false, "error": error.to_string()}),
            };
            if let Err(error) = budget.charge(&entry) {
                failed += 1;
                results.push(json!({
                    "ok": false,
                    "error": format!("batch response budget exceeded; current step may have completed: {error}"),
                }));
                break;
            }
            results.push(entry);
            if was_error {
                failed += 1;
                if stop {
                    break;
                }
            }
        }
        Ok(json!({
            "completed": results.len() - failed,
            "failed": failed,
            "results": results,
        }))
    }
}

/// Layout facts shared by `doc.check` and `doc.inspect`.
fn summary(built: &Built) -> Value {
    let pages = &built.pages;
    let lines: u32 = pages
        .pages
        .iter()
        .flat_map(|page| page.blocks.iter())
        .map(|block| block.lines_total)
        .sum();
    let overflow = pages.pages.iter().filter(|page| page.overflow).count();
    let non_normal = pages
        .pages
        .iter()
        .flat_map(|page| page.blocks.iter())
        .filter(|block| block.stage != soma_core::FallbackStage::Normal)
        .count();
    json!({
        "title": built.document.display_title(),
        "language": built.document.meta.language,
        "blocks": built.document.blocks.len(),
        "pages": pages.page_count(),
        "lines": lines,
        "overflow_pages": overflow,
        "non_normal_blocks": non_normal,
        "canonical_hash": format!("{:016x}", pages.hash()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::automation::params::OpenParams;

    fn inline(source: &str) -> OpenParams {
        OpenParams {
            source: Some(source.to_string()),
            from: Some(String::from("md")),
            ..OpenParams::default()
        }
    }

    #[test]
    fn open_validates_template_and_keeps_the_previous_session_on_failure() {
        let mut headless = Headless::new();
        let summary = headless.open(inline("# 标题\n\n正文。\n")).unwrap();
        assert_eq!(summary["open"], true);
        assert_eq!(summary["document"]["pages"], 1);
        assert_eq!(summary["source"]["kind"], "inline");

        let bad = OpenParams {
            template: Some(String::from("not: [valid yaml")),
            ..inline("x")
        };
        assert!(headless.open(bad).is_err());
        // The previous session is still open and unchanged.
        assert_eq!(headless.inspect().unwrap()["document"]["pages"], 1);

        // The built-in template is accepted inline.
        let good = OpenParams {
            template: Some(crate::DEFAULT_TEMPLATE.to_string()),
            ..inline("一段。\n")
        };
        assert!(headless.open(good).is_ok());
        // Inline source requires a format.
        let missing_from = OpenParams {
            source: Some(String::from("x")),
            ..OpenParams::default()
        };
        assert!(headless.open(missing_from).is_err());
        // path and source are mutually exclusive.
        let both = OpenParams {
            path: Some(String::from("doc.md")),
            ..inline("x")
        };
        assert!(headless.open(both).is_err());
    }

    #[test]
    fn commands_need_an_open_document_except_stateless_ones() {
        let mut headless = Headless::new();
        let error = headless.command_run("doc.check", json!({})).unwrap_err();
        assert!(error.to_string().contains("no document is open"));
        let tikz = headless
            .command_run("diagram.tikz", json!({"source": "flowchart LR\nA-->B"}))
            .unwrap();
        assert!(tikz["tikz"].as_str().unwrap().contains("tikzpicture"));
        headless.open(inline("一段。")).unwrap();
        let checked = headless.command_run("doc.check", json!({})).unwrap();
        assert_eq!(checked["pages"], 1);
        let pages = headless.command_run("doc.pages", json!({})).unwrap();
        assert!(pages["pages"].is_array());
        let text = headless.command_run("text.extract", json!({})).unwrap();
        assert!(text["text"].as_str().unwrap().contains("一段"));
    }

    #[test]
    fn batch_continues_after_an_error_when_stop_on_error_is_false() {
        let mut headless = Headless::new();
        headless.open(inline("一段。")).unwrap();
        let reply = headless
            .batch(
                &json!({
                    "steps": [
                        {"command": "doc.check"},
                        {"command": "doc.render", "params": {"format": "nope"}},
                        {"command": "doc.outline"},
                    ],
                    "stop_on_error": false,
                }),
                BatchReplyBudget::default(),
            )
            .unwrap();
        assert_eq!(reply["completed"], 2);
        assert_eq!(reply["failed"], 1);
        assert_eq!(reply["results"].as_array().unwrap().len(), 3);
        // Stop at the first error by default.
        let stopped = headless
            .batch(
                &json!({"steps": [
                    {"command": "doc.check"},
                    {"command": "doc.render", "params": {"format": "nope"}},
                    {"command": "doc.outline"}
                ]}),
                BatchReplyBudget::default(),
            )
            .unwrap();
        assert_eq!(stopped["results"].as_array().unwrap().len(), 2);
    }
}
