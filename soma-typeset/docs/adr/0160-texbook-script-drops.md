# ADR-0160: TeXbook script drops and both-script gap placement

Status: Accepted — 2026-12-16
Related: ADR-0070 (Math v2), ADR-0076 (Typst alignment), ADR-0159 (preview variants and rule 18(c))
Supersedes: the script-drop choice and the rule 18(c) wording of ADR-0159

## Context

ADR-0159 removed a cap that had pinned the superscript of a scripted base to
4/5 of the x-height. For the display integral in the online default sample
that changed the upper limit from `0.35 em` to `above - SuperscriptBaselineDropMax`
= `1361 - 250 = 1111‰` (13.332 pt at 12 pt), and the lower limit sits
`below + SubscriptBaselineDropMin` = `861 + 200 = 1061‰` (12.732 pt) below the
baseline. Those values follow the `MATH` table's suggested drops used by
LuaTeX with New Computer Modern Math, but they are larger than what the
standard LaTeX rendering (pdflatex Computer Modern, KaTeX, MathJax) shows, and
the user compared them directly:

- the upper `∞` pokes 0.71 pt above the integral's ink top, so the upper limit
  looks too high;
- the lower `-∞` hangs 2.49 pt below the integral's ink bottom, so the lower
  limit looks too low;
- the same table values also pull an inline `\sum_{i=1}^{n}` apart:
  `n` sits at 500‰ and `i = 1` at 450‰ where LaTeX puts them at 364‰ and
  300‰.

The two values in TeXbook rule 18 are not font suggestions but the symbol
font's `sup_drop` and `sub_drop` (cmsy10: 0.386 em and 0.05 em). LaTeX, KaTeX
and MathJax all use them. The `MATH` table's `SuperscriptBaselineDropMax`
(250‰) and `SubscriptBaselineDropMin` (200‰) in New Computer Modern Math are
different recommendations, tuned for OpenType engines rather than for the
TeXbook look.

Separately, rule 18(c) was implemented as an unconditional raise of the
superscript bottom to `SuperscriptBottomMaxWithSubscript` (4/5 x-height) with
the subscript moved down by the same amount, and then the whole gap deficit was
split evenly. The TeXbook / Typst 0.15 algorithm (`compute_script_shifts`
in `typst-layout/src/math/scripts.rs`) acts only when the superscript–subscript
gap is below `SubSuperscriptGapMin`: raise the superscript bottom toward
`SuperscriptBottomMaxWithSubscript` by at most that deficit, then split the
remaining deficit equally between superscript and subscript.

## Decision

- **Script baseline drops use TeXbook's symbol-font constants.** `sup_drop`
  is 386‰ and `sub_drop` is 50‰ (`MathStyle::default`). `apply_params()` does
  not replace them with the face's `MathParam::SupDrop` / `MathParam::SubDrop`
  (`SuperscriptBaselineDropMax` / `SubscriptBaselineDropMin`). The metrics
  table still carries those values for hosts that read it directly, and every
  other `MATH` constant keeps replacing the fallback as before.
- **Both scripts present:** compute
  `gap = lift + drop - sup_depth - sub_height`. If `gap < sub_sup_gap`, set
  `increase = sub_sup_gap - gap`, `sup_only = clamp(sup_bottom_max_sub -
  (lift - sup_depth), 0, increase)`, `lift += sup_only + ceil((increase -
  sup_only) / 2)`, `drop += floor((increase - sup_only) / 2)`. Otherwise the
  pair does not move. This is the TeXbook rule as Typst implements it and
  agrees with the OpenType MATH description of `SuperscriptBottomMaxWithSubscript`
  ("maximum level to which the ink bottom of the superscript can be pushed
  before the subscript starts being moved down").

With New Computer Modern Math's display integral variant (`integral.v1`, ink
1361‰/861‰) at 12 pt this gives:

| | MATH drops (before) | TeXbook drops (now) | LaTeX/KaTeX |
| :--- | ---: | ---: | ---: |
| upper limit baseline above main baseline | 13.332 pt (1111‰) | 11.700 pt (975‰) | 11.688 pt (0.974 em) |
| lower limit baseline below main baseline | 12.732 pt (1061‰) | 10.932 pt (911‰) | 10.947 pt (0.912 em) |
| upper `∞` ink vs integral ink top | 0.71 pt above | 0.92 pt below | 0.93 pt below |
| lower `∞` ink vs integral ink bottom | 2.49 pt below | 0.69 pt below | 0.71 pt below |

The upper and lower limits match KaTeX's placement within 0.02 pt. For the
welcome sample's inline `\sum_{i=1}^{n}` at 11 pt the superscript baseline is
364‰ (was 500‰) and the subscript baseline 300‰ (was 450‰), also matching
KaTeX.

## Consequences

- The display integral's limits sit just inside the glyph's top and bottom,
  as in LaTeX/KaTeX; the upper limit no longer rises above the top hook and
  the lower limit no longer hangs below the bottom.
- Inline big-operator scripts are tucked closer to the glyph in the same way.
- Ordinary bases (`x^2`, `x_i`) are unchanged: `sup_shift`/`sub_shift` and the
  ink bounds still dominate there.
- The engine deliberately departs from LuaTeX + `unicode-math` + New Computer
  Modern Math for these two constants; a host that wants raw `MATH` values can
  preset `sup_drop = 250`, `sub_drop = 200` on `MathStyle`.
- Tests: `a_display_integral_uses_the_design_variant_and_its_limits_clear_the_glyph`
  now asserts 386/50 and the 975‰/911‰ positions;
  `a_script_pair_opens_only_a_gap_below_sub_superscript_gap_min` replaces the
  old 4/5 x-height test and checks the Typst gap rule.
- No `modelVersion`, `rulesVersion`, schema, template or corpus baseline change.

## Alternatives

- **Keep the `MATH` drops (250/200).** Matches LuaTeX with NewCMMath, but is
  1.6 pt wider at the top and 1.8 pt at the bottom than the LaTeX rendering the
  user compares against.
- **Cap the superscript at `SuperscriptBottomMaxWithSubscript` again.**
  That was the original bug: it pins the integral's upper limit to 4.2 pt
  above the baseline (mid-height), and breaks tall bases.
- **Apply the superscript raise unconditionally.** Raises ordinary script
  pairs whose gap is already sufficient and moves the subscript down, which
  is not what rule 18(c) says.

## Alignment

- Code: `crates/soma-math/src/lib.rs` (`MathStyle::default`, `apply_params`,
  `side_scripts`).
- Tests: `crates/soma-math/tests/math.rs`.
- Docs: `docs/math.md`, `docs/soma-atlas.html`.
