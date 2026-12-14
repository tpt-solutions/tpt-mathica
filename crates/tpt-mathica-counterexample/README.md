# tpt-mathica-counterexample

The counterexample engine. Given a claim over Nat, Bool, or small finite
domains, it searches for an assignment that falsifies it, explains the failure,
and suggests repairs. It also hosts the stress-test engine used by the CLI.

- **Package:** `tpt-mathica-counterexample` (library name `tpt_mathica_counterexample`)
- **Version:** 0.1.0 (see [CHANGELOG.md](CHANGELOG.md))
- **License:** MIT OR Apache-2.0

## Role in the workspace

The counterexample engine is the "disprove" side of the lab (spec §7.6). It is
used by:

- `tpt-mathica-conjecture`, to classify mutants as refuted.
- `tpt-mathica-challenge`, to search for models of `A and not C`.
- `tpt-mathica-bridge` and `tpt-mathica-dsl`, for evaluation and property checks.
- `tpt-mathica-cli`, for the `conjecture` and `stress` commands.

It depends on `tpt-mathica-kernel`, `tpt-mathica-parser`, and
`tpt-mathica-elaborator`, plus `proptest` for randomized search.

## Modules

| Module | Contents |
| --- | --- |
| `eval` | `Val`, `Env`, `EvalError`, `eval`, `max_for(width)`. Width-limited evaluation |
| `search` | `search`, `explain`, `SearchOutcome`, `DomValue`. Bounded exhaustive enumeration |
| `proptest` | `proptest_search` for property-based search with an optional seed |
| `repair` | `suggest_repairs` and `hypothesis_of`. Candidate repairs for a failing conjecture |
| `stress` | `StressOpts`, `VarTy`, `Assignment`, and the stress-test entry points. Boundary-biased inputs, multi-variable search, shrinking, and rule analysis |

## Search strategy

1. **Bounded exhaustive search** enumerates values over `Nat` up to a bound, over `Bool`, and over small finite types. It returns `Counterexample`, `Exhausted`, or `Unsupported`.
2. **Property-based search** draws random cases, with a configurable count and seed.
3. **Stress testing** uses boundary-biased inputs, searches several variables together, and shrinks any failure to a minimal input. Each failing property is explained: the guard value of each rule, which rule applies, and the value each rule sets.

Arithmetic is evaluated at a bit width set by the caller (`--width` on the CLI).
Inputs where an expression overflows that width are not counted as counterexamples.

The crate also builds for `wasm32-unknown-unknown`. There `getrandom` uses its
`wasm_js` backend, and the browser playground uses the stress engine through
`tpt-mathica-dsl`.

## Example

```rust
use tpt_mathica_counterexample::{search, explain, SearchOutcome};

// let outcome = search(&term, 32);
// if let SearchOutcome::Counterexample(values) = outcome {
//     println!("{}", explain(&term, &values).unwrap_or_default());
// }
```

Command-line use goes through the `tpt-mathica` binary (crate `tpt-mathica-cli`):

```sh
tpt-mathica conjecture "forall n : Nat, n + 1 > n" --random 512
tpt-mathica stress examples/discount.econ --domain econ --cases 1000
```

## Testing

```sh
cargo test -p tpt-mathica-counterexample
```

The `tests/` directory holds integration tests, including `div_mod.rs`, which
covers division and modulus edge cases.

## License

Dual licensed under either of [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
