//! `soma` — one command from a source document to rendered output.
//!
//! ```text
//! soma render --input doc.tex --template book.yaml --format html --out doc.html
//! soma render --input doc.md  --format svg
//! soma render --input doc.md  --format json
//! soma check  --input doc.md  --template book.yaml
//! ```
//!
//! The CLI owns only I/O and the choice of frontend/renderer. Parsing, styling,
//! layout and rendering are the library crates; nothing here re-implements
//! typesetting, and the output is the same canonical result the gates hash.

pub mod automation;

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use soma_core::{BreakConfig, StyleId, VerticalParams};
use soma_doc::Document;
use soma_engine::EngineConfig;
use soma_layout::{BoxKind, PaginationStrategy, StyledMetrics, TextSource};
use soma_metrics::MetricsTable;
use soma_render_pdf::{render as render_pdf, ImageSource, PdfFont, PdfFonts, PdfMetadata};
use soma_template::{parse_template, resolve, StyledDoc, Template};

const USAGE: &str = "\
soma — deterministic Chinese-first typesetting

usage:
  soma render --input <file|dir|-> [--from md|html|tex|docx|pandoc-json]
              [--template <file>] [--engine <file>]
              [--format html|svg|json|pdf] [--out <path>]
              [--metrics <file>]
              [--font <file[#index]>] [--font-bold <file[#index]>]
              [--font-sans <file[#index]>] [--font-sans-bold <file[#index]>]
              [--font-mono <file[#index]>] [--font-mono-bold <file[#index]>]
              [--font-math <file[#index]>] [--font-fallback <file[#index]>]
              [--hyphenation <auto|off|en-us|file>] [--stats]
  soma check  --input <file|-> [--from md|html|tex|docx|pandoc-json]
              [--template <file>] [--engine <file>]
  soma diagram --input <file|-> [--from mermaid|dot|xmind]
              [--template <file>] [--metrics <file>] [--out <path>]
  soma commands [--json] [--filter <text>]
  soma run    --input <file|-> [--from md|html|tex|docx|pandoc-json]
              [--template <file>] [--engine <file>] [--metrics <file>]
              [--font <file[#index]>] [--font-bold <file[#index]>]
              [--font-sans <file[#index]>] [--font-sans-bold <file[#index]>]
              [--font-mono <file[#index]>] [--font-mono-bold <file[#index]>]
              [--font-math <file[#index]>] [--font-fallback <file[#index]>]
              [--hyphenation <auto|off|en-us|file>]
              --cmd <id> [--params <json>]... [--out <path>] [--format <ext>]
  soma batch  --in <dir> --out <dir> [--format html|svg|json|pdf]
              [--template <file>] [--engine <file>] [--metrics <file>]
              [--font <file[#index]>] [--font-bold <file[#index]>]
              [--font-sans <file[#index]>] [--font-sans-bold <file[#index]>]
              [--font-mono <file[#index]>] [--font-mono-bold <file[#index]>]
              [--font-math <file[#index]>] [--font-fallback <file[#index]>]
              [--hyphenation <auto|off|en-us|file>]
  soma serve  [--port <port>]
              [--control-token <hex> | --control-token-file <path>]
              [--automation-read-root <dir>] [--automation-write-root <dir>]
  soma mcp    [--automation-read-root <dir>] [--automation-write-root <dir>]
  soma --version

  --input     .md / .markdown, .html / .htm, .tex / .latex, .docx, .json;
              a directory (batch) or '-' (stdin)
  --from      source format for '-', or to override a file extension
  --template  pure-YAML template; omitted uses the built-in Plex design
  --engine    soma.engine/1 configuration; omitted uses proposal-v2
  --format    html (default), svg, json (canonical page result), or pdf
  --metrics   soma.metrics table; omitted uses the embedded table.
              Generate one with tools/metrics-gen to match a PDF font.
  --font      TrueType font for PDF output (required by --format pdf)
  --font-bold optional bold face; falls back to --font
  --font-sans optional sans face; falls back to --font
  --font-sans-bold optional bold sans face
  --font-mono optional monospaced face; falls back to --font-sans, then --font
  --font-mono-bold optional bold monospaced face
  --font-math optional math face; omitted uses the bundled New Computer
              Modern Math the embedded table was measured from, then probes
              installed faces, then falls back to --font with a warning
  --font-fallback optional rescue face for glyphs --font lacks
  --hyphenation <auto|off|en-us|file>; auto (default) uses bundled en-us
              patterns for long lowercase Latin words; a path reads a TeX set
  --stats     print pages, blocks, lines, canonical hash (and the chosen
              math face for PDF) to stderr
  --out       output path; '-' or omitted writes to stdout.
              With --input <dir> this must be a directory: every supported
              file directly inside it writes <stem>.<format-extension> there.
              Batch mode is non-recursive and one-shot; there is no --watch.

  commands    list the automation command registry (id, label, parameters)
  run         open one document, run --cmd steps in order, print each JSON
              result; --out saves the rendered document (--format picks it)
  batch       render every supported file in --in to <out>/<stem>.<ext>;
              --out must differ from --in
  serve       keep one session and answer JSON lines on stdio, or on
              127.0.0.1:<port> with an auth-first frame; see docs/mcp.md
  mcp         run the MCP server on stdio; see docs/mcp.md

exit codes:
  0  success
  1  input, template, engine, layout, render, or write error
  2  usage error: unknown command or flag, missing value, bad --params JSON
";

/// The built-in design: the Plex reference page (ADR-0088). It is the same
/// file `scripts/plex.sh` renders, embedded so a single binary still works.
const DEFAULT_TEMPLATE: &str = include_str!("../../../examples/templates/plex.yaml");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    Html,
    Svg,
    Json,
    Pdf,
}

impl Format {
    pub(crate) fn extension(self) -> &'static str {
        match self {
            Self::Html => "html",
            Self::Svg => "svg",
            Self::Json => "json",
            Self::Pdf => "pdf",
        }
    }

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Html => "html",
            Self::Svg => "svg",
            Self::Json => "json",
            Self::Pdf => "pdf",
        }
    }

    pub(crate) fn mime(self) -> &'static str {
        match self {
            Self::Html => "text/html",
            Self::Svg => "image/svg+xml",
            Self::Json => "application/json",
            Self::Pdf => "application/pdf",
        }
    }

    pub(crate) fn from_name(name: &str) -> Option<Self> {
        match name {
            "html" => Some(Self::Html),
            "svg" => Some(Self::Svg),
            "json" => Some(Self::Json),
            "pdf" => Some(Self::Pdf),
            _ => None,
        }
    }
}

/// How local image reads are resolved. The trusted local CLI reads beside the
/// input; automation confines reads beneath the granted read root, or denies
/// them when no read authority was granted at launch.
#[derive(Clone, Debug)]
pub(crate) enum ImageScope {
    Trusted,
    Root(PathBuf),
    Deny,
}

/// The frontend, fixed by extension or by `--from` for a stream.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SourceFormat {
    Markdown,
    Html,
    Latex,
    Docx,
    /// Pandoc's JSON AST (`pandoc -t json`), the interchange path from Org,
    /// DocBook, and Pandoc's own Markdown reader.
    Pandoc,
}

impl SourceFormat {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Html => "html",
            Self::Latex => "tex",
            Self::Docx => "docx",
            Self::Pandoc => "pandoc-json",
        }
    }

    pub(crate) fn from_cli(value: &str) -> Option<Self> {
        match value {
            "md" | "markdown" => Some(Self::Markdown),
            "html" | "htm" => Some(Self::Html),
            "tex" | "latex" => Some(Self::Latex),
            "docx" => Some(Self::Docx),
            "pandoc" | "pandoc-json" | "json" => Some(Self::Pandoc),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Options {
    pub(crate) input: String,
    pub(crate) from: Option<SourceFormat>,
    pub(crate) template: Option<String>,
    pub(crate) engine: Option<String>,
    pub(crate) format: Format,
    pub(crate) out: Option<String>,
    pub(crate) stats: bool,
    pub(crate) metrics: Option<String>,
    pub(crate) font: Option<String>,
    pub(crate) font_bold: Option<String>,
    pub(crate) font_sans: Option<String>,
    pub(crate) font_sans_bold: Option<String>,
    pub(crate) font_mono: Option<String>,
    pub(crate) font_mono_bold: Option<String>,
    pub(crate) font_math: Option<String>,
    pub(crate) font_fallback: Option<String>,
    pub(crate) hyphenation: Option<String>,
    /// Source text supplied directly by an automation command instead of a
    /// file path (the CLI always uses a path or stdin).
    pub(crate) inline_source: Option<String>,
    /// Template / engine YAML supplied directly instead of a file path.
    pub(crate) template_inline: Option<String>,
    pub(crate) engine_inline: Option<String>,
    /// Where local images may be read from; see [`ImageScope`].
    pub(crate) image_scope: ImageScope,
}

impl Options {
    /// Every option at its default: no source, no template override, HTML
    /// output, trusted local image reads. Automation fills the fields it needs.
    pub(crate) fn empty() -> Self {
        Self {
            input: String::new(),
            from: None,
            template: None,
            engine: None,
            format: Format::Html,
            out: None,
            stats: false,
            metrics: None,
            font: None,
            font_bold: None,
            font_sans: None,
            font_sans_bold: None,
            font_mono: None,
            font_mono_bold: None,
            font_math: None,
            font_fallback: None,
            hyphenation: None,
            inline_source: None,
            template_inline: None,
            engine_inline: None,
            image_scope: ImageScope::Trusted,
        }
    }
}

/// A CLI failure: usage errors exit 2, everything else exits 1.
enum CliError {
    Usage(String),
    Failure(String),
}

impl CliError {
    fn message(&self) -> &str {
        match self {
            Self::Usage(message) | Self::Failure(message) => message,
        }
    }

    fn code(&self) -> i32 {
        match self {
            Self::Usage(_) => 2,
            Self::Failure(_) => 1,
        }
    }
}

/// [`run`] on the raw process arguments. An argument that is not valid Unicode
/// is a usage error naming its position and a lossy rendering (exit 2), never
/// a panic: `std::env::args()` aborts the process on one.
pub fn run_os(
    args: &[std::ffi::OsString],
    out: &mut dyn std::io::Write,
    err: &mut dyn std::io::Write,
) -> i32 {
    let mut strings = Vec::with_capacity(args.len());
    for (i, arg) in args.iter().enumerate() {
        match arg.clone().into_string() {
            Ok(value) => strings.push(value),
            Err(raw) => {
                let _ = writeln!(
                    err,
                    "soma: argument {} is not valid Unicode: `{}`\n\n{USAGE}",
                    i + 1,
                    raw.to_string_lossy()
                );
                return 2;
            }
        }
    }
    run(&strings, out, err)
}

/// Run the CLI. Returns the process exit code (0 ok, 1 failure, 2 usage).
pub fn run(args: &[String], out: &mut dyn std::io::Write, err: &mut dyn std::io::Write) -> i32 {
    let Some(command) = args.first() else {
        let _ = write!(err, "{USAGE}");
        return 2;
    };
    match command.as_str() {
        "-h" | "--help" | "help" => {
            let _ = write!(out, "{USAGE}");
            return 0;
        }
        "-V" | "--version" | "version" => {
            let _ = writeln!(out, "soma {}", env!("CARGO_PKG_VERSION"));
            return 0;
        }
        _ => {}
    }
    let result = match command.as_str() {
        "render" => render(&args[1..]),
        "check" => check(&args[1..]),
        "diagram" => diagram(&args[1..]),
        "commands" => commands_command(&args[1..], out),
        "run" => run_commands(&args[1..], out, err),
        "batch" => batch_command(&args[1..], out, err),
        "serve" => serve_command(&args[1..], err),
        "mcp" => mcp_command(&args[1..]),
        other => Err(CliError::Usage(format!(
            "unknown command `{other}`\n\n{USAGE}"
        ))),
    };
    match result {
        Ok(()) => 0,
        Err(error) => {
            let _ = writeln!(err, "soma: {}", error.message());
            error.code()
        }
    }
}

pub(crate) fn parse_options(args: &[String], allow_format: bool) -> Result<Options, String> {
    let mut input: Option<String> = None;
    let mut from = None;
    let mut template = None;
    let mut engine = None;
    let mut format = Format::Html;
    let mut out = None;
    let mut stats = false;
    let mut metrics = None;
    let mut font = None;
    let mut font_bold = None;
    let mut font_sans = None;
    let mut font_sans_bold = None;
    let mut font_mono = None;
    let mut font_mono_bold = None;
    let mut font_math = None;
    let mut font_fallback = None;
    let mut hyphenation = None;

    let mut index = 0;
    while index < args.len() {
        let arg = args[index].as_str();
        let mut value = || -> Result<String, String> {
            index += 1;
            args.get(index)
                .cloned()
                .ok_or_else(|| format!("{arg} needs a value"))
        };
        match arg {
            "--input" | "-i" => input = Some(value()?),
            "--from" => {
                let name = value()?;
                from = Some(SourceFormat::from_cli(&name).ok_or_else(|| {
                    format!("unknown source format `{name}` (expected md, html, tex, docx, or pandoc-json)")
                })?);
            }
            "--template" | "-t" => template = Some(value()?),
            "--engine" => engine = Some(value()?),
            "--out" | "-o" => out = Some(value()?),
            "--metrics" => metrics = Some(value()?),
            "--font" => font = Some(value()?),
            "--font-bold" => font_bold = Some(value()?),
            "--font-sans" => font_sans = Some(value()?),
            "--font-sans-bold" => font_sans_bold = Some(value()?),
            "--font-mono" => font_mono = Some(value()?),
            "--font-mono-bold" => font_mono_bold = Some(value()?),
            "--font-math" => font_math = Some(value()?),
            "--font-fallback" => font_fallback = Some(value()?),
            "--hyphenation" => hyphenation = Some(value()?),
            "--stats" => stats = true,
            "--format" | "-f" if allow_format => {
                format = match value()?.as_str() {
                    "html" => Format::Html,
                    "svg" => Format::Svg,
                    "json" => Format::Json,
                    "pdf" => Format::Pdf,
                    other => return Err(format!("unknown format `{other}`")),
                }
            }
            other => return Err(format!("unknown argument `{other}`\n\n{USAGE}")),
        }
        index += 1;
    }

    Ok(Options {
        input: input.ok_or_else(|| format!("--input is required\n\n{USAGE}"))?,
        from,
        template,
        engine,
        format,
        out,
        stats,
        metrics,
        font,
        font_bold,
        font_sans,
        font_sans_bold,
        font_mono,
        font_mono_bold,
        font_math,
        font_fallback,
        hyphenation,
        inline_source: None,
        template_inline: None,
        engine_inline: None,
        image_scope: ImageScope::Trusted,
    })
}

fn render(args: &[String]) -> Result<(), CliError> {
    let options = parse_options(args, true).map_err(CliError::Usage)?;
    if options.input != "-" && Path::new(&options.input).is_dir() {
        return render_directory(&options).map_err(CliError::Failure);
    }
    render_one(&options, None).map_err(CliError::Failure)
}

/// A parsed, styled, laid-out document: everything a renderer needs.
pub(crate) struct Built {
    pub(crate) document: Document,
    pub(crate) styled: StyledDoc,
    pub(crate) pages: soma_layout::PagedLayout,
    pub(crate) media: Vec<soma_docx::MediaFile>,
}

/// Rendered bytes plus the diagnostics a caller may want to report.
pub(crate) struct Rendered {
    pub(crate) bytes: Vec<u8>,
    pub(crate) warnings: Vec<String>,
}

/// Parse, style and lay out `options`' document. This is the one build entry
/// point shared by `soma render`, `soma check` and the automation commands.
pub(crate) fn build(options: &Options) -> Result<Built, String> {
    let pipeline = pipeline(options)?;
    let metrics = load_metrics(options)?;
    let pages = layout(
        &pipeline.document,
        &pipeline.styled,
        &pipeline.engine,
        pipeline.vertical,
        &metrics,
        options,
    )?;
    Ok(Built {
        document: pipeline.document,
        styled: pipeline.styled,
        pages,
        media: pipeline.media,
    })
}

/// Render a built document in `options.format`.
pub(crate) fn render_bytes(options: &Options, built: &Built) -> Result<Rendered, String> {
    let pages = &built.pages;
    let styled = &built.styled;
    let document = &built.document;
    let assets = FileImages::load(options, pages).with_embedded(&built.media);
    let mut warnings = Vec::new();
    let bytes = match options.format {
        Format::Html => {
            soma_render_html::render_with(pages, styled.table(), &pages.text, &assets).into_bytes()
        }
        Format::Svg => {
            soma_render_svg::render_with(pages, styled.table(), &pages.text, &assets).into_bytes()
        }
        Format::Json => {
            let mut json = pages.canonical_json();
            json.push('\n');
            json.into_bytes()
        }
        Format::Pdf => {
            let metrics = load_metrics(options)?;
            let needs_math = pages_have_math(pages);
            let faces = load_pdf_fonts(options, &metrics, needs_math)?;
            let title = document.display_title();
            let author = {
                let names: Vec<&str> = document
                    .meta
                    .authors
                    .iter()
                    .map(|author| author.name.as_str())
                    .collect();
                if names.is_empty() {
                    None
                } else {
                    Some(names.join(", "))
                }
            };
            let metadata = PdfMetadata {
                title: title.as_deref(),
                author: author.as_deref(),
                language: document.meta.language.as_deref(),
            };
            let fonts = PdfFonts {
                regular: &faces.regular,
                bold: faces.bold.as_ref(),
                sans: faces.sans.as_ref(),
                sans_bold: faces.sans_bold.as_ref(),
                mono: faces.mono.as_ref(),
                mono_bold: faces.mono_bold.as_ref(),
                math: faces.math.as_ref(),
                fallback: faces.fallback.as_ref(),
            };
            let bytes = render_pdf(pages, styled, &pages.text, &fonts, &metadata, &assets)
                .map_err(|error| format!("pdf: {error}"))?;
            if options.stats {
                match &faces.math_source {
                    MathSource::Explicit => eprintln!(
                        "math: {} (explicit)",
                        options.font_math.as_deref().unwrap_or("")
                    ),
                    MathSource::Auto(spec) => eprintln!("math: {spec} (auto)"),
                    MathSource::None => eprintln!("math: none"),
                }
            }
            if needs_math && faces.math.is_none() {
                warnings.push(String::from(
                    "no installed math face matches the metrics table; \
                     formula symbols use the body face (pass --font-math <file>)",
                ));
            }
            bytes
        }
    };
    Ok(Rendered { bytes, warnings })
}

fn render_one(options: &Options, label: Option<&str>) -> Result<(), String> {
    let built = build(options)?;
    let rendered = render_bytes(options, &built)?;
    for warning in &rendered.warnings {
        eprintln!("soma: warning: {warning}");
    }
    match options.format {
        Format::Html | Format::Svg | Format::Json => {
            let text = String::from_utf8(rendered.bytes)
                .map_err(|_| String::from("internal error: text renderer returned non-UTF-8"))?;
            write_output(options, &text)?;
        }
        Format::Pdf => write_bytes(options, &rendered.bytes)?,
    }
    if options.stats {
        print_stats(label, &built.pages);
    }
    Ok(())
}

/// Render every supported file directly inside `--input` into `--out`.
///
/// Batch mode is deliberately one-shot and non-recursive: no watcher, no
/// traversal, and no output path the user did not give. Every target is
/// checked against the input set before the first write, so a collision
/// (for example `a.html` read and `a.md` written as `a.html` in the same
/// directory) is an error instead of a silent overwrite.
pub(crate) fn render_directory(options: &Options) -> Result<(), String> {
    if options.from.is_some() {
        return Err(String::from(
            "--from applies to one input, not to a directory",
        ));
    }
    let out_argument = options.out.as_deref().filter(|path| *path != "-");
    let Some(out_argument) = out_argument else {
        return Err(format!(
            "{}: --input <dir> needs --out <dir> (batch mode never overwrites sources)",
            options.input
        ));
    };
    let out_dir = PathBuf::from(out_argument);
    if out_dir.exists() && !out_dir.is_dir() {
        return Err(format!(
            "{out_argument}: --out must be a directory for --input <dir>"
        ));
    }

    let entries =
        std::fs::read_dir(&options.input).map_err(|error| format!("{}: {error}", options.input))?;
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| format!("{}: {error}", options.input))?;
        let path = entry.path();
        let is_file = entry
            .file_type()
            .map_err(|error| format!("{}: {error}", path.display()))?
            .is_file();
        if is_file && supported_input(&path) {
            files.push(path);
        }
    }
    files.sort();
    if files.is_empty() {
        return Err(format!(
            "{}: no supported files (md, html, tex, docx, json) in the directory",
            options.input
        ));
    }

    std::fs::create_dir_all(&out_dir).map_err(|error| format!("{out_argument}: {error}"))?;
    let out_dir =
        std::fs::canonicalize(&out_dir).map_err(|error| format!("{out_argument}: {error}"))?;
    let inputs: BTreeSet<PathBuf> = files
        .iter()
        .filter_map(|file| std::fs::canonicalize(file).ok())
        .collect();

    let mut jobs = Vec::with_capacity(files.len());
    let mut targets = BTreeSet::new();
    for file in &files {
        let stem = file
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or_else(|| format!("{}: file stem is not UTF-8", file.display()))?;
        let target = out_dir.join(format!("{stem}.{}", options.format.extension()));
        let canonical = std::fs::canonicalize(&target).unwrap_or_else(|_| {
            out_dir.join(target.file_name().expect("the target has a file name"))
        });
        if inputs.contains(&canonical) {
            return Err(format!(
                "{}: output would overwrite an input file; choose a different --out directory",
                target.display()
            ));
        }
        if !targets.insert(canonical) {
            return Err(format!(
                "{}: two input files share this output path",
                target.display()
            ));
        }
        jobs.push((file.clone(), target));
    }

    for (file, target) in jobs {
        let label = file
            .to_str()
            .ok_or_else(|| format!("{}: file name is not UTF-8", file.display()))?;
        let mut single = options.clone();
        single.input = label.to_string();
        single.out = Some(
            target
                .to_str()
                .ok_or_else(|| format!("{}: path is not UTF-8", target.display()))?
                .to_string(),
        );
        render_one(&single, Some(label))?;
    }
    Ok(())
}

pub(crate) fn supported_input(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "md" | "markdown" | "html" | "htm" | "tex" | "latex" | "docx" | "json"
    )
}

pub(crate) fn print_stats(label: Option<&str>, pages: &soma_layout::PagedLayout) {
    let line = format!(
        "pages={} blocks={} lines={} fallbacks={} canonicalHash={:016x}",
        pages.page_count(),
        pages
            .pages
            .iter()
            .map(|page| page.blocks.len())
            .sum::<usize>(),
        pages
            .pages
            .iter()
            .flat_map(|page| page.blocks.iter())
            .map(|block| block.lines_total)
            .sum::<u32>(),
        pages.text.fallback_count(),
        pages.hash()
    );
    match label {
        Some(label) => eprintln!("{label}: {line}"),
        None => eprintln!("{line}"),
    }
}

/// Parse a diagram dialect name (`mermaid`, `mmd`, `flowchart`, `dot`,
/// `graphviz`, `xmind`).
pub(crate) fn diagram_dialect(name: &str) -> Result<soma_doc::DiagramDialect, String> {
    match name {
        "mermaid" | "mmd" | "flowchart" => Ok(soma_doc::DiagramDialect::Mermaid),
        "dot" | "graphviz" => Ok(soma_doc::DiagramDialect::Graphviz),
        "xmind" => Ok(soma_doc::DiagramDialect::Xmind),
        other => Err(format!("unknown diagram dialect `{other}`")),
    }
}

/// Compile one diagram source to TikZ. `template_text` and `metrics` default
/// to the built-in Plex template and embedded table.
pub(crate) fn diagram_tikz(
    source: &str,
    dialect: soma_doc::DiagramDialect,
    template_text: Option<&str>,
    metrics: Option<&[u8]>,
) -> Result<String, String> {
    let template_text = match template_text {
        Some(text) => text.to_string(),
        None => DEFAULT_TEMPLATE.to_string(),
    };
    let template = parse_template(&template_text).map_err(|error| error.to_string())?;
    let document = Document::default();
    let styled = resolve(&document, &template).map_err(|error| error.to_string())?;
    let table = match metrics {
        Some(bytes) => MetricsTable::parse(bytes).map_err(|error| error.to_string())?,
        None => MetricsTable::embedded(),
    };
    let styled_metrics = soma_layout::StyledMetrics::new(&table, &styled);
    let style = styled
        .style(StyleId(0))
        .cloned()
        .unwrap_or_else(soma_template::ComputedStyle::base);
    let options = soma_diagram::Options {
        label_size: style.font_size,
        line_gap: style.line_height,
        line_width: soma_core::Width::from_em_frac(1, 25),
        max_label_width: style.font_size.scale(16, 1),
    };
    let mut text = soma_layout::DiagramText::new(&style, &styled_metrics, StyleId(0));
    let layout = soma_diagram::layout(dialect, source, &options, &mut text)
        .map_err(|error| error.to_string())?;
    Ok(soma_diagram::to_tikz(&layout))
}

fn diagram(args: &[String]) -> Result<(), CliError> {
    let mut input: Option<String> = None;
    let mut from: Option<String> = None;
    let mut template_path: Option<String> = None;
    let mut metrics_path: Option<String> = None;
    let mut out: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        let arg = args[index].as_str();
        let mut value = || -> Result<String, CliError> {
            index += 1;
            args.get(index)
                .cloned()
                .ok_or_else(|| CliError::Usage(format!("{arg} needs a value")))
        };
        match arg {
            "--input" | "-i" => input = Some(value()?),
            "--from" => from = Some(value()?),
            "--template" | "-t" => template_path = Some(value()?),
            "--metrics" => metrics_path = Some(value()?),
            "--out" => out = Some(value()?),
            "-h" | "--help" => {
                print!("{USAGE}");
                return Ok(());
            }
            other => {
                return Err(CliError::Usage(format!(
                    "unknown diagram argument `{other}`"
                )))
            }
        }
        index += 1;
    }
    let input = input.ok_or_else(|| CliError::Usage(String::from("diagram needs --input")))?;
    let source = if input == "-" {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|error| CliError::Failure(format!("stdin: {error}")))?;
        text
    } else {
        std::fs::read_to_string(&input)
            .map_err(|error| CliError::Failure(format!("{input}: {error}")))?
    };
    let dialect = match from.as_deref() {
        Some(name) => diagram_dialect(name).map_err(CliError::Usage)?,
        None if input.ends_with(".dot") || input.ends_with(".gv") => {
            soma_doc::DiagramDialect::Graphviz
        }
        None if input.ends_with(".xmind") => soma_doc::DiagramDialect::Xmind,
        None => soma_doc::DiagramDialect::Mermaid,
    };
    let template_text = match template_path {
        Some(path) => Some(
            std::fs::read_to_string(&path)
                .map_err(|error| CliError::Failure(format!("{path}: {error}")))?,
        ),
        None => None,
    };
    let metrics_bytes = match metrics_path {
        Some(path) => Some(
            std::fs::read(&path).map_err(|error| CliError::Failure(format!("{path}: {error}")))?,
        ),
        None => None,
    };
    let tikz = diagram_tikz(
        &source,
        dialect,
        template_text.as_deref(),
        metrics_bytes.as_deref(),
    )
    .map_err(CliError::Failure)?;
    match out {
        Some(path) if path != "-" => std::fs::write(&path, tikz)
            .map_err(|error| CliError::Failure(format!("{path}: {error}")))?,
        _ => print!("{tikz}"),
    }
    Ok(())
}

fn check(args: &[String]) -> Result<(), CliError> {
    let options = parse_options(args, false).map_err(CliError::Usage)?;
    if options.input != "-" && Path::new(&options.input).is_dir() {
        return Err(CliError::Failure(format!(
            "{}: check expects one file; directory batch mode is render-only",
            options.input
        )));
    }
    let pipeline = pipeline(&options).map_err(CliError::Failure)?;
    let metrics = load_metrics(&options).map_err(CliError::Failure)?;
    let pages = layout(
        &pipeline.document,
        &pipeline.styled,
        &pipeline.engine,
        pipeline.vertical,
        &metrics,
        &options,
    )
    .map_err(CliError::Failure)?;
    let document = &pipeline.document;
    let overflow = pages.pages.iter().filter(|page| page.overflow).count();
    let emergency = pages
        .pages
        .iter()
        .flat_map(|page| page.blocks.iter())
        .filter(|block| block.stage != soma_core::FallbackStage::Normal)
        .count();

    println!("source: {}", options.input);
    println!(
        "language: {}",
        document.meta.language.as_deref().unwrap_or("-")
    );
    println!("blocks: {}", document.blocks.len());
    println!("pages: {}", pages.page_count());
    println!("overflow pages: {overflow}");
    println!("non-normal blocks: {emergency}");
    println!("canonical hash: {:016x}", pages.hash());
    Ok(())
}

pub(crate) struct Pipeline {
    document: Document,
    styled: StyledDoc,
    engine: BreakConfig,
    vertical: VerticalParams,
    /// Images that came from inside a container (a `.docx` archive).
    media: Vec<soma_docx::MediaFile>,
}

pub(crate) fn pipeline(options: &Options) -> Result<Pipeline, String> {
    let format =
        match (&options.inline_source, options.from) {
            (Some(_), None) => return Err(String::from(
                "inline source needs --from md|html|tex|pandoc-json (there is no file extension)",
            )),
            (_, forced) => source_format(&options.input, forced)?,
        };
    let (mut document, media) =
        read_document(&options.input, format, options.inline_source.as_deref())?;

    let base = image_base(options);
    enrich_image_sizes(&mut document, &base, &options.image_scope);

    let template_source = match (&options.template_inline, &options.template) {
        (Some(source), _) => source.clone(),
        (None, Some(path)) => {
            std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?
        }
        (None, None) => DEFAULT_TEMPLATE.to_string(),
    };
    let template: Template =
        parse_template(&template_source).map_err(|error| format!("template: {error}"))?;
    let styled = resolve(&document, &template).map_err(|error| format!("template: {error}"))?;

    let engine_source = match (&options.engine_inline, &options.engine) {
        (Some(source), _) => Some(source.clone()),
        (None, Some(path)) => {
            Some(std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?)
        }
        (None, None) => None,
    };
    let (engine, vertical) = match engine_source {
        Some(source) => {
            let config = EngineConfig::parse(&source).map_err(|error| error.to_string())?;
            (config.break_config(), config.vertical())
        }
        // One default for CLI, automation and the Studio: proposal-v2 keeps
        // the 8em tail window without its charge overriding natural CJK word
        // breaks (ADR-0162). An explicit `--engine` still selects its own
        // preset, including `latex-v1` for LaTeX compatibility (ADR-0069).
        None => (
            BreakConfig::from_params(soma_core::ParamSet::proposal_v2()),
            VerticalParams::default_v1(),
        ),
    };
    Ok(Pipeline {
        document,
        styled,
        engine,
        vertical,
        media,
    })
}

/// The frontend comes from `--from` when given, otherwise from the extension.
/// A stream has no name to inspect, so `--input -` without `--from` is an
/// error rather than a guess (ADR-0029).
pub(crate) fn source_format(
    input: &str,
    forced: Option<SourceFormat>,
) -> Result<SourceFormat, String> {
    if let Some(format) = forced {
        return Ok(format);
    }
    if input == "-" {
        return Err(String::from(
            "--input - needs --from md|html|tex|docx|pandoc-json (a stream has no extension)",
        ));
    }
    let extension = Path::new(input)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match extension.as_str() {
        "md" | "markdown" => Ok(SourceFormat::Markdown),
        "html" | "htm" => Ok(SourceFormat::Html),
        "tex" | "latex" => Ok(SourceFormat::Latex),
        "docx" => Ok(SourceFormat::Docx),
        "json" | "pandoc" => Ok(SourceFormat::Pandoc),
        other => Err(format!(
            "{input}: unsupported input `{other}` (expected md, html, tex, docx, or json)"
        )),
    }
}

/// Read the source bytes. Stdin is read as bytes so `.docx` works there too;
/// text frontends then require valid UTF-8.
pub(crate) fn read_document(
    input: &str,
    format: SourceFormat,
    inline: Option<&str>,
) -> Result<(Document, Vec<soma_docx::MediaFile>), String> {
    let label = if inline.is_some() {
        "<source>"
    } else {
        input_label(input)
    };
    let bytes = match inline {
        Some(text) => {
            if format == SourceFormat::Docx {
                return Err(String::from(
                    "inline source cannot be docx; pass a .docx file as input",
                ));
            }
            text.as_bytes().to_vec()
        }
        None if input == "-" => {
            let mut bytes = Vec::new();
            std::io::stdin()
                .read_to_end(&mut bytes)
                .map_err(|error| format!("stdin: {error}"))?;
            bytes
        }
        None => std::fs::read(input).map_err(|error| format!("{label}: {error}"))?,
    };
    if format == SourceFormat::Docx {
        return soma_docx::parse_docx_with_media(&bytes)
            .map_err(|error| format!("{label}: {}", error.reason));
    }
    let source = String::from_utf8(bytes)
        .map_err(|error| format!("{label}: input is not valid UTF-8 ({})", error.utf8_error()))?;
    let document = match format {
        SourceFormat::Markdown => soma_md::parse_markdown(&source),
        SourceFormat::Html => soma_html::parse_html(&source),
        SourceFormat::Latex => soma_latex::parse_latex(&source),
        SourceFormat::Docx => unreachable!("handled above"),
        SourceFormat::Pandoc => soma_pandoc::parse_pandoc_json(&source)
            .map_err(|error| format!("{label}: {}", error.reason))?,
    };
    Ok((document, Vec::new()))
}

pub(crate) fn input_label(input: &str) -> &str {
    if input == "-" {
        "<stdin>"
    } else {
        input
    }
}

/// Images sit next to the input file. A stream has no directory, so the
/// current directory is the only sensible base.
fn input_base(input: &str) -> PathBuf {
    if input == "-" {
        PathBuf::from(".")
    } else {
        Path::new(input)
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf()
    }
}

/// Where local images are looked up: beside a file input, or beneath the
/// granted read root for an inline source.
pub(crate) fn image_base(options: &Options) -> PathBuf {
    if options.inline_source.is_some() {
        match &options.image_scope {
            ImageScope::Root(root) => root.clone(),
            _ => PathBuf::from("."),
        }
    } else {
        input_base(&options.input)
    }
}

/// Resolve one image file, refusing paths that escape the granted read root
/// when automation is scoped.
pub(crate) fn permitted_image(base: &Path, src: &str, scope: &ImageScope) -> Option<PathBuf> {
    match scope {
        ImageScope::Trusted => Some(base.join(src)),
        ImageScope::Root(root) => {
            let canonical = std::fs::canonicalize(base.join(src)).ok()?;
            canonical.starts_with(root).then_some(canonical)
        }
        ImageScope::Deny => None,
    }
}

/// Read the intrinsic pixel size of each local image so the layout knows its
/// aspect ratio. DocIR deliberately carries no width, but an image's own size
/// is a fact about the asset, not a style (the same rule the Word importer
/// follows). A missing or unsupported file is left alone: the layout keeps its
/// aspect fallback.
pub(crate) fn enrich_image_sizes(document: &mut Document, base: &Path, scope: &ImageScope) {
    enrich_blocks(&mut document.blocks, base, scope);
    for footnote in &mut document.footnotes {
        enrich_blocks(&mut footnote.blocks, base, scope);
    }
    if let Some(cover) = document.meta.cover.as_mut() {
        if let Some(logo) = cover.logo.as_mut() {
            enrich_image(logo, base, scope);
        }
    }
}

pub(crate) fn enrich_blocks(blocks: &mut [soma_doc::Block], base: &Path, scope: &ImageScope) {
    for block in blocks {
        match block {
            soma_doc::Block::Figure(node) => enrich_image(&mut node.image.source, base, scope),
            soma_doc::Block::Paragraph(node) => enrich_inlines(&mut node.inlines, base, scope),
            soma_doc::Block::Heading(node) => enrich_inlines(&mut node.inlines, base, scope),
            soma_doc::Block::Table(node) => {
                enrich_inlines(&mut node.caption, base, scope);
                for row in &mut node.rows {
                    for cell in &mut row.cells {
                        enrich_blocks(&mut cell.blocks, base, scope);
                    }
                }
            }
            soma_doc::Block::List(node) => {
                for item in &mut node.items {
                    enrich_blocks(&mut item.blocks, base, scope);
                }
            }
            soma_doc::Block::BlockQuote(node) => enrich_blocks(&mut node.blocks, base, scope),
            soma_doc::Block::Generated(node) => enrich_blocks(&mut node.blocks, base, scope),
            _ => {}
        }
    }
}

pub(crate) fn enrich_inlines(inlines: &mut [soma_doc::Inline], base: &Path, scope: &ImageScope) {
    for inline in inlines {
        match inline {
            soma_doc::Inline::Image(node) => enrich_image(&mut node.source, base, scope),
            soma_doc::Inline::Strong(node)
            | soma_doc::Inline::Emphasis(node)
            | soma_doc::Inline::Underline(node)
            | soma_doc::Inline::Strikethrough(node)
            | soma_doc::Inline::SmallCaps(node)
            | soma_doc::Inline::Superscript(node)
            | soma_doc::Inline::Subscript(node) => enrich_inlines(&mut node.children, base, scope),
            soma_doc::Inline::Link(node) => enrich_inlines(&mut node.children, base, scope),
            _ => {}
        }
    }
}

fn enrich_image(image: &mut soma_doc::ImageRef, base: &Path, scope: &ImageScope) {
    if image.intrinsic.is_some() || image.src.contains("://") || image.src.starts_with("data:") {
        return;
    }
    let Some(path) = permitted_image(base, &image.src, scope) else {
        return;
    };
    let Ok(bytes) = std::fs::read(path) else {
        return;
    };
    if let Some((width_px, height_px)) = image_size(&bytes) {
        image.intrinsic = Some(soma_doc::ImageIntrinsic {
            width_px,
            height_px,
        });
    }
}

/// PNG IHDR or a JPEG start-of-frame, in pixels.
fn image_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") && bytes.len() >= 24 {
        let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
        return (width > 0 && height > 0).then_some((width, height));
    }
    if !bytes.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut at = 2usize;
    while at + 9 <= bytes.len() {
        if bytes[at] != 0xFF {
            at += 1;
            continue;
        }
        let marker = bytes[at + 1];
        // Standalone markers carry no length.
        if (0xD0..=0xD9).contains(&marker) || marker == 0x01 || marker == 0xFF {
            at += 2;
            continue;
        }
        let length = u16::from_be_bytes([bytes[at + 2], bytes[at + 3]]) as usize;
        if length < 2 {
            return None;
        }
        let frame = matches!(
            marker,
            0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF
        );
        if frame && at + 9 <= bytes.len() {
            let height = u16::from_be_bytes([bytes[at + 5], bytes[at + 6]]) as u32;
            let width = u16::from_be_bytes([bytes[at + 7], bytes[at + 8]]) as u32;
            return (width > 0 && height > 0).then_some((width, height));
        }
        at += 2 + length;
    }
    None
}

pub(crate) fn load_metrics(options: &Options) -> Result<MetricsTable, String> {
    match options.metrics.as_deref() {
        None => Ok(MetricsTable::embedded()),
        Some(path) => {
            let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
            MetricsTable::parse(&bytes).map_err(|error| format!("{path}: {error}"))
        }
    }
}

/// Resolve `--hyphenation`. `auto` (and the default) uses the bundled en-us
/// set for long lowercase Latin words; `off` disables it; a path reads a TeX
/// pattern set. `en-us` names the bundled set explicitly.
pub(crate) fn hyphenation_patterns(
    options: &Options,
) -> Result<Option<soma_hyphen::Patterns>, String> {
    match options.hyphenation.as_deref() {
        Some("off") | Some("none") => Ok(None),
        Some("en") | Some("en-us") | Some("en_us") | Some("auto") | None => Ok(Some(
            soma_hyphen::Patterns::parse(soma_hyphen::ENGLISH_PATTERNS),
        )),
        Some(path) => Ok(Some(soma_hyphen::Patterns::parse(
            &std::fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?,
        ))),
    }
}

pub(crate) fn layout(
    document: &Document,
    styled: &StyledDoc,
    engine: &BreakConfig,
    vertical: VerticalParams,
    table: &MetricsTable,
    options: &Options,
) -> Result<soma_layout::PagedLayout, String> {
    let metrics = StyledMetrics::new(table, styled);
    let patterns = hyphenation_patterns(options)?;
    soma_layout::layout_with_hyphenation(
        document,
        styled,
        &metrics,
        engine,
        PaginationStrategy::VerticalKp,
        vertical,
        patterns.as_ref(),
    )
    .map_err(|error| error.to_string())
}

/// Load the fonts requested by `--format pdf`.
/// The four faces a PDF can embed: body, bold, math and a rescue face.
struct PdfFaceSet {
    regular: PdfFont,
    bold: Option<PdfFont>,
    sans: Option<PdfFont>,
    sans_bold: Option<PdfFont>,
    mono: Option<PdfFont>,
    mono_bold: Option<PdfFont>,
    math: Option<PdfFont>,
    fallback: Option<PdfFont>,
    /// How the math face was chosen, for `--stats` and the warning.
    math_source: MathSource,
}

enum MathSource {
    /// `--font-math` was given; trusted as-is.
    Explicit,
    /// Probed, and its advances agree with the metrics table.
    Auto(&'static str),
    /// No math face: formula symbols are drawn with the body face.
    None,
}

/// The embedded metrics table was measured from New Computer Modern Math,
/// the face Typst 0.13 uses for formulas. Bundling the same face makes the
/// default machine-independent (ADR-0079).
const EMBEDDED_MATH_FACE: &[u8] = include_bytes!("../assets/NewCMMath-Regular.otf");

/// Installed math faces to try when `--font-math` is omitted, in preference
/// order. A candidate is used only when its advances agree with the metrics
/// table: a different math face resolves the same ordinals but draws variants
/// at other sizes and places limits from other ink (ADR-0077).
const MATH_FACE_CANDIDATES: &[&str] = &[
    "/usr/share/texmf-dist/fonts/opentype/public/newcomputermodern/NewCMMath-Regular.otf",
    "/usr/share/texmf/fonts/opentype/public/newcomputermodern/NewCMMath-Regular.otf",
    "/usr/share/texlive/texmf-dist/fonts/opentype/public/newcomputermodern/NewCMMath-Regular.otf",
    "/usr/share/fonts/OTF/NewCMMath-Regular.otf",
    "/usr/share/fonts/newcomputermodern/NewCMMath-Regular.otf",
    "/usr/share/texmf-dist/fonts/opentype/public/lm-math/latinmodern-math.otf",
    "/usr/share/texmf/fonts/opentype/public/lm-math/latinmodern-math.otf",
    "/usr/share/texlive/texmf-dist/fonts/opentype/public/lm-math/latinmodern-math.otf",
    "/usr/share/fonts/OTF/latinmodern-math.otf",
    "/usr/share/fonts/lm-math/latinmodern-math.otf",
    "/usr/share/fonts/noto/NotoSansMath-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansMath-Regular.ttf",
    "/usr/share/fonts/opentype/noto/NotoSansMath-Regular.ttf",
    "/usr/share/fonts/google-noto/NotoSansMath-Regular.ttf",
    "/usr/local/share/fonts/NotoSansMath-Regular.ttf",
    "/usr/share/fonts/TTF/DejaVuMathTeXGyre.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuMathTeXGyre.ttf",
    "/usr/share/fonts/dejavu/DejaVuMathTeXGyre.ttf",
    "/usr/share/fonts/OTF/texgyrepagella-math.otf",
    "/usr/share/fonts/tex-gyre-math/texgyrepagella-math.otf",
    "/usr/share/texmf/fonts/opentype/public/tex-gyre-math/texgyrepagella-math.otf",
    "/usr/share/texlive/texmf-dist/fonts/opentype/public/tex-gyre-math/texgyrepagella-math.otf",
    "/usr/share/fonts/OTF/LibertinusMath-Regular.otf",
    "/usr/share/fonts/libertinus/LibertinusMath-Regular.otf",
    "/System/Library/Fonts/Supplemental/STIXTwoMath.otf",
    "/Library/Fonts/STIXTwoMath.otf",
    "C:\\Windows\\Fonts\\STIXTwoMath.otf",
    "C:\\Windows\\Fonts\\cambria.ttc#1",
];

pub(crate) fn load_pdf_fonts(
    options: &Options,
    table: &MetricsTable,
    needs_math: bool,
) -> Result<PdfFaceSet, String> {
    let regular = options
        .font
        .as_deref()
        .ok_or_else(|| String::from("--format pdf needs --font <path[#index]>"))?;
    let regular = load_pdf_font(regular)?;
    let bold = match options.font_bold.as_deref() {
        Some(spec) => Some(load_pdf_font(spec)?),
        None => None,
    };
    let sans = match options.font_sans.as_deref() {
        Some(spec) => Some(load_pdf_font(spec)?),
        None => None,
    };
    let sans_bold = match options.font_sans_bold.as_deref() {
        Some(spec) => Some(load_pdf_font(spec)?),
        None => None,
    };
    let mono = match options.font_mono.as_deref() {
        Some(spec) => Some(load_pdf_font(spec)?),
        None => None,
    };
    let mono_bold = match options.font_mono_bold.as_deref() {
        Some(spec) => Some(load_pdf_font(spec)?),
        None => None,
    };
    let (math, math_source) = match options.font_math.as_deref() {
        Some(spec) => (Some(load_pdf_font(spec)?), MathSource::Explicit),
        None if needs_math => match installed_math_face(table) {
            Some((font, spec)) => (Some(font), MathSource::Auto(spec)),
            None => (None, MathSource::None),
        },
        None => (None, MathSource::None),
    };
    let fallback = match options.font_fallback.as_deref() {
        Some(spec) => Some(load_pdf_font(spec)?),
        None => None,
    };
    Ok(PdfFaceSet {
        regular,
        bold,
        sans,
        sans_bold,
        mono,
        mono_bold,
        math,
        fallback,
        math_source,
    })
}

/// Whether any block on any page carries a formula. The probe reads font files,
/// so a text-only document never pays for it.
pub(crate) fn pages_have_math(pages: &soma_layout::PagedLayout) -> bool {
    pages
        .pages
        .iter()
        .flat_map(|page| page.blocks.iter())
        .any(|block| {
            block.math.is_some()
                || block
                    .inline_math
                    .iter()
                    .any(|inline| !inline.math.items.is_empty() || !inline.math.rules.is_empty())
        })
}

fn installed_math_face(table: &MetricsTable) -> Option<(PdfFont, &'static str)> {
    if let Some(font) = embedded_math_face(table) {
        return Some((font, "built-in New Computer Modern Math"));
    }
    MATH_FACE_CANDIDATES.iter().find_map(|spec| {
        let (path, index) = split_font_spec(spec).ok()?;
        let bytes = std::fs::read(path).ok()?;
        let font = PdfFont::from_bytes(bytes, index).ok()?;
        math_face_matches(table, &font).then_some((font, *spec))
    })
}

/// The bundled face, accepted only when it is the one the table measured.
fn embedded_math_face(table: &MetricsTable) -> Option<PdfFont> {
    let font = PdfFont::from_bytes(EMBEDDED_MATH_FACE.to_vec(), 0).ok()?;
    math_face_matches(table, &font).then_some(font)
}

/// Whether `font` is the face `table`'s math metrics came from.
///
/// The table carries numbers, not a font name; `Face::math_matches` samples its
/// math glyph advances and compares them in the table's own unit (1/4096 em).
fn math_face_matches(table: &MetricsTable, font: &PdfFont) -> bool {
    table
        .math_face()
        .is_some_and(|face| face.math_matches(|codepoint| font.advance_4096(codepoint)))
}

fn load_pdf_font(spec: &str) -> Result<PdfFont, String> {
    let (path, index) = split_font_spec(spec)?;
    let bytes = std::fs::read(path).map_err(|error| format!("{path}: {error}"))?;
    PdfFont::from_bytes(bytes, index).map_err(|error| format!("{path}: {error}"))
}

fn split_font_spec(spec: &str) -> Result<(&str, u32), String> {
    match spec.rsplit_once('#') {
        Some((path, index)) => Ok((
            path,
            index
                .parse::<u32>()
                .map_err(|_| format!("{spec}: face index must be a number"))?,
        )),
        None => Ok((spec, 0)),
    }
}

/// Image assets that sit next to the input document.
///
/// Only local paths are read: a source string with a scheme (`http:`, `data:`,
/// …) is ignored, so a document can never make the renderer talk to the
/// network. Anything that fails to load leaves the figure as a placeholder
/// rather than failing the run (ADR-0047).
struct FileImages {
    files: std::collections::BTreeMap<String, Vec<u8>>,
}

impl FileImages {
    fn load(options: &Options, pages: &soma_layout::PagedLayout) -> Self {
        let base = image_base(options);
        let mut files = std::collections::BTreeMap::new();
        for page in &pages.pages {
            for block in &page.blocks {
                if block.kind != BoxKind::Figure {
                    continue;
                }
                let Some(src) = pages.text.block_image(block.node) else {
                    continue;
                };
                if files.contains_key(src) || src.contains("://") || src.starts_with("data:") {
                    continue;
                }
                let Some(path) = permitted_image(&base, src, &options.image_scope) else {
                    continue;
                };
                if let Ok(bytes) = std::fs::read(path) {
                    files.insert(String::from(src), bytes);
                }
            }
        }
        Self { files }
    }
}

impl FileImages {
    /// Images that travelled inside the input (a `.docx` archive) are keyed by
    /// the same name the DocIR uses, so the renderers need no special case.
    /// A file next to the input wins: it lets an author override an embedded
    /// asset without editing the archive.
    fn with_embedded(mut self, media: &[soma_docx::MediaFile]) -> Self {
        for file in media {
            self.files
                .entry(file.name.clone())
                .or_insert_with(|| file.bytes.clone());
        }
        self
    }
}

impl ImageSource for FileImages {
    fn image(&self, src: &str) -> Option<&[u8]> {
        self.files.get(src).map(|bytes| bytes.as_slice())
    }
}

fn write_bytes(options: &Options, output: &[u8]) -> Result<(), String> {
    match options.out.as_deref() {
        None | Some("-") => {
            use std::io::Write;
            std::io::stdout()
                .write_all(output)
                .map_err(|error| format!("stdout: {error}"))
        }
        Some(path) => std::fs::write(path, output).map_err(|error| format!("{path}: {error}")),
    }
}

fn write_output(options: &Options, output: &str) -> Result<(), String> {
    match options.out.as_deref() {
        None | Some("-") => {
            print!("{output}");
            Ok(())
        }
        Some(path) => std::fs::write(path, output).map_err(|error| format!("{path}: {error}")),
    }
}

// ---------------------------------------------------------------------------
// Automation subcommands: commands, run, batch, serve, mcp
// ---------------------------------------------------------------------------

fn next_value(args: &[String], index: &mut usize, flag: &str) -> Result<String, CliError> {
    *index += 1;
    args.get(*index)
        .cloned()
        .ok_or_else(|| CliError::Usage(format!("{flag} needs a value")))
}

/// `soma commands [--json] [--filter <text>]`
fn commands_command(args: &[String], out: &mut dyn Write) -> Result<(), CliError> {
    let mut json_output = false;
    let mut filter: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => json_output = true,
            "--filter" => filter = Some(next_value(args, &mut index, "--filter")?.to_lowercase()),
            "-h" | "--help" => {
                write!(out, "{USAGE}").map_err(|error| CliError::Failure(error.to_string()))?;
                return Ok(());
            }
            other => {
                return Err(CliError::Usage(format!(
                    "unknown commands argument `{other}`"
                )));
            }
        }
        index += 1;
    }
    let entries: Vec<serde_json::Value> = automation::commands::list_entries(None)
        .into_iter()
        .filter(|entry| {
            filter
                .as_ref()
                .is_none_or(|needle| automation::commands::entry_matches(entry, needle))
        })
        .collect();
    let mut text = String::new();
    if json_output {
        let pretty = serde_json::to_string_pretty(&serde_json::Value::Array(entries))
            .map_err(|error| CliError::Failure(error.to_string()))?;
        text.push_str(&pretty);
        text.push('\n');
    } else {
        for entry in &entries {
            let id = entry["id"].as_str().unwrap_or("");
            let label = entry["label"].as_str().unwrap_or("");
            let params = entry["params"].as_str().unwrap_or("");
            text.push_str(&format!("{id:<16} {label:<26} {params}\n"));
        }
    }
    out.write_all(text.as_bytes())
        .map_err(|error| CliError::Failure(format!("stdout: {error}")))
}

/// `soma run --input <file|-> … --cmd <id> [--params <json>]… [--out <path>]`
fn run_commands(
    args: &[String],
    out: &mut dyn Write,
    _err: &mut dyn Write,
) -> Result<(), CliError> {
    let mut open = automation::params::OpenParams::default();
    let mut input: Option<String> = None;
    let mut steps: Vec<(String, serde_json::Value)> = Vec::new();
    let mut out_path: Option<String> = None;
    let mut format: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        let flag = args[index].as_str();
        match flag {
            "--input" | "-i" => input = Some(next_value(args, &mut index, flag)?),
            "--from" => open.from = Some(next_value(args, &mut index, flag)?),
            "--template" | "-t" => open.template_path = Some(next_value(args, &mut index, flag)?),
            "--engine" => open.engine_path = Some(next_value(args, &mut index, flag)?),
            "--metrics" => open.metrics = Some(next_value(args, &mut index, flag)?),
            "--hyphenation" => open.hyphenation = Some(next_value(args, &mut index, flag)?),
            "--font" => open.font = Some(next_value(args, &mut index, flag)?),
            "--font-bold" => open.font_bold = Some(next_value(args, &mut index, flag)?),
            "--font-sans" => open.font_sans = Some(next_value(args, &mut index, flag)?),
            "--font-sans-bold" => open.font_sans_bold = Some(next_value(args, &mut index, flag)?),
            "--font-mono" => open.font_mono = Some(next_value(args, &mut index, flag)?),
            "--font-mono-bold" => open.font_mono_bold = Some(next_value(args, &mut index, flag)?),
            "--font-math" => open.font_math = Some(next_value(args, &mut index, flag)?),
            "--font-fallback" => open.font_fallback = Some(next_value(args, &mut index, flag)?),
            "--cmd" => steps.push((next_value(args, &mut index, flag)?, serde_json::json!({}))),
            "--params" => {
                let Some((id, slot)) = steps.last_mut().map(|(id, slot)| (id.clone(), slot)) else {
                    return Err(CliError::Usage(String::from(
                        "--params must follow a --cmd",
                    )));
                };
                let raw = next_value(args, &mut index, flag)?;
                *slot = serde_json::from_str(&raw).map_err(|error| {
                    CliError::Usage(format!("bad --params JSON for `{id}`: {error}"))
                })?;
            }
            "--out" => out_path = Some(next_value(args, &mut index, flag)?),
            "--format" | "-f" => format = Some(next_value(args, &mut index, flag)?),
            "-h" | "--help" => {
                write!(out, "{USAGE}").map_err(|error| CliError::Failure(error.to_string()))?;
                return Ok(());
            }
            other => {
                return Err(CliError::Usage(format!("unknown run argument `{other}`")));
            }
        }
        index += 1;
    }
    let input = input.ok_or_else(|| CliError::Usage(String::from("run needs --input <file|->")))?;
    if input == "-" {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|error| CliError::Failure(format!("stdin: {error}")))?;
        open.source = Some(text);
        if open.from.is_none() {
            return Err(CliError::Usage(String::from(
                "--input - needs --from md|html|tex|pandoc-json",
            )));
        }
    } else {
        open.path = Some(input);
    }
    if steps.is_empty() && out_path.is_none() {
        return Err(CliError::Usage(String::from(
            "run needs at least one --cmd (or --out)",
        )));
    }
    if let Some(name) = format.as_deref() {
        if Format::from_name(name).is_none() {
            return Err(CliError::Usage(format!(
                "unknown format `{name}` (expected html, svg, json, or pdf)"
            )));
        }
    }
    let mut headless = automation::Headless::new();
    headless
        .open(open)
        .map_err(|error| CliError::Failure(error.to_string()))?;
    for (id, params) in steps {
        let result = headless
            .command_run(&id, params)
            .map_err(|error| CliError::Failure(format!("`{id}`: {error}")))?;
        let line = serde_json::to_string(&serde_json::json!({"command": id, "result": result}))
            .map_err(|error| CliError::Failure(error.to_string()))?;
        writeln!(out, "{line}").map_err(|error| CliError::Failure(format!("stdout: {error}")))?;
    }
    if let Some(path) = out_path {
        headless
            .save(&path, format.as_deref())
            .map_err(|error| CliError::Failure(error.to_string()))?;
    }
    Ok(())
}

fn same_dir(a: &Path, b: &Path) -> bool {
    matches!(
        (std::fs::canonicalize(a), std::fs::canonicalize(b)),
        (Ok(a), Ok(b)) if a == b
    )
}

/// `soma batch --in <dir> --out <dir> [--format …] [style options]`
fn batch_command(
    args: &[String],
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> Result<(), CliError> {
    let mut open = automation::params::OpenParams::default();
    let mut in_dir: Option<String> = None;
    let mut out_dir: Option<String> = None;
    let mut format: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        let flag = args[index].as_str();
        match flag {
            "--in" => in_dir = Some(next_value(args, &mut index, flag)?),
            "--out" => out_dir = Some(next_value(args, &mut index, flag)?),
            "--format" | "-f" => format = Some(next_value(args, &mut index, flag)?),
            "--template" | "-t" => open.template_path = Some(next_value(args, &mut index, flag)?),
            "--engine" => open.engine_path = Some(next_value(args, &mut index, flag)?),
            "--metrics" => open.metrics = Some(next_value(args, &mut index, flag)?),
            "--hyphenation" => open.hyphenation = Some(next_value(args, &mut index, flag)?),
            "--font" => open.font = Some(next_value(args, &mut index, flag)?),
            "--font-bold" => open.font_bold = Some(next_value(args, &mut index, flag)?),
            "--font-sans" => open.font_sans = Some(next_value(args, &mut index, flag)?),
            "--font-sans-bold" => open.font_sans_bold = Some(next_value(args, &mut index, flag)?),
            "--font-mono" => open.font_mono = Some(next_value(args, &mut index, flag)?),
            "--font-mono-bold" => open.font_mono_bold = Some(next_value(args, &mut index, flag)?),
            "--font-math" => open.font_math = Some(next_value(args, &mut index, flag)?),
            "--font-fallback" => open.font_fallback = Some(next_value(args, &mut index, flag)?),
            "-h" | "--help" => {
                write!(out, "{USAGE}").map_err(|error| CliError::Failure(error.to_string()))?;
                return Ok(());
            }
            other => {
                return Err(CliError::Usage(format!("unknown batch argument `{other}`")));
            }
        }
        index += 1;
    }
    let in_dir = in_dir.ok_or_else(|| CliError::Usage(String::from("batch needs --in <dir>")))?;
    let out_dir =
        out_dir.ok_or_else(|| CliError::Usage(String::from("batch needs --out <dir>")))?;
    let in_path = PathBuf::from(&in_dir);
    if !in_path.is_dir() {
        return Err(CliError::Failure(format!(
            "{in_dir}: --in must be a directory"
        )));
    }
    let extension = match format.as_deref() {
        Some(name) => {
            let parsed = Format::from_name(name).ok_or_else(|| {
                CliError::Usage(format!(
                    "unknown format `{name}` (expected html, svg, json, or pdf)"
                ))
            })?;
            parsed.extension()
        }
        None => Format::Html.extension(),
    };
    std::fs::create_dir_all(&out_dir)
        .map_err(|error| CliError::Failure(format!("{out_dir}: {error}")))?;
    if same_dir(&in_path, Path::new(&out_dir)) {
        return Err(CliError::Failure(format!(
            "--out {out_dir} is the --in folder, so the results would replace the originals: choose another --out folder"
        )));
    }
    let out_canonical = std::fs::canonicalize(&out_dir)
        .map_err(|error| CliError::Failure(format!("{out_dir}: {error}")))?;
    let entries = std::fs::read_dir(&in_path)
        .map_err(|error| CliError::Failure(format!("{in_dir}: {error}")))?;
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| CliError::Failure(format!("{in_dir}: {error}")))?;
        let path = entry.path();
        let is_file = entry
            .file_type()
            .map(|file_type| file_type.is_file())
            .unwrap_or(false);
        if is_file && supported_input(&path) {
            files.push(path);
        }
    }
    files.sort();
    if files.is_empty() {
        return Err(CliError::Failure(format!(
            "{in_dir}: no supported files (md, html, tex, docx, json) in the directory"
        )));
    }
    let mut claimed: BTreeSet<PathBuf> = BTreeSet::new();
    let (mut ok, mut failed) = (0usize, 0usize);
    for file in files {
        let stem = file
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("");
        let target = out_canonical.join(format!("{stem}.{extension}"));
        let outcome = (|| -> Result<(), String> {
            if !claimed.insert(target.clone()) {
                return Err(format!(
                    "{}: two input files share this output path",
                    target.display()
                ));
            }
            let mut headless = automation::Headless::new();
            let mut params = open.clone();
            params.path = Some(file.to_string_lossy().into_owned());
            headless.open(params).map_err(|error| error.to_string())?;
            headless
                .save(&target.to_string_lossy(), Some(extension))
                .map_err(|error| error.to_string())?;
            Ok(())
        })();
        match outcome {
            Ok(()) => {
                ok += 1;
                let _ = writeln!(out, "ok    {} -> {}", file.display(), target.display());
            }
            Err(error) => {
                failed += 1;
                let _ = writeln!(err, "FAIL  {}: {error}", file.display());
            }
        }
    }
    let _ = writeln!(out, "{ok} succeeded, {failed} failed");
    if failed > 0 {
        Err(CliError::Failure(format!("{failed} file(s) failed")))
    } else {
        Ok(())
    }
}

/// `soma serve [--port …] [--control-token(-file) …] [--automation-*-root …]`
fn serve_command(args: &[String], err: &mut dyn Write) -> Result<(), CliError> {
    let mut port: Option<String> = None;
    let mut token: Option<String> = None;
    let mut token_file: Option<String> = None;
    let mut read_root: Option<String> = None;
    let mut write_root: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        let flag = args[index].as_str();
        match flag {
            "--port" => port = Some(next_value(args, &mut index, flag)?),
            "--control-token" => token = Some(next_value(args, &mut index, flag)?),
            "--control-token-file" => token_file = Some(next_value(args, &mut index, flag)?),
            "--automation-read-root" => read_root = Some(next_value(args, &mut index, flag)?),
            "--automation-write-root" => write_root = Some(next_value(args, &mut index, flag)?),
            "-h" | "--help" => {
                print!("{USAGE}");
                return Ok(());
            }
            other => {
                return Err(CliError::Usage(format!("unknown serve argument `{other}`")));
            }
        }
        index += 1;
    }
    let workspace = automation::AuthorizedWorkspace::new(
        read_root.as_deref().map(Path::new),
        write_root.as_deref().map(Path::new),
    )
    .map_err(|error| CliError::Failure(error.to_string()))?;
    let headless = std::sync::Arc::new(std::sync::Mutex::new(
        automation::Headless::with_workspace(workspace),
    ));
    match port {
        Some(port) => {
            let port: u16 = port
                .parse()
                .map_err(|_| CliError::Usage(format!("bad --port `{port}`")))?;
            let generated = token.is_none() && token_file.is_none();
            let token = automation::security::server_token(
                token.as_deref(),
                token_file.as_deref().map(Path::new),
            )
            .map_err(|error| CliError::Failure(error.to_string()))?;
            if generated {
                let _ = writeln!(err, "soma serve control token: {token}");
            }
            let addr = format!("127.0.0.1:{port}");
            automation::security::serve_tcp(&addr, headless, token, |local| {
                let _ = writeln!(err, "soma serve listening on {local}");
            })
            .map_err(|error| CliError::Failure(error.to_string()))
        }
        None => {
            let stdin = std::io::stdin();
            automation::rpc::serve_lines(&headless, stdin.lock(), std::io::stdout())
                .map_err(|error| CliError::Failure(format!("serve: {error}")))
        }
    }
}

/// `soma mcp [--automation-read-root <dir>] [--automation-write-root <dir>]`
fn mcp_command(args: &[String]) -> Result<(), CliError> {
    let mut read_root: Option<String> = None;
    let mut write_root: Option<String> = None;
    let mut index = 0usize;
    while index < args.len() {
        let flag = args[index].as_str();
        match flag {
            "--automation-read-root" => read_root = Some(next_value(args, &mut index, flag)?),
            "--automation-write-root" => write_root = Some(next_value(args, &mut index, flag)?),
            "-h" | "--help" => {
                print!("{USAGE}");
                return Ok(());
            }
            other => {
                return Err(CliError::Usage(format!("unknown mcp argument `{other}`")));
            }
        }
        index += 1;
    }
    let workspace = automation::AuthorizedWorkspace::new(
        read_root.as_deref().map(Path::new),
        write_root.as_deref().map(Path::new),
    )
    .map_err(|error| CliError::Failure(error.to_string()))?;
    let server = automation::SomaMcp::headless_with_workspace(workspace);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|error| CliError::Failure(error.to_string()))?;
    runtime
        .block_on(server.serve_stdio())
        .map_err(|error| CliError::Failure(error.to_string()))
}
