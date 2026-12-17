# Command line: `soma`

`soma` is the thin I/O shell over the pipeline. It parses one source file,
resolves one template, lays out, and renders. It never re-implements
typesetting: the output is the same canonical result the gates hash.

Design record: ADR-0029 (the CLI) and ADR-0158 (automation).

## Commands

```sh
soma render --input <file|-> [--from md|html|tex|docx|pandoc-json] [--template <file>] [--engine <file>] \
            [--format html|svg|json|pdf] [--out <file|dir>] [--metrics <file>] \
            [--font <file[#index]>] [--font-bold <file[#index]>] \
            [--font-sans <file[#index]>] [--font-sans-bold <file[#index]>] \
            [--font-mono <file[#index]>] [--font-mono-bold <file[#index]>] \
            [--font-math <file[#index]>] [--font-fallback <file[#index]>] \
            [--hyphenation <auto|off|en-us|file>] [--stats]
soma check  --input <file> [--template <file>] [--engine <file>]
soma diagram --input <file|-> [--from mermaid|dot|xmind] [--template <file>] \
            [--metrics <file>] [--out <path>]
soma commands [--json] [--filter <text>]
soma run    --input <file|-> [--from ...] [--template <file>] [--engine <file>] \
            [--metrics <file>] [--font* …] [--hyphenation …] \
            --cmd <id> [--params <json>]... [--out <path>] [--format <ext>]
soma batch  --in <dir> --out <dir> [--format html|svg|json|pdf] [style options]
soma serve  [--port <port>] [--control-token <hex> | --control-token-file <path>] \
            [--automation-read-root <dir>] [--automation-write-root <dir>]
soma mcp    [--automation-read-root <dir>] [--automation-write-root <dir>]
soma --help
soma --version
```

| Flag | Meaning |
|---|---|
| `--input`, `-i` | Source document. `-` reads stdin (requires `--from`); a directory processes all supported files non-recursively and requires `--out <dir>`. Extension picks the frontend: `.md`, `.html`, `.tex`, `.docx`, or `.json` (Pandoc AST). |
| `--from` | Input format override for stdin or when the extension is absent: `md`, `html`, `tex`, `docx`, or `pandoc-json` (`json` is accepted as an alias). |
| `--template`, `-t` | Pure-YAML template. Omitted: the built-in Plex reference — A4, 25.4 mm margins, IBM Plex Sans SC 10 pt on a 15 pt baseline, no paragraph indent, a 14 pt paragraph skip, natural-width three-rule tables, a cover when metadata exists, a TOC when headings exist, and the Rust-book code panel (ADR-0088). The former LaTeX `article` default is archived as `examples/templates/latex-article.yaml`. |
| `--engine` | `soma.engine/1` file. Omitted: `proposal-v2` — the same default as the Studio and automation (`tolerance=1500`, 8em short-tail window, balanced tail charge; ADR-0162). `--engine` can still select `latex-v1` for LaTeX article behaviour (`tolerance=1260`, ragged last line; ADR-0069). |
| `--format`, `-f` | `html` (default), `svg`, `json` (canonical page result), or `pdf`. |
| `--font-fallback` | Optional rescue face for glyphs `--font` lacks. Layout must have measured it: add a `fallback:` face to the metrics table (`tools/metrics-gen --face fallback:normal:<file>`). Without it, missing glyphs render as `.notdef`. |
| `--hyphenation` | Liang hyphenation for long lowercase Latin words. Omitted or `auto`: the bundled American English pattern set (`soma-hyphen/data/en-us.pat`, hyph-utf8 licence in its header). `off` disables it. `en-us` names the bundled set, and any other value is a TeX pattern file. URL/path fragments, uppercase acronyms and words shorter than six letters are never broken. |
| `--metrics` | `soma.metrics/7` table; omitted uses the embedded Noto CJK + New Computer Modern Math table. Older versions still load. A version 3+ table carries per-glyph horizontal ink, so layout can land a line end on the ink instead of a class average; version 5 adds the math face's `MATH` constants and per-glyph vertical ink (ADR-0070); version 6 adds the vertical `MathVariants`, so display operators and radicals use the font's design glyphs (ADR-0075); version 7 adds the radical gaps, display fraction gaps and top accent attachments (ADR-0076). |
| `--font` | TrueType font for `--format pdf`; `path#index` selects a TTC face. Required for PDF. |
| `--font-bold`, `--font-math` | Optional bold/math faces. An explicit `--font-math` is trusted as given. Omitted, with a formula in the document, the CLI uses the bundled New Computer Modern Math (the embedded table's face), then probes installed faces; a candidate must match the table's advances (ADR-0077). If none matches, formula symbols use the body face and a warning is printed. |
| `--font-sans`, `--font-sans-bold` | Optional sans family (`font-family: sans` / `hei` / `gothic`). Omitted: fall back to `--font` / `--font-bold`. |
| `--font-mono`, `--font-mono-bold` | Optional monospaced family (`font-family: mono`). Omitted: fall back to the sans face, then the body face (ADR-0089). The metrics table must contain a `mono:` face for layout to use it; `tools/metrics-gen --face mono:normal:<file>` measures one. |
| `--cmd`, `--params` | `run` only: a registry command id and its JSON parameters (repeated; `--params` applies to the preceding `--cmd`). See [`mcp.md`](mcp.md) for the registry. |
| `--in`, `--out` | `batch` only: input directory of supported files and output directory. `--out` equal to `--in` or its alias is refused. |
| `--json`, `--filter` | `commands` only: print the registry as JSON, or filter by id/label/summary. |
| `--port` | `serve` only: listen on `127.0.0.1:<port>` with the auth-first handshake instead of stdio. |
| `--control-token`, `--control-token-file` | `serve --port` token (mutually exclusive). Omitted: a random 64-hex token is printed to stderr. |
| `--automation-read-root`, `--automation-write-root` | Directory authority for `serve`/`mcp` file paths. Omitted authority fails closed. Paths are relative with `/` or absolute beneath the root; traversal is rejected. |
| `--version`, `-V` | Print the package version and exit. |
| `--out`, `-o` | Output path; `-` or omitted writes to stdout. In directory batch mode this must be a directory; each input writes `<stem>.<format-extension>` and collisions are rejected before writing. |
| `--stats` | Print `pages`, `blocks`, `lines`, and the canonical hash to stderr. For PDF, also print the resolved math face: `math: <path> (auto)`, `math: <path> (explicit)`, or `math: none`. |

`tools/metrics-gen` also audits installed fonts (`--audit <dir>`), writes a
fingerprint library (`--fingerprints <csv>`) and recognises an unknown face
against one (`--identify <font> --library <csv>`), checks a face against a
document's character set (`--coverage`) and ranks rescue faces (`--fallback`).
See [`docs/fonts.md`](fonts.md) and [`docs/mixed-font.md`](mixed-font.md).
`scripts/fonts.sh` picks a face and writes the table in one step.

`check` parses and lays out, then prints document facts (`blocks`, `pages`,
`overflow pages`, `non-normal blocks`, `canonical hash`). It writes no output
file.

`diagram` compiles one Mermaid/DOT/XMind source without a document wrapper
and prints TikZ to stdout (or `--out`). `--from` accepts `mermaid`, `mmd`,
`flowchart`, `dot`, `graphviz`, or `xmind`; without it, `.mmd`/`.mermaid`,
`.dot`/`.gv` and `.xmind` pick the dialect. See [`docs/diagrams.md`](diagrams.md).

## Automation

```sh
# The command registry.
soma commands --json --filter doc.

# Open one document, run commands in order, print each JSON result, save HTML.
soma run --input note.md --cmd doc.check --cmd doc.render \
  --params '{"format":"svg"}' --out note.html

# Render every supported file in ./drafts to ./out (never the input folder).
soma batch --in drafts --out out --format pdf --font book.ttf --metrics book.smt

# Keep one session open and answer JSON lines on stdio.
soma serve
# Same, on loopback TCP with an auth-first handshake.
soma serve --port 7090 --automation-read-root drafts --automation-write-root out

# MCP over stdio for an agent client.
soma mcp --automation-read-root drafts --automation-write-root out
```

`run` and `batch` print JSON results (`{"command": id, "result": …}`) and
errors to stderr. `serve` and `mcp` apply the workspace policy: file paths
from requests are confined to `--automation-read-root` and
`--automation-write-root`, and omitting a root removes that authority. The
full protocol, command registry, MCP tools/resources, budgets and auth rules
are in [`mcp.md`](mcp.md).

## Input syntaxes

| Extension | Frontend |
|---|---|
| `.md`, `.markdown` | `soma-md` (documented CommonMark/GFM subset) |
| `.html`, `.htm` | `soma-html` (semantic whitelist) |
| `.tex`, `.latex` | `soma-latex` (documented subset, math source) |
| `.docx` | `soma-docx` (dependency-free zip/OOXML import; no layout fidelity) |
| `.json` | `soma-pandoc` (Pandoc AST from `pandoc -t json`; also accepts Weavon's Pandoc-compatible JSON) |

Anything else is an error: the CLI never guesses.

## Examples

```sh
# Markdown to a self-contained HTML page on stdout.
soma render --input note.md > note.html

# LaTeX article with a book template, SVG output.
soma render --input paper.tex --template book.yaml --format svg --out paper.svg

# PDF with an embedded TrueType subset and bookmarks, measured with the same face.
cargo run --manifest-path tools/metrics-gen/Cargo.toml -- \
  --out misans.smt --face serif:normal:/usr/share/fonts/misan/MiSans-Normal.ttf
soma render --input book.tex --template book.yaml --format pdf \
  --font /usr/share/fonts/misan/MiSans-Normal.ttf --metrics misans.smt --out book.pdf

# Markdown from stdin.
cat note.md | soma render --input - --from md > note.html

# Batch: every supported file in a directory, one output per input.
soma render --input drafts/ --out out/ --format pdf \
  --font book.ttf --metrics book.smt

# Canonical JSON for a diff or a golden test.
soma render --input note.md --format json

# Is the document within budget?
soma check --input book.md --template book.yaml
```

## Studio: `soma-studio`

`soma-studio` is the Axum I/O boundary for the web workbench; the UI itself is
`crates/soma-studio-ui` (Leptos CSR, the whole engine in wasm). See
[`docs/studio.md`](studio.md) for the views, URL parameters, font probe, SSE
reload semantics, security headers and the S1–S11 gates.

```sh
cd crates/soma-studio-ui && trunk build --release && cd ../..
cargo run -p soma-studio -- \
  --input examples/book/full.tex \
  --template examples/templates/plex.yaml \
  --metrics examples/templates/plex.smt \
  --font ~/.fonts/IBMPlexSansSC_Regular.ttf \
  --font-bold ~/.fonts/IBMPlexSansSC_Bold.ttf \
  --font-sans ~/.fonts/IBMPlexSansSC_Regular.ttf \
  --font-sans-bold ~/.fonts/IBMPlexSansSC_Bold.ttf \
  --font-mono /usr/share/fonts/noto/NotoSansMono-Regular.ttf \
  --font-mono-bold /usr/share/fonts/noto/NotoSansMono-Bold.ttf \
  --font-math /usr/share/texmf-dist/fonts/opentype/public/newcomputermodern/NewCMMath-Regular.otf \
  --font-fallback ~/.fonts/IBMPlexSansSC_Regular.ttf \
  --port 7070
```

It accepts the same template, engine, metrics and font flags as `soma`, plus
`--port`, `--dist`, `--open`, `--no-watch`, and `--no-auto-font`. It has no
`--format`: the browser renders the proof from the engine's page fragments, and
PDF export is `POST /api/pdf` (command palette or `⌘K`). The server never
re-breaks the document for the proof.

When font flags are omitted, the server probes fontconfig for Noto Serif/Sans
CJK SC and Noto Sans Mono and accepts a face only if it covers CJK (or `A` for
mono). Auto faces are referenced by family name in the proof and subset into
the PDF, so a missing `--font` does not yield a blank export. `--no-auto-font`
disables this discovery.

## Exit codes

| Code | Meaning |
|---|---|
| `0` | Success |
| `1` | Input, template, engine, layout, render, or write error |
| `2` | Usage error: unknown command or flag, missing value, bad `--params` JSON |

Messages go to stderr and include the path or the failing argument. The CLI
never prints a partial document on error.

## Tests

`crates/soma-cli/tests/cli.rs` runs the real binary: Markdown → HTML, LaTeX math
→ renderer spans, canonical JSON schema, SVG output, a custom template changing
the page width, `--out` file writing, `check`, and the three error paths
(unknown extension, missing input, missing argument).

`crates/soma-cli/tests/automation.rs` covers the automation surface through
the real binary: the registry, exit codes, `run`, `batch`, `serve` over stdio
with scoped roots and traversal refusal, and `mcp` (tool listing, strict
arguments, scoped files, resources, malformed lines). Unit tests in
`src/automation/` cover workspace path rules, parameter validation, budgets,
bounded line reads and the TCP auth handshake.
