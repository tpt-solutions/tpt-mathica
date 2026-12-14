# TPT Mathica

A mathematical reasoning lab. It looks for counterexamples to conjectures,
checks small proofs with a trusted kernel, stress-tests business rules, and
differentially tests implementations against a specification.

It is a research and teaching tool in an early state. The command line is the
main interface, and an editor language server is available.

## Install

You need a stable Rust toolchain.

```sh
cargo install --path crates/tpt-mathica-cli        # the tpt-mathica command
cargo install --path crates/tpt-mathica-lsp        # the language server (optional)
```

To run without installing, use `cargo run -p tpt-mathica-cli -- <args>`.

The VS Code extension lives in `editors/vscode`. It needs Node.js:

```sh
cd editors/vscode && npm install && npm run build
```

Then point the extension at the server with the `tpt-mathica.serverPath`
setting if `tpt-mathica-lsp` is not on your `PATH`.

## Quickstart

Run these from the repository root.

**1. Catch a bug in an implementation.** `net` is the Lean spec. `discount_buggy`
is an implementation with a rounding error, and `discount_fixed` is the
corrected one. The `bridge` command runs both on the same inputs. (The examples
are built with `cargo build -p tpt-mathica-cli --examples`. A Python version,
`examples/discount.py`, works the same way.)

```sh
$ tpt-mathica bridge examples/discount.lean --fn net --exec target/debug/examples/discount_buggy --cases 500
net: MISMATCH with `target/debug/examples/discount_buggy`
  minimal input: qty = 2, price = 5
  spec gives 9, implementation gives 10
  first found: qty = 63, price = 16385
$ echo $?
1
$ tpt-mathica bridge examples/discount.lean --fn net --exec target/debug/examples/discount_fixed --cases 500
net: agrees with `target/debug/examples/discount_fixed` on 270 inputs, 230 skipped where the spec overflows 64-bit arithmetic
```

**2. Check a file of theorems.** Every declaration is checked, and the proof
bodies go through the kernel.

```sh
$ tpt-mathica check examples/theorems/arithmetic.tpt
  [OK]   two  (kernel-checked)
  [OK]   four  (kernel-checked)
  [OK]   two_is_two  (kernel-checked)
  [OK]   four_is_four  (kernel-checked)
  [OK]   addition  (kernel-checked)
  [OK]   division  (kernel-checked)
  [OK]   remainder  (kernel-checked)
  [OK]   every_nat_equals_itself  (kernel-checked)
```

**3. See a wrong claim rejected.** Exit status 1 means at least one check failed.

```sh
$ tpt-mathica check examples/theorems/rejected.tpt
  [FAIL] wrong_sum: `refl`: the two sides are not definitionally equal
  [FAIL] wrong_division: `refl`: the two sides are not definitionally equal
  [FAIL] not_by_refl: `refl`: the two sides are not definitionally equal
  [OK]   five
  [FAIL] stale_definition: `refl`: the two sides are not definitionally equal
```

**4. Find a counterexample to a false conjecture.**

```sh
$ tpt-mathica conjecture "forall n : nat, n + 0 = n + 1"
Searching for counterexample...
  method = bounded exhaustive enumeration (bound = 100)

Found counterexample: 0
  (native evaluation, untrusted until the kernel confirms it)

Evaluation:
  (0 = 1) is false
```

**5. Stress-test a pricing rule set.** The `no_overcharge` property fails, and
the tool gives a minimal witness.

```sh
$ tpt-mathica stress examples/discount.econ --domain econ
rules:
  conflict: rules `bulk` and `vip` disagree on `discount` at qty = 15, price = 274877906944
properties:
  [HOLDS]  discount_bounded (checked on 300 inputs, not a proof)
  [FAILS]  no_overcharge at qty = 0, price = 501 (native evaluation, untrusted until the kernel confirms it)
      first found: qty = 0, price = 70368744177664
      why: rule `bulk` (guard `(qty >= 10)` is false): does not apply
      why: rule `vip` (guard `(price > 500)` is true): applies, so discount = 25
      why: `discount` is 25, `(price * qty)` is 0
      why: claim `(discount <= (price * qty))` is false
      edge case: overflows 64-bit arithmetic at qty = 4398046511103, price = 4194305
```

**6. Solve a puzzle.**

```sh
$ tpt-mathica stress examples/knights.logic --domain logic
1 solution(s):
  A is a knight, B is a knave
```

**7. Start your own file.** `new` writes a commented starter that the matching
command accepts unchanged.

```sh
tpt-mathica new econ --out pricing.econ
tpt-mathica stress pricing.econ --domain econ
```

More examples, with expected results, are in [examples/README.md](examples/README.md).

## Commands

| Command | Purpose |
| --- | --- |
| `check <file> [--db PATH]` | Check declarations and their proofs. `--db` records them in SQLite. |
| `watch <file>` | Re-check a file on each save, printing only the verdicts that changed. |
| `conjecture <expr> [--random [N]]` | Search for a counterexample to a conjecture. |
| `mutate <expr> [--bound N] [--db PATH]` | Generate rewritten variants and classify each one. `--db` records each candidate and its verdict in the conjecture bank. |
| `bank list --db PATH` | List the conjectures recorded by `mutate --db`, with their proof, counterexample and failed-attempt counts. |
| `challenge <file> [--bound N]` | Test a claim against its assumptions and axioms. |
| `dsl <file> [--domain D]` | Translate an `econ`, `logic` or `crypto` spec and print it. |
| `stress <file> [--domain D] [--bound N] [--cases N] [--width W]` | Stress-test properties and rules. |
| `bridge <spec.lean> --fn NAME --exec "CMD" [--cases N] [--width W] [--timeout MS]` | Differentially test a Lean `def` against a command. |
| `lean import <lemmas.json> [--library PATH]` | Import Lean lemma statements. No Lean proof is accepted. |
| `lean export [--library PATH] [--out FILE]` | Write the library back in the `lean import` format. |
| `new <econ\|logic\|crypto\|theorem> [--out PATH] [--force]` | Write a commented starter file. |

Run `tpt-mathica --help` for every option.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Success: everything checked, or no counterexample was found. |
| 1 | A check failed: a declaration, a property, a spec mismatch, or two rules that conflict. |
| 2 | Usage error: bad arguments or an unknown command. |
| 3 | The check could not run: the implementation or spec could not be executed. |

Exit code 3 is separate from 1 so that CI can tell a broken setup from a real
disagreement.

## Verdicts

Results say how much they establish.

- `PROVED (bounded to N)` from `challenge`: no counterexample up to N. This is
  bounded evidence, not a general proof.
- `NO COUNTEREXAMPLE to N, not proved` from `mutate`: the same kind of evidence.
- `[OK]` from `check`: checked by the kernel. This is the strongest result.

## File formats

Four input formats are used: declarations (`check`), challenge files
(`challenge`), dialect specs (`dsl`, `stress`), and Lean lemma exports
(`lean import`). The grammar for each is in [docs/grammar.md](docs/grammar.md).

## Limits

- Kernel numerals are unary, so large numbers are slow to normalise.
- Term-mode proofs use `refl` and `fun`. Proofs by induction are not available
  in this file format yet.
- External provers (E, Vampire, Z3, cvc5) are optional and must be installed
  separately. Set `TPT_EPROVER` or `TPT_VAMPIRE` to a binary path, or put them
  on `PATH`. Tests that need them print a skip message when they are missing.
- `bridge` runs the implementation as a separate process, one call per input.
  It is slow for large case counts.
- Lean interop does not run Lean. Lean statements are only translated and
  checked for well-formedness.

## Project layout

The workspace has one crate per engine, with the `tpt-mathica-` prefix. The
main ones:

- `tpt-mathica-kernel`: the trusted kernel (dependent types, universes, equality).
- `tpt-mathica-parser` and `tpt-mathica-elaborator`: surface syntax and checking.
- `tpt-mathica-counterexample`, `tpt-mathica-conjecture`, `tpt-mathica-challenge`:
  search and classification.
- `tpt-mathica-automation`: external provers and SMT, with certificate checking.
- `tpt-mathica-dsl` and `tpt-mathica-bridge`: dialects and differential testing.
- `tpt-mathica-database`: SQLite storage, used by `check --db` and the conjecture bank.
- `tpt-mathica-lsp`: the language server.
- `tpt-mathica-playground`: a wasm build of the stress checker, for `playground/index.html`.
- `tpt-mathica-cli`: the `tpt-mathica` command.

`spec.txt` describes the design. `TODO.md` tracks what is done and what is
planned.

## Development

```sh
cargo build -p tpt-mathica-cli --examples  # the bridge test runs these binaries
cargo test -p tpt-mathica-cli            # CLI golden tests on the examples
cargo test -p tpt-mathica-kernel         # one crate at a time
```

## Licence

Dual licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE),
at your option.
