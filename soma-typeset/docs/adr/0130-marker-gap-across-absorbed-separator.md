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
2. **Restore the separator as a structural `Space`.** The boundary after the
   last marker atom (`count - 1`) is set to `BoundaryKind::Space`, so the
   measured space width counts in the line's natural width even when ADR-0126
   absorbed the source space. Its stretch and shrink are zero, so the gap is
   fixed.
3. **Do not trim a hanging marker that sits against an absorbed separator.**
   The glyph-ink pass would trim the marker's leading bearing and shorten the
   line's effective width while the boxes stay put; zero the marker's left cap
   after that pass. The pin then clamps its shift to the line's right edge, so
   the first content box cannot push the last box into the margin.
4. **Pin the content whenever a measured marker exists.** The pin sets the
   content x to `line.indent + marker_width`; the boundary kind no longer
   decides whether the gap is pinned. The normal list path keeps the previous
   trim-undo behaviour.
5. **No engine version change.** Line breaking and the cost model are
   untouched; the horizontal position of existing boxes and the first line's
   measured width change.

## Consequences

- A bullet or number is separated from a quote, bracket or other full-width
  opening mark by the measured marker gap; the text column and the wrapped
  lines agree.
- The first line's width now includes the structural marker space, so a full
  line is justified or broken against the real measure instead of overrunning
  the right edge by the gap and the trim. The break may move by one word
  compared with the overlapping version; that is the correct trade.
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
