# Changelog

All notable changes to `tpt-mathica-kernel` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Simple typed lambda calculus with `Var`, `Type`, `Pi`, `Lam`, and `App`, using de Bruijn indices.
- Capture-avoiding `shift` and `subst`, and normalization via `whnf` and `normalize`.
- Dependent Pi types.
- Inductive `Nat` with `Zero` and `Succ`.
- Equality type with `Refl`, and `def_eq` for definitional equality.
- Predicative, cumulative universes with `Level` and `universe_of`.
- Type inference and checking through `infer` and `check`.
- `denote` for evaluating closed propositions.
- `KernelError` for structured failure reporting.
- Integration tests in `tests/kernel_tests.rs`.
- Crate metadata: description, README, keywords, and categories.
- `Provenance`, the evidence behind a verdict: kernel-checked, structural proof, certified or uncertified external proof, bounded search, sampled inputs, or native evaluation. `is_proof` says which ones establish a statement.

### Changed

- Numeral equality, hashing, drop, and typing walk unary `Succ` chains in a loop. A 200,000-layer numeral no longer overflows a 16 MB stack. Ill-typed chains still report `InvalidSucc`.
- `Succ` spines are unwound with `while let`.
