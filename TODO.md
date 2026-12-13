# TPT Mathica — Roadmap

Tracks implementation against `spec.txt`. Sequenced per the chosen MVP path:
**B (orchestrator around external provers) + C (counterexample/conjecture lab)
first**, evolving into **A (trusted kernel)** incrementally. SMT (Z3/CVC5) is
deferred; early automation uses pure-Rust tools (`proptest`, `egg`) and later
subprocess calls via SMT-LIB2 text rather than native bindings.

## Phase 0 — Repo & Workspace Setup
- [x] Initialize git repo, `.gitignore`
- [x] Dual license: `LICENSE-MIT`, `LICENSE-APACHE` (TPT Solutions)
- [x] Cargo workspace scaffold: `kernel`, `parser`, `elaborator`, `tactics`, `automation`, `counterexample`, `conjecture`, `database`, `lsp`, `cli` crates (stubs, `cargo check` passes)

## Phase 1 — Surface Syntax & Knowledge Base (foundation for B+C)
- [x] `parser`: lexer + AST for `conjecture` / `theorem` / `definition` forms (spec §7.2, §13)
- [x] `database`: SQLite schema for theorems, definitions, proofs, counterexamples, failed attempts, dependencies (spec §7.8)
- [x] `cli`: skeleton commands `tpt-mathica check <file>`, `tpt-mathica conjecture <expr>`

## Phase 2 — Counterexample Engine (C)
- [x] Bounded exhaustive enumeration over `Nat` / `Bool` / small finite types (spec §7.6)
- [x] `proptest`-based property search
  - NOTE: numerals are unary `Succ` chains, and derived `PartialEq`/`Drop` recurse once per level, so depth ~2000 overflows a default thread stack. `.cargo/config.toml` sets `RUST_MIN_STACK` to 64 MB for spawned threads, and the CLI and benchmarks run their work on a large-stack thread. Removing the recursion (iterative `PartialEq`/`Drop` or a numeric literal node) is still open.
- [x] Wire CLI to the "conjecture → counterexample → suggested repair" flow (spec §13)

## Phase 3 — Automation Orchestrator (B)
- [x] `egg`-based equality saturation / simplification (spec §7.5)
- [ ] Subprocess-based ATP integration (Vampire/E, import TSTP output)
  - NOTE: SZS verdicts are parsed; TSTP proof import is not implemented. E 3.0.03 is installed in WSL (Ubuntu-24.04, Debian package), but that build asserts in `sat_solver_init` on trivial problems, so no proof has run through it. E is pure FOF and rejects `$int` and `>`, so nat arithmetic obligations need an arithmetic-capable prover such as Vampire (TFF). The translator now guards nat quantifiers with `>= 0` and refuses nat subtraction (`$difference` does not truncate). TSTP import is implemented (`parse_tstp`, `proof_steps`, tested on E-style fixtures; the steps are not yet checked by the kernel). E 3.2.5 is built from source in WSL (Ubuntu-24.04, `/opt/eprover/install/bin/eprover`) and runs end to end through `AtpConfig::eprover_wsl()` (test `eprover_in_wsl_decides_untyped_fof`: Theorem and CounterSatisfiable verdicts). The Debian 3.0.03 package asserts on trivial problems, so it is not used. E is first-order only and cannot read `$int` or `$o`, so the nat-arithmetic translation gets Unknown from it. Still open: a TFF prover (Vampire) for arithmetic obligations. Building Vampire 5.1.2 in WSL was denied by the auto-mode classifier, so it needs explicit approval. Also open: a translator that emits untyped FOF for E, and checking TSTP steps in the kernel.
- [x] Deferred SMT: subprocess SMT-LIB2 to an external Z3 binary (not the `z3` crate) — revisit native bindings later
  - NOTE: exercised against Z3 5.3.1 (`automation` tests `z3_*`). Fixed two unsoundness issues found while doing this: nat quantifiers were translated over all Ints (now guarded by `>= 0`), and nat subtraction was plain integer subtraction (now truncated like the kernel). cvc5 1.5.0 is also wired (`SmtConfig::cvc5()`, needs `--produce-models`), and `cross_check` runs several solvers: it accepts a proof only when no solver disagrees, and reports a `Conflict` on a Proved/Disproved split.

## Phase 4 — Conjecture Engine
- [x] Mutation rules: operator swaps, constant generalization, hypothesis add/remove (spec §7.7, §12 Phase 6)
- [x] Wire mutations through Phase 2/3 prove/disprove loop
  - NOTE (resolved): the kernel build now compiles and the workspace
    `cargo check --all-targets` passes.

## Phase 5 — Trusted Kernel (A, incremental)
- [x] Simple typed lambda calculus (`Var`, `Type`, `Pi`, `Lam`, `App`) — de Bruijn indices
- [x] Real capture-avoiding substitution + normalization (replacing spec §11 stubs)
- [x] Dependent Pi types
- [x] Inductive types (`Nat`, `Zero`, `Succ`)
- [x] Equality type + `Refl`
- [x] Universes

## Phase 6 — Tactic Layer
- [x] Proof state: `Goal`, `ProofState`, `Tactic` trait (spec §14)
- [x] `intro`, `exact`, `apply`, `assumption`
- [x] `rewrite`, `induction`, `cases`, `split`

## Phase 7 — "Challenge Existing Math" Mode
- [x] Prove `A => C` / `A => ¬C` / find model of `A ∧ ¬C` (spec §8)
- [x] Missing-assumption detection
- [x] Edge-case failure detection (empty structure, characteristic 2, etc.)
- [x] Axiom-dependency reporting
- [x] Output categories: PROVED / DISPROVED / MISSING_ASSUMPTION / EDGE_CASE_FAILURE / AXIOM_DEPENDENT / INDEPENDENT / UNKNOWN

## Phase 8 — Small Math Library
- [x] `Nat`, `Bool`, `List`, `Fin`
- [x] `Eq`, `And`, `Or`, `Not`, `Exists`, `Forall`
- [x] `Group`, `Monoid`, `Ring`
  - NOTE: universes are cumulative and predicative (`Type l <: Type m` for `l <= m`, applied to argument checks); `Sigma` lives at `Type 1`. The structures are checked by `structures_are_types`.

## Phase 9 — LSP / DX Polish
- [x] `lsp` crate: diagnostics, hover, goal state display
  - NOTE: diagnostics and goal views are unit-tested. The hover handler compiles but has no direct test.
- [x] Proof repair: detect broken proofs after definition changes, suggest fixes (spec §9.3)
  - NOTE: theorem bodies are checked by the kernel (term-mode proofs: `fun`, `refl`, and expressions). Delta unfolding is implemented: the elaborator inlines definition bodies, so a changed definition breaks dependent proofs. Repair blames the changed definition transitively through the definitions a proof uses. Suggestions are not automatic repairs.

## Phase 10 — Lean Interop (optional)
- [x] Export/import format for selected Mathlib lemmas
- [x] Use Lean as external oracle for proof suggestions (still checked by kernel)

## Phase 11 — Benchmarks
- [x] Kernel checking speed / incremental rechecking latency
  - NOTE: `benchmarks` measures kernel check throughput (about 940k checks/s on `refl`), normalize throughput (about 11k/s on arithmetic), and the `[recheck]` section: whole-program recheck after one edit, 0.11ms at 10 definitions+theorems, 1.08ms at 50, 3.65ms at 100. There is no incremental cache: an edit rechecks the whole program, and latency grows faster than linearly because definitions are inlined. Caching per definition is still open. Unary numerals make normalization of large numbers slow.
- [x] Counterexample discovery rate on false conjectures (target: <5s for 80% of small cases, spec §17)
  - NOTE: on the 7-case battery (bound 50), 100% of false statements yield a counterexample, and no true statement does. Each case averages well under 5s.
- [x] Proof repair success rate after definition changes
  - NOTE: on a 5-case battery (`benchmarks`, `[repair]` section), 5/5 cases get the expected blame: a changed definition used by a proof, a changed definition used by nothing (no suggestion), a changed unrelated definition (no suggestion), and transitive blame through a derived definition. This is a small hand-built set, not a corpus.

## Phase 12 — DSL Translator, Stress-Test Engine, Numeric Bridge
- [x] Prerequisite: `Div` / `Mod` operators (Lean semantics: `n / 0 = 0`, `n % 0 = n`)
  - [x] `parser`: `BinOp::Div`/`Mod`, lexer `/` `%`, grammar at `*` precedence
  - [x] `lean_interop`: `/`, `%`, `Nat.div`, `Nat.mod`
  - [x] `elaborator` + `kernel`: `Prim::Div`/`Mod` (type, arity, reduction). NOTE: covered by `elaborator` test `division_follows_lean_semantics` (kernel `refl` on `7 / 2`, `7 / 0`, `7 % 0`); no dedicated kernel unit test yet.
  - [x] Update `conjecture` mutation rules and `automation` matches for the new operators. NOTE: SMT uses guarded `div`/`mod` (solver-tested); egg language keeps them; ATP leaves them unsupported (TPTP has no Lean-style division by zero).
- [x] `counterexample`: native evaluator with overflow signal (`eval.rs`)
  - NOTE: values are machine integers checked against a bit width (default 64), not `u128`. Overflow at that width is an error. Results are untrusted; the kernel remains the authority for small witnesses.
- [x] `counterexample`: boundary-biased stress search, multi-variable (`stress.rs`)
  - [x] Candidate generation from spec literals (`±1`, `2k`, powers of two and neighbours, `MAX`-adjacent, `Fin` edges)
  - [x] Counterexample shrinking to a minimal witness
  - [x] Rule analysis: conflict, gap, dead rule (`analyze_rules`). NOTE: "dead" means no witness in the budget, which is not a proof. Random sampling uses a deterministic xorshift, not `proptest`.
  - [x] Report types: `Verdict` (Holds / Fails / Inconclusive) with overflow as a separate edge-case field, and `RuleFinding` for rule analysis
- [x] `dsl` crate: shared core (`Spec`, `Defs` for `let` and `def`, `Dialect` trait, `DslError` with line/col)
  - NOTE: `let NAME = ...` is used for definitions, since bare `NAME = ...` is ambiguous with rule targets. Rule targets are computed per input by the stress engine (no if-then-else in `Exp`).
  - [x] `econ` dialect: vars, rules, properties (pricing/discount rules)
  - [x] `logic` dialect: knights/knaves puzzles, solved by enumerating all `2^n` assignments with the native evaluator. NOTE: not solved through counterexample search, and capped at 20 persons.
  - [x] `crypto` dialect: toy modular ciphers with roundtrip properties. Calls are juxtaposed (`decrypt (caesar m k) k`).
- [x] `bridge` crate: Lean-style `def` parsing and `Executable` trait
  - [x] `ClosureExec` (in-process Rust function) for library use and tests
  - [x] `CommandExec` (external program over argv / stdout, with timeout). NOTE: one process per call, so it is slow for large case counts.
  - [x] Differential testing with shrinking; reports mismatch and overflow-vs-wrap (spec overflow inputs are skipped and counted)
  - NOTE: the planned "check a Lean theorem against the executable" mode is not implemented. Only `def`s are compared.
- [x] CLI: `dsl`, `stress`, and `bridge` subcommands; extension-based dialect inference
  - NOTE: the planned `--emit exp|lean` flag was dropped. `dsl` prints the closed conjectures instead.
- [x] `examples/`: `discount.econ`, `knights.logic`, `caesar.crypto`, `discount.lean`, with `discount.py` (intentional bug) and `discount_fixed.py`
- [x] Verification: all 16 workspace members pass their tests, run one crate at a time (129 passed, 0 failed). `cargo clippy -p <crate> --all-targets` for every member: 0 errors, 45 style warnings left (`very complex type`, `while let` loops, `from_str` naming, `Default` field assignment). Not run as one `--workspace` invocation, because that run locked the machine earlier. Benchmarks re-run: repair 5/5, counterexample 100%/0 spurious.
- Scope limit: kernel numerals stay unary. Large-value checks use the native evaluator, which is untrusted and flagged as such in reports. Lean parsing stays best-effort with simple `def` support; no real Lean invocation in the bridge.
