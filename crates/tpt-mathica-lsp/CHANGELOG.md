# Changelog

All notable changes to `tpt-mathica-lsp` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Language Server Protocol backend `Backend`, built on `tower-lsp`, served over stdio by `run_stdio`.
- Diagnostics with `Diag` and `Severity`, from `analyze`.
- Goal state display through `DeclInfo` and `Analysis`.
- Hover handling for declarations. It has no direct unit test yet.
- Proof repair: `repair` detects theorems broken by a definition change and suggests fixes, blaming the changed definition transitively (spec §9.3).
- Position and range utilities for converting between byte offsets and LSP positions.
- Crate metadata: description, README, keywords, and categories.
- `tpt-mathica-lsp` binary. It runs the server on a large-stack thread, since the kernel recurses deeply on unary numerals. Editors can now start the server.
- The server keeps one `Checker` between runs, so re-checks use the theorem result cache.
