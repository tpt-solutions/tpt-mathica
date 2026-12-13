# Changelog

All notable changes to `tpt-mathica-tactics` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- `Named` name-based proof representation, with `to_kernel` and `from_kernel` conversions.
- `Goal`, `ProofState`, `TacticResult`, and the `Tactic` trait.
- Tactics `intro`, `exact`, `apply`, and `assumption`.
- Tactics `rewrite`, `induction`, `cases`, and `split`.
- Helpers `named_def_eq`, `replace`, and `subst_name`.
- Crate metadata: description, README, keywords, and categories.
