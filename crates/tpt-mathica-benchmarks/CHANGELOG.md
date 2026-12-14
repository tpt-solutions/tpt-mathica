# Changelog

All notable changes to `tpt-mathica-benchmarks` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- `benchmarks` binary with a dependency-free timing harness (spec §17).
- Kernel checking benchmark, including a re-check latency proxy.
- Kernel normalization benchmark on arithmetic terms.
- Counterexample discovery benchmark over a battery of false conjectures, reporting latency and rate against the 5-second target.
- Large-stack worker thread for deep numerals.
- Crate metadata: description, README, keywords, and categories.
- Cached recheck section, which measures re-checks through the elaborator's result cache.
