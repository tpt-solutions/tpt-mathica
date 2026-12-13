# Changelog

All notable changes to `tpt-mathica-dsl` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Shared line-oriented core: `var`, `let`, `def`, `rule`, and `property` declarations.
- `Dialect` trait, `dialect(name)`, and `dialect_for_extension`.
- `econ` dialect (`Econ`) producing properties over the core.
- `crypto` dialect (`Crypto`) producing properties over the core.
- `logic` dialect (`Logic`) producing constraints, with `solve` returning satisfying assignments.
- `Spec`, `Property`, `DslError`, and `target_of`.
- Integration tests in `tests/dialects.rs`.
- Crate metadata: description, README, keywords, and categories.
