# ADR-0132: Bundle English hyphenation patterns and enable them conservatively

Status: Accepted — 2026-12-10
Related: ADR-0059 (Liang hyphenation), ADR-0101 (Studio hyphenation file)

## Context

ADR-0059 added Liang hyphenation as an external pattern set; ADR-0101 wired
the Studio to a project-side `hyphen-en.pat`. Both left the default off. The
only checked-in pattern file was a 264-byte sample that covered two words, so
a normal `soma render` still treated every Latin run as one atom.

The Weavon comparison made the cost visible. On the same Chinese sample,
Weavon broke `hyphenationhyphenation…` at a pattern point; SOMA left it
overfull. The same happened for English documents without an explicit
`--hyphenation` flag. A CLI that only works after the user finds a TeX
pattern file is not a complete hyphenation feature.

## Decision

- **Bundle the hyph-utf8 American English patterns.** The 4,938-pattern file
  (Gerard D.C. Kuiken, 1990/2004/2005) is copied to
  `crates/soma-hyphen/data/en-us.pat` with its copyright and permission
  notice. `soma_hyphen::ENGLISH_PATTERNS` exposes it as `include_str!`; no
  sidecar file and no runtime file access are required.
- **Default to `auto`.** `soma render`, `soma check` and the Studio use the
  bundled set when no custom patterns are supplied. `--hyphenation off`
  disables it, `--hyphenation en-us` names the bundled set explicitly, and any
  other value is still a TeX pattern file. A custom file always wins.
- **Keep the existing safety guards.** Only lowercase ASCII words of at least
  six letters are split. Words next to `/`, `:`, `.`, `@`, `_` or `-`, and
  words containing uppercase letters, are left alone, so URLs, paths, crate
  names, identifiers and acronyms stay intact.
- **Studio uses the same bundled set in native and wasm builds.** The pattern
  text is compiled into `soma-studio-core` through `soma-hyphen`, so
  `wasm = native` remains true without an `/api/hyphenation` fetch.
- **No core version bump.** Patterns are a language resource, not a break
  rule: the same document with and without patterns already produced different
  layout hashes under ADR-0101. `rulesVersion` stays 5; the resulting
  `hyphenated` flags and line breaks are in the canonical result.

## Consequences

- Long lowercase Latin words no longer overflow the measure in default builds.
  Chinese documents with English prose benefit without a flag; English
  documents get ordinary TeX-style hyphenation.
- Documents that contain such words change their line breaks and canonical
  layout hash. Documents without them are unchanged. This is a default-policy
  change, not a schema change.
- The bundled pattern data adds about 32 KB to the source tree and to
  `soma-studio-core`'s wasm build. The K-P browser slice does not reference the
  constant, so its 65 KB budget is unaffected unless it starts to.
- A German, French or other non-English word may be split by English patterns
  when it is lowercase. That is the price of a useful default; a project can
  pass its own pattern file or turn hyphenation off.
- The licence is compatible with the repository: copying and distribution are
  permitted provided the copyright and permission notice are preserved. The
  notice stays in the data file and is recorded in `PROVENANCE.md`.

## Alternatives considered

- **Keep the default off and document `--hyphenation`.** Rejected: the
  comparison showed the default is the product. A feature that requires an
  external file is not usable for the common case.
- **Enable patterns only when `lang` starts with `en`.** Rejected: mixed
  Chinese/English documents are the common case, and the existing guards
  already keep identifiers and URLs safe. Weavon hyphenates the Latin runs in
  the same sample.
- **Ship a reduced pattern set.** Rejected: a partial set produces arbitrary
  hyphenation and is harder to explain than the full hyph-utf8 set.
- **Put the pattern file in the template.** Rejected by ADR-0101: templates
  are portable design documents, not resource paths.

## Alignment

- `crates/soma-hyphen/data/en-us.pat`, `crates/soma-hyphen/src/lib.rs`
- `crates/soma-cli/src/main.rs` (`--hyphenation auto|off|en-us|file`)
- `crates/soma-studio-core/src/lib.rs` (shared native/wasm build)
- `crates/soma-studio-core/tests/studio.rs` (auto hyphenation)
- `docs/cli.md`, `docs/studio.md`, `docs/debt.md`, `README.md`,
  `PROVENANCE.md`
- `CHANGELOG.md`
