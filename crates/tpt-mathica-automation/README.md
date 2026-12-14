# tpt-mathica-automation

Proof automation for TPT Mathica. This crate runs three kinds of external or
third-party reasoning engines and combines their answers:

- **Equality saturation** with `egg`, for simplification.
- **Subprocess first-order ATP** (Vampire by default, E as an alternative, via TSTP output).
- **Subprocess SMT** (Z3 and cvc5 over SMT-LIB2), for arithmetic obligations.

It also hosts the structural prover (`prove`) used by the conjecture engine.

- **Package:** `tpt-mathica-automation` (library name `tpt_mathica_automation`)
- **Version:** 0.1.0 (see [CHANGELOG.md](CHANGELOG.md))
- **License:** MIT OR Apache-2.0

## Trust model

Automation results are *evidence*, not proofs. The specification (spec §6)
keeps the kernel trusted, so:

- A `Proved` answer from an external solver is never accepted on its own.
- `cross_check` runs several SMT solvers and accepts a proof only when none of them disagrees. A split between `Proved` and `Disproved` is reported as `Conflict`.
- `proof_check` re-verifies printed TSTP refutations (resolution, factoring, subsumption, demodulation). The kernel does not yet check them.

## Modules

| Module | Contents |
| --- | --- |
| `simplify` | `simplify`, equality saturation with `egg` |
| `atp` | `AtpConfig`, `AtpOutcome`, `to_tptp`, `prove_atp`, TSTP parsing (`parse_tstp`, `proof_steps`, `TstpStep`) |
| `smt` | `SmtConfig`, `SmtOutcome`, `to_smtlib`, `prove_smt`, `cross_check`, `CrossCheck` |
| `proof_check` | Re-verifies printed TSTP refutations |
| crate root | `prove`, `ProveResult`, `prove_external`, `ExternalVerdict` |

## Backends

| Backend | Configuration | Notes |
| --- | --- | --- |
| Vampire 5.1.2 | `AtpConfig::vampire_default()` | Default. Uses `TPT_VAMPIRE` or `PATH` when present, otherwise the WSL build. Typed, so it handles `$int` arithmetic. |
| E 3.2.5 in WSL | `AtpConfig::eprover_wsl()` | Built from source in WSL Ubuntu-24.04 at `/opt/eprover/install/bin/eprover`. First-order only: it cannot read `$int` or `$o`. |
| Z3 | `SmtConfig` (subprocess) | Tested against Z3 5.3.1. Nat quantifiers are guarded by `>= 0`, and nat subtraction is truncated to match the kernel. |
| cvc5 | `SmtConfig::cvc5()` | Tested against cvc5 1.5.0. Needs `--produce-models`. |

The Debian E 3.0.03 package asserts on trivial problems and is not used.

## Example

```rust
use tpt_mathica_automation::{prove, simplify};
use tpt_mathica_automation::{prove_external, AtpConfig, SmtConfig};

// let simplified = simplify(&term);
// let verdict = prove_external(&term, &AtpConfig::eprover_wsl(), &SmtConfig::cvc5());
```

External tools must be installed and on the configured path before the
subprocess tests that use them can run.

## Testing

```sh
cargo test -p tpt-mathica-automation
```

The `z3_*`, cvc5, and `eprover_in_wsl_decides_untyped_fof` tests need the
corresponding tools. The `eprover_in_wsl_decides_untyped_fof` test expects both a
Theorem verdict and a CounterSatisfiable verdict.

## License

Dual licensed under either of [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
