# tpt-mathica-elaborator

Elaboration: turns surface-syntax expressions (`Exp`) into trusted-kernel terms
(`RcTerm`) with correct de Bruijn indices. It also checks whole declaration
programs and provides helpers for the counterexample engine.

- **Package:** `tpt-mathica-elaborator` (library name `tpt_mathica_elaborator`)
- **Version:** 0.1.0 (see [CHANGELOG.md](CHANGELOG.md))
- **License:** MIT OR Apache-2.0

## Role in the workspace

Elaboration is the bridge between the parser and the kernel:

```text
parser (Exp, Decl) -> elaborator -> kernel (RcTerm, check)
```

Definitions are inlined during elaboration. When a definition changes, every
theorem that depends on it changes too, which is what lets `tpt-mathica-lsp`
blame the right declaration during proof repair.

The crate depends on `tpt-mathica-kernel` and `tpt-mathica-parser`.

## Public API

| Function | Purpose |
| --- | --- |
| `elaborate(exp)` | Convert one `Exp` into an `RcTerm` |
| `elaborate_decl(decl)` | Convert one declaration |
| `elaborate_with(defs, exp)` | Elaborate with a set of previously elaborated definitions in scope |
| `check_program(src)` | Parse, elaborate, and kernel-check a whole source file. Returns each declaration with its `Result` |
| `check_theorem_body(...)` | Check a theorem's proof term against its statement |
| `to_prop(t)` | Convert a boolean-valued term into a proposition |
| `Checker` | Checks a program incrementally, reusing cached results from earlier runs |

## Caching

`Checker` keeps each theorem's and conjecture's result, keyed by its text and by
the earlier definitions whose names it mentions. An edit rechecks only the
declarations it can affect. The cache clears above 4096 entries. `watch` and the
language server keep one `Checker` between runs to use it.

`tests/incremental.rs` checks cached answers against a fresh `check_program`.

## Example

```rust
use tpt_mathica_elaborator::check_program;

let src = "definition two : nat := 2\n\
           theorem t : two = 2 := refl\n";

match check_program(src) {
    Ok(results) => {
        for (name, outcome) in results {
            match outcome {
                Ok(()) => println!("{name}: ok"),
                Err(e) => println!("{name}: {e}"),
            }
        }
    }
    Err(e) => eprintln!("parse error: {e}"),
}
```

Boolean equalities such as `a = b` on `nat` are read as kernel `Eq Nat a b`.

## Testing

```sh
cargo test -p tpt-mathica-elaborator
```

The unit tests cover de Bruijn index correctness, delta unfolding of definitions,
and the theorem-body checks used by proof repair.

## License

Dual licensed under either of [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
