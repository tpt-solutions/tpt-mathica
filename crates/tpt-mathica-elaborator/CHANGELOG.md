# Changelog

All notable changes to `tpt-mathica-elaborator` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- `elaborate` and `elaborate_decl`, which convert surface syntax into kernel terms with correct de Bruijn indices.
- `elaborate_with` for elaboration in a context of earlier definitions.
- `check_program` for parsing, elaborating, and kernel-checking a source file.
- `check_theorem_body` for checking term-mode proofs (`fun`, `refl`, and expressions).
- Delta unfolding: definition bodies are inlined, so changing a definition affects dependent proofs.
- `to_prop` for turning boolean terms into propositions.
- Crate metadata: description, README, keywords, and categories.
- Result cache for theorems and conjectures, keyed by their text and by the earlier definitions whose names they mention. An edit rechecks only the declarations it can affect. The cache clears above 4096 entries.
- `tests/incremental.rs`, which checks cached answers against a fresh `check_program`.

### Changed

- `check_program` returns a named `CheckResults` type.
