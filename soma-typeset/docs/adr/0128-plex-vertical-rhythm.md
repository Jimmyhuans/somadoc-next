# ADR-0128: Plex vertical rhythm for headings, lists, quotes and display blocks

- Status: Accepted
- Date: 2026-12-05
- Related: ADR-0088 (Plex default), ADR-0126 (Plex spacing), ADR-0127
  (centred H1, no default TOC)
- Touches: `examples/templates/plex.yaml`, `crates/soma-layout/src/lib.rs`,
  template hashes, `docs/template.md`, `CHANGELOG.md`

## Context

ADR-0126 tightened the Plex rhythm for prose: 14pt between paragraphs, H3 at
11pt and H4 at 10.5pt, and small list margins. The spacing was expressed in
`em` on each element, so the same declaration produced different gaps at
different type sizes (H1 `1em` was 14.4pt, body `1em` was 10pt). Two faults
followed:

1. **The gap below a heading was too small.** A centred H1 sat one line above
   the first paragraph; H2–H4 were tighter still. The heading levels were
   legible by size but not by space, so a page read as one undifferentiated
   block.
2. **Display blocks were glued to the following text.** A list kept 4pt below
   its last item, a quotation kept its final paragraph's 6pt skip, and a table,
   code panel and formula all ended 6–9pt above the next paragraph. Because
   paragraph `space-before` is zero, nothing compensated: only the block's own
   `space-after` exists.

A third, latent fault made quotation spacing untrustworthy: `BlockQuote` was
not a layout block. Its `space-before`/`space-after` declarations were never
read; only the child paragraphs' styles reached the page. The template appeared
to ask for 1em around a quotation while the layout delivered the paragraph
rule (14pt above, 6pt below).

Vertical margins in this engine **add** — they do not collapse. For example, a
paragraph's 14pt `space-after` plus a heading's `space-before` is the real gap.
Any rhythm must therefore be designed in sums, not in per-element values read
in isolation.

## Decision

1. **Express the Plex vertical rhythm in points.** `pt` is independent of the
   element's own font size, so the step between heading levels stays stable and
   a later font-size change cannot silently move the page rhythm.
2. **Set the heading steps to 30/24/20/16pt above and 20/12/8/6pt below**,
   counting the preceding paragraph's 14pt skip:

   | Level | `space-before` | total above | `space-after` |
   | --- | ---: | ---: | ---: |
   | H1 | 16pt | 30pt | 20pt |
   | H2 | 10pt | 24pt | 12pt |
   | H3 | 6pt | 20pt | 8pt |
   | H4 | 2pt | 16pt | 6pt |
   | H5/H6 (generic) | 12pt | 26pt | 6pt |

   The level sizes stay as in ADR-0126 (14.4/12/11/10.5pt); H1 stays centred
   (ADR-0127). **Superseded in part:** ADR-0136 changed H1 to 28/28, and
   ADR-0137 changed the scale to 16/13/11.5/10.5 and the totals to
   42/28/22/18 above and 28/12/8/6 below.
3. **Give every display block a 14pt bottom margin and no top margin of its
   own.** A preceding paragraph already supplies 14pt, so a zero `space-before`
   yields the body rhythm instead of a doubled gap. Lists, quotations, code
   panels, tables, figures, diagrams and display formulas all share this rule.
   Nested lists keep a 6pt bottom margin so the outer item still reads as one
   unit.
4. **Keep the tighter coupling inside composite blocks.** Table and figure
   captions sit 6pt from their object (`tableCaption` before 0/after 6,
   `figureCaption` before 6/after 14); quoted paragraphs keep 6pt between each
   other. The block's own 14pt bottom margin wins over the last child's 6pt
   through the existing `Glue::outer` rule (`max`, not sum).
5. **Make `BlockQuote` a real margin owner.** `soma-layout` now applies the
   quote's `before_glue`/`after_glue` to its first and last flow item with
   `Glue::outer`, exactly as a list does. The template declarations start
   reaching the page; the last quoted paragraph can no longer touch the body
   text.
6. **Add a `thematicBreak` rule** (0pt before, 14pt after) so a horizontal rule
   is not glued to the paragraphs it separates.

No engine model changes: `modelVersion`, `rulesVersion` and the canonical
schema stay put. The template hash moves, and the `LayoutResult` coordinates of
documents with headings, lists or quotations change.

## Consequences

- A centred H1 now has a visible band of air below it; the H1→body gap is the
  largest in the document, followed by H2, H3, H4. The same space hierarchy
  reads on every page.
- The gap between a list/quote/code block/table/formula and the next paragraph
  is the body's 14pt, so those blocks no longer look pasted onto the text.
- Quotations gain their declared outer margins. A quote followed by a paragraph
  shows 14pt instead of 6pt; a multi-paragraph quote keeps 6pt between its own
  paragraphs.
- The template's canonical length grows from 15,294 to 15,929 bytes (new rules
  and `pt` values); `template_hash` becomes
  `15_269_447_154_409_887_406`. Tests that pin the hash and length are updated.
- Page counts can shift where the extra 6–8pt below display blocks crosses a
  page boundary. The full sample still fits in nine pages.
- Templates that declare `blockQuote` margins now see them honoured. This is a
  layout fix, not a new capability: the declaration was already part of the
  template schema.

## Alternatives considered

- **Keep `em` and scale each value per heading size.** Rejected: the resulting
  numbers are not comparable across levels, and a future font-size edit moves
  the rhythm again. `pt` states the design directly.
- **Set a non-zero `space-before` on every display block.** Rejected: it adds to
  the preceding paragraph's 14pt and produces 20–24pt gaps that are larger than
  the heading steps, inverting the hierarchy.
- **Reduce the paragraph skip to 0 and let every block own both margins.**
  Rejected for this change: 14pt is the established body rhythm and is pinned by
  the reference test; changing it would reflow every document for no gain in
  consistency.
- **Give `BlockQuote` its own `FlowItem` wrapper.** Rejected: the quote's
  children are ordinary paragraphs and the page breaker already understands
  them. Applying `outer` margins to the first/last child is the smallest change
  and matches the list implementation.
- **Add a template-level "vertical rhythm" macro.** Rejected: the template
  language deliberately has no variables or arithmetic; explicit `pt` values
  keep the canonical form and the hash reviewable.

## Verification

- `target/spacing.md` covers H1–H4, prose, unordered and ordered lists,
  quotation, code, table and display formula; the rendered
  `target/spacing-after.pdf` was compared page by page with the previous
  `spacing-before.pdf`.
- `examples/book/full.tex` renders to nine pages; the list, quotation, table,
  figure and formula pages were inspected for vertical rhythm.
- `cargo test --workspace` passes after updating the reference template hash
  and length. No SVG/PDF golden changed: the gate fixtures do not use the Plex
  template's affected blocks.
