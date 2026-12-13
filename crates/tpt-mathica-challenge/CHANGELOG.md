# Changelog

All notable changes to `tpt-mathica-challenge` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Challenge file parser `parse_challenge`, with variable declarations, assumptions, and a claim.
- `run`, a bounded exhaustive search that classifies a challenge.
- Output categories `PROVED`, `DISPROVED`, `MISSING_ASSUMPTION`, `EDGE_CASE_FAILURE`, `AXIOM_DEPENDENT`, `INDEPENDENT`, and `UNKNOWN`.
- Missing-assumption detection.
- Edge-case failure detection, including empty structures and characteristic 2.
- Axiom-dependency reporting.
- Types `Domain`, `VarDecl`, `Challenge`, `Model`, `Verdict`, and `Report`.
- Crate metadata: description, README, keywords, and categories.
