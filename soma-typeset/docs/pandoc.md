# Pandoc JSON: use SOMA after an existing toolchain

`soma render` reads Pandoc's JSON AST directly. That makes SOMA the Chinese
typesetting back end for any source Pandoc can read — Markdown, LaTeX, Org,
DocBook, Typst, and the Pandoc-compatible mode of Weavon — without asking the
author to rewrite the document.

```sh
pandoc report.md -t json -o report.json
soma render --input report.json --template examples/book/book.yaml \
  --format pdf --font /path/to/serif.ttc#0 --out report.pdf
```

`--from pandoc-json` names the format explicitly for stdin; `--from json` is
an alias, and a `.json` extension selects it automatically:

```sh
pandoc report.org -t json | soma render --input - --from pandoc-json --format html
```

The front end is `soma-pandoc`; its only dependency is the JSON reader in the
same crate. It does not invoke Pandoc, and it does not link a JSON library into
the core.

## What is mapped

| Pandoc | DocIR |
|---|---|
| `Para`, `Plain` | `Paragraph` |
| `Header` | `Heading` (level 1–6; id becomes the anchor) |
| `BlockQuote` | `BlockQuote` |
| `CodeBlock` | `CodeBlock`; a `mermaid`, `dot`, or `xmind` class becomes a `Diagram` |
| `BulletList`, `OrderedList` | `List` (ordered keeps the start number; style collapses) |
| `DefinitionList` | `List` with run-in bold terms and `role: description` |
| `LineBlock` | `Paragraph` with hard line breaks |
| `Table` (modern and legacy) | `Table`; column alignments and `ColWidth` shares are kept |
| `Figure` | `Figure` when its body is a single image; otherwise its blocks |
| `Div` | its blocks (a generic wrapper has no DocIR node) |
| `HorizontalRule` | `ThematicBreak` |
| `Math` display | `MathBlock`; inline math stays `MathInline` |
| `Note` | `FootnoteRef` plus a real `FootnoteDef` (same page in layout) |
| `Strong`, `Emph`, `Underline`, `Strikeout`, `Superscript`, `Subscript`, `SmallCaps` | the matching inline container |
| `Code`, `Link`, `Image` | `Code`, `Link`, `Image` (attributes keep `anchor`/`lang`) |
| `Quoted` | the source quote marks plus the children |
| `Cite` | the display inlines (no bibliography yet) |
| `RawInline`, `RawBlock` | parsed by `soma-html`/`soma-latex` when the fragment is understood; otherwise `Raw` with the payload and a visible fallback |
| `Meta` | title (rich), subtitle, authors (name/affiliation/email/orcid), date, language, keywords, and arbitrary scalar fields |

Inline HTML that Pandoc leaves as paired `RawInline` tags (`<strong>`,
`<em>`, `<u>`, `<del>`, `<sup>`, `<sub>`, `<small>`) is paired back into
semantic containers, so mixed Markdown + HTML does not show literal tags.

## What is not mapped

- **Citations and bibliography.** `Cite` keeps the display inlines; there is
  no `.bib` reader in DocIR.
- **Ordered-list numbering styles.** `Example`, `LowerRoman`, `UpperAlpha`
  and the delimiters collapse to "ordered, starting at N". DocIR has no
  standalone numbering style.
- **Column widths that Pandoc leaves as `ColWidthDefault`.** They become
  `share = 0`, and the table shaper chooses the width from content. An
  explicit `ColWidth` becomes an integer per-mille share.
- **Span attributes.** Only `id` and `lang` survive; other key/value pairs
  are not style inputs.
- **Pandoc templates.** A `template` metadata value is stored as the
  `pandoc-template` field; it is not loaded as a SOMA template.

## With Weavon

Weavon speaks Pandoc 3.14 and can emit JSON. SOMA can therefore consume
Weavon's conversion output and apply its Chinese line breaker, footnote and
index model:

```sh
weavon notes.md -t json -o notes.json
soma render --input notes.json --template examples/book/book.yaml --format pdf \
  --font /path/to/serif.ttc#0 --out notes.pdf
```

This keeps each tool on its strong side: Weavon reads and converts the
document, SOMA lays out Chinese text.

## Determinism

The reader is a hand-written recursive-descent parser over bytes and builds
DocIR in source order. It uses no float, no map iteration, and no host
facility, so the same JSON produces the same canonical DocIR hash in native
and `wasm32-wasip1` builds. The existing canonical-JSON and cross-target hash
gates cover it.
