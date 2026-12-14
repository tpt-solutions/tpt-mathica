# Changelog

All notable changes to `tpt-mathica-counterexample` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Width-limited evaluator: `Val`, `Env`, `EvalError`, `eval`, and `max_for`.
- Bounded exhaustive search over `Nat`, `Bool`, and small finite types: `search`, `explain`, `SearchOutcome`, and `DomValue`.
- Property-based search `proptest_search`, with an optional seed.
- Repair suggestions `suggest_repairs` and `hypothesis_of`.
- Stress-test engine: boundary-biased inputs, multi-variable search, shrinking, and rule analysis.
- Integration tests, including `tests/div_mod.rs`.
- Crate metadata: description, README, keywords, and categories.
- `stress` explanations for each failing property: each rule's guard value, which rule applies, the value each rule sets, and both sides of a comparison.

### Changed

- Builds for `wasm32-unknown-unknown`. `getrandom` uses its `wasm_js` backend on that target only, and `proptest` is built without its default fork and timeout features.

### Fixed

- Clippy warnings removed in the proptest config and the peel result type.
