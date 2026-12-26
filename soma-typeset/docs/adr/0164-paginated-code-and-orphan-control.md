# ADR-0164: Splittable code panels, paragraph orphan/widow control, and safer CJK breaks

Status: Accepted — 2026-12-27
Related: ADR-0013 (widows/orphans), ADR-0144 (centred code panels and
wrapping), ADR-0150 (table continuation and code splitting), ADR-0151
(textbook code listing), ADR-0153 (CJK gap cost)

## Context

A review of a nine-page mixed Chinese/Python/YAML document exposed four
classes of defects that the engine still allowed:

1. **Long code blocks were atomic unless taller than a page.** A listing that
   did not fit the remainder of its page moved whole to the next page, leaving
   a large hole, or split into page-sized chunks that were not aware of
   statement structure. Wrapped continuation lines started at column zero, so
   a broken signature read like a new top-level statement.
2. **Page-edge clauses were only soft.** A paragraph could still be split with
   one line on each page, and a thematic break could be left alone at the foot
   of a page or pushed to the top of the next page right under the running-head
   rule, where it read as a double rule.
3. **Word breaks inside common Chinese terms.** A small bigram table missed
   terms such as `交付物`, `不变量`, and `负向样本`, and the word-break price
   was smaller than the CJK gap cost it competed with.
4. **Low-contrast code furniture.** Plex's comment green, line-number grey and
   language-tag grey were too light in print.

## Decision

### Code panels split at source-line boundaries

- A code panel is now a `FlowItem` whose `parts` are its visual code lines.
  It may break across pages at source-line boundaries whenever the fragment
  fits the page. A panel that fits stays one panel.
- `code_safe_breaks` scans the source with bracket depth, string/char literals,
  triple-quoted strings, multiline backticks, block comments (`/* */`) and
  line comments (`//`, `#`), plus backslash continuations. A line is safe to
  break after only when all these states are closed. Rust lifetimes are not
  mistaken for char literals; Python uses indentation: a break is safe only at
  a top-level boundary (the next code line starts at column 0), so a function
  body stays together.
- If a bracketed/indented block is taller than a page, a fallback pass allows
  breaks at source-line boundaries once a segment exceeds the available page
  height; a single source line taller than a page allows breaks between its
  visual lines. This mirrors longtable: a page break inside an oversized block
  is preferable to overflow.
- Every fragment rebuilds the closed frame: top rule, bottom rule and the
  line-number gutter. The first fragment carries the language label; every
  continuation fragment carries the `（续）` badge. The page DP reserves the
  continuation badge/padding/top rule at the page top (`start_reserve`) and the
  closing padding/bottom rule at the page bottom (`end_reserve`).
- A page break inside a code panel keeps at least two visual lines on each
  side; the end of the listing may end a page normally.
- A wrapped code line keeps its source indentation on continuation lines,
  with a minimum of four spaces and at most half the code measure. The breaker
  gets an inverse `hang` so the first line uses the full code width; the boxes
  are shifted by the measured hang after breaking.

### Paragraph orphan/widow hard constraints and separator binding

- A paragraph's line parts honour the template's `orphan-lines` and
  `widow-lines` (default 2) as breakability constraints: a page may not end
  with fewer than `orphan-lines` lines of a paragraph, nor start with fewer
  than `widow-lines` lines. The greedy fallback still has the final say for a
  pathological page.
- Reference templates set `keep-with-next: true` on `thematicBreak`. A
  keep-with-next rule that would start a page is dropped there (it has nothing
  above it to separate and would double the running-head rule).
- The left-aligned/ragged last line now pays the same `short_last_scale` cost
  as a justified last line, so a long ragged paragraph does not choose a tail
  of only a few characters for free.

### CJK word table and code furniture contrast

- The packed bigram table is regenerated from the jieba dictionary shipped
  with OpenCC with frequency >= 150 (previously >= 500), plus the lexical seeds
  `一句话`, `决定权`, `交付物`, `不变量` and `负向`. The word-break price rises
  from 250 to 600 so it outweighs the CJK gap charge of an ordinary
  justification adjustment while remaining a soft price (a narrow table cell
  can still break).
- Plex darkens syntax comments (`#484848`), strings (`#006400`), line numbers
  (`#6b6b6b`) and the language label (`#555555`); Tufte darkens its line
  numbers; Novel binds thematic breaks with keep-with-next.

### Versions

- `modelVersion` 9 -> 10: paginated code fragments, paragraph orphan/widow
  constraints and ragged last-line pricing change the page DP result.
- `rulesVersion` 10 -> 11: CJK word bigram table and word-break price change
  line-breaking rules.
- Template canonical hashes move with the Plex/Tufte/Novel style changes; the
  reference hash test is updated.

## Consequences

- A code panel that does not fit the rest of its page now starts on that page
  and continues on the next, with a closed frame and `（续）` on every
  continuation fragment. Page density is balanced instead of leaving large
  holes; line numbers remain global to the listing.
- A split never lands inside a bracketed or indented block unless that block
  alone is taller than a page, and never leaves a single code line at a page
  edge.
- Two-line paragraphs move as a unit; longer paragraphs keep at least two
  lines at both edges. A thematic break is never stranded at a page bottom or
  doubled under the running head.
- Common lexical terms (`交付物`, `不变量`, `负向样本`, `期望值`, ...) are no
  longer split when a feasible boundary exists; the table-cell case that had
  no feasible alternative can still split (soft price).
- Existing templates that do not set the new colours or keep-with-next keep
  their canonical bytes.

## Alternatives

- **Only split a code panel at the top level (depth zero) with no fallback.**
  Rejected: a single 200-line function or class would be unbreakable and
  overflow the page.
- **Split code at any source line.** Rejected: a page break between two lines
  of a call expression or inside a Python function body reads as a new
  statement.
- **Keep code panels atomic and shrink the code font.** Rejected: the review
  explicitly asks not to shrink code; pagination is the right tool.
- **Use penalties instead of hard rules for paragraph widows/orphans.**
  Rejected: the template already declared the counts, and a soft price still
  let a page edge keep one line when a badness trade looked good.
- **Forbid CJK word breaks entirely.** Rejected: narrow table cells sometimes
  have no feasible break outside the term; a soft higher price keeps the
  common case intact without causing emergency overflow.
