# ADR-0130: The marker gap survives an absorbed separator

- Status: Accepted
- Date: 2026-12-05
- Related: ADR-0123 (measured marker hang), ADR-0126 (a full-width mark
  absorbs an adjacent space)
- Touches: `crates/soma-layout/src/lib.rs`,
  `crates/soma-layout/tests/a6_blocks.rs`, `CHANGELOG.md`

## Context

A list item whose first content character is a full-width opening mark
(`“浏览器内运行同一内核”…`) drew the marker on top of the text. The marker
prefix is `• `, but ADR-0126 correctly absorbs the source space before a
full-width mark: the boundary between the bullet and the quote is zero-width
`Normal`, not `Space`.

`pin_marker_gap` was only armed when the marker's separator boundary was
`Space`. With the absorbed boundary it never ran, so the quote stayed at the
bullet's advance (0.5em) instead of `indent + marker_width`; the quote's ink
overlapped the bullet. The same code also assumed the content atom was index 1,
which is wrong for `10. `: it compiles to two atoms (`10`, `.`).

## Decision

1. **Locate the content by the marker's atom count, not by a boundary kind.**
   The list branch compiles the marker prefix and passes its atom count to
   `paragraph_item_with_hang`. The first content atom is that count.
2. **Zero the separator boundary by index.** The boundary after the last
   marker atom is `count - 1`, whether it ended up `Space` or the absorbed
   zero-width `Normal`.
3. **Pin the content whenever a measured marker exists.** The pin sets the
   content x to `line.indent + marker_width`; the boundary kind no longer
   decides whether the gap is pinned.
4. **No engine version change.** Line breaking and the cost model are
   untouched; only the horizontal position of an existing box changes.

## Consequences

- A bullet or number is separated from a quote, bracket or other full-width
  opening mark by the measured marker gap; the text column and the wrapped
  lines agree.
- Ordered markers with two or more digits keep their text column, because
  their atom count is now measured rather than assumed.
- The canonical layout hash moves for documents whose list items start with a
  full-width opening mark. No golden fixture changed; the regression is pinned
  by `a_list_item_starting_with_an_opening_quote_keeps_the_marker_gap` and the
  existing `a_two_digit_ordered_marker_keeps_the_text_column`.

## Alternatives considered

- **Keep the marker's space instead of absorbing it.** Rejected: ADR-0126
  removed the visible double gap after full-width marks; the marker separator
  is the same case.
- **Hard-code content index 1.** Rejected: `10. ` is two atoms, and a future
  marker (Roman numerals, a custom bullet) would break again.
- **Pin only when the marker is a bullet.** Rejected: the defect is the
  absorbed separator, not the marker glyph; ordered markers need the same
  guarantee.
