# ADR-0131: Diagram fallbacks never abort a document; subgraphs, state diagrams and outlines

Status: Accepted — 2026-12-10

## Context

Four defects shared one trigger: a diagram that the compiler could not draw
used to damage more than the diagram.

1. A diagram whose style says `align: center` (the Plex default) and whose
   source fails to parse falls back to `code_item` with the same style. The
   inline kernel intentionally rejects centred paragraphs
   (`BreakError::UnsupportedAlign`), so the code path returned
   `LayoutError::code breaking failed` and the **whole document** failed.
2. A Mermaid `subgraph` accepted an id only to discard it. `L4 --> L3` then
   created two ghost nodes; the real members had no edges, so every group was
   placed on rank zero and the diagram grew to ~137 em. The page fitter could
   not reach its 60% floor and fell back to source.
3. `stateDiagram-v2` was routed to the flowchart grammar and failed on its
   first transition, so every state diagram degraded to a code block.
4. An `xmind` fence was ordinary code; the tree never reached the diagram IR.

The common lesson is that a diagram is optional decoration around content, but
the fallback path must be as safe as the success path.

## Decision

### 1. Render-only alignment is not a kernel property

`code_item` passes `kernel_align(computed.align)` to the paragraph style. The
kernel still supports left alignment only; centring remains a renderer
decision. A diagram fallback therefore keeps the diagram's box and spacing
but breaks its source as a normal left-aligned code panel.

This is deliberately local: the kernel contract and `UnsupportedAlign` are
unchanged.

### 2. Subgraph ids are edge operands

`Builder` records `subgraph` ids in `group_ids`. `parse_group` returns an
`Operand::{Node, Group}`; a bare identifier that names a declared group and is
not followed by a shape or class marker is a group. A group edge expands to:

- an invisible constraint edge between every source member and every target
  member, so ranks place all of `L4` above all of `L3`; and
- one visible arrow from the last declared source member to the first declared
  target member, so the relation is drawn without a bundle of lines.

The first declaration owns a duplicate id; later duplicates stay anonymous
rather than failing a generated document.

DOT clusters do not expose ids as edge operands yet; a DOT edge naming a
cluster is still a node reference.

### 3. State diagrams are a Mermaid grammar, not a new dialect

`mermaid::parse` inspects the first meaningful line. `stateDiagram` and
`stateDiagram-v2` go to `state::parse`; the dialect stays `Mermaid`, so DocIR,
the CLI and every frontend keep their existing vocabulary.

The accepted subset is:

- `[*] --> State`, `State --> State`, `State --> [*]`, optional `: label`;
- `direction TB|TD|BT|LR|RL`;
- `state Name` and `state "Long name" as Name`;
- `%%` comments; `hide`, `classDef`, `class`, `style` and `scale` are inert.

`[*]` becomes one shared start circle and one shared end double-circle.
Composite states, notes and unknown statements are errors, and the diagram
falls back to code. The state graph uses rounded rectangles.

### 4. XMind input is the Markdown outline

`DiagramDialect::Xmind` accepts only an explicit `xmind` fence (or an HTML
class), never an untagged sniff: a shell comment `# install` must stay code.
Each `#`…`######` heading is a node; the first level is the root, deeper levels
attach to the nearest declared parent. The layout direction is left-to-right.
A real `.xmind` archive is a ZIP container and is not accepted.

### 5. Vertical edge labels reserve space

A group frame needs one title line plus padding between ranks. State graphs
carry long CJK transition labels, so the vertical rank gap reserves the
tallest wrapped label and one slot per label leaving the same rank. Labels sit
beside the node column (never on top of it) and stack down the gap; a label
that would overflow clamps to the gap's bottom edge.

These are layout-quality adjustments inside `soma-diagram`; no cost model or
kernel value changes.

## Consequences

- A malformed diagram can no longer fail a render. The fallback is a code
  panel with the original source, as ADR-0102 promised.
- The ranked-subgraph example fits at 100% (about 34 em), so its labels keep
  their design size.
- State diagrams and Markdown outlines produce ordinary `DiagramLayout`
  vectors; PDF, SVG, HTML and TikZ export need no new backend.
- `xmind` outlines and `stateDiagram-v2` sources are new canonical dialect /
  header values. Existing documents serialize identically; no
  `docIrVersion`, `modelVersion` or `rulesVersion` change.
- Dense state graphs may place several labels in one rank gap. The layout is
  bounded and deterministic, but collision-free label routing remains future
  work.

## Alternatives considered

- **Let the kernel accept centred paragraphs.** Rejected: centring is not a
  break problem, and widening the kernel contract for a fallback would make
  every alignment a breaker concern.
- **Model a subgraph as a node in the layout graph.** Rejected for now: it
  requires container nodes in ranking, routing and frame geometry. Constraint
  edges plus one visible arrow solve the reported failure with far less new
  machinery.
- **Map `stateDiagram-v2` to a new `DiagramDialect::State`.** Rejected: the
  dialect describes the source family, and a state diagram is still Mermaid
  syntax. The header already disambiguates the grammar.
- **Sniff untagged `#` outlines as XMind.** Rejected: too many code fences
  start with a comment. Explicit `xmind` is the safe boundary.
- **Draw every group-pair edge.** Rejected: 15 arrows between two subgraphs
  obscure the diagram and add no information.

## Alignment

- `crates/soma-layout/src/lib.rs` (`code_item`, `kernel_align`)
- `crates/soma-diagram/src/mermaid.rs` (operands, group ids, state dispatch)
- `crates/soma-diagram/src/state.rs`
- `crates/soma-diagram/src/xmind.rs`
- `crates/soma-diagram/src/layout.rs` (rank gap, label slots)
- `crates/soma-doc/src/block.rs`, `reader.rs`; `soma-cli`, `soma-html`
- `docs/diagrams.md`
- Tests: `crates/soma-diagram/tests/mermaid.rs`,
  `crates/soma-layout/tests/e29_diagram_fit.rs`
