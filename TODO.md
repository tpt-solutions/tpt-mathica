# TPT Mathica — Roadmap

Tracks implementation against `spec.txt`. Sequenced per the chosen MVP path:
**B (orchestrator around external provers) + C (counterexample/conjecture lab)
first**, evolving into **A (trusted kernel)** incrementally. SMT (Z3/CVC5) is
deferred; early automation uses pure-Rust tools (`proptest`, `egg`) and later
subprocess calls via SMT-LIB2 text rather than native bindings.

## Phase 0 — Repo & Workspace Setup
- [x] Initialize git repo, `.gitignore`
- [x] Dual license: `LICENSE-MIT`, `LICENSE-APACHE` (TPT Solutions)
- [ ] Cargo workspace scaffold: `kernel`, `parser`, `elaborator`, `tactics`, `automation`, `counterexample`, `conjecture`, `database`, `lsp`, `cli` crates (stubs, `cargo check` passes)

## Phase 1 — Surface Syntax & Knowledge Base (foundation for B+C)
- [ ] `parser`: lexer + AST for `conjecture` / `theorem` / `definition` forms (spec §7.2, §13)
- [ ] `database`: SQLite schema for theorems, definitions, proofs, counterexamples, failed attempts, dependencies (spec §7.8)
- [ ] `cli`: skeleton commands `tpt-mathica check <file>`, `tpt-mathica conjecture <expr>`

## Phase 2 — Counterexample Engine (C)
- [ ] Bounded exhaustive enumeration over `Nat` / `Bool` / small finite types (spec §7.6)
- [ ] `proptest`-based property search
- [ ] Wire CLI to the "conjecture → counterexample → suggested repair" flow (spec §13)

## Phase 3 — Automation Orchestrator (B)
- [ ] `egg`-based equality saturation / simplification (spec §7.5)
- [ ] Subprocess-based ATP integration (Vampire/E, import TSTP output)
- [ ] Deferred SMT: subprocess SMT-LIB2 to an external Z3 binary (not the `z3` crate) — revisit native bindings later

## Phase 4 — Conjecture Engine
- [ ] Mutation rules: operator swaps, constant generalization, hypothesis add/remove (spec §7.7, §12 Phase 6)
- [ ] Wire mutations through Phase 2/3 prove/disprove loop

## Phase 5 — Trusted Kernel (A, incremental)
- [ ] Simple typed lambda calculus (`Var`, `Type`, `Pi`, `Lam`, `App`) — de Bruijn indices
- [ ] Real capture-avoiding substitution + normalization (replacing spec §11 stubs)
- [ ] Dependent Pi types
- [ ] Inductive types (`Nat`, `Zero`, `Succ`)
- [ ] Equality type + `Refl`
- [ ] Universes

## Phase 6 — Tactic Layer
- [ ] Proof state: `Goal`, `ProofState`, `Tactic` trait (spec §14)
- [ ] `intro`, `exact`, `apply`, `assumption`
- [ ] `rewrite`, `induction`, `cases`, `split`

## Phase 7 — "Challenge Existing Math" Mode
- [ ] Prove `A => C` / `A => ¬C` / find model of `A ∧ ¬C` (spec §8)
- [ ] Missing-assumption detection
- [ ] Edge-case failure detection (empty structure, characteristic 2, etc.)
- [ ] Axiom-dependency reporting
- [ ] Output categories: PROVED / DISPROVED / MISSING_ASSUMPTION / EDGE_CASE_FAILURE / AXIOM_DEPENDENT / INDEPENDENT / UNKNOWN

## Phase 8 — Small Math Library
- [ ] `Nat`, `Bool`, `List`, `Fin`
- [ ] `Eq`, `And`, `Or`, `Not`, `Exists`, `Forall`
- [ ] `Group`, `Monoid`, `Ring`

## Phase 9 — LSP / DX Polish
- [ ] `lsp` crate: diagnostics, hover, goal state display
- [ ] Proof repair: detect broken proofs after definition changes, suggest fixes (spec §9.3)

## Phase 10 — Lean Interop (optional)
- [ ] Export/import format for selected Mathlib lemmas
- [ ] Use Lean as external oracle for proof suggestions (still checked by kernel)

## Phase 11 — Benchmarks
- [ ] Kernel checking speed / incremental rechecking latency
- [ ] Counterexample discovery rate on false conjectures (target: <5s for 80% of small cases, spec §17)
- [ ] Proof repair success rate after definition changes
