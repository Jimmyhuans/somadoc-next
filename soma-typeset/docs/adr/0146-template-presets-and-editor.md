# ADR-0146: Template presets and the in-browser template editor

Status: Accepted — 2026-12-11
Related: ADR-0003 (pure YAML template), ADR-0052 (family-aware faces),
ADR-0138 (Plex default), ADR-0144 (code panel)

## Context

The Studio shipped with one built-in page design (`plex.yaml`). A reader who
wanted the long-form Chinese page — serif body, first-line indent, no paragraph
gap — had to edit the YAML in a text editor and reload the page. The template
panel only displayed the file read-only, and the rebuild button gave no way to
try another design without changing the source tree.

Two facts made a picker practical:

- the template hash already pins a design, and a preset is just a named
  `(template, metrics)` pair;
- the browser bundle already fetches fonts on demand for PDF export, so a
  second body face does not have to enter the initial payload.

## Decision

- Add a second built-in preset, `novel.yaml`: A4, 26 mm margins, Source Han
  Serif SC at 10.5 pt on a 1.8 baseline, two-character first-line indent, no
  paragraph gap, centred chapter headings, a centred quotation block, and the
  existing code panel and three-rule table.
- Ship `novel.smt` next to the template. A preset always carries its metrics
  table; `family: serif` must not be measured with Plex's advances.
- The tab bar gets a template picker left of the rebuild button. Built-ins,
  `file` (the project's template, server mode), and user templates stored in
  `localStorage` share one `<select>`. Switching a preset swaps the template,
  the metrics table and the body face, then rebuilds.
- The template panel becomes an editor: a YAML textarea bound to the live
  template, an "apply and rebuild" action, and "save as custom template". Saved
  templates live under `soma.templates` as a JSON name→YAML map and appear in
  the picker immediately. Deleting the selected custom template falls back to
  the Plex preset.
- The browser fetches Source Han Serif only when the active template contains
  `family: serif`. A Plex document does not pay the 4 MB.
- `plex.yaml`, its hash test, and all page-count invariants are unchanged. The
  default remains Plex.

## Consequences

- A user can compare the proposal page and a book page without leaving the
  workbench, and can keep a project-specific YAML beside the built-ins.
- The proof and the PDF use the same source: the selected template and the
  matching metrics table. A custom YAML that asks for a family with no shipped
  face is still measured by the table selected for its body family; a future
  font pack extends `local::metrics_for_template`.
- `localStorage` is the only persistence for custom templates. There is no
  server write path, which keeps the public bundle static.
- The static gate now covers the picker (`S15`), the editor/save/delete path
  (`S16`), and a serif PDF export with a title (`S17`).

## Alternatives

- **Compile every preset into the wasm and switch by index.** Rejected: the
  YAML would no longer be editable or diffable, and custom templates still
  need a storage path.
- **Keep one template and tell users to edit the file.** Rejected: it makes the
  most visible quality choice (serif vs sans page) a rebuild-time decision.
- **Measure every family with one table.** Rejected: Source Han Serif and Plex
  have different advances; the line breaks would drift from the drawn glyphs.
