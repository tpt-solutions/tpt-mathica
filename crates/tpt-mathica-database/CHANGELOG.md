# Changelog

All notable changes to `tpt-mathica-database` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- SQLite schema for theorems, definitions, proofs, counterexamples, failed attempts, and dependencies (spec §7.8).
- Types `Object`, `ObjectKind`, `Proof`, `ProofMethod`, `Counterexample`, `FailedAttempt`, and `Db`.
- `DatabaseError` for storage and serialization failures.
- Bundled SQLite through `rusqlite`, with no system dependency.
- Storage of tags, notation, examples, and formalization metadata.
- Crate metadata: description, README, keywords, and categories.

### Changed

- The `from_str` helpers are renamed `from_name`, so they no longer shadow the `FromStr` trait.
