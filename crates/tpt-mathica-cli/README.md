# tpt-mathica-cli

The command-line interface for TPT Mathica. It builds the `tpt-mathica` binary,
which exposes the lab's engines (type checking, conjecture search, mutation,
challenge mode, DSL translation, stress testing, and the Lean differential
bridge) from one entry point.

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
tpt-mathica conjecture <expr> [--random [N]]
    Search for a counterexample. --random N uses randomized property testing
    with N cases (default 256).

tpt-mathica mutate <expr> [--bound N]
    Generate and classify mutants (spec §7.7, §12).

tpt-mathica check <file>
    Type-check declarations. Prints [OK] or [FAIL] for each one.

tpt-mathica challenge <file> [--bound N]
    Challenge a claim against assumptions (spec §8).

tpt-mathica dsl <file> [--domain D]
    Translate an econ, logic, or crypto spec and print it.

tpt-mathica stress <file> [--domain D] [--bound N] [--cases N] [--width W]
    Stress-test properties and rules. Exits with status 1 on failure.

tpt-mathica bridge <spec.lean> --fn NAME --exec "CMD" [--cases N] [--width W] [--timeout MS]
    Differentially test a Lean definition against an external command.
    Exits with status 1 on mismatch.
```

## Examples

```sh
tpt-mathica check path/to/declarations.decl
tpt-mathica conjecture "forall n : Nat, n + 1 > n" --random 512
tpt-mathica mutate "forall n : Nat, n + 0 = n" --bound 32
tpt-mathica challenge examples/challenges/identity.tpt --bound 32
tpt-mathica dsl examples/discount.econ --domain econ
tpt-mathica stress examples/discount.econ --domain econ --cases 1000
tpt-mathica bridge examples/discount.lean --fn net --exec "python3 examples/discount.py" --cases 500
```

The `examples/` directory at the repository root has sample inputs:

- `examples/challenges/`: challenge files, including `identity.tpt`, `edge_zero.tpt`, `squared.tpt`, and `axiom_dependent.tpt`.
- `discount.econ` and `discount.lean`, with `discount.py` and `discount_fixed.py` as implementations to compare against the Lean spec.
- `knights.logic` and `caesar.crypto`, for the logic and crypto dialects.

## Exit codes

- `0`: the command completed successfully.
- `1`: a property failed (`stress`), the implementation disagrees with the spec (`bridge`), or a file failed to parse or check.
- `2`: usage error, such as an unknown subcommand or bad arguments.

## Structure

| File | Contents |
| --- | --- |
| `src/main.rs` | Argument dispatch, `conjecture`, `mutate`, `check`, `challenge`, and the help text |
| `src/dsl_cmd.rs` | `dsl`, `stress`, and `bridge` |

Engine work runs on large-stack worker threads. The default main-thread stack on
Windows (1 MB) is too small for deep numerals (see the kernel README).

## Testing

```sh
cargo test -p tpt-mathica-cli
```

## License

Dual licensed under either of [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
