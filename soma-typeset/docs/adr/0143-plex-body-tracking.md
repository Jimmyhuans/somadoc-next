# ADR-0143: Plex body tracking and the table-cell exception

Status: Accepted — 2026-12-10
Related: ADR-0081 (Plex reference), ADR-0138 (body leading), ADR-0139/0140
(punctuation squeeze), ADR-0142 (quote breathing)

## Context

With punctuation compressed and a 1.5 body leading, the default Plex page
sets more characters per line than before. The lines are justified to the
measure, so after the squeeze they often land exactly on the measure with
little or no inter-character air; the user described the text as "挤在一起
的一块" and asked for wider letter spacing.

The template model already has `letter-spacing`, applied by the breaker as a
fixed extra advance between atoms. The question is whether to add it to the
body and how to keep the table page budget.

## Decision

The Plex document style sets `letter-spacing: 0.03em` (0.3 pt at 10 pt).
Table cells override it to `0`, so the capability matrix keeps its width,
row count and two-page budget. Headings inherit the tracking, which suits
their larger sizes.

No engine version changes: this is a template declaration, not a new break
rule. The reference template hash and canonical length move with it.

## Consequences

- Body text gains a visible but restrained breath between characters; the
  punctuation targets keep their directional gaps on top of the tracking.
- `full.tex` stays 9 pages, `capabilities.md` 2, `welcome` 2, the proposals
  10/10, `code.pdf` 3 and `book.pdf` 11.
- Table rows do not grow, so the table page does not spill to a third page.
- A template that wants solid setting can omit the declaration or use
  `letter-spacing: 0`.

## Alternatives

- **0.02 em.** Too subtle at 10 pt; the sample still read as a solid block.
- **0.05 em.** Visibly loose and likely to cost a page in the longer samples;
  rejected as a default.
- **Tracking in cells too.** Rejected: `capabilities.md` goes to three pages;
  tables are read in columns and do not need the same breath as prose.
- **Increase the font size instead.** Rejected: it changes the page grid and
  the LaTeX-derived type scale, not just the tracking.

## Alignment

- Code: `examples/templates/plex.yaml` (`document` and `paragraph within cell`
  declarations).
- Tests: `crates/soma-template/tests/a2_reference_hashes.rs` (hash
  `2_536_285_098_512_822_685`, 17,817 bytes).
- Docs: `docs/template.md` §11, `CHANGELOG.md`.
