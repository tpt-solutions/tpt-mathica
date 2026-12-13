# Cookbook

Short recipes for common tasks. Each one runs from the repository root, and the
commands are the ones covered by the golden tests.

## Check a pricing rule before a release

Stress-test the rules with more cases than the default:

```sh
tpt-mathica stress examples/discount.econ --domain econ --cases 1000
```

Exit status 1 means a property failed. The output gives a minimal input. Add
the command to CI to fail the build on a new counterexample.

## Validate a cipher round trip

```sh
tpt-mathica stress examples/caesar.crypto --domain crypto --cases 500
```

`roundtrip_letters` should hold for letters. Properties that fail show the
input that breaks them.

## Prove a small lemma

Write the claim as a challenge file, with the assumptions it needs:

```sh
tpt-mathica challenge examples/challenges/identity.tpt --bound 32
```

`PROVED (bounded to 32)` means no counterexample up to 32. It is not a general
proof. For a general proof, write a declaration and check it with `check`,
using term-mode proofs (`refl`, `fun`).

## Find which assumption a claim needs

```sh
tpt-mathica challenge examples/challenges/squared.tpt --bound 8
```

`MISSING_ASSUMPTION` lists a hypothesis that would repair the claim.

## Check an implementation against its spec

Write the specification as a Lean-style `def`, then run the implementation
through `bridge`:

```sh
tpt-mathica bridge examples/discount.lean --fn net --exec "python3 examples/discount_fixed.py" --cases 500
```

On Windows, use `python` in place of `python3`.

Exit 0 means the two agree on every input compared. Exit 1 gives a minimal
disagreement. Exit 3 means the implementation could not be run, which is a setup
problem and not a result.

## Start a file for a new domain

```sh
tpt-mathica new econ --out pricing.econ
tpt-mathica stress pricing.econ --domain econ
```

`new` refuses to overwrite an existing file unless you pass `--force`.

## Record checked theorems

```sh
tpt-mathica check examples/theorems/arithmetic.tpt --db work.db
```

Each declaration and each failure is written to the SQLite file. Names are unique
per file. Re-running an unchanged file reuses its rows, and failures accumulate
as a history. If a declaration has changed since it was recorded, the run stops
with an error: use a new file, or rename the declaration.

## Import Lean statements

```sh
tpt-mathica lean import examples/lean_mathlib_sample.json --library lib.json
```

Statements are checked for well-formedness only. No Lean proof is accepted.
