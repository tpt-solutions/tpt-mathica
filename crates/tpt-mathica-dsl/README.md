# tpt-mathica-dsl

A translator for small domain-specific languages. Each dialect is compiled to the
surface syntax (`tpt-mathica-parser`'s `Exp`) that the counterexample engine and
the kernel already understand, so a domain specification becomes ordinary
conjectures, properties, or constraints.

- **Package:** `tpt-mathica-dsl` (library name `tpt_mathica_dsl`)
- **Version:** 0.1.0 (see [CHANGELOG.md](CHANGELOG.md))
- **License:** MIT OR Apache-2.0

## The shared core

Every dialect uses one line-oriented core:

```text
var qty, price : nat          -- declare quantified variables
let total = price * qty       -- inlined wherever it is used
def f(x, y) = x + y           -- function, called by juxtaposition: f a b
rule bulk : qty >= 10 => discount = 10   -- guard => target = expression
property name : claim         -- a claim over the declared variables
```

Dialects differ in vocabulary and in what a `Spec` means.

## Dialects

| Dialect | Extension | Output |
| --- | --- | --- |
| `econ` | `.econ` | Properties over the core, such as pricing and discount rules |
| `crypto` | `.crypto` | Properties over the core, such as a toy Caesar cipher over a 26-letter alphabet |
| `logic` | `.logic` | Constraints (knights and knaves), which are solved rather than falsified |

`dialect(name)` returns a boxed `Dialect` for a name. `dialect_for_extension`
maps a file extension to a dialect name. `Dialect` is the trait each dialect
implements.

## Types

- `Spec` is a translated specification: its variables, rules, and properties.
- `Property` is one named claim.
- `DslError` reports a line and message for a malformed spec.
- `target_of(effect)` finds the assigned target in a rule's effect.
- `Econ`, `Crypto`, and `Logic` are the three dialect types.
- `report::stress_text` renders a stress report: the rules, `[HOLDS]`, `[FAILS]` and `[UNKNOWN]` lines, `why:` explanations, edge cases, and puzzle solutions. It returns the text and a failed flag, which is set when a property fails or two rules conflict. The CLI and the browser playground both use it.

## Example

`examples/discount.econ` is an economics spec. Translate it with the CLI:

```sh
tpt-mathica dsl examples/discount.econ --domain econ
```

From Rust:

```rust
use tpt_mathica_dsl::{dialect, dialect_for_extension};

let name = dialect_for_extension("econ").expect("known extension");
let d = dialect(name).expect("known dialect");
```

For logic puzzles, `logic::solve(&spec)` returns the satisfying assignments.
See `examples/knights.logic`.

## Testing

```sh
cargo test -p tpt-mathica-dsl
```

`tests/dialects.rs` covers each dialect's translation.

## License

Dual licensed under either of [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
