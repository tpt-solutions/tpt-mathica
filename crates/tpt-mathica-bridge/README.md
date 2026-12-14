# tpt-mathica-bridge

The numeric bridge. It connects a Lean-style executable specification to real
code and reports where the two disagree. The specification is a set of
single-line `def`s over `Nat`, such as:

```lean
def net (qty : Nat) (price : Nat) : Nat := price * qty - price * qty / 10
```

The bridge evaluates the spec with its own width-limited evaluator, runs the
implementation on the same inputs, compares the results, and shrinks any
mismatch to a minimal input.

- **Package:** `tpt-mathica-bridge` (library name `tpt_mathica_bridge`)
- **Version:** 0.1.0 (see [CHANGELOG.md](CHANGELOG.md))
- **License:** MIT OR Apache-2.0

## Trust model

The spec evaluator is **untrusted** and width-limited. A disagreement is a
finding to investigate, not a verdict about either side. Inputs where the spec
overflows the configured width are skipped and counted, because the spec's
arithmetic is not defined there.

## Modules

| Module | Contents |
| --- | --- |
| `spec` | `parse_defs` and `SpecFn`. Parses single-line `def`s over `Nat` |
| `exec` | The `Executable` trait, `ClosureExec` and `CommandExec` implementations, `ExecError`, and `parse_output` |
| `diff` | `differential`, `BridgeOpts`, `BridgeReport`, and `BridgeVerdict`. Input generation, comparison, and shrinking |

## Implementations

Anything that implements `Executable` can be the implementation under test. The
trait has one method, `call(&self, args: &[u128]) -> Result<Val, ExecError>`.

- `ClosureExec` wraps an in-process Rust closure.
- `CommandExec` runs an external command. The command receives the inputs and
  writes its result to stdout, which `parse_output` reads.

## Options

`BridgeOpts` implements `Default`. Its fields include `cases`, the maximum
number of input vectors to try (default 500), and the bit width used for the
spec's arithmetic.

Inputs come from the stress engine's boundary-biased generators, so edge values
are tried early.

## Example

```rust
use tpt_mathica_bridge::{differential, parse_defs, BridgeOpts, ClosureExec};

let defs = parse_defs(
    "def net (qty : Nat) (price : Nat) : Nat := price * qty - price * qty / 10",
)?;
let spec = &defs[0];

// Wrap the Rust implementation under test in a ClosureExec.
// let imp = ClosureExec(|args: &[u128]| /* ... */);

// let report = differential(spec, &imp, &BridgeOpts::default());
```

From the command line, see `tpt-mathica bridge` in [the CLI crate](../tpt-mathica-cli/README.md).
The `examples/discount.lean` spec comes with a Rust pair, `discount_buggy` and
`discount_fixed`, and a Python pair, `discount.py` and `discount_fixed.py`. The Rust
pair is built with `cargo build -p tpt-mathica-cli --examples` and needs no
interpreter.

## Testing

```sh
cargo test -p tpt-mathica-bridge
```

## License

Dual licensed under either of [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
