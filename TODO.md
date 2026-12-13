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
  - NOTE: numerals are unary `Succ` chains. Equality, hashing, drop and typing now walk a chain in a loop, so 200 000-layer numerals work on a 16 MB stack (`crates/tpt-mathica-kernel/tests/deep_numerals.rs`). `.cargo/config.toml` still sets `RUST_MIN_STACK` to 64 MB, and the CLI and benchmarks run their work on a large-stack thread, for other deep terms. A numeric literal node is still open.
- [x] Wire CLI to the "conjecture → counterexample → suggested repair" flow (spec §13)

## Phase 3 — Automation Orchestrator (B)
- [x] `egg`-based equality saturation / simplification (spec §7.5)
- [x] Subprocess-based ATP integration (Vampire/E, import TSTP output)
  - NOTE: SZS verdicts are parsed; TSTP proof import is not implemented. E 3.0.03 is installed in WSL (Ubuntu-24.04, Debian package), but that build asserts in `sat_solver_init` on trivial problems, so no proof has run through it. E is pure FOF and rejects `$int` and `>`, so nat arithmetic obligations need an arithmetic-capable prover such as Vampire (TFF). The translator now guards nat quantifiers with `>= 0` and refuses nat subtraction (`$difference` does not truncate). TSTP import is implemented (`parse_tstp`, `proof_steps`, tested on E-style fixtures; the steps are not yet checked by the kernel). E 3.2.5 is built from source in WSL (Ubuntu-24.04, `/opt/eprover/install/bin/eprover`) and runs end to end through `AtpConfig::eprover_wsl()` (test `eprover_in_wsl_decides_untyped_fof`: Theorem and CounterSatisfiable verdicts). The Debian 3.0.03 package asserts on trivial problems, so it is not used. E is first-order only and cannot read `$int` or `$o`. Done: `Encoding::UntypedFof` (used by `AtpConfig::eprover_wsl()`) writes nat as a `nat/1` sort with uninterpreted arithmetic, numerals as `s`-chains, and the 18 ℕ-true axioms in `NAT_AXIOMS_UNTYPED`. E `Disproved` is reported as `Unknown` because its countermodel need not be a model of ℕ. Test `eprover_untyped_proves_nat_fact_from_axioms` checks a real E proof. Vampire 5.1.2 is built in WSL at `/opt/vampire/bin/vampire` (`AtpConfig::vampire_wsl()`, typed TFF, `--proof tptp`). `prove_atp_checked` re-checks the printed TSTP with `proof_check::check_refutation`. The checker verifies resolution, factoring, subsumption and one-step demodulation from the clauses, not from rule names. `cnf_transformation` (clausification) is a trusted leaf. Untyped Vampire proofs of nat facts are certified. Typed (TFF) proofs that use Vampire's `evaluation` step are proved but not certified, because arithmetic evaluation is not modelled. Superposition and equality-resolution steps are reported as unverified. This checker is separate from the dependent-type kernel: proofs are not reconstructed as kernel terms. Vampire's countermodels are not used, since typed arithmetic runs time out, and a typed `Disproved` is still open.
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
  - NOTE: `benchmarks` measures kernel check throughput (about 940k checks/s on `refl`), normalize throughput (about 11k/s on arithmetic), and the `[recheck]` section: whole-program recheck after one edit, 0.11ms at 10 definitions+theorems, 1.08ms at 50, 3.65ms at 100. `elaborator::Checker` caches each theorem's and conjecture's result, keyed by its text and by the earlier definitions it names, so an edit rechecks only the declarations it can affect. `watch` and the LSP keep one `Checker` between runs. The cached recheck is about 2x faster at 50 declarations (0.39 ms against 0.71 ms per check, and every theorem comes from the cache), not more, because definitions are still re-elaborated on every call. Caching the definitions too is open. Unary numerals make normalization of large numbers slow.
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

## Phase 13 — Review Findings: Correctness, Usability, Adoption
Found in a review of the built CLI (2026-12-13). Verified by running the binary
on current source, not only by reading code. Test suite not re-run for this list.

### 13a. Correctness (fix first)
- [x] `check` ignores theorem proofs: `check_decl` in `crates/tpt-mathica-cli/src/main.rs` matches `Decl::Theorem { ty, .. }`, so `body` is never checked. A wrong proof of a well-formed statement reports `[OK]`. Route the body through the kernel `check`.
  - Status: done. `cmd_check` now calls `check_program`, which checks proof bodies through the kernel.
  - Test: `theorem wrong : forall n : nat, n = n := fun n : nat, refl 7` must FAIL.
- [x] `check` rejects true equality theorems: `theorem add0 : forall n : nat, n + 0 = n := fun n : nat, refl n` fails with `expected a sort, found Const(BoolTy)`. Equalities elaborate to `Bool`, and the statement check expects a sort. Accept `Bool`-valued props, or convert `EqNat` to kernel `Eq` before the check.
  - Status: done. `refl` is the term-mode proof; `add0` needs induction, which this format lacks, so it is correctly rejected.
  - Test: `theorem t : 2 * 2 = 4 := refl` must report `[OK]`, and `theorem t : 2 * 2 = 5 := refl` must FAIL. (`add0` needs induction, so `refl` rejecting it is correct.)
- [x] `check` never adds definitions to the context: `check_decl` takes `&mut Context` but never pushes. `definition twice : nat := 2 * 2` then `theorem t2 : twice = 4 := refl 4` fails with `unbound variable: twice`. Push each checked definition.
  - Status: done. Definitions are unfolded for later declarations (`check_program`).
- [x] `challenge` labels bounded results `VERDICT: PROVED`. On `examples/challenges/identity.tpt --bound 8` the evidence is 9 assignments. Introduce a verdict level that states the bound (e.g. `PROVED (bounded to N)`), or keep `PROVED` only where the kernel or an external prover certified it.
  - Status: done. The word is now `PROVED (bounded to N)`.
- [x] `mutate` and `challenge` disagree. `mutate "forall n : nat, n + 0 = n" --bound 16` gives 0 proved and 7 unknown for a statement `challenge` calls PROVED. Make the two commands share one verdict vocabulary and provenance.
  - Status: done. `mutate` reports `NO COUNTEREXAMPLE to N, not proved` for bounded-only survivors, and `challenge` states its bound. A shared provenance column is still open (see 13c).
- [x] Bridge conflates a broken executable with a mismatch. With Python missing (Windows exit `9009`), `bridge` exits 1, the same code the README documents for a mismatch. Add a distinct exit code (e.g. 3) for execution failure, and a clear message.
  - Status: done. Execution failure exits 3; mismatch stays at 1.
- [x] Logic printer drops parentheses. `dsl examples/knights.logic --domain logic` prints `(A -> ((not A) or (not B)) and ((not A) or (not B)) -> A)`, which reads wrongly. Print with full parenthesisation from the AST.
  - Status: done. The arrow now prints with parentheses, and `knights.logic` prints unambiguously.
- [x] `conjecture` finds no repair for a false conjecture such as `forall n : nat, n + 0 = n + 1`, printing `(none found within bound)`. Investigate whether the repair search can propose `n + 0 = n`, or document the limit.
  - Status: done. `n + 0 = n + 1` is false for every `n`, so no assumption can repair it, and "none found" is the correct answer. The output now also lists rewritten variants that survived the bounded search, when there are any. A related bug was found and fixed: `challenge's missing-assumption search accepted vacuous assumptions such as `n > 8` at bound 8, which rule out every case and so "repaired" a false claim. Regression tests are in `crates/tpt-mathica-challenge/tests/vacuous_repair.rs`.

### 13b. Hygiene before committing
- [x] Scrub the personal path from `crates/tpt-mathica-automation/tests/fixtures/vampire_nat_eq2.tstp` (`/mnt/c/Users/phill/...` in the `file(...)` lines). The `tests/` directory is untracked. Replace with a neutral name such as `untyped_eq2.p`.
- [x] Make prover paths configurable: `crates/tpt-mathica-automation/src/atp.rs` lines 65 and 88 hardcode `/opt/eprover/install/bin/eprover` and `/opt/vampire/bin/vampire`. Read `TPT_EPROVER` and `TPT_VAMPIRE` from the environment, fall back to `PATH`, and skip the WSL-dependent tests with a clear message when no prover is found.
  - Status: done. `TPT_EPROVER` and `TPT_VAMPIRE` override the lookup, then `PATH`, then WSL. The native paths are not run on this machine.
- [x] Review and commit the uncommitted ATP work (`atp.rs`, `lib.rs`, `proof_check.rs`, `tests/`). Run `cargo test -p tpt-mathica-automation` first.
  - Status: done. Committed in stages (see git log). Automation tests pass (48).
- [x] Reconcile TODO claims with the code: the Phase 9 LSP item is marked done, but no binary exists (see 13c). Phase 9's repair note says theorem bodies are kernel-checked, which the CLI `check` path does not do (13a, first item).
  - Status: done. The LSP binary exists (Phase 13c), and the CLI `check` path now checks proof bodies through `check_program`, as the Phase 9 note says.
- [x] Clear the clippy style warnings noted in Phase 12
  - Status: done. The workspace has no clippy warnings, and the CI clippy job now fails on any warning (`-D warnings`). The count of 45 in earlier notes was stale.

### 13c. Missing or unwired features
- [x] Ship the LSP as a binary: `tpt-mathica-lsp` exposes `run_stdio()` but has no `[[bin]]` target, so no editor can launch it. Add a `tpt-mathica-lsp` binary, then a minimal VS Code extension (syntax highlighting plus the LSP client).
  - Status: done. `tpt-mathica-lsp` binary added; VS Code client in `editors/vscode` compiles. Not yet exercised in an interactive VS Code session.
- [x] Wire the database: `tpt-mathica-cli` and `tpt-mathica-lsp` depend on `tpt-mathica-database`, but nothing calls it. Persist theorems, definitions, verdicts and counterexamples. Add a `--db PATH` flag, and make `*.db` (already in `.gitignore`) the default location.
  - Status: done, with a different default. `--db PATH` takes an explicit path; there is no implicit `*.db` default. Re-runs reuse rows, and a changed declaration is an error.
- [x] Expose Lean interop from the CLI: add a `tpt-mathica lean export|import` subcommand over `tpt-mathica-lean-interop`, and use `examples/lean_mathlib_sample.json` as its example input. Currently no command reaches that crate.
  - Status: done as `tpt-mathica lean import` and `lean export`. Export writes the library's Lean statements in the import format, and a golden test round-trips them.
- [x] Decide the fate of orphaned crates: `tpt-mathica-library` (Phase 8) has no dependents, and `tpt-mathica-tactics` is a CLI dependency that is never imported. Either wire each into a command (e.g. `tpt-mathica prove <file>` for tactics) or remove the dependency and mark the crate as internal.
  - Status: decided. `tpt-mathica-tactics` is removed from the CLI dependencies. `tpt-mathica-library` has no dependents and no command, and is left as an internal crate.
- [x] Drop unused CLI dependencies once 13c items above are decided, so `cargo tree` reflects what the binary uses.
  - Status: done. Unused CLI dependencies (`tactics`, `thiserror`, `tracing`, `tracing-subscriber`) are removed.
- [x] Add a `watch` mode: `tpt-mathica watch <file>` reruns checks on save and prints verdict changes. Builds on the incremental-recheck numbers in Phase 11.
  - Status: done. Polls the file's modification time and prints only verdicts that changed, including declarations that were removed. Not covered by an automated test, since it runs forever.
- [x] Add a trust-level column to every verdict: kernel-certified, proof-checked (TSTP re-verified), external oracle, bounded search, or untrusted native evaluation. Shared across `check`, `challenge`, `mutate`, `stress`, `conjecture`.
  - Status: done as output labels. `check` says (kernel-checked), `stress` says (bounded search, not a proof) or (native evaluation, untrusted), and `conjecture` and `mutate` say how each result was obtained. The labels come from one `Provenance` type in `tpt-mathica-kernel`, used by `check`, `conjecture` and `mutate` in the CLI and by the DSL reports. `challenge` prints the same wording as a `PROVENANCE:` line when it reports `PROVED`.

### 13d. Usability
- [x] Add a root `README.md`: what the project is, install (`cargo install --path crates/tpt-mathica-cli`), a 60-second quickstart with three commands and their real output, the status of each subcommand, and a link to `spec.txt`.
- [x] Lead the quickstart with the bug hunt: `examples/discount.py` is an intentionally wrong implementation that `bridge` catches.
  - Status: done. Python is used when present. A Python-free pair is in `crates/tpt-mathica-cli/examples` (`discount_buggy`, `discount_fixed`), built with `cargo build -p tpt-mathica-cli --examples`.
  - Status: done. The README quickstart's first step runs `bridge` on `discount_buggy` and `discount_fixed`, with output copied from the binary. The `bridge` golden tests check the same results.
- [x] Document the two input formats: the challenge format (`variables:` / `claim:`) and the declaration format (`theorem` / `definition`). Add `docs/grammar.md` with one worked example each. Remove or correct the `.decl` extension the CLI README mentions, which nothing uses.
  - Status: done. `docs/grammar.md`. The CLI README is updated to match the commands, and the stale `.decl` mention is gone.
- [x] Improve error messages: `fun n => body` fails with `expected Colon, found Eq`, because the grammar requires `fun n : T, body`. Report the expected form, and add line and column to declaration parse errors, as the DSL already does.
  - Status: done. The `=>` slip gets a hint, and declaration parse errors and lexer errors report line and column (tests in `crates/tpt-mathica-parser/tests/positions.rs`).
- [x] Make `--help` complete: list `bridge --timeout MS`, which the CLI README documents but the help text omits, and show exit codes in `--help`.
- [x] Make CLI output consistent: pick one style for verdict lines across `check`, `challenge`, `mutate`, `stress` and `conjecture`.
  - Status: done. Per-declaration and per-property lines use a bracketed tag and a name: `[OK]`, `[FAIL]` (check), `[HOLDS]`, `[FAILS]`, `[UNKNOWN]` (stress), `[PROVED]`, `[DISPROVED]`, `[NO COUNTEREXAMPLE ...]` (mutate). `challenge` and `conjecture` report one verdict each, so they keep their single-line headers.

### 13e. Examples and templates (adoption)
- [x] Add `tpt-mathica new <dialect>`: scaffold a commented starter file for `econ`, `logic` or `crypto`, and for the theorem format.
  - Status: done. `tpt-mathica new econ|logic|crypto|theorem`.
- [x] Add `examples/theorems/`: 10 to 15 small true and false statements with expected verdicts. Use them as a regression suite and as tutorial material.
  - Status: done. `examples/theorems/` has 13 declarations across two files, one passing and one failing.
- [x] Add golden-output tests for every documented command example (README and `docs/`), so the docs cannot drift from the binary.
  - Status: done for the documented CLI examples. `crates/tpt-mathica-cli/tests/golden.rs` runs each one and checks exit codes and output.
- [x] Add an example gallery to the README: a pricing rule set (`discount.econ`), a knights puzzle (`knights.logic`), a cipher (`caesar.crypto`), and a challenge file (`examples/challenges/`), each with the command to run and the expected output.
- [x] Write a "write your own dialect" guide for the `dsl` crate's `Dialect` trait, with a minimal worked dialect.
  - Status: done as `docs/dialects.md`. It covers reusing the shared syntax (the `econ` dialect is one short file) and writing a parser for new syntax (`logic`). No new dialect was added as code.
  - Status: done as a pointer guide, `docs/dialects.md`. It has no worked new dialect yet.
- [x] Publish a cookbook of common tasks: checking a pricing rule before a release, validating a cipher roundtrip, proving a lemma with `challenge`, and differential testing against a reference implementation.
  - Status: done. `docs/cookbook.md`.

### 13f. Automation and CI
- [x] Add a GitHub Actions workflow (none exists): `cargo test --workspace` and `cargo clippy --workspace --all-targets`, on Windows and Linux. The Windows job needs no WSL provers, so gate the WSL tests behind an environment variable.
  - Status: done. `.github/workflows/ci.yml`. Not run here, and the YAML is not validated locally.
- [x] Add a CI job that runs `stress` and `bridge` on the example files, as a gate against regressions in the example rule sets.
  - Status: done. The golden tests run `stress` and `bridge` on the example files.
- [x] Add an `xtask` (or `justfile`) with `test`, `examples` (runs every documented command and diffs against golden output), and `provers` (checks which external provers are installed and reports them).
  - Status: done. `justfile` with `test`, `examples`, `provers` and `release`. Needs `just` installed.
- [x] Add a pre-commit hook that runs `check` on any changed `.tpt` file.
  - Status: done. `.githooks/pre-commit`. Enable with `git config core.hooksPath .githooks`.
- [x] Add a release workflow that builds the CLI binary for Windows, Linux and macOS and attaches it to a tagged release.
  - Status: done. `.github/workflows/release.yml`. Not run here. Triggered by `v*` tags.

### 13g. Innovative directions (exploratory, not committed)
- [x] Browser playground: compile the pure-Rust DSL, stress and kernel crates to WASM, so people can try the tool without installing it. `CommandExec` is excluded from the WASM build.
  - Status: built and exercised, not yet opened in a real browser. `crates/tpt-mathica-playground` is a `cdylib` with a C ABI, and the report text is shared with the CLI through `dsl::report::stress_text`. `playground/index.html` runs it, and its header gives the build and serve steps. Randomness comes from the host (`crypto.getRandomValues`), so the module has no wasm-bindgen imports. Node tests drive the exports directly. Tested: wasm32 build, native unit tests, and the page script's syntax. Node tests (`playground/test/playground.test.mjs`) drive the exports and pass. A CI job (`playground` in `ci.yml`) builds the wasm module and runs them. Not tested: the page in a browser, and the CI job on GitHub.
- [x] CI gate for business rules: a GitHub Action that runs `stress` on pricing or discount rule files in pull requests and comments on any new counterexample.
  - Status: done, not yet run on GitHub. `.github/workflows/rules-gate.yml` stresses changed `.econ`, `.logic` and `.crypto` files and fails on a counterexample or rule conflict. On failure it comments the reports on the PR, for same-repository PRs only (fork PRs have a read-only token). It updates one comment in place, found by a hidden marker, instead of adding a new one each run. Not yet run on GitHub. A later passing run leaves the old failure comment in place.
- [x] Conjecture bank: store mutants and their verdict history in the database, so surviving conjectures form a browsable feed of candidate results.
  - Status: done. `mutate --db PATH` records each candidate with its verdict, and `bank list --db PATH` shows the history. Non-propositions such as `(n * 1)` are skipped before they are stored (commit `3fe52cf`).
- [x] Explain-why for disproofs: for each counterexample, show the minimal witness and the specific rule or property that fires, reusing the shrinking in `stress.rs`.
  - Status: done. `stress` prints `why:` lines from `stress::explain_failure`: the rules that fire, their guards, and the claim's sides. The golden tests check the output.
- [x] More DSL domains as packs: unit conversion, tax brackets, scheduling. Each one ships with examples and a test file, which makes them useful templates.
  - Status: done as econ packs in `examples/packs/`, not as new syntax: tax brackets, unit conversion, and shift pay (scheduling). Each has a correct file and a buggy twin, and five golden tests pin the verdicts. Rule conflicts now fail `stress` (exit 1), which the gate relies on. Not done: packs for domains that need new syntax, such as dates or intervals.
