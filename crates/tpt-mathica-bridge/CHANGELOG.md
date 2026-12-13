# Changelog

All notable changes to `tpt-mathica-bridge` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- `parse_defs` and `SpecFn` for single-line `def`s over `Nat`.
- `Executable` trait with `ClosureExec` (in-process) and `CommandExec` (external command) implementations.
- `parse_output` and `ExecError` for reading implementation results.
- `differential` with `BridgeOpts`, `BridgeReport`, and `BridgeVerdict`.
- Boundary-biased input generation, reusing the stress engine's generators.
- Shrinking of mismatches to minimal inputs.
- Counting of inputs skipped because the spec overflowed the configured width.
- Crate metadata: description, README, keywords, and categories.
