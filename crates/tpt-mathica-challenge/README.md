# tpt-mathica-challenge

"Challenge Existing Math" mode (spec §8). Given a set of assumptions `A` and a
claim `C` over explicitly declared variables, it classifies the claim into one of
the spec's output categories.

- **Package:** `tpt-mathica-challenge` (library name `tpt_mathica_challenge`)
- **Version:** 0.1.0 (see [CHANGELOG.md](CHANGELOG.md))
- **License:** MIT OR Apache-2.0

## Output categories

Every run ends in one of these verdicts (`Verdict`):

| Verdict | Meaning |
| --- | --- |
| `PROVED` | The claim holds for every assignment that satisfies the assumptions, within the search bound |
| `DISPROVED` | The claim fails for some assignment that satisfies the assumptions |
| `MISSING_ASSUMPTION` | The claim fails in cases that an additional assumption would exclude |
| `EDGE_CASE_FAILURE` | The claim fails only at a degenerate case, such as zero or an empty structure |
| `AXIOM_DEPENDENT` | The claim depends on an axiom, and the report records that dependency |
| `INDEPENDENT` | Neither the claim nor its negation follows from the assumptions within the bound |
| `UNKNOWN` | The lab cannot decide within its bound |

Because the search is bounded, a `PROVED` verdict is evidence over the searched
domain. It is not a kernel-checked proof. Use the kernel and the tactic layer for
that. The CLI prints `PROVED (bounded to N)` and a `PROVENANCE` line taken from the
shared `Provenance` type.

A missing-assumption repair must leave at least one case that satisfies every
assumption. Without that rule, a vacuous candidate such as `n > 8` at bound 8
would "repair" a false claim. Lines starting with `--` or `//` are comments in
challenge files.

## Challenge files

A challenge file has a `variables:` section with declarations such as `n : nat`,
and a `claim:` section. Assumptions are listed in their own section. The
challenge in `examples/challenges/identity.tpt` is:

```text
variables:
  n : nat

claim:
  n + 0 = n
```

The assumptions and claim are quantifier-free propositions over those variables.
They use arithmetic and order comparisons on `Nat`, boolean combinators, and
implications.

## How it works

1. `parse_challenge` reads the variables, assumptions, and claim.
2. `run(challenge, bound)` searches the variable domain up to `bound`, using the
   kernel's evaluation (`denote`) to decide each instance.
3. The result is a `Report`, which contains the verdict and the evidence used
   to reach it.

## Example

```rust
use tpt_mathica_challenge::{parse_challenge, run};

let src = std::fs::read_to_string("examples/challenges/identity.tpt")?;
let challenge = parse_challenge(&src)?;
let report = run(&challenge, 32);
```

From the command line:

```sh
tpt-mathica challenge examples/challenges/identity.tpt --bound 32
```

The output starts with `VERDICT:` and then lists the claim and the assumptions.

## Public API

Types: `Domain`, `VarDecl`, `Challenge`, `Model`, `Verdict`, and `Report`.
Functions: `parse_challenge` and `run`.

## Testing

```sh
cargo test -p tpt-mathica-challenge
```

## License

Dual licensed under either of [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
