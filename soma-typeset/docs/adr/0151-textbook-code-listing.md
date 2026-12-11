# ADR-0151: Textbook code listings — gutter line numbers, no panel fill

Status: Accepted — 2026-12-12
Related: ADR-0090 (code panel box model), ADR-0137 (Plex design), ADR-0144
(code wrapping), ADR-0150 (split code panels)

## Context

The Plex reference template copied the Rust book's code panel: a `#f6f7f6`
fill, symmetric 2 em insets, 0.5 em / 0.8 em padding, and a language tag in
the top-right corner. That reads as a web/editor panel, not as a book listing.

The requested reference is a textbook listing: restrained, no fill, line
numbers in a left gutter, and the code close to the body's left edge. The
template model could already describe a background and padding, but it had no
way to draw line numbers, and the line number must not change the code's
wrapping or disappear when a tall panel is split across pages.

## Decision

- `codeBlock` gains `line-numbers: true|false` (default `false`). It is a
  template declaration, not an engine parameter; `rulesVersion` does not change.
- `codeBlock` also gains `code-rules: true|false` (default `false`). When on,
  layout draws a hairline top rule, a bottom rule, and (with line numbers) a
  vertical rule after the number gutter. Thickness and colour come from the
  generated `element: codeRule` style (`rule-width`, `color`; default 0.5 pt,
  `#a6a6a6`). The rules are ordinary placed blocks, so a page fragment gets its
  own complete frame.
- When numbering is on, layout reserves a left gutter inside the panel. Its
  width is the measured width of the widest line number (the last source line)
  in the `codeLineNumber` style plus three quarters of the code font size.
  Numbers are right-aligned in that area; code starts after the gutter.
- Only the first visual line of each source line carries a number. A wrapped
  continuation line leaves the gutter empty; code wrapping uses
  `inner_width - gutter`.
- A line number is a normal atom of the panel. Its box is prepended to the code
  line's boxes, so it shares the code baseline and travels with the line when a
  tall panel is split. Continuation pages therefore keep their numbers, and the
  existing `（续）` badge still marks the fragment.
- The number atoms are appended after the code atoms, so the source text's atom
  indices stay stable for diagnostics and tests.
- New generated style `element: codeLineNumber`, inheriting `codeLabel`. Plex
  declares mono 7.5 pt, `#8a8a8a`, zero tracking.
- The generated furniture names `codeLineNumber`, `codeContinuation` and
  `tableContinuation` join the template's `ELEMENTS` list. The last two were
  documented as overridable but rejected by the selector parser; this ADR fixes
  that.
- The Plex template's `codeBlock` becomes: a centred box (2 em insets on both
  sides), 0.6 em horizontal / 0.4 em vertical padding, no background,
  `line-numbers: true`, `code-rules: true`, `code-label: true`, 8 pt before,
  14 pt after. The code stays left-aligned inside the frame.

## Consequences

- The default listing is a centred hairline box with a line-number gutter and
  a rule between the numbers and the code; there is no fill. Code keeps the
  frame's left inset and therefore stays left-aligned instead of being centred
  line by line.
- A split panel is framed on every page: the frame thickness is taken out of
  the page budget before the line slices are measured, so the top and bottom
  rules cannot push the fragment over the content box.
- The panel's background and padding remain available to templates that want the
  old card look; only the Plex reference changes.
- The Plex template hash and canonical length move; the reference hash test is
  updated.
- Line numbers are part of the text layer. Copying a listing from the PDF also
  copies the numbers. Making them decoration-only would need a separate text
  layer and is deferred.
- Digits are drawn in the `codeLineNumber` face. A template with no mono face
  still renders them; they simply inherit the label's style.
- No engine parameter, no `rulesVersion` change, no DocIR change.

## Alternatives

- **Draw numbers as a separate gutter block.** Rejected: page assembly would
  have to keep two blocks in sync, and a split would have to rebuild the gutter.
- **Hang numbers in the page margin (negative x).** Deferred: it needs renderer
  clipping guarantees for HTML/SVG. The current gutter stays inside the measure.
- **Number every visual line, including wrapped continuations.** Rejected:
  textbooks number source lines; numbering wrapped fragments invents lines that
  are not in the source.
- **Keep the Rust book fill and add numbers on top.** Rejected: the request is
  explicitly a restrained, fill-free textbook listing.
