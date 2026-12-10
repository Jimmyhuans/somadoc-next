# ADR-0134: Read Pandoc's JSON AST as a front end

Status: Accepted — 2026-12-10
Related: ADR-0029 (CLI front ends), ADR-0001 (DocIR boundary)

## Context

SOMA already had Markdown, HTML, LaTeX, and Word front ends. Each covers a
documented subset, and a document that uses constructs outside that subset
degrades to Raw nodes. Pandoc, however, is the de-facto interchange format for
Markdown, Org, DocBook, Typst, and Weavon: it reads all of them and emits one
stable JSON AST.

Competitive research against Weavon (v0.3.0) showed the practical gap. Weavon
speaks Pandoc 3.14 and can convert to JSON; SOMA could only consume the
original source. A user with a Pandoc pipeline had to choose between Weavon's
conversion and SOMA's Chinese layout.

## Decision

- **Add `soma-pandoc`, a `no_std + alloc` front end** that reads
  `pandoc -t json` with a small in-crate JSON reader. It depends on
  `soma-doc`, `soma-html`, and `soma-latex` only; no `serde`, no JSON crate,
  no host facility.
- **Map the semantic core**: paragraphs, headings, quotes, code/diagram
  fences, all three list kinds, line blocks, rules, figures, tables (modern
  and legacy shapes), math, notes, links, images, inline containers, quote
  marks, and metadata (title, subtitle, authors, date, language, keywords).
- **Reuse the existing raw-fragment routes.** A raw HTML or LaTeX inline/block
  is passed to `soma-html`/`soma-latex` when they understand it; otherwise it
  stays `Raw` with its payload and a visible fallback.
- **Pair raw inline HTML tags.** Pandoc keeps `<strong>`/`</strong>` as two
  `RawInline` nodes in Markdown input. The reader pairs the supported
  emphasis tags into real containers so mixed source does not display literal
  tags.
- **CLI and Studio select it by `.json` or `--from pandoc-json`.** `json` is
  an alias. Batch mode includes `.json`; a non-Pandoc JSON file fails with the
  missing `pandoc-api-version` message instead of being guessed at.
- **No schema or core change.** DocIR already models every mapped construct.
  `SourceKind` stays `Unknown` for this source; the canonical result and
  layout hash are produced by the normal pipeline.

## Consequences

- `pandoc report.md -t json | soma render - --from pandoc-json ...` works, and
  so does the same path from Weavon's Pandoc-compatible output. The two tools
  can be composed instead of compared only.
- The front end is deliberately lossy where DocIR is: citations keep their
  display inlines, ordered-list styles collapse to a start number, Span
  key/values other than `id`/`lang` are dropped, and Pandoc templates are
  stored as a metadata field rather than loaded.
- A Pandoc document can contain a construct no front end knows; that construct
  survives as `Raw` rather than disappearing. This is the same rule as every
  other front end.
- The JSON reader rejects nesting deeper than 128 levels and validates string
  escapes, so a hostile input is an error, not a panic or unbounded recursion.
- The crate is not in the browser K-P slice; the Studio's wasm build includes
  it for `.json` previews. The slice's 65 KB budget is unaffected.
