# ADR-0154: Only a continued table may end a page without badness

Status: Accepted — 2026-12-12
Related: ADR-0150 (table continuation), ADR-0013 (vertical K-P), ADR-0106
(book layout pass)

## Context

ADR-0150 exempted a page that ends a table from page badness: the leftover was
read as the table's own ragged end, not a hole to balance. That kept a long
table from splitting evenly into two half-full pages, but it applied to every
page ending at a table's last row, including a short table that leaves most of
the page empty.

A seven-row table in a long strategy draft exposed the cost: the table ended
page 2 at 136,055 of roughly 285,000 units (48% of the page). The paragraph
after it would have fitted easily, yet the DP ended the page because the
exemption made that break free. The following pages then filled to ~281,000
each and the last page absorbed the displaced content (183,769 units). The
document kept six pages, but page 2 carried a ~150,000-unit hole while page 6
carried the content that should have filled it.

The exemption is only correct when a table was cut by an earlier page: the
row band ends because the page ran out, not because the table ended.

## Decision

- The end-of-table badness exemption applies only when the table **continues
  from an earlier page**. The check is the row index of the first band of that
  table on the page: `first.row > 0`. A table that starts at row 0 on this
  page and ends here pays ordinary `page_badness`.
- The club penalty for a table's last page with fewer than two body rows still
  applies, but only in the continued case; a short table that stays whole is
  not a widow.
- `score_pages` mirrors the rule, so the reported pagination cost and the DP
  agree.
- No new parameter, schema, template or hash. `soma.pages/11`,
  `verticalHash` and `engineHash` are unchanged; this is a correction of the
  ADR-0150 scoring rule, not a new model.

## Consequences

- The strategy draft's page 2 now fills to 268,554 units (94%) with the table
  and the paragraphs that follow it; the heading for the next section opens
  page 3. The document still has six pages, and the last page is 52,426 units
  instead of 183,769.
- A long table behaves as ADR-0150 describes: its continuation pages still
  fill before they break, and its last page (row > 0) may be short without
  badness.
- A table that starts and ends on one page is now treated like any other
  short block: the DP would rather fill the page than break after it.
- The Chinese corpus is unchanged: `ALL,44,599,1141,…`; `e8_table_split` and
  the table-page fixtures stay green.

## Alternatives

- **Exempt only when the next item does not fit.** Rejected: footnotes and
  keep-with-next groups make "fits" a local guess, and the semantic condition
  is whether the table was cut, not what follows it.
- **Remove the exemption entirely.** Rejected: it regresses ADR-0150 — a long
  table's last page would be balanced against earlier table pages and split a
  few rows early again.
- **Exempt only tables longer than one page.** Rejected: length is not the
  property that matters; a long table that fits on one page has the same
  problem as a short one.

## Alignment

- Code: `crates/soma-layout/src/pagination.rs` (`place_segment`,
  `score_pages`).
- Tests: `pagination::tests::a_short_table_does_not_excuse_a_short_page`;
  `crates/soma-layout/tests/e8_table_split.rs`; the corpus report.
- Docs: `CHANGELOG.md`; `docs/adr/0150-…` remains the record of the original
  exemption.
