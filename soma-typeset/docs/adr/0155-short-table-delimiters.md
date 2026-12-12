# ADR-0155: A short dash run is a table delimiter, not a width hint

Status: Accepted — 2026-12-12
Related: ADR-0087 (natural tables and dash shares), ADR-0065 (column shares)

## Context

GFM accepts a delimiter row whose cells contain one or more hyphens; three is
only the conventional spelling. `soma-md` required at least three, so a table
written by an auto-formatter or a model with a short first separator

```markdown
| 阶段 | 研究方向 | 核心交付 |
| -- | ------------------------- | ---------------------- |
```

was not recognized as a table at all: the seven lines became one paragraph.
This is not an edge case for the product — AI-authored Markdown frequently
matches the separator width to the header instead of writing `---`.

The same dash counts also feed the pandoc-style column-share hint from
ADR-0087. If short runs were accepted as hints, this table would ask for a
29‰ first column (about 1.2 em), far too narrow for `阶段`; the natural-width
floor would save the rendering, but the hint would still distort the other
columns.

## Decision

- `table_delimiter` accepts **one or more** hyphens per cell. A cell
  containing only `-`/`--` is a valid delimiter.
- Column shares are derived from dash counts only when **every** cell has at
  least three dashes. If any cell is shorter, all shares are zero: the
  separator was formatted to fit, not written as a proportion request.
- Alignment syntax (`:---`, `---:`, `:---:`) is unchanged, including on short
  runs.
- No IR, template, schema or hash change. `Column.share` already carries zero
  as "size from content".

## Consequences

- The example table renders as a table with content-sized columns; the short
  first separator no longer becomes a ~1 em column.
- `| --- | -------- |` still yields shares 272/728; a table with all-equal
  dashes still yields zero shares.
- A line of only `-` or `--` following a line with a pipe can now start a
  table where it used to be a paragraph. That is the GFM reading, and the
  result is a one-column table; no document in the corpus exercises the old
  behaviour.
- The `soma-md` unit and integration tests cover the two-dash delimiter and
  the no-hint rule.

## Alternatives

- **Keep the three-dash minimum.** Rejected: it rejects valid GFM and makes a
  common AI formatting habit unrenderable.
- **Accept short runs as width hints.** Rejected: a 2-dash cell is usually a
  fitted separator, and proportional widths from it produce a strip too
  narrow for its own header.
- **Normalise short runs to three before deriving shares.** Rejected: it
  still turns an accidental shape into a proportion (2→3 against 25 stays
  ~10‰), and hides the intent instead of ignoring it.

## Alignment

- Code: `crates/soma-md/src/lib.rs` (`table_delimiter`,
  `shares_from_dashes`).
- Tests: `crates/soma-md/src/lib.rs` unit tests;
  `crates/soma-md/tests/a5_md.rs`
  (`a_two_dash_delimiter_is_still_a_table`,
  `a_short_dash_run_is_not_a_width_hint`).
- Docs: `CHANGELOG.md`; ADR-0087 remains the record of the dash-share
  feature.
