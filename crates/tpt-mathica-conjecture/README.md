# tpt-mathica-conjecture

The conjecture engine. It takes a seed conjecture, produces a battery of
single-edit mutants, and classifies each mutant as provable, refuted, or
undecided. The result shows which variations of a statement survive, which are
falsified, and which the lab cannot decide within its bound.

- **Package:** `tpt-mathica-conjecture` (library name `tpt_mathica_conjecture`)
- **Version:** 0.1.0 (see [CHANGELOG.md](CHANGELOG.md))
- **License:** MIT OR Apache-2.0

## Role in the workspace

This is the "conjecture" side of the three-engine design (spec §3, §12):

```text
seed -> mutate -> for each mutant:
           automation::prove      -> Proved       (sound, structural)
           counterexample::search -> Refuted      (with a counterexample)
           otherwise              -> Unknown
```

The crate depends on `tpt-mathica-kernel`, `tpt-mathica-parser`,
`tpt-mathica-elaborator`, `tpt-mathica-counterexample`, and `tpt-mathica-automation`.

## Mutation rules

`mutate(exp)` returns a `Vec<Mutant>`. Each `Mutant` records the rule that produced it.

| `MutationRule` | Effect |
| --- | --- |
| Operator swap | Replaces one operator with another, for example `<` with `<=` or `+` with `*` |
| Constant generalization | Replaces a literal with a variable, or a variable with a different literal |
| Hypothesis add | Adds an assumption to the conjecture |
| Hypothesis remove | Drops an assumption from the conjecture |

`run` keeps only mutants that are propositions: relations, connectives,
quantifiers, and Boolean constants. A bare arithmetic term such as `(n * 1)` states
no claim, so it is dropped rather than classified.

## Types

- `Verdict` is the classification of a single candidate. `NoCounterexample` marks a
  mutant that survived only the bounded search. It is reported as not proved.
- `Candidate` is a conjecture under evaluation.
- `Report` collects the verdicts. The CLI lists the provable mutants and the refuted ones, then prints a summary with counts of proved, disproved, and unknown cases.

## Example

```rust
use tpt_mathica_conjecture::{mutate, run};

// let mutants = mutate(&seed_exp);
// let report = run(&seed_exp, 64);
```

Command-line use:

```sh
tpt-mathica mutate "forall n : Nat, n + 0 = n" --bound 32
```

## Testing

```sh
cargo test -p tpt-mathica-conjecture
```

## License

Dual licensed under either of [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
