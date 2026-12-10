# ADR-0135: Water-fill table columns and keep hanging markers inside the measure

Status: Accepted — 2026-12-10
Related: ADR-0058 (hanging list markers), ADR-0090 (table rules), ADR-0128 (Plex vertical rhythm)

## Context

Rendering `docs/capabilities.md` exposed three box-model defects that the
unit fixtures had missed:

1. **A short column was starved by a long prose column.** Natural table sizing
   distributed the measure in proportion to each column's *unwrapped*
   paragraph width. The description column in the capability matrix is dozens
   of times wider than the status column, so the status column fell to its
   floor width and `supported` was hyphenated as `sup-ported`. The table was
   full-width, but its column allocation was unusable.
2. **A one-line table row had no vertical breathing room.** Cell blocks were
   stacked without their `space-before`/`space-after`; the template's cell
   padding never reached the row height, so adjacent rows touched. Changing
   the cell padding in a template had no visible effect.
3. **The first line of a list ended past the right measure.** A hanging marker
   is the first atom of the paragraph. The breaker spent the marker's left
   bearing as an `edge_trim` budget, then `pin_marker_gap` undid the trim on
   the marker after breaking and shifted the text to its column. The line had
   been admitted with width that the pin then spent, so the last box could sit
   1–3 pt outside the measure. The effect is invisible in the box numbers and
   obvious in the PDF.

The Studio's "fit width" also did not depend on the splitter signal, so
dragging the source/proof divider left the proof page at its old scale.

## Decision

- **Water-fill natural columns without share hints.** Start every column at
  its floor, then give columns their measured width from narrowest to widest;
  once the remaining columns are all wider than the common cap, split the rest
  evenly. Short columns keep their content width, long prose shares the
  remainder, and the widths still sum to the measure exactly. Markdown dash
  counts, `<colgroup>` and Word grid hints keep the existing share algorithm.
- **Count cell block margins in the row height.** A table cell applies its
  items' `before`/`after` glue around the placed blocks, exactly as page flow
  does for ordinary blocks.
- **Give table cells 0.15 em top and bottom padding in the Plex template.**
  Two adjacent rows then meet at 0.3 em, about three points at 10 pt. Larger
  values (0.2 em) force the capability matrix onto a third page; 0.15 em is
  the largest value that stays at two pages.
- **Skip left edge trim on a hanging first line.** The marker lives in the
  margin; its bearing is not a text-column trim. The marker pin still puts the
  marker and the first text glyph on their measured columns, but the line may
  no longer spend the same width twice. `pin_marker_gap` keeps its undo path
  for a trim that does exist (for example a first atom after an absorbed
  separator).
- **Recompute proof fit when the split or pane visibility changes.** The fit
  effect reads the split ratio and the source/proof visibility signals, so a
  splitter drag re-runs the zoom calculation in the same frame as the pane
  resize.

## Consequences

- The capability matrix fits in two pages, `supported` is not hyphenated, and
  `unterminated_code_span` fits its column without wrapping.
- Table rows have a visible gap; the value is a template decision, not a
  hard-coded pixel. A future `table.row-gap` property can expose it without
  changing this algorithm.
- List first lines end on the measure with hanging punctuation; wrapped lines
  still align to the text column. The existing list-marker test now asserts
  `trim_left == 0` instead of exercising the removed double-spend.
- The Studio splitter now changes the proof zoom; S3 checks that the page slot
  actually narrows after a drag and returns after a double-click reset.
- No DocIR, canonical JSON, or PDF schema changes. Templates that set no cell
  spacing keep their old compact rows; templates that set it now get it.
