# Changelog

All notable changes to `tpt-mathica-playground` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
This crate is not published.

## [Unreleased]

### Added

- `tpt-mathica-playground`, a `cdylib` with a C ABI: `tm_alloc`, `tm_free`, and `tm_stress`.
- `tm_stress` returns a status byte, a length, and the report text from `dsl::report::stress_text`.
- Native unit tests for the dispatch: a failing econ spec, a puzzle, an unknown dialect, and a parse error.
- Node tests in `playground/test/` for the wasm exports, run by CI.
- Browser page `playground/index.html`, which shows each result with its trust label.
