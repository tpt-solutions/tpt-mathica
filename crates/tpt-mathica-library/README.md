# tpt-mathica-library

The small math library for TPT Mathica (spec §7.2, Phase 8). It provides the
foundational types and structures, built from and checked by the trusted kernel:

- Types: `Nat`, `Bool`, `List`, and `Fin`.
- Logical connectives and quantifiers: `Eq`, `And`, `Or`, `Not`, `Exists`, and `Forall`.
- Algebraic structures: `Monoid`, `Group`, and `Ring`.
- Core functions on lists: `append`, `length`, `map`, and `rev`, plus `add` on `Nat`.

- **Package:** `tpt-mathica-library` (library name `tpt_mathica_library`)
- **Version:** 0.1.0 (see [CHANGELOG.md](CHANGELOG.md))
- **License:** MIT OR Apache-2.0

## Design

Every item is an `RcTerm` built with the kernel's constructors. Nothing here is
trusted on its own: the structures are checked by the kernel's `check`, and the
test `structures_are_types` confirms that they are well-formed types.

Universes are cumulative and predicative. `Sigma` lives at `Type 1`.

The crate depends only on `tpt-mathica-kernel`.

## API

Constructors for literals and basic types:

| Function | Produces |
| --- | --- |
| `nat(n)` | The natural number literal `n` |
| `prop_bool(b)` | A boolean proposition |
| `nat_type()`, `bool_type()` | The types `Nat` and `Bool` |
| `list_type(a)`, `fin_type(n)` | `List a` and `Fin n` |

Logical connectives and quantifiers:

| Function | Produces |
| --- | --- |
| `equal(ty, lhs, rhs)` | `Eq ty lhs rhs` |
| `and(p, q)`, `or(a, b)`, `not(a)` | Conjunction, disjunction, negation |
| `exists(a_ty, b_ty)`, `forall(a_ty, b_ty)` | Quantified types |

Structures and functions:

| Function | Produces |
| --- | --- |
| `monoid_type()`, `group_type()`, `ring_type()` | The algebraic structure types |
| `append_term()`, `length_term()`, `map_term()`, `rev_term()` | List functions |
| `add_term()` | Addition on `Nat` |

`Binder` describes a binder when constructing quantified terms.

## Example

```rust
use tpt_mathica_library::{equal, nat, nat_type};

// The proposition 2 = 2 over Nat, as a kernel term. Pass it to
// tpt_mathica_kernel::check to certify it.
let statement = equal(nat_type(), nat(2), nat(2));
```

## Testing

```sh
cargo test -p tpt-mathica-library
```

## License

Dual licensed under either of [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
