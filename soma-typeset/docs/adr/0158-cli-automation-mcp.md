# ADR-0158: Standardized automation surface: CLI library, command registry, MCP and control server

Status: Accepted — 2026-12-15
Related: ADR-0029 (one command CLI), ADR-0006 (determinism and versioning)

## Context

`soma` had three subcommands (`render`, `check`, `diagram`) implemented in a
single binary file with the pipeline and I/O mixed together:

- everything exited 1, including usage errors, and a typo in a flag was not
  consistently reported as a usage error;
- there was no way for an agent or script to discover what could be run,
  keep one session open, or call typesetting over MCP;
- an automation surface would otherwise need to re-implement the pipeline or
  open file paths without any filesystem scope.

The PhotoCraft project standardised its CLI and automation layer: a thin
binary over a reusable library, a strict subcommand flag table (exit 2 for
usage errors), a headless session core, a command registry, a JSON-lines
control server, a workspace capability for untrusted paths, reply budgets,
and an MCP server built on `rmcp` with strict tool schemas. That design has
already been validated for agent use, so this project follows it.

## Decision

- **Library plus thin binary.** `soma-cli` exposes `[lib]` (`soma_cli`) with
  the subcommand table, `run` / `run_os`, and the pipeline entry points
  `build` / `render_bytes` / `diagram_tikz`. `src/main.rs` only forwards
  `std::env::args_os` to `run_os`. Non-Unicode arguments are a usage error,
  never a panic.
- **Exit codes.** `0` success, `1` runtime failure, `2` usage error (unknown
  command or flag, missing value, bad `--params` JSON, unknown format name).
- **Automation modules** in `crates/soma-cli/src/automation/`:
  - `commands.rs`: one registry table (`doc.check`, `doc.render`,
    `doc.pages`, `doc.outline`, `text.extract`, `diagram.tikz`) with
    declared parameters, strict validation (JSON object only, unknown keys
    rejected by name, required and choice checks before any work) and
    enabled state for a session. It feeds `soma commands`, `engine.commands`,
    the MCP `command_list` tool and `soma://commands`.
  - `headless.rs`: one `Headless` session (source, template, engine, metrics,
    hyphenation, font paths) over the pipeline. Open validates the new
    document before replacing the old one; typesetting is pure, so a failing
    command has no state to roll back. `render` returns inline content
    (UTF-8 text, base64 for PDF) up to 5 MiB or writes through the workspace;
    `save` infers the format from the path extension.
  - `workspace.rs`: `AuthorizedWorkspace` with separate read/write roots.
    Request paths are relative with `/` or absolute beneath the canonical
    root; traversal, `\\`, drive/device prefixes, empty components and
    escaping symlinks are rejected. Omitted authority fails closed. Writes
    are atomic (temp file, fsync, rename) and need an existing parent.
    Image reads in the pipeline honour the same scope (`ImageScope`).
  - `rpc.rs`: JSON-lines control server with the envelope
    `{"id","method","params"}` → `{"id","ok","result"|"error"}`, methods
    `engine.commands`, `engine.execute`, `doc.open/inspect/render/save/close`,
    `session.list`, `batch`, `methods`. Batch steps are strict and
    non-transactional; nested batches are refused; panics answer the request
    and the server keeps serving.
  - `security.rs`: bounded line reads (1 MiB), TCP auth-first handshake
    (10 s deadline, constant-time token compare, 8 connections),
    token file/argument/generation.
  - `budgets.rs`: 8 MiB JSON reply, 5 MiB inline render output, 64 batch
    steps, bounded batch accumulation.
  - `server.rs`: MCP server on `rmcp 3.5` with tools `command_list`,
    `command_run`, `command_batch`, `doc_open`, `doc_inspect`, `doc_render`,
    `doc_save`, `doc_close`, resources `soma://document` and
    `soma://commands`, strict schemas (`additionalProperties:false`, `$defs`
    inlined, unknown arguments `-32602`), budgets, malformed JSON lines
    answered `-32700` with `id:null`, and the same bounded-line transport.
- **CLI subcommands.** `commands`, `run`, `batch`, `serve`, `mcp` are added;
  `render`, `check` and `diagram` keep their flags and output. `batch`
  refuses `--out` equal to `--in` (canonical paths) and continues after a
  per-file failure, reporting `ok`/`FAIL` lines and a summary.
- **No new typesetting behaviour.** No schema, template, engine, preset,
  rules version or corpus baseline changes.

## Consequences

- Agents and scripts get one discoverable registry, a session, MCP and a
  plain JSON-lines protocol without a UI; all use the same pipeline bytes as
  `soma render`.
- `soma run` and `soma batch` reject unknown flags instead of ignoring them,
  and usage errors are distinguishable by exit code 2.
- Automation file access is denied unless roots are granted, and confined
  to them when granted; a request cannot read or write outside its root or
  through an escaping symlink.
- The CLI binary now links `rmcp`, `tokio`, `schemars` and `base64` through
  its library. The wasm/Studio build does not depend on `soma-cli`, so the
  browser module is unchanged.
- The existing `soma-cli` integration tests keep passing unchanged; 32 new
  tests cover the registry, exit codes, `run`, `batch`, `serve`, `mcp`,
  workspace rules, budgets and TCP auth.

## Alternatives

- **A separate `soma-automation` crate.** PhotoCraft splits it out because
  its automation layer has a bridge to a running GUI. Here the pipeline lives
  in `soma-cli` and the automation surface is a thin layer over it; a module
  keeps one crate and one dependency edge. It can be split out later without
  changing the protocol.
- **Reusing `soma-studio-core` as the session core.** Rejected: the CLI
  deliberately stays independent of the UI-oriented crate (ADR-0029), and
  the automation surface needs the same file I/O the CLI already owns.
- **`cap-std` directory handles (as PhotoCraft uses).** Rejected for now:
  canonicalise-and-check plus strict component rules cover the same threat
  model (traversal, absolute outsiders, escaping symlinks) without a new
  dependency. If path races become a concern, the workspace module is the
  single place to swap in capabilities.
- **A stateful editing session (undo, partial edits).** Rejected: typesetting
  is a pure function of source and configuration. `doc.open` replaces the
  session atomically, and there is no partial state to roll back.

## Alignment

- Code: `crates/soma-cli/src/lib.rs`, `crates/soma-cli/src/main.rs`,
  `crates/soma-cli/src/automation/{mod,commands,headless,workspace,rpc,security,budgets,server,params}.rs`.
- Tests: `crates/soma-cli/tests/automation.rs`, `crates/soma-cli/tests/cli.rs`,
  unit tests in `src/automation/`.
- Docs: `docs/mcp.md`, `docs/cli.md`, `docs/README.md`, `CHANGELOG.md`.
