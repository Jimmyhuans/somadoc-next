# ADR-0141: Blank quote lines start a paragraph

Status: Accepted — 2026-12-10
Related: ADR-0078 (Markdown front end), ADR-0104 (shared inline scanner)

## Context

The Markdown front end treated a run of `>` lines as one paragraph and joined
every line with a space. A blank quote line (`>` or `> `) was collected as an
empty string and disappeared into that join. The result was a single flowing
paragraph: a quoted poem such as

```markdown
> 世人都晓神仙好，惟有功名忘不了。
>
> 古今将相在何方？荒冢一堆草没了。
```

reflowed across the measure instead of keeping its stanzas on separate lines.

## Decision

A block quote is parsed as a container of paragraphs:

- a blank quote line ends the current paragraph;
- consecutive non-blank quote lines stay one paragraph and join with a space,
  exactly like a soft break in a normal Markdown paragraph;
- a trailing double space or backslash produces the same `\n` hard break that
  the normal paragraph path emits;
- the block quote's source span covers the whole quote, while each paragraph
  carries its own content span;
- an empty quote keeps one empty paragraph, so the block itself is not lost.

No layout or engine version changes: the front end now emits the block
structure the layout already supports.

## Consequences

- The four stanzas of the sample become four paragraphs inside one
  `BlockQuote`, each set on its own line with the quote block's paragraph
  spacing.
- A prose block quote written as one long line is unaffected; a hard-wrapped
  prose quote still reflows, because its source line breaks are soft.
- Poets can force a line inside one paragraph with two trailing spaces or a
  backslash, the same convention as ordinary Markdown.
- The capability note changes from "`>` lines become one `BlockQuote`
  paragraph" to "blank `>` line starts a paragraph; hard breaks stay inside a
  paragraph".

## Alternatives

- **Every `>` line is a hard break.** Rejected: a prose quote hard-wrapped at
  80 columns would break at every source line instead of reflowing.
- **Keep one paragraph and ignore blank quote lines (previous behaviour).**
  Rejected: it destroys stanza structure and is the reported bug.
- **Turn each `>` line into its own paragraph.** Rejected for consecutive
  lines: it would add block spacing between lines that are one sentence.

## Alignment

- Code: `crates/soma-md/src/lib.rs` (`parse_markdown` block-quote branch,
  `quote_paragraph`).
- Tests: `crates/soma-md/tests/a5_md.rs`
  (`a_blank_quote_line_starts_a_new_paragraph`,
  `a_hard_break_inside_a_quote_stays_one_paragraph`).
- Docs: `crates/soma-md/src/capabilities.rs`, `docs/capabilities.md`,
  `CHANGELOG.md`.
