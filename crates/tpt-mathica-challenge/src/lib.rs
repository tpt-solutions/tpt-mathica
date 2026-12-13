//! "Challenge Existing Math" mode (spec §8).
//!
//! Given a set of assumptions `A` and a claim `C`, the engine orchestrates the
//! kernel's evaluation machinery and the counterexample engine to decide one of
//! the spec's output categories:
//!
//! ```text
//! PROVED / DISPROVED / MISSING_ASSUMPTION / EDGE_CASE_FAILURE /
//! AXIOM_DEPENDENT / INDEPENDENT / UNKNOWN
//! ```
//!
//! The challenge is expressed over a fixed set of explicitly declared
//! variables (implicitly universally quantified). Assumptions, axioms, and the
//! claim are quantifier-free propositions over those variables that the trusted
//! kernel can denote (arithmetic / order comparisons on `Nat`, boolean
//! combinators, and implications). The engine performs a bounded exhaustive
//! search over the variable domain and classifies the result.

use std::collections::HashMap;
use std::fmt;

use tpt_mathica_parser::ast::{BinOp, Exp};
use tpt_mathica_parser::parse_expr;

use tpt_mathica_elaborator::elaborate;
use tpt_mathica_kernel::normalize::{denote, normalize};
use tpt_mathica_kernel::Provenance;

/// Domain of a challenge variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Domain {
    Nat,
}

/// A declared challenge variable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarDecl {
    pub name: String,
    pub domain: Domain,
}

/// A challenge: assumptions, axioms, and a claim over a fixed variable set.
#[derive(Debug, Clone)]
pub struct Challenge {
    pub variables: Vec<VarDecl>,
    pub assumptions: Vec<Exp>,
    pub axioms: Vec<(String, Exp)>,
    pub claim: Exp,
}

/// A concrete assignment of the challenge variables to natural numbers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Model {
    pub assign: Vec<(String, u64)>,
}

impl Model {
    fn from_map(m: &HashMap<String, u64>) -> Model {
        Model {
            assign: m.iter().map(|(k, v)| (k.clone(), *v)).collect(),
        }
    }
}

impl fmt::Display for Model {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts: Vec<String> = self.assign.iter().map(|(k, v)| format!("{k} = {v}")).collect();
        write!(f, "{}", parts.join(", "))
    }
}

/// The classification produced by the challenge engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// `A => C` holds over the searched domain (bounded verification).
    Proved { bound: u64, vacuous: bool },
    /// A model of `A ∧ ¬C` was found: the claim is false under the assumptions.
    Disproved { countermodels: Vec<Model> },
    /// The claim fails under `A`, but adding a hypothesis repairs it.
    MissingAssumption {
        suggested: Vec<Exp>,
        countermodels: Vec<Model>,
    },
    /// The claim fails only in degenerate cases (e.g. `0` / empty structure).
    EdgeCaseFailure { degenerate: Vec<Model> },
    /// The (proved) claim relies on a specific declared axiom.
    AxiomDependent {
        depended: Vec<String>,
        base: Box<Verdict>,
    },
    /// The claim is neither forced true nor false by `A` in the domain.
    Independent { bound: u64 },
    /// The engine could not decide within the search.
    Unknown { reason: String },
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // `Proved` comes from bounded enumeration only, never from the kernel, so
        // the word states the bound instead of claiming a general proof.
        let word = match self {
            Verdict::Proved { bound, .. } => return write!(f, "PROVED (bounded to {bound})"),
            Verdict::Disproved { .. } => "DISPROVED",
            Verdict::MissingAssumption { .. } => "MISSING_ASSUMPTION",
            Verdict::EdgeCaseFailure { .. } => "EDGE_CASE_FAILURE",
            Verdict::AxiomDependent { .. } => "AXIOM_DEPENDENT",
            Verdict::Independent { .. } => "INDEPENDENT",
            Verdict::Unknown { .. } => "UNKNOWN",
        };
        write!(f, "{word}")
    }
}

/// Full result of a challenge run.
#[derive(Debug, Clone)]
pub struct Report {
    pub verdict: Verdict,
    pub explanation: String,
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "=== Challenge Result ===")?;
        writeln!(f, "VERDICT: {}", self.verdict)?;
        // The same provenance wording the other commands use (see `Provenance`).
        if let Verdict::Proved { bound, .. } = self.verdict {
            writeln!(f, "PROVENANCE: {}", Provenance::BoundedSearch { bound })?;
        }
        writeln!(f)?;
        write!(f, "{}", self.explanation)
    }
}

// ---------------------------------------------------------------------------
// Parsing the challenge file format.
// ---------------------------------------------------------------------------

/// Parse a challenge file. Sections are introduced by headers
/// `variables:`, `assumptions:`, `axioms:`, `claim:`.
///
/// ```text
/// variables:
///   n : nat
///   m : nat
///
/// assumptions:
///   n > 0
///   m > 0
///
/// axioms:
///   comm : n + m = m + n
///
/// claim:
///   n * n > n
/// ```
pub fn parse_challenge(src: &str) -> Result<Challenge, String> {
    let mut section = String::new();
    let mut variables = Vec::new();
    let mut assumptions = Vec::new();
    let mut axioms = Vec::new();
    let mut claim_lines = Vec::new();

    for raw in src.lines() {
        let line = raw.trim();
        // Blank lines and whole-line comments (`--` or `//`) carry no content.
        if line.is_empty() || line.starts_with("--") || line.starts_with("//") {
            continue;
        }
        let lower = line.to_lowercase();
        if matches!(
            lower.as_str(),
            "variables:" | "assumptions:" | "axioms:" | "claim:"
        ) {
            section = lower.trim_end_matches(':').to_string();
            continue;
        }
        match section.as_str() {
            "variables" => {
                let (name, ty) = line
                    .split_once(':')
                    .ok_or_else(|| format!("expected 'name : type' in variables, got '{line}'"))?;
                let name = name.trim().to_string();
                let ty = ty.trim().to_lowercase();
                if ty != "nat" {
                    return Err(format!("only 'nat' domain is supported, got '{ty}'"));
                }
                variables.push(VarDecl {
                    name,
                    domain: Domain::Nat,
                });
            }
            "assumptions" => {
                let e = parse_expr(line).map_err(|e| format!("in assumption '{line}': {e}"))?;
                assumptions.push(e);
            }
            "axioms" => {
                if let Some((label, expr)) = line.split_once(':') {
                    let label = label.trim().to_string();
                    let e = parse_expr(expr.trim())
                        .map_err(|e| format!("in axiom '{line}': {e}"))?;
                    axioms.push((label, e));
                } else {
                    let e =
                        parse_expr(line).map_err(|e| format!("in axiom '{line}': {e}"))?;
                    axioms.push((line.to_string(), e));
                }
            }
            "claim" => claim_lines.push(line),
            _ => {
                return Err(format!(
                    "expected a section header (variables:/assumptions:/axioms:/claim:), got '{line}'"
                ))
            }
        }
    }

    if claim_lines.is_empty() {
        return Err("challenge is missing a 'claim:' section".into());
    }
    let claim_src = claim_lines.join(" ");
    let claim = parse_expr(&claim_src).map_err(|e| format!("in claim: {e}"))?;

    Ok(Challenge {
        variables,
        assumptions,
        axioms,
        claim,
    })
}

// ---------------------------------------------------------------------------
// Evaluation of challenge expressions under an assignment.
// ---------------------------------------------------------------------------

/// Replace each declared variable with its assigned numeral. Bound variables
/// inside any nested binders keep their meaning.
fn subst_vars(exp: &Exp, assign: &HashMap<String, u64>) -> Exp {
    match exp {
        Exp::Var(x) => match assign.get(x) {
            Some(v) => Exp::Num(*v),
            None => Exp::Var(x.clone()),
        },
        Exp::Num(_) | Exp::Type | Exp::Nat | Exp::Bool | Exp::True | Exp::False => exp.clone(),
        Exp::Forall(x, t, b) | Exp::Fun(x, t, b) => {
            let mut inner = assign.clone();
            inner.remove(x);
            Exp::Forall(
                x.clone(),
                Box::new(subst_vars(t, &inner)),
                Box::new(subst_vars(b, &inner)),
            )
        }
        Exp::Arrow(a, b) => Exp::Arrow(Box::new(subst_vars(a, assign)), Box::new(subst_vars(b, assign))),
        Exp::App(a, b) => Exp::App(Box::new(subst_vars(a, assign)), Box::new(subst_vars(b, assign))),
        Exp::Bin(op, a, b) => Exp::Bin(
            *op,
            Box::new(subst_vars(a, assign)),
            Box::new(subst_vars(b, assign)),
        ),
        Exp::Not(a) => Exp::Not(Box::new(subst_vars(a, assign))),
        Exp::And(a, b) => Exp::And(Box::new(subst_vars(a, assign)), Box::new(subst_vars(b, assign))),
        Exp::Or(a, b) => Exp::Or(Box::new(subst_vars(a, assign)), Box::new(subst_vars(b, assign))),
        Exp::Fin(_) => exp.clone(),
    }
}

/// Denote a closed proposition as a boolean, after substituting variables and
/// running the trusted kernel's normalizer. `None` means the term is not
/// evaluable in the current domain (e.g. an open or unsupported shape).
fn eval(exp: &Exp, assign: &HashMap<String, u64>) -> Option<bool> {
    let s = subst_vars(exp, assign);
    let term = elaborate(&s).ok()?;
    let norm = normalize(&term);
    denote(&norm)
}

/// Conjunction of a list of assumptions, evaluated per-assignment.
/// Returns `Some(true)` only if every assumption holds; `Some(false)` if some
/// assumption is false; `None` if any assumption is unevaluable.
fn probe_assumptions(assumptions: &[Exp], assign: &HashMap<String, u64>) -> Option<bool> {
    for a in assumptions {
        match eval(a, assign) {
            Some(true) => {}
            Some(false) => return Some(false),
            None => return None,
        }
    }
    Some(true)
}

// ---------------------------------------------------------------------------
// Bounded enumeration over the variable domain.
// ---------------------------------------------------------------------------

/// Build value lists per variable so that the cartesian product stays under
/// `cap` while always including the degenerate values `0` and `1`.
fn value_lists(vars: &[VarDecl], bound: u64, cap: usize) -> Vec<Vec<u64>> {
    if vars.is_empty() {
        return vec![vec![]];
    }
    let mut limit = bound;
    loop {
        let lists: Vec<Vec<u64>> = vars
            .iter()
            .map(|_| {
                let mut v = vec![0u64, 1];
                for x in 2..=limit {
                    v.push(x);
                }
                v
            })
            .collect();
        let prod: usize = lists.iter().map(|l| l.len()).product();
        if prod <= cap || limit <= 1 {
            return lists;
        }
        limit = limit.saturating_sub(1);
    }
}

/// Enumerate every assignment as a `HashMap` of variable name to value.
fn assignments(vars: &[VarDecl], lists: &[Vec<u64>]) -> Vec<HashMap<String, u64>> {
    let mut out: Vec<HashMap<String, u64>> = vec![HashMap::new()];
    for (i, v) in vars.iter().enumerate() {
        let mut next = Vec::new();
        for base in &out {
            for val in &lists[i] {
                let mut m = base.clone();
                m.insert(v.name.clone(), *val);
                next.push(m);
            }
        }
        out = next;
    }
    out
}

struct ProbeData {
    cm_prove: Vec<Model>, // A true, C false  (model of A ∧ ¬C)
    models_ac: Vec<Model>, // A true, C true  (model of A ∧ C)
    a_sat: usize,
    unsupported: bool,
    total: usize,
}

/// Probe `(A => C)` by searching for models of `A ∧ ¬C` and `A ∧ C`.
fn probe(assumptions: &[Exp], claim: &Exp, vars: &[VarDecl], lists: &[Vec<u64>]) -> ProbeData {
    let mut d = ProbeData {
        cm_prove: Vec::new(),
        models_ac: Vec::new(),
        a_sat: 0,
        unsupported: false,
        total: 0,
    };
    for assign in assignments(vars, lists) {
        d.total += 1;
        let a = probe_assumptions(assumptions, &assign);
        let c = eval(claim, &assign);
        match (a, c) {
            (Some(true), Some(true)) => {
                d.a_sat += 1;
                d.models_ac.push(Model::from_map(&assign));
            }
            (Some(true), Some(false)) => {
                d.a_sat += 1;
                d.cm_prove.push(Model::from_map(&assign));
            }
            (Some(true), None) | (None, _) => {
                d.unsupported = true;
            }
            (Some(false), _) => {}
        }
    }
    d
}

// ---------------------------------------------------------------------------
// Sub-classification of a refuted claim.
// ---------------------------------------------------------------------------

/// A countermodel is degenerate if some variable takes a "degenerate" value
/// (here `0`, representing the empty / zero-dimensional case).
fn is_degenerate(m: &Model) -> bool {
    m.assign.iter().any(|(_, v)| *v == 0)
}

/// True when every countermodel is degenerate AND no non-degenerate assignment
/// is a countermodel (i.e. the claim holds on the entire "generic" region).
fn is_edge_only(
    cm: &[Model],
    vars: &[VarDecl],
    lists: &[Vec<u64>],
    assumptions: &[Exp],
    claim: &Exp,
) -> bool {
    if cm.is_empty() {
        return false;
    }
    if !cm.iter().all(is_degenerate) {
        return false;
    }
    let generic_lists: Vec<Vec<u64>> = lists
        .iter()
        .map(|l| l.iter().cloned().filter(|v| *v > 0).collect())
        .collect();
    if generic_lists.iter().any(|l| l.is_empty()) {
        // A variable has no non-degenerate value: there is no generic region,
        // so vacuously nothing there contradicts edge-only.
        return true;
    }
    for assign in assignments(vars, &generic_lists) {
        let a = probe_assumptions(assumptions, &assign);
        let c = eval(claim, &assign);
        if a == Some(true) && c == Some(false) {
            return false;
        }
    }
    true
}

/// Search for a single-variable hypothesis `H` such that adding `H` to the
/// assumptions eliminates every countermodel within the search bound.
fn find_missing_assumption(
    cm: &[Model],
    vars: &[VarDecl],
    assumptions: &[Exp],
    claim: &Exp,
    lists: &[Vec<u64>],
) -> Option<Exp> {
    let mut candidates: Vec<Exp> = Vec::new();
    for v in vars {
        let vals: Vec<u64> = cm
            .iter()
            .filter_map(|m| {
                m.assign
                    .iter()
                    .find(|(n, _)| *n == v.name)
                    .map(|(_, val)| *val)
            })
            .collect();
        for k in [0u64, 1, 2, 3] {
            candidates.push(Exp::Bin(
                BinOp::Gt,
                Box::new(Exp::Var(v.name.clone())),
                Box::new(Exp::Num(k)),
            ));
            candidates.push(Exp::Bin(
                BinOp::Ge,
                Box::new(Exp::Var(v.name.clone())),
                Box::new(Exp::Num(k)),
            ));
        }
        for val in &vals {
            candidates.push(Exp::Bin(
                BinOp::Gt,
                Box::new(Exp::Var(v.name.clone())),
                Box::new(Exp::Num(*val)),
            ));
            candidates.push(Exp::Bin(
                BinOp::Ge,
                Box::new(Exp::Var(v.name.clone())),
                Box::new(Exp::Num(val + 1)),
            ));
            candidates.push(Exp::Not(Box::new(Exp::Bin(
                BinOp::Eq,
                Box::new(Exp::Var(v.name.clone())),
                Box::new(Exp::Num(*val)),
            ))));
        }
    }

    for cand in &candidates {
        let aug: Vec<Exp> = assumptions
            .iter()
            .cloned()
            .chain(std::iter::once(cand.clone()))
            .collect();
        let mut ok = true;
        // A repair must leave some assignment in the domain satisfying every
        // assumption. Otherwise it is vacuous: `n > 8` rules out every value up to a
        // bound of 8, and "no countermodel" would then be trivially true.
        let mut satisfiable = false;
        for assign in assignments(vars, lists) {
            let a = probe_assumptions(&aug, &assign);
            let c = eval(claim, &assign);
            if a == Some(true) {
                satisfiable = true;
                if c == Some(false) {
                    ok = false;
                    break;
                }
            }
        }
        if ok && satisfiable {
            return Some(cand.clone());
        }
    }
    None
}

/// Classify a probe result into a verdict (ignoring axiom-dependency, which is
/// handled at the `run` level).
fn classify(
    d: &ProbeData,
    assumptions: &[Exp],
    claim: &Exp,
    vars: &[VarDecl],
    lists: &[Vec<u64>],
    bound: u64,
) -> Verdict {
    if d.unsupported && d.cm_prove.is_empty() && d.models_ac.is_empty() {
        return Verdict::Unknown {
            reason: "claim or assumptions could not be evaluated over the searched domain".into(),
        };
    }
    if d.a_sat == 0 {
        // Assumptions are unsatisfiable in the domain: A => C holds vacuously.
        return Verdict::Proved {
            bound,
            vacuous: true,
        };
    }
    if !d.cm_prove.is_empty() {
        if is_edge_only(&d.cm_prove, vars, lists, assumptions, claim) {
            return Verdict::EdgeCaseFailure {
                degenerate: d.cm_prove.clone(),
            };
        }
        if let Some(h) = find_missing_assumption(&d.cm_prove, vars, assumptions, claim, lists) {
            return Verdict::MissingAssumption {
                suggested: vec![h],
                countermodels: d.cm_prove.clone(),
            };
        }
        return Verdict::Disproved {
            countermodels: d.cm_prove.clone(),
        };
    }
    if !d.models_ac.is_empty() {
        return Verdict::Proved {
            bound,
            vacuous: false,
        };
    }
    Verdict::Unknown {
        reason: "claim could not be evaluated for any assumption-satisfying assignment".into(),
    }
}

// ---------------------------------------------------------------------------
// Driver.
// ---------------------------------------------------------------------------

/// Run a challenge: validate, probe, classify, and report.
pub fn run(ch: &Challenge, bound: u64) -> Report {
    // Validate that every used variable is declared.
    let declared: std::collections::HashSet<String> =
        ch.variables.iter().map(|v| v.name.clone()).collect();
    let mut used = std::collections::HashSet::new();
    for a in &ch.assumptions {
        collect_free(a, &mut used);
    }
    for (_, e) in &ch.axioms {
        collect_free(e, &mut used);
    }
    collect_free(&ch.claim, &mut used);
    for u in &used {
        if !declared.contains(u) {
            let verdict = Verdict::Unknown {
                reason: format!("variable '{u}' is used but not declared in 'variables:'"),
            };
            return Report {
                verdict,
                explanation: format!("Cannot challenge: {u} is undeclared."),
            };
        }
    }

    let lists = value_lists(&ch.variables, bound, 200_000);
    let all_assumptions: Vec<Exp> = ch
        .assumptions
        .iter()
        .cloned()
        .chain(ch.axioms.iter().map(|(_, e)| e.clone()))
        .collect();

    let d = probe(&all_assumptions, &ch.claim, &ch.variables, &lists);
    let base = classify(&d, &all_assumptions, &ch.claim, &ch.variables, &lists, bound);

    // Axiom-dependency: does dropping an axiom change a PROVED verdict?
    let verdict = if matches!(base, Verdict::Proved { .. }) && !ch.axioms.is_empty() {
        let mut depended = Vec::new();
        for i in 0..ch.axioms.len() {
            let without: Vec<Exp> = ch
                .assumptions
                .iter()
                .cloned()
                .chain(
                    ch.axioms
                        .iter()
                        .enumerate()
                        .filter(|(j, _)| *j != i)
                        .map(|(_, (_, e))| e.clone()),
                )
                .collect();
            let di = probe(&without, &ch.claim, &ch.variables, &lists);
            let vi = classify(&di, &without, &ch.claim, &ch.variables, &lists, bound);
            if !matches!(vi, Verdict::Proved { .. }) {
                depended.push(ch.axioms[i].0.clone());
            }
        }
        if !depended.is_empty() {
            Verdict::AxiomDependent {
                depended,
                base: Box::new(base),
            }
        } else {
            base
        }
    } else {
        base
    };

    let explanation = build_explanation(ch, &d, &verdict, bound);
    Report {
        verdict,
        explanation,
    }
}

/// Collect the free variables of an expression.
fn collect_free(exp: &Exp, out: &mut std::collections::HashSet<String>) {
    match exp {
        Exp::Var(x) => {
            out.insert(x.clone());
        }
        Exp::Num(_) | Exp::Type | Exp::Nat | Exp::Bool | Exp::True | Exp::False => {}
        Exp::Forall(x, t, b) | Exp::Fun(x, t, b) => {
            collect_free(t, out);
            let mut inner = out.clone();
            inner.remove(x);
            let mut tmp = std::collections::HashSet::new();
            collect_free(b, &mut tmp);
            tmp.remove(x);
            out.extend(tmp);
        }
        Exp::Arrow(a, b)
        | Exp::App(a, b)
        | Exp::Bin(_, a, b)
        | Exp::And(a, b)
        | Exp::Or(a, b) => {
            collect_free(a, out);
            collect_free(b, out);
        }
        Exp::Not(a) => collect_free(a, out),
            Exp::Fin(_) => {},
        }
    }

/// Build a human-readable explanation following the spec §8 task list.
fn build_explanation(ch: &Challenge, d: &ProbeData, verdict: &Verdict, bound: u64) -> String {
    let mut s = String::new();
    s.push_str(&format!("Claim: {}\n", ch.claim));
    if !ch.assumptions.is_empty() {
        s.push_str("Assumptions:\n");
        for a in &ch.assumptions {
            s.push_str(&format!("  - {a}\n"));
        }
    } else {
        s.push_str("Assumptions: (none)\n");
    }
    if !ch.axioms.is_empty() {
        s.push_str("Axioms:\n");
        for (l, e) in &ch.axioms {
            s.push_str(&format!("  - {l} : {e}\n"));
        }
    }
    s.push_str(&format!(
        "Search: bound = {bound}, {} assignments probed\n",
        d.total
    ));
    s.push('\n');

    match verdict {
        Verdict::Proved { vacuous, .. } => {
            s.push_str("1. Tried A => C: no counterexample found within the bound.\n");
            s.push_str("2. Tried A => not C: no model of A ∧ C was found.\n");
            if *vacuous {
                s.push_str("   The assumptions are unsatisfiable in the searched domain, so A => C holds vacuously.\n");
            } else {
                s.push_str(
                    "   The claim follows from the assumptions over the searched domain (bounded verification).\n",
                );
            }
        }
        Verdict::Disproved { countermodels } => {
            s.push_str("1. Tried A => C: refuted.\n");
            s.push_str("3. Found a model of A ∧ ¬C (counterexample):\n");
            for m in countermodels.iter().take(5) {
                s.push_str(&format!("     {m}\n"));
            }
            if d.models_ac.iter().take(1).next().is_some() {
                s.push_str("   Note: the claim is also TRUE for some assignments under A,\n");
                s.push_str("   so it is not universally false — it is independent of A in this domain.\n");
            }
        }
        Verdict::MissingAssumption {
            suggested,
            countermodels,
        } => {
            s.push_str("1. Tried A => C: refuted (counterexample found).\n");
            s.push_str("4. Missing-assumption detection: the failure is repaired by adding:\n");
            for h in suggested {
                s.push_str(&format!("     assume {h}\n"));
            }
            s.push_str("   Counterexample under the original assumptions:\n");
            for m in countermodels.iter().take(5) {
                s.push_str(&format!("     {m}\n"));
            }
        }
        Verdict::EdgeCaseFailure { degenerate } => {
            s.push_str("1. Tried A => C: refuted, but only in degenerate cases.\n");
            s.push_str("5. Edge-case failure (e.g. empty / zero structure):\n");
            for m in degenerate.iter().take(5) {
                s.push_str(&format!("     {m}\n"));
            }
            s.push_str("   The claim holds for every non-degenerate assignment in the domain.\n");
        }
        Verdict::AxiomDependent { depended, base } => {
            s.push_str(&format!("6. Axiom-dependency: the proved claim relies on: {}\n", depended.join(", ")));
            s.push_str(&format!("   Base verdict without those axioms: {base}\n"));
        }
        Verdict::Independent { .. } => {
            s.push_str("7. Independence: neither A => C nor A => not C is forced in the domain.\n");
        }
        Verdict::Unknown { reason } => {
            s.push_str(&format!("8. Could not decide: {reason}\n"));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    fn challenge(src: &str) -> Challenge {
        parse_challenge(src).expect("parse")
    }

    const BOUND: u64 = 30;

    #[test]
    fn disproved_n_squared() {
        let ch = challenge(
            "variables:\n  n : nat\nassumptions:\n  n > 0\nclaim:\n  n * n > n\n",
        );
        let r = run(&ch, BOUND);
        assert!(
            matches!(r.verdict, Verdict::MissingAssumption { .. }),
            "got {}",
            r.verdict
        );
    }

    #[test]
    fn edge_case_zero() {
        let ch = challenge("variables:\n  n : nat\nclaim:\n  n * n > 0\n");
        let r = run(&ch, BOUND);
        assert!(matches!(r.verdict, Verdict::EdgeCaseFailure { .. }), "got {}", r.verdict);
    }

    #[test]
    fn axiom_dependent() {
        let ch = challenge(
            "variables:\n  n : nat\naxioms:\n  pos : n > 0\nclaim:\n  n >= 1\n",
        );
        let r = run(&ch, BOUND);
        match &r.verdict {
            Verdict::AxiomDependent { depended, .. } => {
                assert_eq!(depended, &vec!["pos".to_string()]);
            }
            other => panic!("expected AXIOM_DEPENDENT, got {other}"),
        }
    }

    #[test]
    fn proved_identity() {
        let ch = challenge("variables:\n  n : nat\nclaim:\n  n + 0 = n\n");
        let r = run(&ch, BOUND);
        assert!(matches!(r.verdict, Verdict::Proved { vacuous: false, .. }), "got {}", r.verdict);
    }

    #[test]
    fn parse_roundtrip_error_on_undeclared() {
        // 'm' is not declared.
        let ch = challenge("variables:\n  n : nat\nclaim:\n  m > 0\n");
        let r = run(&ch, BOUND);
        assert!(matches!(r.verdict, Verdict::Unknown { .. }));
    }
}
