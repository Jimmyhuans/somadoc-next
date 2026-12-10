# ADR-0138: Straight-quote orientation and the Plex body leading

Status: Accepted — 2026-12-10
Related: ADR-0081 (Plex reference template), ADR-0086 (half leading),
ADR-0124 (punctuation classes), ADR-0126 (CJK word prices),
ADR-0135 (table box model), ADR-0137 (Plex design pass)

## Context

A pure-Chinese sample set in the Plex default exposed two defects.

**Straight quotes are unclassified.** Curly quotes `“”‘’` have fixed
`PunctClass::Open` / `Close` values, and the rules layer forbids a break before
a closing mark. Straight ASCII `'` and `"` had `PunctClass::None`, so a closing
quote could begin a line: `…'子建'，千` broke before the second `'`. The same
mark is an apostrophe inside a Latin word (`don't`, `O'Reilly`), so a fixed
class would either break kinsoku for whole-word runs or reject valid words.

**The 14.4 pt baseline reads tight for Chinese.** The Plex template transcribes
pandoc `soma.latex`: 10 pt on `\linespread{1.2}` of a 12 pt article baseline,
i.e. 1.44. Latin prose at that leading is the LaTeX reference; sustained Han
text has no ascender/descender rhythm to borrow from and looks denser. The
constraint is the two-page `docs/capabilities.md` invariant: a bare 1.5 body
pushes it to three pages because the capability matrix is the tallest block.

## Decision

### Straight-quote orientation

`soma-rules` orients a straight quote from its neighbours and from the state of
the current quote run; the glyph is unchanged.

- A quote after whitespace or an opening mark and before a word char is open.
- A quote before whitespace or a closing/middle/dash mark and after a word char
  is close.
- Ambiguous positions alternate from the run state; the state resets at a
  paragraph start and at the structural list-marker sentinel.
- The state carries across inline spans (`Builder::last_char` and the two run
  flags survive `push_text` calls), so `他说'子建'` split by bold or a link
  still closes at the right mark.
- A quote consumed inside a `LatinRun` never reaches the classifier, so
  `don't` and `O'Reilly` stay one atom and take no line-start rule.

Closing straight quotes therefore get `PunctClass::Close` and the existing
break-before-close prohibition applies with no new breaker code. The rules
version moves 5 → 6.

The accepted edge case is the inch/second mark after a number (`6"`): the
neighbours make it close, which is the desired prohibition, but a run of
straight quotes around a measurement is still a heuristic rather than Unicode
`Quotation_Mark` orientation.

### Plex body leading

The default template sets `document { line-height: 1.5 }` (10 pt on 15 pt).
Paragraph `space-after` stays 14 pt; table cells move 1.5 → 1.45 so the
capability matrix still fits two pages. The 1.45 is a page-budget choice, not a
new table style: cells keep their 0.15 em vertical pad and the 1.5 line box is
gone only because body text now supplies the surrounding leading.

## Consequences

- A straight closing quote can no longer start a line; the sample's
  `'子建'，千` now keeps the quote with the preceding Han character.
- The canonical `LayoutResult` gains no field; existing JSON readers are
  unaffected apart from values. `rulesVersion` 6 marks the break-rule change.
- Body lines gain 0.6 pt of leading; `plex.pdf` stays 9 pages, `code.pdf` 3,
  `capabilities.md` 2, `book.pdf` 11. The Plex template hash and length move.
- `a2_template` pins `Rational::new(3, 2)`; `a2_reference_hashes` pins
  `8_736_570_138_570_928_888` / `17_647` bytes.
- The test suite adds orientation, double-quote and apostrophe cases in
  `crates/soma-rules/tests/quotes.rs`.

## Alternatives

- **Treat every straight quote as close.** Rejected: an opening quote would
  then be forbidden at a line head too, and quotes after a space would not
  open.
- **Treat every straight quote as open.** Rejected: closing quotes start lines
  again, the original bug.
- **Rewrite straight quotes to curly in the parser.** Rejected: it changes the
  source text and the copyable output; typography is not transcription.
- **Keep 1.44 and reduce paragraph spacing instead.** Rejected: the user's
  complaint is line density within a paragraph; trimming block skips would
  weaken the LaTeX rhythm the template is named after.
- **Set body 1.5 and leave cells 1.5.** Rejected: `capabilities.md` becomes
  three pages, breaking the published page invariant.

## Alignment

- Code: `crates/soma-rules/src/lib.rs` (`quote_class`, `Builder::class_of`,
  `last_char`), `crates/soma-core/src/params.rs` (`rules_version` 6),
  `examples/templates/plex.yaml`.
- Tests: `crates/soma-rules/tests/quotes.rs`,
  `crates/soma-template/tests/a2_template.rs`,
  `crates/soma-template/tests/a2_reference_hashes.rs`.
- Docs: `docs/template.md` §11, `README.md`, `docs/cli.md`, `CHANGELOG.md`.
