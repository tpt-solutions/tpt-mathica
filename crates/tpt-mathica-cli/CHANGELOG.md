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
