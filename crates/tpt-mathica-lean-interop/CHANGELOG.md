# Changelog

All notable changes to `tpt-mathica-lean-interop` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Versioned export and import format `tpt-mathica-lean/1`, with `LeanLemma`, `LeanLemmaSet`, `ImportedLemma`, `Library`, and `VerificationStatus`.
- `LeanOracle`, which runs Lean as a subprocess and returns `OracleOutcome` and `OracleSuggestion` values marked `kernel_checked = false`.
- `lean_to_exp` and `LeanTranslateError`, a best-effort translator from Lean statements to the surface syntax.
- `try_surface`, the non-failing variant of the translator.
- Sample export `examples/lean_mathlib_sample.json`.
- Crate metadata: description, README, keywords, and categories.

### Changed

- The ASCII `forall` is accepted alongside `∀` in Lean statements.
- Lean JSON exports with a UTF-8 byte-order mark load correctly.
- Arrows are parenthesised in translated statements.
