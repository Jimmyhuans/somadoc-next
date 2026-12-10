# ADR-0136: Give the Plex H1 and list items more vertical air

Status: Accepted — 2026-12-10
Related: ADR-0128 (Plex vertical rhythm), ADR-0135 (table and list box model)

## Context

The Plex template is the default for proposals and the Studio. Its H1 is
often the document's overall title, but it carried only 16 pt above and 20 pt
below. A title that is also the top of a page needs more separation from the
page edge and from the first paragraph than a section heading inside the flow.

List items had `space-after: 0` and no `space-before`, so a numbered or
bulleted run read as one dense block. Wrapped lines within an item were
already correct; the missing distinction was between items.

## Decision

- **H1: 28 pt above, 28 pt below.** This is a template value, not an engine
  constant. It gives a title page-like opening without making every H2/H3
  heavier; lower levels keep the ADR-0128 rhythm.
- **List item paragraphs: `space-before: 0.2em`, `space-after: 0`.** Two
  points at 10 pt separate adjacent items while wrapped lines keep the normal
  line height. The list block's own `space-before/space-after` still owns the
  boundary with surrounding prose, so the last item does not add a second gap.

## Consequences

- `welcome.md` and `docs/capabilities.md` reflow; both still fit their
  previous page counts.
- The Plex reference-template hash and canonical length move. No DocIR,
  canonical page schema, or engine parameter changes.
- A template that wants tighter lists can override the same selector; the
  engine does not hard-code the value.
