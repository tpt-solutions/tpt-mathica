# Changelog

All notable changes to `tpt-mathica-cli` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- `tpt-mathica` binary with a command dispatcher and `--help`.
- `check` to type-check declaration files.
- `conjecture` to search for counterexamples, with `--random N` for property testing.
- `mutate` to generate and classify mutants, with `--bound N`.
- `challenge` to classify a claim against its assumptions, with `--bound N`.
- `dsl` to translate econ, logic, and crypto specs, with `--domain D`.
- `stress` to stress-test properties and rules, with `--domain`, `--bound`, `--cases`, and `--width`. Exits with status 1 on failure.
- `bridge` to differentially test a Lean definition against an external command, with `--fn`, `--exec`, `--cases`, `--width`, and `--timeout`. Exits with status 1 on mismatch.
- Large-stack worker thread for deep numeral recursion.
- Crate metadata: description, README, keywords, and categories.
- `watch <file>`: re-checks on save and prints only the verdicts that changed, reporting removed declarations.
- `bank list --db PATH`, and `mutate --db PATH` records each candidate in the conjecture bank with its history.
- `lean export [--library PATH] [--out FILE]`, which writes the library back in the `lean import` format.
- `check --db PATH` records declarations and failures in SQLite. An unchanged file reuses its rows.
- `lean import`, `new`, and exit codes 0 to 3, all listed by `--help`.
- Python-free bridge pair, `discount_buggy` and `discount_fixed`, built as Rust examples with `cargo build -p tpt-mathica-cli --examples`.
- Each result is labelled with how it was obtained: kernel-checked, bounded search, certified structural proof, or untrusted native evaluation.
- `conjecture` lists surviving rewritten variants when no repair is found.

### Changed

- `check` runs through the shared checker, so proof bodies go through the kernel. Before, it ignored proofs.
- `bridge` exits 3 when the implementation or spec cannot run, which is separate from exit 1 for a real mismatch.
- `stress` exits 1 when two rules disagree on an input.
- `stress` explains each failing property: the rules that bear on the minimal input and the value each sets.
- `mutate` reports bounded-only survivors as `NO COUNTEREXAMPLE`, not `UNKNOWN`.
- The stress report text moved into `tpt-mathica-dsl`. Its output is unchanged.

### Fixed

- Unused workspace dependencies removed.
- The golden bridge test needs the `discount_*` example binaries. CI builds them before the golden and workspace test jobs.
