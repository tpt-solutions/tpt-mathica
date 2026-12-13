# Changelog

All notable changes to `tpt-mathica-conjecture` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- `mutate` and `Mutant`, which generate single-edit mutants of a conjecture.
- `MutationRule` with operator swaps, constant generalization, and hypothesis add and remove.
- `run`, which classifies each mutant as proved, refuted, or unknown within a bound.
- `Verdict`, `Candidate`, and `Report` types for presenting results.
- Wiring of mutations through the automation prover and the counterexample search.
- Crate metadata: description, README, keywords, and categories.
