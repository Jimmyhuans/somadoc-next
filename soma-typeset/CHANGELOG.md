# Changelog

## Unreleased — 2026-12-27

- Code panels now split across pages at safe source-line boundaries
  (ADR-0164). `code_safe_breaks` tracks brackets, strings/triple quotes,
  comments and Python indentation, so a page break stays at a top-level or
  block boundary; an oversized bracket block falls back to source-line splits.
  Each fragment rebuilds its closed top/bottom/gutter rules and continuation
  fragments carry `（续）`; a fragment keeps at least two code lines. Wrapped
  code continuation lines hang by their source indentation (minimum four
  spaces, at most half the measure) instead of column zero.
- Paragraph pagination honours template `orphan-lines` / `widow-lines` as
  hard breakability constraints (default 2), so a two-line paragraph moves as a
  unit and a longer one never leaves one line at a page edge. Thematic breaks
  set `keep-with-next` in the reference templates and a keep-with-next rule at
  a page top is dropped, removing the double rule under the running head.
  Left-aligned ragged paragraphs now pay the same short-last-line cost as
  justified ones.
- The CJK word-internal bigram table is regenerated from jieba (frequency
  >= 150) with lexical seeds `交付物`, `不变量`, `负向` (25,280 packed pairs);
  `CJK_WORD_BREAK_PENALTY` rises from 250 to 600 so the DP prefers a word
  boundary over an extra CJK gap. Plex/Tufte/Novel darken code comments,
  strings, line numbers and labels. `modelVersion` 10 / `rulesVersion` 11;
  Plex template canonical hash and length move with the colour/keep binding.
- `footnote.placement: margin` puts footnotes in a right-hand margin column
  (ADR-0163). `footnote.margin-width` sets the column width; body blocks
  reserve it with `indent-right`, while tables, figures and code panels keep
  the full content measure. Each note block is compiled at
  `margin-width − 1.5em`, placed top-aligned with its first reference line and
  stacked in reference order with a `0.75em` gap. The vertical K-P breaker
  treats margin-column fit as a page-feasibility condition (so a note that
  would cross the bottom moves its line to the next page; only a single-item
  page may overflow and flag `page.overflow`), and the greedy fallback uses the
  same test. SVG, HTML, PDF and the Studio overlay draw margin notes without
  the bottom rule/offset; footer placement and existing canonical hashes are
  unchanged. The new `examples/templates/tufte.yaml` template and Studio
  `Tufte（边注）` preset use it, with the same IBM Plex Sans SC faces and
  `plex.smt` metrics as the first (Plex) template; `docs/template.md` and
  ADR-0163 document the geometry and limits.

- PDF footnote numbers now enter the embedded font subset explicitly. A
  document whose only digits were note numbers could previously draw the
  marker/note number as `.notdef` because the synthetic digits were never
  collected as used glyphs.

- The CLI, automation and Studio now share one default engine, `proposal-v2`
  (ADR-0162): it keeps `proposal-v1`'s 1.5 tolerance and 8em short-tail
  window, but lowers `short_last_scale` from 2,000,000 to 1,500. The old
  charge was ~1,000× the CJK word-break price, so the DP split `同一份` and
  `服务器` and left justified lines ragged just to add one character to the
  last line. `welcome.md` now breaks at natural word boundaries with full
  right edges. `--engine` / `preset: latex-v1`, `book-v1` and `proposal-v1`
  remain selectable and unchanged.

- The default Plex template is now v4 and gives multi-page documents a quiet
  running header and page context: continuation pages carry the H1 running
  title in an 8 mm header band with a 0.3 pt `#c8c8c8` rule, the footer reads
  `{page} / {pages}` in 8.5 pt muted type, and a new `opening` master (selected
  with `start-master`) hides the header on pages opened by an H1 so a title or
  chapter opener is not duplicated (ADR-0161). The 25.4 mm content box, type
  scale and paragraph rhythm are unchanged; `capabilities.md` (2),
  `welcome.md` (2) and `full.tex` (9) keep their page counts.

- Script baseline drops use the TeXbook symbol-font values 386‰/50‰
  (`MathStyle::sup_drop`/`sub_drop`) instead of the face's `MATH`
  `SuperscriptBaselineDropMax`/`SubscriptBaselineDropMin` (ADR-0160). A
  display integral's upper limit moves from 1111‰ to 975‰ (11.700 pt at 12 pt)
  and its lower limit from 1061‰ to 911‰ (10.932 pt), matching LaTeX/KaTeX
  within 0.02 pt: the upper `∞` no longer rises above the integral's top hook
  and the lower `-∞` no longer hangs below its bottom. Inline
  `\sum_{i=1}^{n}` tucks its limits to 364‰/300‰. Rule 18(c) now opens the
  both-script gap only when it is below `SubSuperscriptGapMin`, raising the
  superscript bottom toward `SuperscriptBottomMaxWithSubscript` by at most the
  deficit and splitting the rest equally, as Typst does. No `modelVersion`,
  `rulesVersion` or corpus change.

- The math preview now draws the same vertical design variants as the PDF
  (ADR-0159). The browser proof's SVG could not address unencoded OpenType
  MATH variants, so it drew the base glyph uniformly scaled — a display
  integral was too wide and fat, and its limits crowded it. `MathItem` gains
  `preview_variant_char()` (PUA `0xE000 + slot * 12 + index`), the
  browser-local Studio serves `NewCMMath-Preview.otf` (same outlines plus
  those cmap entries, generated by `scripts/local-assets.sh`) and renders with
  `SvgOptions { preview_math_variants: true }`; the PDF still uses
  `NewCMMath-Regular.otf` and the MATH table. Big-operator and delimiter
  fallback glyphs also set `text_scale_x` to the variant advance (as radicals
  already did), so the default HTML/SVG output no longer overflows its box.
  Separately, rule 18(c) is applied in the right direction: with both scripts
  present the superscript bottom is raised to at least
  `SuperscriptBottomMaxWithSubscript` above the baseline (moving the subscript
  down equally), and the script gap is opened evenly. A display integral's
  upper limit now sits beside the top of the glyph instead of at mid-height.
  No `modelVersion`, `rulesVersion` or corpus change.

- The CLI and automation surface are standardized on the PhotoCraft
  pattern (ADR-0158). `soma-cli` now exposes a library with a strict
  subcommand table: usage errors (unknown command or flag, missing value,
  bad `--params` JSON) exit **2** instead of 1, and non-Unicode arguments
  are reported without panicking. New subcommands: `soma commands
  [--json] [--filter]` lists the command registry (`doc.check`, `doc.render`,
  `doc.pages`, `doc.outline`, `text.extract`, `diagram.tikz`); `soma run`
  opens one document, runs `--cmd` steps and prints each JSON result;
  `soma batch --in --out` renders a directory and refuses `--out` equal to
  `--in`; `soma serve` answers JSON lines (`engine.commands`,
  `engine.execute`, `doc.open/inspect/render/save/close`, `session.list`,
  `batch`, `methods`) on stdio or loopback TCP with an auth-first handshake;
  `soma mcp` serves the same session over MCP (tools `command_list`,
  `command_run`, `command_batch`, `doc_open`, `doc_inspect`, `doc_render`,
  `doc_save`, `doc_close`; resources `soma://document`, `soma://commands`).
  Automation file access is confined to `--automation-read-root` /
  `--automation-write-root` (omitted authority fails closed, traversal and
  escaping symlinks are rejected, writes are atomic), replies are capped at
  8 MiB (5 MiB inline render output, 64 batch steps, 1 MiB request lines),
  and unknown tool arguments return JSON-RPC `-32602`. No typesetting,
  template or wasm change; see `docs/mcp.md`.

- Pasting a draft with two-space hard breaks after CJK characters no longer
  kills the Studio. The paragraph joiner removed one byte from the trimmed
  line, which panicked inside `。`; it now strips only a trailing backslash.
  A wasm panic also shows a red banner instead of looking like an ignored
  paste. ADR-0157.
- Table cells now centre their line-box leading, and the Plex reference drops
  the 0.15 em cell paragraph pad. The header sat high in its row and the
  midrule was 8.5 pt below the header ink; rows were 17.5 pt apart. The cell
  text now sits between the rules (gaps 4.7–4.9 pt at 10 pt, body rows
  14.5 pt), matching a measured booktabs XeLaTeX table (4.7–5.3 pt, 14.35 pt).
  Plex's header rule becomes 0.5 pt (booktabs' light rule). The Plex template
  hash moves; the `table-page` corpus sample is unchanged. ADR-0156.
- A table delimiter cell may contain one or two hyphens, not only three or
  more. A model-formatted table such as `| -- | ---- |` was parsed as a
  paragraph; it is now a table. Dash-derived column shares are taken only
  when every cell has at least three dashes, so a separator fitted to the
  header width does not become a 1 em column. ADR-0155.
- A page that ends with a table now pays page badness unless the table
  continues from an earlier page. ADR-0150 exempted every table-ending page,
  so a short table could end a half-empty page for free: a seven-row table in
  a long strategy draft ended page 2 at 48% and pushed the following
  paragraphs to later pages. The DP now fills the page; a long table's
  continuation pages keep their ragged-end exemption. No schema or hash
  change. ADR-0154.
- Han-gap justification now has a price. `BoundaryRole::CjkGap` tags the
  automatic gap between two CJK atoms, and `costs.cjk_gap` (weight 2,000 in
  `default-v1`) charges the opening a line asks of those gaps. A line that
  leans on Han-gap stretch — or, after the ADR-0152 cap, on the white space
  that replaces it — no longer looks free to the DP. The one-page sample keeps
  `浏览器` together at the end of its introduction; the corpus keeps
  `ALL,44,599,1141` and loses one rhythm jump. The fourth item's 10 em hole
  remains: the only alternative is splitting `boundary_deviation`, which is
  priced higher by design. `modelVersion` 8 → 9; every `paramHash` moves.
  ADR-0153.
- Justification no longer stretches past the boundary's declared budget. A
  long inline-code run can leave a line 10 em underfull; previously the whole
  deficit was scaled onto CJK/CJK gaps, opening about 2 em between Han
  characters (the fourth ordered-list item of the one-page conclusion).
  `spread` now distributes at most the positive stretch budget and leaves the
  rest as line-end white space; `Line::adjustment` still reports the required
  amount for cost/diagnostics. ADR-0152.
- Vertical page badness no longer normalizes by the height of the block that
  opens the page. `layout_with` passes the document line height; a zero
  `body_height` now falls back to a page-relative body line (capacity / 40) in
  both the DP and the score. A figure-first page can no longer make half a page
  of blank space look cheap. D92 is closed.
- Code listings in the Plex reference are now textbook style: a centred box
  with hairline top/bottom rules and a vertical rule after the line-number
  gutter, no fill. `codeBlock` gains `line-numbers` and `code-rules`; the
  gutter is measured in the new `codeLineNumber` style, numbers ride with
  their source line through a page split, wrapped continuation lines leave the
  gutter empty, and `codeRule` carries the rules' width and colour (ADR-0151).
  `codeLineNumber`, `codeContinuation`, `codeRule` and `tableContinuation` are
  now accepted template selector names (the last two continuations were
  documented but rejected by the parser).
- A continued table now prints `续表` at the top-left of the next page, repeats
  the header below it, and closes the page where it was cut with the table's
  outer rule. A long table fills each page before it breaks (longtable
  behaviour); the page that ends the table may be short, but pays the club
  penalty when it holds fewer than two body rows. A code panel that fits stays
  atomic; a panel taller than a page splits at measured line boundaries into
  page-sized panels, and each continuation panel repeats the language tag with
  `（续）` in its top-right corner (ADR-0150).
- Markdown math now accepts the LaTeX vocabulary models commonly emit:
  `\land`, `\lor`, `\lnot`, `\nRightarrow`, `\implies`, `\iff`,
  `\therefore`, `\because`, `\boxed` and friends. `\boxed{\text{...}}`
  draws a real frame; a long callout wraps at the display measure instead of
  crossing the margin, and an overwide display formula is re-laid at the
  largest size that fits (ADR-0148).
- A Markdown block quote is now parsed as blocks. Consecutive `>` lines keep
  their source line as a hard break (poetry, table rows, AI answers), a blank
  `>` line still starts a new paragraph, and a GFM table or list inside the
  quote keeps its structure instead of becoming literal text (ADR-0149).
- Studio gains a template picker left of the rebuild button and an editable
  模板 YAML panel. `长文 / 小说（宋体）` is a new built-in preset: serif body,
  10.5 pt / 1.8, 2 em first-line indent, zero paragraph gap, 26 mm margins,
  with its own `novel.smt` metrics table. Custom templates are saved by name in
  `localStorage` and appear in the picker; deleting the active one falls back
  to Plex. The serif face pair is fetched only when the template asks for
  `family: serif` (ADR-0146).
- A DocIR normaliser folds ASCII `, . : ; ! ?` to full-width forms when they
  follow Han, shared by Markdown, HTML, LaTeX and DOCX. Digits, URLs, code,
  math, diagrams and raw payloads are untouched; the pass is idempotent
  (ADR-0147).
- Studio PDF export now uses `display_title()` for metadata, matching the CLI;
  a heading-only document gets a `/Title` instead of an empty dictionary.
- Static gate adds S15 (preset picker swaps template, metrics and proof face),
  S16 (save/delete a custom template) and S17 (serif PDF is embedded and
  titled).

- A full-width mark now sets the punctuation budget even when the other
  glyph is a narrow ASCII quote or bracket. `。"` uses the full-width tight
  target, so the closing quote hugs the period, and the following Han text
  keeps the third-em outside breath. If a blank side is below its target the
  layout adds fixed width instead of only squeezing. `rulesVersion` 10
  (ADR-0145).

- Block quotes centre their text in the Plex default; the block keeps its
  2 em insets, so the stanza itself sits on the page's optical axis.
- Code panels are centred by equal 2 em insets. Code inside stays
  left-aligned and now wraps at spaces at the panel's inner width; the old
  full-measure, never-wrapping panel is gone. Left-aligned paragraphs use a
  ragged line model, so a space-only code line can break without justification
  (`modelVersion` 8, ADR-0144).
- Quotes now breathe a third of an em on the outside and hug the sentence
  inside: `：“` opens up, `“这` stays tight, `。”` keeps the closing quote on
  the period, and `” 然` breathes again. A pair with a quote uses the tight
  target when an ink side faces the gap and the third-em breath when both
  sides are blank. `rulesVersion` 9 (ADR-0142).
- The Plex body gains 0.03 em tracking so the justified Chinese text no longer
  sets as one solid block; table cells override it to zero and the capability
  table keeps its two pages. The template hash moves to
  `2_536_285_098_512_822_685` / 17,817 bytes (ADR-0143).

- Punctuation squeeze is directional now: an opening quote or bracket keeps
  its blank outside and hugs the enclosed text, a closing quote does the
  reverse, and `，。？！：；、` attach to the clause before them with the
  blank after. Blank side 1/4 em (half 1/8), ink side 1/16 em (half 1/32);
  the corpus keeps 44 pages and 3 fitness jumps. `rulesVersion` 8 (ADR-0140).
- A blank `>` line now ends a paragraph inside a Markdown block quote, so a
  quoted poem keeps its stanzas on separate lines; consecutive `>` lines are
  still one paragraph and hard breaks stay inline (ADR-0141).
- Punctuation–text boundaries now target a quarter-em ink gap (half-width:
  an eighth) and the squeeze is part of the line's natural width before the
  breaker runs, so every mark tightens the line instead of only the mark that
  lands on the edge. The Chinese corpus sets 47 → 44 pages with the same
  `fitness_jumps` floor of 3; a 1/3 em target was rejected (64 jumps).
  `rulesVersion` 7 (ADR-0139).
- A straight ASCII quote now gets an opening or closing `PunctClass` from its
  neighbours and the current quote run, carried across inline spans. A closing
  `'`/`"` is forbidden at a line head like `’`/`”`; word-internal apostrophes
  (`don't`, `O'Reilly`) stay inside the Latin run. `rulesVersion` 6 (ADR-0138).
- The Plex default body moves from 1.44 to 1.5 (10 pt on 15 pt) so Chinese
  paragraphs get more air; table cells move to 1.45 so `capabilities.md` keeps
  its two pages. Plex stays 9 pages and the code sample 3; the template hash
  moves (ADR-0138).

- Code blocks can draw the fence's language tag in the panel's top-right
  corner (`codeBlock { code-label: true }`, `element: codeLabel`); Plex uses
  7.5 pt uppercase mono with 0.08 em tracking. The tag is a normal text line,
  so it does not participate in code breaking.
- List markers now use a fixed 0.5 em `\labelsep` (`BoundaryKind::MarkerSpace`,
  private `U+E002` sentinel) instead of the face's 2.5 pt space. The Plex
  `listItem` column is 1.5 em; two-digit numbers widen the text column by the
  measured marker width.
- The Plex default template now has a 16/13/11.5/10.5 pt heading scale with
  42/28/22/18 pt above and 28/12/8/6 pt below, a 20 pt document-title role for
  a leading H1, a 0.5 pt `thematicBreak` (`rule-width`), 2 em CJK quotations at
  9.5 pt, a bottom-anchored cover colophon, and a 16 pt index title (ADR-0137).
- Table header rows carry `role: header` and can be styled with a `row`
  selector; the Plex template makes them bold. GFM/HTML column alignment is
  consumed by layout, so `:---`/`:---:`/`---:` cells align as authored.
- CJK emphasis now draws a 着重号 dot under each Han character in PDF, SVG and
  HTML; Latin emphasis keeps its italic shape (ADR-0137).
- Table columns now water-fill: a short status column keeps its measured
  width while a long prose column shares the remainder, instead of the prose
  column taking almost the whole measure and hyphenating `supported`
  (ADR-0135). Cell block margins are counted in the row height, and the Plex
  template gives cells 0.15 em of vertical padding (0.3 em between rows).
- A hanging list marker no longer spends its left bearing as a line-edge trim:
  the first text line now ends on the measure instead of 1–3 pt past it. Short
  camelCase identifiers in inline code stay whole (`RawBlock/RawInline`), while
  long identifiers still get fallback seams (ADR-0135).
- The Studio proof recomputes its fit zoom when the source/proof splitter or a
  pane visibility toggles; S3 checks that a drag narrows the page slot.
- The CLI reflows `docs/capabilities.md` in two pages with intact columns; the
  Plex reference-template hash moves with the cell padding and title rhythm.
- The Plex H1 now has 28 pt above and below, and list items get 0.2 em before,
  so a document title and a numbered or bulleted run read as separate units
  (ADR-0136).

- PDF TrueType subsets now compact glyph ids and carry a `CIDToGIDMap` stream
  (ADR-0132 follow-up). The Plex comparison sample drops from 276 KB to
  184 KB and `pdffonts` marks every face as `sub=yes`.
- CFF subsets now flatten every retained Type 2 charstring, dropping local and
  global subrs and rebuilding private dicts without `Subrs` (ADR-0133). The
  Chinese book sample drops from 1.27 MB to 143 KB with all seven pages
  pixel-identical; an unsupported program falls back to the verbatim path.
- A `soma-pandoc` front end reads `pandoc -t json` and emits DocIR (ADR-0134).
  The CLI and Studio select it for `.json` / `--from pandoc-json`, so SOMA can
  follow Pandoc or Weavon's Pandoc-compatible output; mixed inline HTML tags,
  footnotes, definitions, modern/legacy tables and raw HTML/LaTeX are mapped.
- The book template gives lists an outer indent, an item column and a nested
  step, so nested lists no longer sit at the same left edge as their parent.
- Hyphenation is on by default: the hyph-utf8 American English pattern set is
  bundled in `soma-hyphen`, `--hyphenation off` disables it, and URLs, paths,
  uppercase acronyms and short words are skipped. CLI and Studio share the
  same set, so `wasm = native` still holds (ADR-0132).
- The book template keeps natural table width, so a right-aligned numeric
  column no longer touches the previous column at A5.
- `docs/competitive/` now includes a reproducible Chinese publishing benchmark
  (`book.md`, `weavon.css`, `scripts/compare-weavon.py`) covering footnotes,
  index, tables, hyphenation, math, fonts and same-machine determinism, plus a
  25-document corpus run (`scripts/benchmark-zh.py`) reporting fill deviation,
  short last lines, overfull/emergency, footnotes, index and table widths.
- A diagram that falls back to its source no longer aborts the document when
  the diagram style is centred: `code_item` breaks the fallback left-aligned
  while the panel keeps the style (ADR-0131).
- Mermaid `subgraph` ids are edge operands. `L4 --> L3` now ranks the two
  groups through member constraints instead of creating ghost nodes, so the
  four-layer stack fits the page at full label size.
- `stateDiagram-v2` is accepted as a Mermaid grammar: states, labelled
  transitions and `[*]` start/end pseudo-states compile to the same vector
  box. Vertical edge labels reserve rank space and sit beside the node column.
- An explicit `xmind` fence accepts a Markdown heading outline and lays it out
  left to right. Untagged heading fences stay code.
- A list item whose first content character is a full-width opening mark (a
  quoted term, a parenthetical) no longer draws its marker on top of the text.
  The marker content index is its measured atom count (`10.` is two atoms), the
  separator is kept as a structural space in the line's natural width, and the
  gap is pinned without pushing the last box past the right edge (ADR-0130).
- The Plex template now states its vertical rhythm in points: H1–H4 step
  30/24/20/16pt above and 20/12/8/6pt below, and lists, quotations, code
  panels, tables, figures and display formulas end 14pt above the next
  paragraph. `BlockQuote` now owns its outer margins in layout, so the
  template's quote spacing reaches the page instead of being ignored
  (ADR-0128).
- The default Plex template no longer declares a contents page; a default
  render starts with the document content, while `book.yaml` and custom
  templates can still opt into `toc:`. H1 is centred (ADR-0127).
- A source space next to a full-width punctuation mark is now zero-width (the
  break opportunity stays); a full-width mark also suppresses the automatic
  CJK/Latin gap, so `。 HCIP` and `； Action` no longer render a visible hole
  (ADR-0126).
- CJK breaks now carry a soft word price from a compact common-word bigram
  table: breaks inside `最终`, `清晰`, `系统`, `检索策略` and `一句话` cost more than
  word boundaries. Short parenthetical groups and `AI 系统`-style acronym terms
  get their own prices. Plex H3/H4 and paragraph/list rhythm are tightened, and
  PDF `/Title` falls back to the first heading.
- Punctuation-adjacent boundaries now carry a small ordinary-glue shrink
  reserve. Only an overfull justified line spends it, so a punctuation-dense
  line can close its empty bearings instead of going overfull or emergency;
  short lines still only stretch and never tighten. `modelVersion` 7 /
  `rulesVersion` 4 (ADR-0125).
- Adjacent punctuation now closes to a measured ink gap (`。”（`, `），`,
  `“（`), independent of the face: `soma-layout` measures the two outlines and
  the breaker subtracts the fixed `pair_squeeze` from the natural width and the
  box positions. Edge trim stays separate and is priced; `PAIR_TRIM` is gone;
  `modelVersion` 6 / `rulesVersion` 3 (ADR-0124).
- The edge-trim cost counts each trimmed side instead of charging once per line.
- List items hang by the measured marker prefix (`• `, `1. `, `10. `), not by
  the template's `first-indent` guess. The text after the marker is pinned to
  the wrapped-line column and the marker is kept on its hang column, so a
  wrapped item and an unwrapped item share both columns exactly; `modelVersion`
  5 (ADR-0123).
- The Studio source pane now shows a diagnostics panel above the editor:
  line/column, message and a suggested fix. Exact spans get a GitHub-style red
  wavy underline through a transparent text mirror; clicking a row selects the
  span (ADR-0122).
- Source lints cover unclosed fences, math parse errors, undefined/duplicate
  footnotes, unclosed `[[...]]` extensions and unmatched LaTeX environments;
  build errors map to a node span when the message names `node N`.
- S14 locks the panel, wavy spans, suggestions and click-to-select in the
  static gate.

## 2026-11-27

- The public Studio is a pure static bundle (ADR-0121). Apache serves `dist/`
  and `/fonts/v2/`; there is no `/api` and no Axum process on somadoc.art.
- `is_local()` now defaults to local on every non-loopback host, so a CDN
  preview or custom domain cannot silently call `/api`.
- Static mode opens `.md`, `.html`, `.tex` and `.docx` in the browser via the
  file picker or a window drop; text and DOCX bytes never leave the page.
- Local verification shows the wasm build summary. The chrome no longer claims
  a runtime `wasm = native`; cross-target equality remains a CI gate.
- `scripts/static.sh` serves `dist/` without Axum and locks S1/S3–S10/S12/S13,
  zero `/api` requests, and a 404 for `/api/health`.

## 0.1.0 — 2026-11-26

The first open-source snapshot.

- Deterministic, integer-only typesetting core: DocIR, pure-YAML templates,
  Knuth–Plass line breaking, vertical pagination, footnotes, tables, math,
  diagrams, indexes, PDF/HTML/SVG renderers.
- Four frontends: Markdown (with embedded LaTeX/HTML), HTML, LaTeX and DOCX.
- All-Rust Studio: the whole engine compiled to wasm, a browser-local mode with
  local verification, TikZ and PDF, and an optional Axum path for files and
  native comparison.
- GB2312 levels 1+2 font subsets shared by the proof and PDF exporter; no
  coverage check and no full-font fallback in the hosted demo.
- Content-hashed UI assets, versioned `/fonts/v2/`, and a single
  `welcome.md` entry document at <https://somadoc.art>.
- 1,006 tests, 120 ADRs, 28 crates; the dated map is
  [`docs/soma-atlas.html`](docs/soma-atlas.html).
