# ADR-0156: Table cells centre their leading and sit on booktabs' rhythm

Status: Accepted — 2026-12-12
Related: ADR-0084 (table rule air), ADR-0087 (natural tables), ADR-0135
(table box model), ADR-0137 (cell alignment), ADR-0155 (short delimiters)

## Context

A three-line table in the Plex reference left the text high in each row and
put the midrule far below the header. Measured on the `V0–V5` sample:

- top rule → header ink: 4.1 pt; header ink → midrule: **8.5 pt**;
- body row pitch: **17.5 pt**, while the text line is 14.5 pt;
- bottom rule gap: 8.5 pt.

Two choices caused it:

1. A cell paragraph carried `space-before: 0.15em` and
   `space-after: 0.15em` (ADR-0135), so every pair of body rows gained 0.3 em.
2. The table placed each cell as a line box with its 1.45 line height, and the
   extra leading of a line box sits **below** the baseline (that is what makes
   body paragraphs meet the page grid). In a one-line cell there is no next
   line to meet, so the leading became a hole under the glyphs.

The reference pandoc template uses booktabs. Measuring a XeLaTeX table at
10 pt with `\linespread{1.2}` gives: rule-to-ink gaps 4.7/5.3 pt around the
midrule, 4.7 pt under the top rule, 5.3 pt above the bottom rule, and a body
row pitch of 14.35 pt. The rule thicknesses are 0.08 em (heavy) and 0.05 em
(light), i.e. 0.8 pt and 0.5 pt.

## Decision

- When a cell block is placed, each of its lines shifts down by half of its
  line-box leading: `(height − ascent − descent) / 2`. The glyph box then
  centres in the line box. Body text keeps its leading below the baseline for
  the baseline grid; the shift is local to table cells.
- The Plex reference drops the cell paragraph's `space-before`/`space-after`.
  Body rows meet at the cell line height; the only vertical air around a rule
  is the existing `1/4 em` rule separation (ADR-0084).
- Plex's header rule is 0.5 pt (booktabs' `\lightrulewidth` at 10 pt); the
  outer rule stays 0.8 pt (`\heavyrulewidth`). The cell line height stays
  1.45, close to the reference's 14.35 pt at 10 pt.
- No IR or schema change. The Plex template's canonical hash and length move;
  the new values are pinned in `a2_reference_hashes.rs`.

## Consequences

Measured on the same sample after the change:

| gap | before | after | booktabs |
|---|---:|---:|---:|
| top rule → header ink | 4.1 pt | 4.8 pt | 4.7 pt |
| header ink → midrule | 8.5 pt | 4.9 pt | 5.3 pt |
| midrule → body ink | 3.9 pt | 4.7 pt | 4.8 pt |
| body row pitch | 17.5 pt | 14.5 pt | 14.35 pt |
| last ink → bottom rule | 8.5 pt | 4.8 pt | 5.3 pt |

- A table in a Plex document is about 3 pt shorter per body row and its text
  is optically centred between the rules. The `table-page` corpus sample keeps
  two pages and 126 lines; the page-free and ratio metrics are unchanged.
- A template that wants airier cells can still set `space-before` /
  `space-after` under `within: cell`; the line-leading shift applies to every
  table cell, so the glyphs stay centred regardless of that padding.
- Existing Plex documents with tables shift vertically; this is a design
  correction, not a regression, and the template hash says so.

## Alternatives

- **Only remove the 0.15 em padding.** Rejected: the row pitch becomes 14.5 pt,
  but the text still sits high and the midrule gap stays ~6.5 pt.
- **Only shift the leading.** Rejected: the 0.3 em row gap remains and the
  table stays 3 pt too loose per row.
- **Use a cell-specific line-height without a shift.** Rejected: the leading
  is still below the baseline; a one-line cell cannot see it as air on both
  sides.
- **Scale the rule separation instead of moving the text.** Rejected: the
  asymmetry is inside the line box, not in the rule separation; changing the
  rule gap only trades one hole for another.

## Alignment

- Code: `crates/soma-layout/src/lib.rs` (table cell block placement).
- Template: `examples/templates/plex.yaml` (cell paragraph spacing, header
  rule width).
- Tests: `crates/soma-template/tests/a2_reference_hashes.rs`,
  `crates/soma-template/tests/a2_template.rs`; the layout and corpus suites.
- Docs: `docs/template.md` (cell rhythm), `CHANGELOG.md`.
