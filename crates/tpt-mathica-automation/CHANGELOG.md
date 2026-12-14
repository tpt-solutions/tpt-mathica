# Changelog

All notable changes to `tpt-mathica-automation` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- `simplify`: equality saturation with `egg`.
- `prove` and `ProveResult`: the structural prover used by the conjecture engine.
- `AtpConfig`, `AtpOutcome`, and `prove_atp`: subprocess ATP integration with SZS verdict parsing.
- `to_tptp`: translation of nat-arithmetic obligations to untyped FOF, with `>= 0` guards and refusal of truncating subtraction.
- TSTP import: `parse_tstp`, `proof_steps`, and `TstpStep`, tested on E-style fixtures.
- `AtpConfig::eprover_wsl()`, running E 3.2.5 inside WSL end to end.
- `SmtConfig`, `SmtOutcome`, `to_smtlib`, and `prove_smt` for SMT-LIB2 subprocess solving.
- `SmtConfig::cvc5()`.
- `cross_check` and `CrossCheck`, which report a `Conflict` on a Proved/Disproved split.
- `prove_external` and `ExternalVerdict`, combining the ATP and SMT paths.
- Crate metadata: description, README, keywords, and categories.

- `TPT_EPROVER` and `TPT_VAMPIRE` set the prover binary path. Otherwise the prover is found on `PATH`, then in the WSL build.
- `proof_check` re-verifies printed TSTP refutations (resolution, factoring, subsumption, demodulation).

### Changed

- Prover tests print a skip message and pass when no prover is installed.

### Fixed

- Clippy warnings removed, so `cargo clippy --workspace --all-targets -- -D warnings` passes.

### Notes

- TSTP steps are not yet checked by `tpt-mathica-kernel`.
- A typed first-order prover (Vampire) for arithmetic obligations is not yet integrated.
