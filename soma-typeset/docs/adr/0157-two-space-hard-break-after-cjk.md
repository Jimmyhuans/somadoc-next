# ADR-0157: A two-space hard break never splits a character

Status: Accepted — 2026-12-12
Related: ADR-0110 (Markdown frontend), ADR-0118 (browser-local Studio)

## Context

A strategy draft pasted into the Studio produced no reaction: the source
editor changed, the preview did not. The draft contained lines ending in two
spaces (a Markdown hard break) whose last character was a CJK full stop:

```markdown
例如：理由复述、冲突识别、规范引用、质疑回应、目标修正、操纵识别。␠␠
每个技能定义输入输出、失败条件、评测集，用 LLM 生成数据训练小模块。␠␠
```

(`␠` marks one space; the source had two real spaces after each `。`.)

`soma-md` joins consecutive source lines into one paragraph. For a hard break
it did:

```rust
let trimmed = next_text.trim_end();
if next_break {
    trimmed[..trimmed.len() - 1].trim_end()
}
```

`trim_end` had already removed the two spaces, so `len() - 1` cut one **byte**
off the last character. With `。` (three bytes) that index is not a UTF-8
boundary, and the parser panicked. In the Studio the parser lives in the wasm
module, and a panic aborts it: the app looks dead rather than reporting an
error.

## Decision

- A hard break strips a trailing **backslash** with `strip_suffix('\\')`. The
  two-space form was already consumed by `trim_end`, so there is nothing to
  remove; no string is sliced by byte offset.
- `ends_with_hard_break` keeps accepting both spellings (two spaces or a
  backslash).
- The Studio's panic hook keeps `console_error_panic_hook` and adds a visible
  banner at the bottom of the page, so a future engine panic is reported
  instead of looking like an ignored paste. The hook is set once and the
  banner is idempotent.
- No schema, template, engine or hash change.

## Consequences

- A hard break after any multibyte character (CJK, emoji, accented Latin)
  parses instead of panicking. `a_two_space_hard_break_after_cjk_does_not_split_a_character`
  covers the exact draft shape.
- A trailing `\` still breaks the line; the backslash is not drawn.
- A panic in the wasm now shows a red "排版引擎崩溃了" bar at the bottom of the
  Studio; refreshing recovers. The console still carries the Rust panic
  message.
- The parser's output for ordinary paragraphs is unchanged; the corpus
  baseline is unchanged.

## Alternatives

- **Catch the panic in the Studio with `catch_unwind`.** Rejected: the wasm
  build panics abort, and unwinding is not available at this size.
- **Remove only `trimmed.len() - text.len()` bytes when the line ends with a
  backslash.** It is correct but easy to get wrong again; `strip_suffix`
  states the intent.
- **Reject the source at the wasm boundary.** Rejected: the input was valid
  Markdown; the parser must not crash on valid UTF-8.

## Alignment

- Code: `crates/soma-md/src/lib.rs` (paragraph continuation),
  `crates/soma-studio-ui/src/main.rs` (panic banner).
- Tests: `crates/soma-md/tests/a5_md.rs`
  (`a_two_space_hard_break_after_cjk_does_not_split_a_character`).
- Docs: `CHANGELOG.md`.
