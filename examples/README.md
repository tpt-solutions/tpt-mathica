# Examples

Every command below runs from the repository root. Exit codes follow the
root README: 0 success, 1 a check failed, 2 usage error, 3 could not run.

## Theorems (`check`)

| File | Command | Expected |
| --- | --- | --- |
| `theorems/arithmetic.tpt` | `tpt-mathica check examples/theorems/arithmetic.tpt` | every line `[OK]`, exit 0 |
| `theorems/rejected.tpt` | `tpt-mathica check examples/theorems/rejected.tpt` | `[FAIL]` on each wrong claim, exit 1 |

`rejected.tpt` is intentionally wrong. It shows the checker catching a false
equality, a bad proof of a true-looking statement, and a definition used
against its stated value.

## Pricing rules (`econ`)

| File | Command | What it shows |
| --- | --- | --- |
| `discount.econ` | `tpt-mathica stress examples/discount.econ --domain econ` | `no_overcharge` fails with a minimal witness; two rules conflict |
| `discount.econ` | `tpt-mathica dsl examples/discount.econ` | the rules, printed back in normalised form |

## Domain packs (`econ`)

Tax brackets, unit conversion and shift pay, each with a correct file and a buggy twin. See [packs/README.md](packs/README.md).

```
tpt-mathica stress examples/packs/tax_brackets_buggy.econ   # exit 1: rules conflict at income = 10000
tpt-mathica stress examples/packs/unit_conversion_buggy.econ # exit 1: [FAILS] never_overstates at cm = 1
```

## Knights and knaves (`logic`)

| File | Command | Expected |
| --- | --- | --- |
| `knights.logic` | `tpt-mathica stress examples/knights.logic --domain logic` | `A is a knight, B is a knave` |

## Ciphers (`crypto`)

| File | Command | What it shows |
| --- | --- | --- |
| `caesar.crypto` | `tpt-mathica stress examples/caesar.crypto --domain crypto` | `roundtrip_letters` holds; `roundtrip_all` and `bad_inverse` fail |

## Differential testing (`bridge`)

`discount.py` is an intentionally wrong implementation of the rule in
`discount.lean`. `discount_fixed.py` is the corrected version.

```sh
tpt-mathica bridge examples/discount.lean --fn net --exec "python3 examples/discount.py" --cases 500
tpt-mathica bridge examples/discount.lean --fn net --exec "python3 examples/discount_fixed.py" --cases 500
```

On Windows use `python`, which is the Python launcher name that works there;
on Linux and macOS use `python3`. (On Windows `python3` is often a Store alias
that does not run, and it is reported as exit 3.)

Python-free: the same pair is built as Rust examples, so no interpreter is needed.

```sh
cargo build -p tpt-mathica-cli --examples
tpt-mathica bridge examples/discount.lean --fn net --exec target/debug/examples/discount_buggy --cases 500
tpt-mathica bridge examples/discount.lean --fn net --exec target/debug/examples/discount_fixed --cases 500
```

The first run reports a `MISMATCH` with a minimal input, `qty = 2, price = 5`, where
the spec gives 9 and the implementation gives 10 (exit 1). The second agrees on
every compared input (exit 0). A missing interpreter is reported as a failure to
run (exit 3), not as a mismatch.

## Challenges (`challenge`)

| File | Command | Verdict |
| --- | --- | --- |
| `challenges/identity.tpt` | `tpt-mathica challenge examples/challenges/identity.tpt --bound 8` | `PROVED (bounded to 8)` |
| `challenges/squared.tpt` | `tpt-mathica challenge examples/challenges/squared.tpt --bound 8` | `MISSING_ASSUMPTION` |
| `challenges/edge_zero.tpt` | `tpt-mathica challenge examples/challenges/edge_zero.tpt --bound 8` | `EDGE_CASE_FAILURE` |
| `challenges/axiom_dependent.tpt` | `tpt-mathica challenge examples/challenges/axiom_dependent.tpt --bound 8` | `AXIOM_DEPENDENT` |

`PROVED` from `challenge` means no counterexample up to the bound. It is not a
general proof. See [docs/grammar.md](../docs/grammar.md) for the file format.

## Lean lemmas (`lean import`)

```sh
tpt-mathica lean import examples/lean_mathlib_sample.json --library lib.json
```

All three sample statements are well-formed. No Lean proof is accepted.
