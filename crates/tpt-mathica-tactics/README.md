# tpt-mathica-tactics

The tactic layer for constructing kernel proofs, either interactively or from
automation. Proofs are built in a name-based representation and converted to
trusted-kernel de Bruijn terms only at the end, where the kernel certifies them.

- **Package:** `tpt-mathica-tactics` (library name `tpt_mathica_tactics`)
- **Version:** 0.1.0 (see [CHANGELOG.md](CHANGELOG.md))
- **License:** MIT OR Apache-2.0

## Role in the workspace

Tactics sit above the kernel and below the user interface and automation:

```text
CLI / LSP / automation -> tactics (ProofState) -> to_kernel -> kernel::check
```

A tactic can be wrong without making the system unsound. Every proof that
reaches the end of a `ProofState` still has to pass the kernel's `check`. The
crate depends only on `tpt-mathica-kernel`.

## Core types

- `Named` is the name-based term representation used while a proof is being
  built. `to_kernel` and `from_kernel` convert between it and `RcTerm`.
- `Goal` is one open proof obligation, with its local assumptions.
- `ProofState` tracks the open goals and the metavariable holes.
- `TacticResult` is the outcome of running a tactic.
- `Tactic` is the trait that every tactic implements.

## Standard tactics

| Tactic | Type | Effect |
| --- | --- | --- |
| `intro(name)` | `Intro` | Introduce a binder into the local context |
| `exact(term)` | `Exact` | Close the goal with a given term |
| `apply(term)` | `Apply` | Reduce the goal using a lemma or function |
| `assumption` | `Assumption` | Close the goal with a matching local hypothesis |
| `rewrite(name)` | `Rewrite` | Rewrite the goal using an equation |
| `induction` | `Induction` | Split a goal into base and step cases |
| `cases(name)` | `Cases` | Case analysis on a hypothesis |
| `split` | `Split` | Split a conjunction into two goals |

Helpers `named_def_eq`, `replace`, and `subst_name` support rewriting and
definitional comparison on `Named` terms.

## Example

```rust
use tpt_mathica_tactics::{Intro, ProofState, Tactic};

// Build a ProofState for a goal, then apply tactics in order.
// Each tactic implements the `Tactic` trait; see state.rs for its method signature.
```

## Testing

```sh
cargo test -p tpt-mathica-tactics
```

## License

Dual licensed under either of [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
