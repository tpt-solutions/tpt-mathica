# tpt-mathica-lean-interop

Interoperability between Lean 4 and TPT Mathica (spec §12 Phase 8, TODO Phase 10).
The crate is the boundary where Lean material enters and leaves the system.
It does not give Lean any authority over what is accepted.

- **Package:** `tpt-mathica-lean-interop` (library name `tpt_mathica_lean_interop`)
- **Version:** 0.1.0 (see [CHANGELOG.md](CHANGELOG.md))
- **License:** MIT OR Apache-2.0

## Trust boundary

Following spec §6, a Lean proof is never accepted until the trusted Rust kernel
verifies it. Two consequences follow:

- Every oracle suggestion is marked `kernel_checked = false`.
- An imported lemma records how far the kernel got in checking it, through `VerificationStatus`.

## Capabilities

### 1. Export and import format (`format`)

A versioned JSON format for selected Mathlib lemmas, with the identifier
`tpt-mathica-lean/1`.

- `LeanLemma` and `LeanLemmaSet` describe lemmas and batches of them.
- `ImportedLemma` is a lemma after import, with its verification status.
- `Library` is the on-disk collection of imported lemmas.
- `VerificationStatus` records how far checking got.

### 2. Lean as an external oracle (`oracle`)

`LeanOracle` runs Lean as a subprocess to suggest proofs. Results come back as
`OracleOutcome` values carrying `OracleSuggestion`s. None of them are trusted
until the kernel checks them.

### 3. Statement translation (`translate`)

`lean_to_exp` converts a Lean statement into the surface `Exp` used by
`tpt-mathica-parser`. This lets the kernel check that the statement is a
well-formed proposition. The translator is best-effort. It reports
`LeanTranslateError` for constructs it does not cover.

`try_surface` is the forgiving variant: it returns `None` instead of an error.

## Example

```rust
use tpt_mathica_lean_interop::{lean_to_exp, try_surface};

let stmt = "forall n : Nat, n + 0 = n";
match lean_to_exp(stmt) {
    Ok(exp) => println!("translated: {exp:?}"),
    Err(e) => eprintln!("not translatable: {e:?}"),
}

let maybe = try_surface(stmt);
```

## Sample data

`examples/lean_mathlib_sample.json` is a sample export in the `tpt-mathica-lean/1`
format. The CLI reads it with `tpt-mathica lean import`, and writes the library
back out in the same format with `tpt-mathica lean export`. Only the Lean
statements are exported. Kernel status stays local.

## Testing

```sh
cargo test -p tpt-mathica-lean-interop
```

Tests cover format round-tripping, including a check that the format identifier
is preserved.

## License

Dual licensed under either of [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
