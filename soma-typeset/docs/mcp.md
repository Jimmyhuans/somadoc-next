# Automation: MCP, control protocol and the command registry

`soma` exposes the same typesetting pipeline the CLI uses to agents and
scripts through three surfaces:

| Surface | Entry point | Transport |
|---|---|---|
| Command registry | `soma commands [--json] [--filter <text>]` | stdout |
| One-shot runs | `soma run --input <file\|-> --cmd <id> [--params <json>]...` | stdout (JSON lines) |
| MCP server | `soma mcp [--automation-read-root <dir>] [--automation-write-root <dir>]` | stdio (JSON-RPC, official `rmcp`) |
| JSON-lines server | `soma serve [--port <port>] [--control-token(-file)] [--automation-*-root <dir>]` | stdio or 127.0.0.1 TCP |

Design record: ADR-0158.

Everything drives one implementation, `soma_cli`'s `build` / `render_bytes`
pipeline: a document rendered through MCP, `serve`, `run` or `soma render`
has the same pages and the same canonical hash.

## Session model

An automation session holds at most one open document: the source (a file
beneath the read root, or inline text with `from`), the template and engine
(built-in, inline YAML, or files beneath the read root), an optional metrics
table, hyphenation and PDF font paths. Typesetting is a pure function of that
state, so there is no partial edit state: a failing command leaves the
session untouched, and `doc.open` validates the new document before replacing
the old one.

`doc.open` returns the same summary as `doc.inspect`:

```json
{
  "open": true,
  "source": {"kind": "file", "name": "doc.md", "format": "md"},
  "template": "default",
  "engine": "proposal-v2",
  "metrics": null,
  "hyphenation": null,
  "document": {
    "title": "标题", "language": null, "blocks": 2, "pages": 1, "lines": 2,
    "overflow_pages": 0, "non_normal_blocks": 0,
    "canonical_hash": "21552ca96036b092"
  }
}
```

An empty session returns `{"open": false, "document": null}`.

## Command registry

One table in `crates/soma-cli/src/automation/commands.rs` feeds `soma commands`,
`engine.commands`, the MCP `command_list` tool and the `soma://commands`
resource. Every id maps to a real capability.

| Id | Needs document | Parameters |
|---|---|---|
| `doc.check` | yes | none. Returns the layout facts: title, language, blocks, pages, lines, overflow pages, non-normal blocks, canonical hash. |
| `doc.render` | yes | `format?` `html` (default), `svg`, `json`, `pdf`; `out?` write beneath the write root instead of returning content. |
| `doc.pages` | yes | none. The canonical page result (same JSON as `--format json`), parsed. |
| `doc.outline` | yes | none. Headings with `level` and `text` in document order. |
| `text.extract` | yes | none. Plain-text projection of the parsed document. |
| `diagram.tikz` | no | `source` (required); `dialect?` `mermaid` (default), `dot`, `xmind`; `template?` template YAML for diagram metrics. |

Each entry is `{id, label, summary, params, paramSpecs, needsDocument,
readOnly, enabled, disabledReason}`; `enabled` and `disabledReason` reflect the
live session (a document command is disabled until `doc.open`). Registry
parameters are validated strictly: `params` must be a JSON object (or
absent/null), unknown keys are errors naming the key, required keys are
enforced, and choice values are checked before any work starts.

`doc.render` without `out` returns:

- `{format, mime, bytes, pages, canonical_hash, encoding: "utf8", content}`
  for `html`, `svg` and `json`;
- `{format, mime, bytes, pages, canonical_hash, encoding: "base64", content}`
  for `pdf`;
- plus `warnings` when the renderer has one (e.g. no math face matched).

With `out` it writes atomically beneath the write root and returns
`{path, format, mime, bytes, pages, canonical_hash}` without the content.
Inline output is limited to 5 MiB; larger output must use `out`.

## MCP tools and resources

Start a scoped session:

```sh
soma mcp --automation-read-root /work/project --automation-write-root /work/project
```

Paths are relative (forward slashes) to the corresponding root, or absolute
paths beneath it; without a root that filesystem authority is absent (fail
closed). Parent traversal, alternate separators, drive/device prefixes and
empty components are rejected before I/O, and resolved paths must stay beneath
the canonical root (so symlinks cannot escape). Writes are atomic (temporary
file, fsync, rename) and the parent directory must already exist.

Tools:

- `command_list`: discover the registry; accepts `filter` and `enabled_only`.
  Returns a JSON array of the entries above.
- `command_run`: `id`, optional `params`; returns the command's JSON result.
- `command_batch`: ordered `steps` of `{id, params?}`, optional
  `stop_on_error` (default true). Returns `{completed, failed, results:[{ok,
  result|error}]}`; stops at the first error unless false. Not an atomic
  transaction: earlier successful steps stay applied, with no rollback. At
  most 64 steps.
- `doc_open`: `path` or inline `source` + `from`; optional `template` or
  `template_path`, `engine` or `engine_path`, `metrics`, `hyphenation`, and
  `font`, `font_bold`, `font_sans`, `font_sans_bold`, `font_mono`,
  `font_mono_bold`, `font_math`, `font_fallback` (`path[#index]`). Returns the
  session summary.
- `doc_inspect`: source kind/name/format, template and engine selection,
  metrics, hyphenation and the layout summary. Empty session:
  `{open:false, document:null}`.
- `doc_render`: `format?`, `out?`; see above.
- `doc_save`: `path` (required), `format?`. The format defaults to the path
  extension when it is `html`, `svg`, `json` or `pdf`, otherwise `html`.
  Returns `{path, format, mime, bytes, pages, canonical_hash}`.
- `doc_close`: drops the session without writing anything; returns
  `{closed: bool}`.

Resources:

- `soma://document` returns live `doc_inspect` JSON.
- `soma://commands` returns live `command_list` JSON including enabled state.

Resource reads are uncached. Tool/resource catalogs are private and cached for
ten minutes.

Unknown tool arguments return JSON-RPC `-32602`, naming the key, before
execution. Tool execution failures return `isError:true` with the error text.
A malformed JSON line receives `-32700` with `id:null`; the next line is still
processed. Every tool has a title, all four annotation hints and
`additionalProperties:false` in its input schema; `$defs` are inlined so
strict schema validators accept it.

## Control protocol (`soma serve`)

`soma serve` keeps one session and answers JSON lines with the envelope
`{"id","method","params"}` → `{"id","ok":true,"result"}` or
`{"id","ok":false,"error"}`. On stdio it serves until EOF; with `--port` it
serves on `127.0.0.1:<port>`.

Methods (snake_case params):

| Method | Params | Result |
|---|---|---|
| `engine.commands` | `filter?`, `enabled_only?` | registry entries |
| `engine.execute` | `command`, `params?` | command result |
| `doc.open` | the `doc_open` parameters | session summary |
| `doc.inspect` | none | session summary |
| `doc.render` | `format?`, `out?` | render reply |
| `doc.save` | `path`, `format?` | saved reply |
| `doc.close` | none | `{closed}` |
| `session.list` | none | `{open, sessions:[{index, name, format, template, engine}]}` |
| `batch` | `steps` (each `{command, params?}` or `{method, params?}`), `stop_on_error?` | `{completed, failed, results}` |
| `methods` | none | the method list |

Unknown parameters on any method are errors naming the key. A batch step's
envelope is strict too (only `command`, `method`, `params`); nested `batch` is
refused. A panic in a command answers that request with an error and the
server keeps serving.

### TCP authentication

A TCP connection must authenticate first. The first line must be:

```json
{"id":"auth","method":"auth","params":{"token":"<control-token>"}}
```

The reply is `{"id":"auth","ok":true,"result":{"authenticated":true}}`. Any
other method before authentication is answered with `"authentication required"`
and the connection closes; a wrong token is answered with `"invalid token"` and
closes. The token comes from `--control-token`, `--control-token-file`, or is
generated (32 random bytes as 64 hex characters) and printed to stderr at
launch when neither is given. Tokens must be at least 16 characters with no
whitespace; comparison is constant time. An unauthenticated connection has 10
seconds to authenticate. At most 8 connections are served at once, and each
line is limited to 1 MiB (`request exceeds 1048576 bytes`).

After authentication, `auth` repeats are answered `"already authenticated"`.

## Budgets

| Limit | Value |
|---|---|
| Encoded JSON reply (JSON-lines transports) | 8 MiB |
| Render output returned inline | 5 MiB |
| Batch steps | 64 |
| Request line on `serve` | 1 MiB |

Replies are encoded completely before writing; an oversized reply becomes a
single error reply with the original `id` saying the operation may have
completed. Batch results are charged against the reply budget as they
accumulate (escaped for MCP text content).

## Examples

```sh
# Discover commands.
soma commands --filter doc.

# Run two commands and save HTML, printing each result as one JSON line.
soma run --input note.md --cmd doc.check --cmd doc.render \
  --params '{"format":"svg"}' --out note.html

# A JSON-lines session on stdio.
printf '%s\n' '{"id":1,"method":"doc.open","params":{"source":"# 标题\n\n正文。","from":"md"}}' \
  '{"id":2,"method":"engine.execute","params":{"command":"doc.check"}}' | soma serve

# A scoped server with a token on loopback.
soma serve --port 7090 --control-token-file ~/.soma-token \
  --automation-read-root ./docs --automation-write-root ./out
```
