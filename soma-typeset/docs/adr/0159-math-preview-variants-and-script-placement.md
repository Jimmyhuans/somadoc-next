# ADR-0159: Math preview draws design variants; rule 18(c) script placement

Status: Accepted — 2026-12-15
Related: ADR-0075 (math variants), ADR-0076 (Typst alignment), ADR-0079 (New Computer Modern Math)
Amended by: ADR-0160 (TeXbook script drops; the both-script gap rule)

## Context

The online default sample (`welcome.md`) contains
`\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi}`. Comparing the browser
proof with the exported PDF showed two defects.

**1. The preview drew a scaled base glyph, not the design variant.** The layout
selects a vertical design variant from the font's `MATH` table for display
operators, delimiters and radicals (for the sample integral it chooses
`integral.v1`, height 2.222 em, advance 0.999 em). The PDF embeds that glyph by
its glyph id. Those glyphs are unencoded, so the SVG proof could only draw the
base character at a fallback size, which the math layout derived from the
variant's height ratio (font-size 2.4 em) and did not compress horizontally.
The integral was therefore wider than its advance and nearly touched its
limits, and its shape was the scaled small glyph rather than the slender display
variant. `radical()` already compressed its fallback with `text_scale_x`, but
`big()` and `delimiter()` left it at 1000.

**2. The upper limit sat too low.** Rule 18(c) was applied as a cap:

```rust
let cap = scale(size, self.style.sup_bottom_max_sub) + sd;
if cap < lift && cap >= floor {
    lift = cap;
}
```

With both scripts present, this lowered the superscript baseline to
`sup_bottom_max_sub + depth` (4/5 of the x-height), even when the base was a
tall operator whose own top had raised the superscript (`lift = above -
sup_drop`). For the display integral the upper `∞` dropped from 1.11 em above
the baseline to 0.35 em — the middle of the glyph — while the lower limit stayed
near the bottom.

## Decision

- **Rule 18(c) is TeXbook's, in the right direction.** When both scripts are
  present, the superscript bottom must be at least `SuperscriptBottomMaxWithSubscript` above the baseline: if it is lower, raise the superscript and
  lower the subscript by the same amount. The gap between the superscript bottom
  and the subscript top must be at least `SubSuperscriptGapMin`; open it equally
  on both sides (`lift += deficit/2`, `drop += deficit/2`). A tall base keeps its
  `above - sup_drop` lift; the integral's upper limit returns to the top of the
  glyph.
- **`big()` and `delimiter()` set `text_scale_x`** to the variant advance over
  the scaled base glyph's advance (same formula as `radical()`), so a text
  renderer draws the fallback inside the variant's width.
- **The browser proof draws the real variant glyphs.** `MathItem` gains
  `preview_variant_char()`: for a non-stretched `MathGlyph::Vertical(i)` item it
  returns the Private Use Area code point
  `0xE000 + slot * 12 + i`, `slot = (base_codepoint * 1946948887 mod 2^32) >> 23`
  (collision-free for the 144 variant bases of New Computer Modern Math).
  `scripts/local-assets.sh` writes `dist/fonts/v2/NewCMMath-Preview.otf`: the
  same outlines with those cmap entries added. The browser-local Studio points
  `--soma-math` at this preview face and calls
  `soma_render_svg::render_fragments_with_options` with
  `SvgOptions { preview_math_variants: true }`, which emits the PUA character at
  `MathItem.design` size and `MathItem.y`. The PDF export still fetches
  `NewCMMath-Regular.otf` and resolves the variant from the MATH table, so both
  outputs draw the same glyph.
- **Default SVG/HTML output is unchanged in structure.** `SvgOptions` defaults
  to `false` (a standalone SVG has no preview face and a PUA character would be
  tofu); HTML output keeps the base glyph compressed via `text_scale_x`. Server
  mode without the preview face keeps the scaled fallback.
- No `modelVersion`, `rulesVersion`, schema, template or corpus change.

## Consequences

- The browser proof of the default sample matches the PDF: the integral shows
  `integral.v1`, the upper limit sits at the glyph's top and the lower limit at
  its bottom.
- Delimiters and radicals also draw their selected design variants in the
  browser, with the same vertical placement as the PDF.
- The deploy bundle gains a ~1.2 MB `NewCMMath-Preview.otf`; the PDF face is
  unchanged. `scripts/static.sh` checks the preview asset is served.
- The browser proof selects PUA characters for vertical variant glyphs, so
  copied text from the proof contains them for those glyphs (`data-math` keeps
  the base character). The canonical page result and PDF text are unchanged.
- Tests: `a_display_integral_uses_the_design_variant_and_its_limits_clear_the_glyph`,
  `a_superscript_with_a_subscript_is_raised_to_four_fifths_x_height`,
  `preview_variant_char_maps_design_variants_to_private_use_code_points`, and
  `the_preview_option_draws_design_variants_through_the_pua_font`.

## Alternatives

- **Keep the scaled base glyph and only compress it.** Smaller change, but the
  preview still shows the wrong shape for integrals and large fences, which is
  what the comparison flagged.
- **Remap base characters to the largest variant.** One character cannot select
  different variants for inline and display styles, and base glyphs must remain
  for text style.
- **Use `ssty`.** It selects script-size alternates, not the display variants
  the `MATH` table lists.
- **Draw variant outlines as SVG paths.** Would need the math font bytes and an
  outline parser in the proof renderer (or a matching path table in every
  metrics table). The preview-font cmap reuses the browser's own font loading
  and the existing layout data (`design`, `variant`).
- **Raise the superscript bottom by adjusting only the superscript.** TeXbook
  rule 18(c) moves both scripts together when the bottom is too low and splits
  the gap deficit; moving both keeps the pair centred on the base.

## Alignment

- Code: `crates/soma-math/src/lib.rs` (`side_scripts`, `fallback_scale_x`,
  `big`, `delimiter`, `MathItem::preview_variant_char`),
  `crates/soma-render-svg/src/lib.rs` (`SvgOptions`,
  `render_fragments_with_options`), `crates/soma-studio-core/src/lib.rs`
  (`svg_fragments_with_options`), `crates/soma-studio-ui/src/{engine,local}.rs`,
  `scripts/local-assets.sh`, `scripts/static.sh`.
- Tests: `crates/soma-math/tests/math.rs`, `crates/soma-render-svg/tests/math.rs`.
- Docs: `docs/math.md`, `CHANGELOG.md`.
