# ADR-0127: The default web template has no contents page and centres H1

- Status: Accepted
- Date: 2026-11-28
- Related: ADR-0088 (Plex default), ADR-0031 (cover/alignment), ADR-0126
  (template rhythm)
- Touches: `examples/templates/plex.yaml`, template hashes/tests,
  `docs/template.md`, `CHANGELOG.md`

## Context

The hosted Studio and the CLI both embed `examples/templates/plex.yaml` as the
default. It declared `toc: {depth: 2, title: 目录}`, so every document with a
heading opened on a contents page. For a short proposal or a single-page note
that page is pure overhead: it delays the document, consumes a page number, and
is not what a reader expects from a web proof.

The same template left H1 at the body's left edge with only a size/weight
change. In the review samples the first-level heading read as a section label
rather than a title.

Book templates (`book.yaml`, `song.yaml`) still need a contents page; this is a
default-template decision, not removal of the TOC capability.

## Decision

1. **Remove `toc:` from the default Plex template.** The engine still supports
   `toc:`; `book.yaml` and any custom template that declares it keep the
   contents page. A default render now starts on page 1 with the document
   content. `LayoutResult.toc` is `null` unless the template asks for one.
2. **Centre H1.** The level-1 heading selector gains `align: center`. H2–H4
   stay left-aligned.
3. **Keep the other template changes from ADR-0126** (14pt paragraph skip,
   H3 11pt/H4 10.5pt, list rhythm).
4. **Template hash moves.** This is a template change only; `modelVersion`,
   `rulesVersion` and the canonical schema are unchanged.

## Consequences

- The hosted Studio's `welcome.md` and any document without an explicit
  `toc:` lose the contents page; page counts drop by one where a TOC used to be
  emitted.
- The CLI's default `the_default_template_is_plex` expectation moves the body
  outline from page 2 to page 1 and expects `"toc":null`.
- A document that wants a contents page must supply a template with `toc:`
  (the shipped book templates do).
- Centred H1 is a visual design change; the heading remains a normal layout
  block and its bookmark/TOC entry is unchanged.
- The default web build is smaller by one generated page for heading-only
  documents, not by any engine change.

## Alternatives considered

- **Keep the TOC and add a Studio-only overlay.** Rejected for now: it would
  duplicate the 15KB template or require an inherit/remove-field extension for
  one boolean, and the CLI default would still disagree with the hosted default.
- **Drop TOC support entirely.** Rejected: book and long-form templates need it;
  the engine's fixed-point TOC is a delivered feature (ADR-0032/0033).
- **Centre every heading.** Rejected: only H1 is a document title; centring H2/H3
  would make the hierarchy flatter, not stronger.
- **Add a `toc: false` switch instead of removing the block.** The parser already
  treats an absent `toc:` as no TOC; a new switch would add a second spelling
  for the same state.
