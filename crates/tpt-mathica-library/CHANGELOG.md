# Changelog

All notable changes to `tpt-mathica-library` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Basic types `Nat`, `Bool`, `List`, and `Fin`, with constructors for literals and types.
- Logical connectives and quantifiers `Eq`, `And`, `Or`, `Not`, `Exists`, and `Forall`.
- Algebraic structures `Monoid`, `Group`, and `Ring`, checked as types by the kernel.
- List functions `append`, `length`, `map`, and `rev`, and `add` on `Nat`.
- `Binder` for constructing quantified terms.
- Cumulative, predicative universe placement (`Sigma` at `Type 1`).
- Crate metadata: description, README, keywords, and categories.
