# tpt-mathica-kernel

The trusted core of TPT Mathica: a small dependent type theory with universes,
normalization, and definitional equality. Every proof and every library
construction in the workspace is ultimately certified by this crate's `check`
function.

- **Package:** `tpt-mathica-kernel` (library name `tpt_mathica_kernel`)
- **Version:** 0.1.0 (see [CHANGELOG.md](CHANGELOG.md))
- **License:** MIT OR Apache-2.0

## Role in the workspace

The kernel is the trust anchor described in the project specification (spec §6).
Nothing else in the workspace is trusted to decide that a term is well typed or
that two terms are equal. Tactics, automation, the LSP, and external provers
(E, Z3, cvc5, Lean) all produce candidate terms, and only the kernel's `check`
can accept them.

The kernel depends only on `thiserror`, `hashbrown`, and `im`. It has no
knowledge of the parser, the CLI, or the database, so it can be audited in
isolation.

## What it implements

| Area | Module | Contents |
| --- | --- | --- |
| Terms | `term` | `Term` and `RcTerm`: `Var`, `Type`, `Pi`, `Lam`, `App`, inductive `Nat` / `Zero` / `Succ`, equality `Eq` / `Refl`, and primitive `Prim` terms |
| Context | `context` | `Context`, the typing environment for de Bruijn variables |
| Universes | `universe`, `level` | `Level`, cumulative and predicative universes, `universe_of` |
| Type checking | `typecheck` | `infer` and `check` |
| Normalization | `normalize` | `whnf`, `normalize`, `def_eq` |
| Substitution | crate root | `shift` and `subst` with capture-avoiding de Bruijn handling |
| Equality | `equality` | Equality type support |
| Primitives | `prim` | Primitive constants (`Prim`) and `prim_type`, which gives the type of each primitive |
| Errors | `error` | `KernelError` |
| Provenance | `provenance` | `Provenance`, the evidence behind a verdict. `is_proof` says which kinds establish a statement |

Universes are cumulative and predicative: `Type l` is a subtype of `Type m` when
`l <= m`, and the rule is applied to argument checks.

## Public API

```rust
use tpt_mathica_kernel::{check, infer, normalize, def_eq, whnf, Context, RcTerm, KernelError};
```

- `infer(ctx, term)` returns the type of a term, or a `KernelError`.
- `check(ctx, term, ty)` verifies that a term has a given type.
- `whnf` and `normalize` reduce terms to weak head normal form and full normal form.
- `def_eq(a, b)` decides definitional equality of two terms.
- `universe_of(ty)` returns the `Level` of a type.
- `denote(t)` evaluates a closed proposition to `Some(bool)`, or `None` when it cannot.
- `shift` and `subst` implement de Bruijn index arithmetic.

## Example

The surface language is handled by `tpt-mathica-elaborator`, which produces
kernel terms. Calling the kernel directly looks like this:

```rust
use tpt_mathica_kernel::{def_eq, normalize, Term};

// Build terms with the constructors in `term`, then:
// let nf = normalize(&t);
// assert!(def_eq(&nf, &expected));
```

See `tests/kernel_tests.rs` for worked examples of checking, normalization, and
rejection of ill-typed terms.

## Known limitations

- Numerals are unary `Succ` chains. Equality, hashing, drop and typing walk a
  chain in a loop, so numerals of 200 000 layers work on a 16 MB stack
  (`tests/deep_numerals.rs`). Other recursion, such as the derived `Debug` output
  and deep non-numeral terms, still needs the enlarged thread stack configured
  in `.cargo/config.toml` (`RUST_MIN_STACK`). A numeric literal node is still
  open (TODO.md, Phase 2).
- The kernel does not yet check TSTP proof steps returned by external provers.
  `tpt-mathica-automation` re-verifies printed refutations itself (`proof_check`),
  but that is not kernel certification.

## Testing

```sh
cargo test -p tpt-mathica-kernel
```

The integration tests in `tests/kernel_tests.rs` exercise checking, substitution,
and normalization. The crate is also compiled as part of
`cargo check --all-targets` for the workspace.

## Contributing

Changes to this crate affect the trust boundary. Keep the code small, keep
changes covered by tests, and record user-visible changes in
[CHANGELOG.md](CHANGELOG.md).

## License

Dual licensed under either of [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
