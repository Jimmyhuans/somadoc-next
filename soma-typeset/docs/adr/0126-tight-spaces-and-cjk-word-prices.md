# ADR-0126: Tight spaces, CJK word prices, and short parenthetical groups

- Status: Accepted
- Date: 2026-11-28
- Related: ADR-0115 (identifier breaks), ADR-0124 (pair gap), ADR-0125
  (punctuation shrink), ADR-0062 (Markdown subset)
- Touches: `soma-rules` (spaces, boundary penalties, word bigrams),
  `soma-core` (no structural change), `soma-doc` (`display_title`),
  `examples/templates/plex.yaml`, tests, docs

## Context

A reader review of the generated two-page document found three distinct
problems:

1. **A source space next to a full-width mark is not content.** `。 HCIP`,
   `； Action` and `， Agent` rendered a full `space_width` hole because
   `space_boundary` always emitted `BoundaryKind::Space`, and the breaker
   measures every Space with `metrics.space_width`. Chinese punctuation already
   carries its side bearing; the extra half-width space is a source artifact.
2. **CJK has no word-level price.** Every Han character is one atom, and every
   CJK–CJK boundary had `penalty: 0`. The DP could split `最终`, `清晰`, `系统`,
   `检索策略` and `一句话` for free, even when a word boundary was available.
3. **Short parentheticals and acronym terms are broken apart.** Only the
   opening/closing hard rule existed; a short `(Hard Core Isolation Principle,
   HCIP)` could break at its comma, and `AI 系统` could break at the space.

The fourth review point — paragraph spacing and heading size — is a template
choice, not a breaker rule. The PDF outlined in the review already had three
bookmarks; only its `/Title` metadata was empty because the source had no title.

## Decision

1. **A space next to a full-width punctuation atom is zero-width.**
   `space_boundary` returns a `BoundaryKind::Normal` boundary with default glue
   when either side is a full-width punctuation atom. The boundary keeps its
   breakability (including the no-line-start/end rules), so `。 HCIP` can still
   break after the period, but the visible gap is gone. Half-width punctuation
   keeps its space (`a, b`). A space between two CJK/Latin text atoms is
   unchanged.
2. **Common CJK word interiors are priced, not forbidden.**
   `soma-rules` carries a sorted table of packed **word-internal bigrams**
   derived from common 2–4 character words (jieba/OpenCC, frequency >= 500,
   plus `一句话`/`决定权`). When an allowed CJK–CJK boundary's pair is in the
   table, its penalty is raised to `CJK_WORD_BREAK_PENALTY = 250` (25 line
   costs at the default `break_penalty` weight). A narrow measure can still
   break; the DP simply prefers the word boundary.
3. **Short parenthetical groups are priced as a unit.**
   Matching `Open`/`Close` atoms with at most `PAREN_GROUP_MAX_ATOMS = 16`
   atoms set `PAREN_GROUP_BREAK_PENALTY = 200` on their internal boundaries.
   Long groups keep the ordinary rules; a group that cannot fit still breaks.
4. **A short all-caps acronym followed by a CJK term gets a space-boundary
   price.** `AI 系统` and `HTTP 请求` pay `MIXED_TERM_BREAK_PENALTY = 300` at the
   space. Lowercase words (`Agent 工程`) do not, because `Agent` is an ordinary
   word and the space is a normal break.
5. **`Document::display_title` falls back to the first heading.** The PDF
   metadata writer now has a title even when the source has no front-matter
   title. Bookmarks were already emitted; this only fills `/Title`.
6. **The Plex template is a little denser.** Paragraph skip 20pt → 14pt,
   H3 10pt → 11pt, H4 10pt → 10.5pt, list before/after 0.6em → 0.25/0.4em.
   This is a design change, not an engine rule.
7. **Version.** `rules_version` 4 → 5. The model version stays 7: the IR shape,
   DP structure, natural width and box coordinates are unchanged; only rule
   penalties and boundary compilation move. `engineHash` includes the rules
   version.

## Consequences

- `。 HCIP` becomes `。HCIP` with the punctuation's own bearing; the break
  opportunity remains. No source text is lost (whitespace was never an atom).
- Word-internal breaks cost 25 lines, so a line that can end at a word boundary
  will do so. The short last line `句话）。` in the review should disappear or
  become a word-boundary line; the corpus metrics must be checked before the
  price is raised or lowered.
- Parenthetical and acronym prices are soft. A narrow column can still split
  `(Hard Core...)` or `AI 系统`; an overfull line is never forced by a penalty.
- The bigram table is 9,735 `u32` entries (≈39KB). It is a word-likeness
  heuristic, not a semantic segmenter; false positives are possible on common
  cross-word bigrams, which is why the penalty is 250 rather than a hard rule.
- `soma-rules` now depends on a generated data module. `PROVENANCE.md` records
  the OpenCC/jieba source and the fact that only the pair table is shipped.
- PDFs from a title-less source get the first heading as `/Title`; no bookmark
  shape changes.
- The Plex page count may move by a line or a page after the spacing change;
  the template is re-rendered and checked.

## Alternatives considered

- **Drop every source space.** Rejected: `word, next` and `Agent 工程` need the
  space; only a full-width mark's own bearing makes the space redundant.
- **Forbid word-internal breaks.** Rejected: a narrow column or a long compound
  would become overfull. Penalty keeps the fallback.
- **Ship the full jieba dictionary.** Rejected: 4.9MB, 350k entries, and a
  dependency on a word list much larger than the engine's wasm budget. The
  bigram table is the compact signal that catches the reported cases.
- **Use a semantic segmenter.** Deferred: it needs a model and a much larger
  runtime; a bigram price is deterministic, cheap, and enough for the first
  pass.
- **Make all parentheticals unbreakable.** Rejected: long English notes and
  formulas must be able to wrap.
- **Use the first heading for `/Title` in the engine canonical result.**
  Rejected: `display_title` is an output concern; the DocIR title remains
  explicit and unchanged.
