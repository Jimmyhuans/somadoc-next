# ADR-0161: Plex running head, opening master and page/total folio

Status: Accepted — 2026-12-18
Related: ADR-0088 (Plex default), ADR-0127 (no default TOC, centred H1),
ADR-0137 (Plex v3 design pass), ADR-0156 (table rhythm)

## Context

A third-party review of a two-page Plex technical memo (`soma-studio-35.pdf`)
read as if headings were indistinguishable from body text, paragraphs had no
spacing, and the pages had no header or footer beyond a bare folio. The
rendered PDF already carried a 20 pt centred title, 13 pt bold H2 headings, a
14 pt paragraph skip and 28/12 pt H2 space before/after; those complaints came
from looking at extracted text, not the page. The review did identify one
real template-level gap: on a multi-page memo, continuation pages had no
document title and the footer showed only `1` / `2`, so a printed or forwarded
page lost its context.

The other requested items (section numbering, tables or diagrams for the
three stages, footnotes and references, source Markdown using `###` instead of
bold lead-ins) are document semantics, not default-template decisions.

## Decision

Plex template version 4 adds page furniture without touching the 25.4 mm
content box, type scale or paragraph rhythm:

- `page.header: 8mm`, `header-text: running-title`, a 0.3 pt `#c8c8c8` rule
  under the running head.
- `page.folio: "{page} / {pages}"`, so every page carries its total context.
- Styles `runningHead` (8 pt, 1.2, 0.04 em tracking, `#666666`, left aligned)
  and `folio` (8.5 pt, 1.2, 0.04 em tracking, `#555555`, centred).
- A new `opening` master with `header: 0`, `footer: 8mm` and the same folio,
  selected by `page.start-master: opening`. A page opened by a level-1 heading
  (the title page or a chapter opener) therefore hides the running head so the
  title is not repeated; continuation pages show the system paragraph under
  the 8 mm band.

The cover master keeps `header: 0` / `footer: 0`. Template `version: 4`; the
Plex canonical hash and length move, pinned in `a2_reference_hashes.rs`.

## Consequences

- Multi-page Plex documents gain a quiet title header and `n / N` footer on
  continuation pages, while page 1 of a title-led memo remains uncluttered.
- No body line breaks or page counts change: the header lives inside the top
  margin, and the footer uses the existing 8 mm band. Verified page counts:
  `docs/capabilities.md` 2, `examples/book/welcome.md` 2,
  `examples/book/full.tex` 9.
- Templates that inherit from Plex or set their own masters are unaffected
  unless they opt into `start-master`; book/novel templates keep their own
  headers and folios.
- `docs/template.md` and the template hash test record the new defaults.

## Alternatives considered

- **Put the running head on every page including the opener.** Rejected: a
  small `CAD 解决方案` repeated directly above a 20 pt centred title looks
  redundant; the opening master gives the report-style convention.
- **Keep the bare `{page}` folio.** Rejected: on a printed two-page memo a
  single number does not say whether another page follows.
- **Fix the review's other points in the template.** Rejected: changing H2 to
  14 pt would move page invariants for no real hierarchy gain (13 pt bold is
  already distinct), and auto-numbering would number the title H1 itself;
  tables, diagrams, footnotes and `###` stages belong in the source document.
- **Add a built-in date/version header.** Rejected: the template has no
  document date or version variable, and a literal value would age badly.
