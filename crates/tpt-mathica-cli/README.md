# tpt-mathica-cli

The command-line interface for TPT Mathica. It builds the `tpt-mathica` binary,
which exposes the lab's engines from one entry point. The root
[README](../../README.md) has the quickstart; this file lists the commands.

- **Package:** `tpt-mathica-cli` (binary `tpt-mathica`)
- **Version:** 0.1.0 (see [CHANGELOG.md](CHANGELOG.md))
- **License:** MIT OR Apache-2.0

## Installation

From the repository root:

```sh
cargo install --path crates/tpt-mathica-cli
```

Or run it without installing:

```sh
cargo run -p tpt-mathica-cli -- --help
```

## Commands

```text
tpt-mathica check <file> [--db PATH]
    Check declarations and their proof bodies through the kernel. Prints [OK]
    or [FAIL] for each one. --db records them in SQLite.

tpt-mathica watch <file>
    Re-check the file whenever it changes. Prints only the verdicts that changed.

tpt-mathica conjecture <expr> [--random [N]]
    Search for a counterexample. --random N uses randomized property testing
    with N cases (default 256).

tpt-mathica mutate <expr> [--bound N] [--db PATH]
    Generate and classify rewritten variants. --db records each candidate and
    its verdict in the conjecture bank.

tpt-mathica bank list --db PATH
    List the conjectures recorded by mutate --db, with their history counts.

tpt-mathica challenge <file> [--bound N]
    Challenge a claim against its assumptions and axioms.

tpt-mathica dsl <file> [--domain D]
    Translate an econ, logic or crypto spec and print it.

tpt-mathica stress <file> [--domain D] [--bound N] [--cases N] [--width W]
    Stress-test properties and rules.

tpt-mathica bridge <spec.lean> --fn NAME --exec "CMD" [--cases N] [--width W] [--timeout MS]
    Differentially test a Lean definition against an external command.

tpt-mathica lean import <lemmas.json> [--library PATH]
    Check Lean lemma statements for well-formedness and store them in a
    library. No Lean proof is accepted.

tpt-mathica lean export [--library PATH] [--out FILE]
    Write the library back out in the lean import format. Only the Lean
    statements are exported. Kernel status is local.

tpt-mathica new <econ|logic|crypto|theorem> [--out PATH] [--force]
    Write a commented starter file.
```

## Examples

```sh
tpt-mathica check examples/theorems/arithmetic.tpt --db work.db
tpt-mathica watch examples/theorems/arithmetic.tpt
tpt-mathica conjecture "forall n : nat, n + 0 = n + 1"
tpt-mathica mutate "forall n : nat, n + 0 = n" --bound 16
tpt-mathica challenge examples/challenges/identity.tpt --bound 8
tpt-mathica stress examples/discount.econ --domain econ --cases 300
tpt-mathica bridge examples/discount.lean --fn net --exec "python examples/discount_fixed.py" --cases 500
tpt-mathica lean import examples/lean_mathlib_sample.json --library lib.json
tpt-mathica new theorem --out starter.tpt
tpt-mathica mutate "forall n : nat, n + 0 = n" --bound 16 --db bank.db
tpt-mathica bank list --db bank.db
tpt-mathica lean export --library lib.json --out lemmas.json
```

[examples/README.md](../../examples/README.md) lists every example with its
expected result. [docs/grammar.md](../../docs/grammar.md) describes the file
formats.

## Exit codes

- `0`: the command completed successfully.
- `1`: a check failed: a declaration, a property, a spec mismatch, or two rules
  that conflict. A file that does not parse also exits 1.
- `2`: usage error, such as an unknown subcommand or bad arguments.
- `3`: `bridge` could not run the implementation or the spec. This is a setup
  problem, not a disagreement.

## Structure

| File | Contents |
| --- | --- |
| `src/main.rs` | Argument dispatch, `conjecture`, `mutate`, `check`, `challenge`, and the help text |
| `src/dsl_cmd.rs` | `dsl`, `stress`, and `bridge` |
| `src/lean_cmd.rs` | `lean import` and `lean export` |
| `src/new_cmd.rs` | `new` and the starter templates |
| `src/watch_cmd.rs` | `watch` |
| `src/bank_cmd.rs` | `bank list`, over the conjecture bank that `mutate --db` writes |
| `examples/discount_buggy.rs`, `examples/discount_fixed.rs` | Rust implementations of the discount spec, for `bridge` without Python. Built by `cargo build -p tpt-mathica-cli --examples` |
| `tests/golden.rs` | Golden tests for the documented examples |

Engine work runs on large-stack worker threads. The default main-thread stack on
Windows (1 MB) is too small for deep numerals (see the kernel README).

## Testing

```sh
cargo test -p tpt-mathica-cli
```

## License

Dual licensed under either of [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
