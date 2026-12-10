# ADR-0137: Plex default-template design pass and the table/emphasis hooks

Status: Accepted — 2026-12-10
Related: ADR-0127 (no default TOC, centred H1), ADR-0128 (vertical rhythm),
ADR-0135 (table box model), ADR-0136 (H1 and list air)

## Context

The Plex template is the default for proposals, the capability matrix and the
Studio. Its A4 / 10 pt / 14.4 pt / 14 pt skeleton is the LaTeX article
reference and stays; the audit in `docs/proposal-default-template.md` found the
edges ad hoc:

- H1 14.4, H2 12, H3 11, H4 10.5 italic: H3/H4 were too close to body size, and
  Plex Sans SC has no italic face, so H4's slant did nothing.
- H2 `space-before` 10 pt is smaller than the 14 pt paragraph skip, so the
  perceived H2 gap was mostly the preceding paragraph.
- `thematicBreak` was a 7.2 pt filled bar: the layout derives its height from
  `line-height / 2`, and the PDF filled the whole box.
- Nested lists added 3.2 em per level; a third level reached 9.6 em, 21% of the
  measure.
- A CJK quotation was only indented: `slant: italic` is a no-op without an
  italic face.
- The cover put the colophon at 44% of the page and left the lower half empty;
  the template had no way to pin it to the bottom.
- Table header rows were structurally marked but had no style hook; `Column.align`
  was already in DocIR (GFM `:---:`) but layout read only `share`.
- `*emphasis*` on Han characters was invisible for the same missing-italic
  reason.

## Decision

### P0: template-only

- Type scale: H1 16, H2 13, H3 11.5, H4 10.5 **bold**.
- Heading rhythm (total above includes the preceding 14 pt paragraph skip):
  42 / 28 / 22 / 18 above and 28 / 12 / 8 / 6 below. H1 stays 28/28.
- A leading H1 with no cover is marked `role: title` by
  `Document::mark_title_heading`; Plex sets it to 20 pt with 28/24 pt. The 24 pt
  below (not 28) is deliberate: `capabilities.md` has no cover, and 28 pt spills
  it to a third page.
- `thematicBreak`: the new `rule-width` property (0.5 pt in Plex); `color`
  remains `#333333`.
- List items use a 1.5 em item column: a 1 em bullet/`1.` advance plus
  LaTeX's 0.5 em `\labelsep`. The rules layer turns the private `U+E002`
  separator into `BoundaryKind::MarkerSpace` with a fixed 0.5 em glue, so the
  gap is not the face's 2.5 pt space. Nested lists add 1 em instead of 2 em.
- Quotations: 2 em both sides, 9.5 pt / 1.55, `#333333`; italic stays for Latin.
- Inline code: `#555555` (7.5:1 on white) at the unchanged 8.75 pt.
- Cover: `cover.colophon: bottom` pins the colophon block to the content bottom;
  the rule's `space-before` is flow-only (0 mm in Plex).
- Index title: 16 pt, so it is not smaller than a section H1.
- Template `version: 3`; Plex hash/length updated.

### P1: table hooks

- `Row::new` writes `role: "header"` on header rows when no role is present.
  The existing selector language can now style them:
  `element: row, role: header { weight: bold }`.
- Layout consumes `Column.align` from DocIR. A non-`Default` column alignment
  overrides the template's generic cell `align`; `Default` keeps it. This is a
  source-semantic hint, not a template preference.
- Table header bold does not change the cell size; the 0.6 pt header rule still
  separates. Column alignment changes `LayoutResult` coordinates for tables
  authored with `:---`/`:---:`/`---:` but not page counts.

### P2: emphasis, marker gap and code labels

- `Decorations::EMPHASIS_DOT` is set on `Inline::Emphasis` runs. PDF and SVG
  draw a dot under each Han character; HTML uses `text-emphasis: dot`. Latin
  atoms skip the dot, so their italic remains.
- The list-marker separator is a private `U+E002` sentinel. `soma-rules` turns
  it into `BoundaryKind::MarkerSpace` with `LIST_MARKER_GAP` (0.5 em), and the
  breaker/layout read its glue directly instead of `Metrics::space_width`.
  `marker_atoms` still counts only the marker text, so the pin finds the first
  text atom; a two-digit marker widens `extra_left` to the measured column.
- The dots and the marker gap are renderer/boundary decisions, not breaker
  inputs; no line breaks change.
- `codeBlock` has an optional `code-label` boolean. When on, `code_item` adds
  a right-aligned line at the panel top using the generated `codeLabel` style
  (Plex: 7.5 pt, 1.2, 0.08 em tracking, `#666`); `text`/`plain` fences do not
  get a tag. The label is a normal text line in the block's atom table, so all
  three renderers draw it through the existing path.

## Consequences

- `capabilities.md` stays at 2 pages, `welcome.md` at 2, `full.tex` at 9,
  `proposal-effect-max.md` at 10, `proposal-web-kp.md` at 10.
- DocIR canonical bytes change for documents with header rows and for a leading
  H1 without a cover (`role` is part of `NodeMeta`); the affected goldens move.
- Template canonical bytes change for every template with a `cover` section
  (the new `colophon` field); Plex and book hashes/lengths move.
- The thematic rule is now a hairline in PDF/SVG/HTML; the old bar was a box
  fill, not a stroke.
- A table with `---:` now right-aligns its numeric column without a per-column
  template rule.
- CJK emphasis is visible in all three renderers; the PDF glyph is a small
  square dot, the SVG a `<rect data-emphasis="1">`, the HTML a CSS
  `text-emphasis` run.
- `rule-width` and `code-label` are new template properties;
  `docs/template.md` lists them as non-inherited.
- A code block with a language now reserves one 7.5 pt label line plus a 1/4 em
  gap at the top of its panel; `code.pdf` stays at three pages.

## Alternatives considered

- **Strict 4 pt spacing scale.** Rejected: 14 pt paragraph skip, 0.15 em cell
  pad and 0.2 em list item gap are page-count constraints; a 2 pt quantum plus
  role names preserves them.
- **H4 italic.** Rejected: Plex Sans SC has no italic face, and a synthetic
  oblique is not the project's renderer behaviour.
- **Bold emphasis instead of dots.** Rejected: it collapses `emphasis` and
  `strong`; the correct Chinese mark is a dot.
- **A border/background for quotes.** Rejected: the template model has no
  border; a background would turn the quote into a panel.
- **Changing body size or margins.** Rejected: 10.5 pt or 30 mm margins push
  `capabilities.md` to three pages.
- **Role route for headers vs a new `tableHeader` element.** The role route is
  smaller but changes DocIR canonical bytes; the element route would need a
  style lookup for a node that does not exist. This ADR takes the role route.

## Verification

- `cargo test --workspace` passes (Plex and book reference hashes/lengths
  updated; new table-header, column-alignment and emphasis tests).
- `scripts/plex.sh` renders `plex.pdf` (9 pages), `code.pdf` (3 pages) and
  `tikz-sample.pdf` (2 pages). `code.pdf` page 1 shows `RUST`/`C` tags in the
  panel corners; the code lines themselves are unchanged.
- `crates/soma-rules/tests/marker_gap.rs` asserts the private marker separator
  is `BoundaryKind::MarkerSpace` with a fixed 0.5 em glue; the list tests pin
  the 1.5 em text column and the two-digit widening.
- `a6_blocks::a_code_block_language_label_sits_in_the_top_right` pins the code
  label line and its right edge; `cjk_emphasis_carries_the_dot_decoration`
  pins the PDF/SVG/HTML emphasis hook.
- The five page-count fixtures above are unchanged.
- PDF/SVG/HTML previews of `welcome.md` show two emphasis dots under “斜体”;
  `full.tex` page 3 shows a bold table header.
- A 3-column GFM table with `:---` / `:---:` / `---:` puts its body cells at
  the left, centre and right edges of their columns.

## Follow-ups (not in this ADR)

- Noto/Source Han fallback: `scripts/noto.sh` regenerates a matching metrics
  table and renders `welcome.md` with the same `plex.yaml`; no separate YAML is
  forked.
- The optional running header is already expressible with `page.header` and
  `header-text`; it stays off by default.
- A Noto/Source Han font preset: the template is font-agnostic; the CLI needs a
  matching metrics table. Document the command rather than fork the YAML.
- Optional running header: `page.header`/`header-text` already exist; the
  default stays off.
