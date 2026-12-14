# tpt-mathica-benchmarks

A timing harness for the core engines, implementing the performance measurements
in spec §17. It has no dependencies beyond the workspace crates, so it reports
wall-clock numbers without pulling in a benchmarking framework.

- **Package:** `tpt-mathica-benchmarks` (binary `benchmarks`, not published)
- **Version:** 0.1.0 (see [CHANGELOG.md](CHANGELOG.md))
- **License:** MIT OR Apache-2.0

## What it measures

1. **Kernel checking speed**, and a cached recheck section that measures re-checks through the elaborator's result cache.
2. **Kernel normalization speed** on arithmetic terms.
3. **Counterexample discovery latency and rate** on a battery of false conjectures. The spec target is under 5 seconds for 80% of small cases.

## Running

```sh
cargo run -p tpt-mathica-benchmarks --release
```

Always use `--release`. Debug timings are not meaningful. The harness runs its
work on a large-stack thread, because kernel numerals are unary `Succ` chains
and deep terms need the stack (see the kernel README).

## Interpreting results

- Compare runs on the same machine and under the same load. Wall-clock numbers
  on a laptop vary with power state and background work.
- The counterexample battery reports how many cases average more than 50 ms, judged against the spec target of under 5 seconds for 80% of small cases.

## Adding a benchmark

Add the measurement to `src/main.rs` alongside the existing ones. Keep inputs
deterministic so results compare across runs.

## License

Dual licensed under either of [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
