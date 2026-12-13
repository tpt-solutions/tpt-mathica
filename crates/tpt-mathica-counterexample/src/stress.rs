//! Stress-test engine: boundary-biased, multi-variable counterexample search
//! over surface claims, shrinking of failing inputs, and rule analysis.
//!
//! This engine works on `tpt_mathica_parser::Exp` through the native evaluator in
//! [`crate::eval`], so it has no knowledge of the DSL or the CLI. Its focus is
//! edge cases:
//!
//! - **Candidates** are drawn from the bound `0..=bound` plus values the claim
//!   itself suggests: literals and their neighbours, `2k`, powers of two and
//!   their neighbours, and the largest value of the width.
//! - **Enumeration** is the Cartesian product of the candidate sets when it
//!   fits in the case budget, and otherwise a deterministic random sample.
//! - **Overflow** at the configured width is reported separately from logical
//!   failure, because it is an edge case of the arithmetic model rather than a
//!   falsified claim.
//! - **Shrinking** reduces a failing input to a smaller one that still fails.
//! - **Rule analysis** reports conflicting rules, gaps, and dead rules.
//!
//! Verdicts from this module are untrusted. The kernel remains the authority.

use std::collections::{BTreeMap, BTreeSet};

use tpt_mathica_parser::ast::{BinOp, Exp};

use crate::eval::{eval, max_for, Env, EvalError, Val};

/// Declared type of a quantified variable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarTy {
    Nat,
    Bool,
    /// `Fin n`: the values `0..n`.
    Fin(u64),
}

/// One value per variable, in declaration order.
pub type Assignment = Vec<(String, Val)>;

/// Search configuration.
#[derive(Debug, Clone, Copy)]
pub struct StressOpts {
    /// Exhaustive range `0..=bound` added to every `Nat` candidate set.
    pub bound: u64,
    /// Maximum number of inputs to evaluate.
    pub cases: u64,
    /// Bit width of naturals. Results that do not fit are overflow.
    pub width: u32,
    /// Seed for random sampling when the product exceeds `cases`.
    pub seed: u64,
}

impl Default for StressOpts {
    fn default() -> Self {
        StressOpts {
            bound: 50,
            cases: 100_000,
            width: 64,
            seed: 0x5EED,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// No counterexample was found within the budget.
    Holds,
    /// The claim is false. `witness` is the first falsifying input found;
    /// `minimal` is the shrunk version.
    Fails {
        witness: Assignment,
        minimal: Assignment,
    },
    /// The claim could not be evaluated.
    Inconclusive(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StressReport {
    pub name: String,
    pub verdict: Verdict,
    /// Shrunk input where width-limited arithmetic overflowed. This is an edge
    /// case, not a logical failure, and it can be set when the verdict is
    /// `Holds`.
    pub overflow: Option<Assignment>,
    /// Inputs evaluated.
    pub cases_run: u64,
}

/// A DSL rule: when `guard` holds, `effect` (of the form `target = expr`)
/// applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleSpec {
    pub name: String,
    pub guard: Exp,
    pub effect: Exp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleFinding {
    /// Two rules set the same target to different values under one input.
    Conflict {
        rules: (String, String),
        target: String,
        witness: Assignment,
    },
    /// No rule for `target` applies under this input.
    Gap {
        target: String,
        witness: Assignment,
    },
    /// The guard never held within the search budget.
    Dead { rule: String },
    /// The effect is not of the form `target = expr`, so it was not analysed.
    Unanalysed { rule: String, reason: String },
}

/// Render an assignment as `x = 1, y = true`.
pub fn render(a: &Assignment) -> String {
    if a.is_empty() {
        return "(no inputs)".into();
    }
    a.iter()
        .map(|(n, v)| format!("{n} = {v}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Check a claim of the form `forall x : T, ..., body` by stress testing.
/// Leading `forall` binders are the quantified variables. The body is the
/// claim.
pub fn stress_forall(name: &str, exp: &Exp, opts: &StressOpts) -> StressReport {
    match peel(exp) {
        Ok((binders, body)) => stress_claim(name, &binders, &[], body, opts),
        Err(e) => inconclusive(name, e),
    }
}

/// Stress test `body` over `binders`. When `rules` is non-empty, each rule
/// target (`target = expr`) is computed per input from the rules before the
/// body is judged, so the body may refer to targets as variables. A target
/// with no applicable rule is `0`, and that case is reported by
/// [`analyze_rules`] as a gap.
pub fn stress_claim(
    name: &str,
    binders: &[(String, VarTy)],
    rules: &[RuleSpec],
    body: &Exp,
    opts: &StressOpts,
) -> StressReport {
    let mut lits = Vec::new();
    literals(body, &mut lits);
    for r in rules {
        literals(&r.guard, &mut lits);
        literals(&r.effect, &mut lits);
    }
    let vars: Vec<(String, Vec<Val>)> = binders
        .iter()
        .map(|(n, t)| (n.clone(), domain(*t, &lits, opts)))
        .collect();

    let mut overflow: Option<Assignment> = None;
    let mut failing: Option<Assignment> = None;
    let mut error: Option<String> = None;
    let cases_run = enumerate(&vars, opts, |a| match judge(a, body, rules, opts) {
        Ok(Val::Bool(true)) => true,
        Ok(Val::Bool(false)) => {
            failing = Some(a.clone());
            false
        }
        Ok(Val::Nat(_)) => {
            error = Some("the claim is a number, not a proposition".into());
            false
        }
        Err(EvalError::Overflow) => {
            overflow.get_or_insert_with(|| a.clone());
            true
        }
        Err(e) => {
            error = Some(e.to_string());
            false
        }
    });

    let verdict = if let Some(e) = error {
        Verdict::Inconclusive(e)
    } else if let Some(w) = failing {
        let minimal = shrink(&vars, &w, &mut |a| {
            matches!(judge(a, body, rules, opts), Ok(Val::Bool(false)))
        });
        Verdict::Fails { witness: w, minimal }
    } else {
        Verdict::Holds
    };
    let overflow = overflow.map(|o| {
        shrink(&vars, &o, &mut |a| {
            matches!(judge(a, body, rules, opts), Err(EvalError::Overflow))
        })
    });
    StressReport {
        name: name.to_string(),
        verdict,
        overflow,
        cases_run,
    }
}

/// Evaluate `body` on one input, after computing rule targets.
fn judge(a: &Assignment, body: &Exp, rules: &[RuleSpec], opts: &StressOpts) -> Result<Val, EvalError> {
    let base = env_of(a);
    let env = with_targets(&base, rules, opts.width)?;
    eval(body, &env, opts.width)
}

/// Extend `base` with the value of each rule target. Rules for a target are
/// tried in declaration order; the first whose guard holds supplies the value.
fn with_targets(base: &Env, rules: &[RuleSpec], width: u32) -> Result<Env, EvalError> {
    let mut env = base.clone();
    let mut targets: Vec<&str> = Vec::new();
    for r in rules {
        if let Some((t, _)) = target_of(&r.effect) {
            if !targets.contains(&t) {
                targets.push(t);
            }
        }
    }
    for t in targets {
        let mut value = Val::Nat(0);
        for r in rules {
            if target_of(&r.effect).map(|x| x.0) != Some(t) {
                continue;
            }
            match eval(&r.guard, base, width)? {
                Val::Bool(true) => {
                    if let Some((_, rhs)) = target_of(&r.effect) {
                        value = eval(rhs, base, width)?;
                    }
                    break;
                }
                Val::Bool(false) => {}
                Val::Nat(_) => {
                    return Err(EvalError::TypeError(format!(
                        "guard of rule `{}` is not a proposition",
                        r.name
                    )))
                }
            }
        }
        env.insert(t.to_string(), value);
    }
    Ok(env)
}

/// Analyse a set of rules over `vars` for conflicts, gaps, and dead rules.
pub fn analyze_rules(
    vars: &[(String, VarTy)],
    rules: &[RuleSpec],
    opts: &StressOpts,
) -> Result<Vec<RuleFinding>, String> {
    let mut findings = Vec::new();
    let mut lits = Vec::new();
    for r in rules {
        literals(&r.guard, &mut lits);
        literals(&r.effect, &mut lits);
    }
    let domains: Vec<(String, Vec<Val>)> = vars
        .iter()
        .map(|(n, t)| (n.clone(), domain(*t, &lits, opts)))
        .collect();

    let mut by_target: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, r) in rules.iter().enumerate() {
        match target_of(&r.effect) {
            Some((t, _)) => by_target.entry(t.to_string()).or_default().push(i),
            None => findings.push(RuleFinding::Unanalysed {
                rule: r.name.clone(),
                reason: "the effect must have the form `target = expression`".into(),
            }),
        }
    }

    let mut ever_true = vec![false; rules.len()];
    let mut conflicts: BTreeMap<(usize, usize), Assignment> = BTreeMap::new();
    let mut gaps: BTreeMap<String, Assignment> = BTreeMap::new();
    let mut error: Option<String> = None;

    let run = enumerate(&domains, opts, |a| {
        let env = env_of(a);
        let mut guards: Vec<Option<bool>> = Vec::with_capacity(rules.len());
        for r in rules {
            match eval(&r.guard, &env, opts.width) {
                Ok(Val::Bool(b)) => guards.push(Some(b)),
                Err(EvalError::Overflow) => guards.push(None),
                Ok(Val::Nat(_)) => {
                    error = Some(format!("guard of rule `{}` is not a proposition", r.name));
                    return false;
                }
                Err(e) => {
                    error = Some(e.to_string());
                    return false;
                }
            }
        }
        for (i, g) in guards.iter().enumerate() {
            if *g == Some(true) {
                ever_true[i] = true;
            }
        }
        for (t, idxs) in &by_target {
            let known = idxs.iter().all(|&i| guards[i].is_some());
            if known && !idxs.iter().any(|&i| guards[i] == Some(true)) {
                gaps.entry(t.clone()).or_insert_with(|| a.clone());
            }
            for (k, &i) in idxs.iter().enumerate() {
                for &j in &idxs[k + 1..] {
                    if guards[i] != Some(true) || guards[j] != Some(true) {
                        continue;
                    }
                    let (Some((_, ri)), Some((_, rj))) =
                        (target_of(&rules[i].effect), target_of(&rules[j].effect))
                    else {
                        continue;
                    };
                    if let (Ok(vi), Ok(vj)) =
                        (eval(ri, &env, opts.width), eval(rj, &env, opts.width))
                    {
                        if vi != vj {
                            conflicts.entry((i, j)).or_insert_with(|| a.clone());
                        }
                    }
                }
            }
        }
        true
    });

    if let Some(e) = error {
        return Err(e);
    }
    for ((i, j), w) in conflicts {
        let target = target_of(&rules[i].effect).map(|(t, _)| t.to_string()).unwrap_or_default();
        findings.push(RuleFinding::Conflict {
            rules: (rules[i].name.clone(), rules[j].name.clone()),
            target,
            witness: w,
        });
    }
    for (target, w) in gaps {
        findings.push(RuleFinding::Gap { target, witness: w });
    }
    if run > 0 {
        for (i, r) in rules.iter().enumerate() {
            if !ever_true[i] {
                findings.push(RuleFinding::Dead {
                    rule: r.name.clone(),
                });
            }
        }
    }
    Ok(findings)
}

// ---------------------------------------------------------------------------
// internals
// ---------------------------------------------------------------------------

fn inconclusive(name: &str, reason: String) -> StressReport {
    StressReport {
        name: name.to_string(),
        verdict: Verdict::Inconclusive(reason),
        overflow: None,
        cases_run: 0,
    }
}

/// `target = expr` → `(target, expr)`.
fn target_of(effect: &Exp) -> Option<(&str, &Exp)> {
    match effect {
        Exp::Bin(BinOp::Eq, l, r) => match l.as_ref() {
            Exp::Var(t) => Some((t.as_str(), r.as_ref())),
            _ => None,
        },
        _ => None,
    }
}

type Peeled<'a> = (Vec<(String, VarTy)>, &'a Exp);

fn peel(exp: &Exp) -> Result<Peeled<'_>, String> {
    let mut vars = Vec::new();
    let mut cur = exp;
    while let Exp::Forall(x, ty, body) = cur {
        let vt = match ty.as_ref() {
            Exp::Nat => VarTy::Nat,
            Exp::Bool => VarTy::Bool,
            Exp::Fin(n) => VarTy::Fin(*n),
            other => return Err(format!("unsupported binder type `{other}`")),
        };
        vars.push((x.clone(), vt));
        cur = body;
    }
    Ok((vars, cur))
}

/// Collect every numeral in `exp`.
pub fn literals(exp: &Exp, out: &mut Vec<u64>) {
    match exp {
        Exp::Num(n) => out.push(*n),
        Exp::Forall(_, t, b) | Exp::Fun(_, t, b) => {
            literals(t, out);
            literals(b, out);
        }
        Exp::Arrow(a, b) | Exp::App(a, b) | Exp::Bin(_, a, b) | Exp::And(a, b) | Exp::Or(a, b) => {
            literals(a, out);
            literals(b, out);
        }
        Exp::Not(a) => literals(a, out),
        _ => {}
    }
}

/// Boundary-biased, ascending, deduplicated candidates for a `Nat`.
fn candidates(lits: &[u64], opts: &StressOpts) -> Vec<u128> {
    let max = max_for(opts.width);
    let mut set = BTreeSet::new();
    for v in 0..=opts.bound as u128 {
        set.insert(v);
    }
    for &k in lits {
        let k = k as u128;
        for d in [k.saturating_sub(1), k, k + 1, k.saturating_mul(2)] {
            set.insert(d);
        }
    }
    for e in 0..opts.width.min(127) {
        let p = 1u128 << e;
        for d in [p - 1, p, p + 1] {
            set.insert(d);
        }
    }
    set.insert(max);
    set.insert(max.saturating_sub(1));
    set.retain(|&v| v <= max);
    set.into_iter().collect()
}

pub fn domain(ty: VarTy, lits: &[u64], opts: &StressOpts) -> Vec<Val> {
    match ty {
        VarTy::Bool => vec![Val::Bool(false), Val::Bool(true)],
        VarTy::Nat => candidates(lits, opts).into_iter().map(Val::Nat).collect(),
        VarTy::Fin(n) => {
            let n = n as u128;
            if n <= 4096 {
                (0..n).map(Val::Nat).collect()
            } else {
                let mut vals: BTreeSet<u128> =
                    candidates(lits, opts).into_iter().filter(|&v| v < n).collect();
                if n > 0 {
                    vals.insert(n - 1);
                }
                vals.into_iter().map(Val::Nat).collect()
            }
        }
    }
}

fn env_of(a: &Assignment) -> Env {
    a.iter().cloned().collect()
}

fn key(v: Val) -> u128 {
    match v {
        Val::Nat(n) => n,
        Val::Bool(b) => b as u128,
    }
}

/// Run `f` on each input, returning the number of inputs run. `f` returns
/// `false` to stop early.
pub fn enumerate(
    vars: &[(String, Vec<Val>)],
    opts: &StressOpts,
    mut f: impl FnMut(&Assignment) -> bool,
) -> u64 {
    if vars.iter().any(|(_, d)| d.is_empty()) {
        return 0;
    }
    let total = vars
        .iter()
        .try_fold(1u64, |acc, (_, d)| acc.checked_mul(d.len() as u64));
    let mut run = 0u64;
    match total {
        Some(t) if t <= opts.cases => {
            for i in 0..t {
                let mut rem = i;
                let mut a: Assignment = vars
                    .iter()
                    .map(|(n, _)| (n.clone(), Val::Bool(false)))
                    .collect();
                for (slot, (_, d)) in a.iter_mut().zip(vars.iter()).rev() {
                    let len = d.len() as u64;
                    slot.1 = d[(rem % len) as usize];
                    rem /= len;
                }
                run += 1;
                if !f(&a) {
                    break;
                }
            }
        }
        _ => {
            let mut rng = Rng(opts.seed | 1);
            for _ in 0..opts.cases {
                let a: Assignment = vars
                    .iter()
                    .map(|(n, d)| (n.clone(), d[(rng.next() % d.len() as u64) as usize]))
                    .collect();
                run += 1;
                if !f(&a) {
                    break;
                }
            }
        }
    }
    run
}

/// Greedy shrinking: repeatedly replace one variable by a smaller candidate
/// while `still` holds.
pub fn shrink(
    vars: &[(String, Vec<Val>)],
    start: &Assignment,
    still: &mut impl FnMut(&Assignment) -> bool,
) -> Assignment {
    let mut cur = start.clone();
    loop {
        let mut improved = false;
        for i in 0..cur.len() {
            let cur_key = key(cur[i].1);
            for &cand in &vars[i].1 {
                if key(cand) >= cur_key {
                    break;
                }
                let mut t = cur.clone();
                t[i].1 = cand;
                if still(&t) {
                    cur = t;
                    improved = true;
                    break;
                }
            }
        }
        if !improved {
            return cur;
        }
    }
}

/// xorshift64: deterministic, dependency-free sampling.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
}

/// Lines that explain why a claim fails at input `a`. For each rule target it
/// shows every rule's guard at this input, and which one applies (the first
/// whose guard holds). For a comparison it shows both sides as well.
///
/// Lines are plain text for the caller to indent. Evaluation errors are reported
/// in the text, not raised.
pub fn explain_failure(a: &Assignment, rules: &[RuleSpec], body: &Exp, width: u32) -> Vec<String> {
    let base = env_of(a);
    let mut out = Vec::new();

    let mut targets: Vec<&str> = Vec::new();
    for r in rules {
        if let Some((t, _)) = target_of(&r.effect) {
            if !targets.contains(&t) {
                targets.push(t);
            }
        }
    }
    for t in &targets {
        let mut applied = false;
        for r in rules {
            let Some((target, rhs)) = target_of(&r.effect) else { continue };
            if target != *t {
                continue;
            }
            let guard = match eval(&r.guard, &base, width) {
                Ok(Val::Bool(b)) => b,
                Ok(Val::Nat(_)) => {
                    out.push(format!("rule `{}`: guard is not a proposition", r.name));
                    continue;
                }
                Err(e) => {
                    out.push(format!("rule `{}`: guard could not be evaluated ({e})", r.name));
                    continue;
                }
            };
            let verdict = if !guard {
                "does not apply".to_string()
            } else if applied {
                "skipped: an earlier rule applies".to_string()
            } else {
                applied = true;
                match eval(rhs, &base, width) {
                    Ok(v) => format!("applies, so {t} = {v}"),
                    Err(e) => format!("applies, but its value could not be evaluated ({e})"),
                }
            };
            out.push(format!("rule `{}` (guard `{}` is {guard}): {verdict}", r.name, r.guard));
        }
        if !applied {
            out.push(format!("no rule applies to `{t}`, so it is 0"));
        }
    }

    let env = match with_targets(&base, rules, width) {
        Ok(env) => env,
        Err(e) => {
            out.push(format!("targets could not be evaluated ({e})"));
            return out;
        }
    };
    let show = |r: &Result<Val, EvalError>| match r {
        Ok(v) => v.to_string(),
        Err(e) => format!("error ({e})"),
    };
    if let Exp::Bin(op, l, r) = body {
        if matches!(op, BinOp::Eq | BinOp::Gt | BinOp::Ge | BinOp::Lt | BinOp::Le) {
            let lv = eval(l, &env, width);
            let rv = eval(r, &env, width);
            out.push(format!("`{l}` is {}, `{r}` is {}", show(&lv), show(&rv)));
        }
    }
    out.push(format!("claim `{body}` is {}", show(&eval(body, &env, width))));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_mathica_parser::parse_expr;

    fn rule(name: &str, guard: &str, effect: &str) -> RuleSpec {
        RuleSpec {
            name: name.into(),
            guard: parse_expr(guard).unwrap(),
            effect: parse_expr(effect).unwrap(),
        }
    }

    #[test]
    fn off_by_one_boundary_is_minimal() {
        // `n > 10` is not implied by `n >= 10`: fails exactly at n = 10.
        let e = parse_expr("forall n : nat, n >= 10 -> n > 10").unwrap();
        let r = stress_forall("p", &e, &StressOpts::default());
        match r.verdict {
            Verdict::Fails { minimal, .. } => {
                assert_eq!(minimal, vec![("n".to_string(), Val::Nat(10))]);
            }
            other => panic!("expected failure, got {other:?}"),
        }
    }

    #[test]
    fn true_claim_holds() {
        let e = parse_expr("forall n : nat, n >= 10 -> n >= 10").unwrap();
        let r = stress_forall("p", &e, &StressOpts::default());
        assert_eq!(r.verdict, Verdict::Holds);
        assert!(r.overflow.is_none());
    }

    #[test]
    fn multi_variable_counterexample_shrinks() {
        // a + b < 100 fails once a + b >= 100; minimal input is (0, 100).
        let e = parse_expr("forall a : nat, forall b : nat, a + b < 100").unwrap();
        let r = stress_forall("p", &e, &StressOpts::default());
        match r.verdict {
            Verdict::Fails { minimal, .. } => assert_eq!(
                minimal,
                vec![("a".to_string(), Val::Nat(0)), ("b".to_string(), Val::Nat(100))]
            ),
            other => panic!("expected failure, got {other:?}"),
        }
    }

    #[test]
    fn overflow_is_separate_from_logical_failure() {
        // x * x >= x is true over unbounded naturals, but overflows 64 bits.
        let e = parse_expr("forall x : nat, x * x >= x").unwrap();
        let r = stress_forall("p", &e, &StressOpts::default());
        assert_eq!(r.verdict, Verdict::Holds);
        let o = r.overflow.expect("overflow witness");
        assert_eq!(o.len(), 1);
        // The shrunk witness is the least value that overflows 64 bits.
        assert_eq!(o[0].1, Val::Nat(1 << 32));
    }

    #[test]
    fn fin_binder_is_enumerated() {
        let e = parse_expr("forall x : Fin 3, x > 1").unwrap();
        let r = stress_forall("p", &e, &StressOpts::default());
        match r.verdict {
            Verdict::Fails { minimal, .. } => {
                assert_eq!(minimal, vec![("x".to_string(), Val::Nat(0))]);
            }
            other => panic!("expected failure, got {other:?}"),
        }
    }

    #[test]
    fn conflicting_rules_are_reported() {
        let vars = vec![("x".to_string(), VarTy::Nat)];
        let rules = vec![
            rule("bulk", "x >= 10", "d = 10"),
            rule("loyal", "x > 5", "d = 20"),
        ];
        let f = analyze_rules(&vars, &rules, &StressOpts::default()).unwrap();
        assert!(f.iter().any(|x| matches!(
            x,
            RuleFinding::Conflict { target, witness, .. }
                if target == "d" && witness == &vec![("x".to_string(), Val::Nat(10))]
        )), "{f:?}");
    }

    #[test]
    fn gap_and_dead_rules_are_reported() {
        let vars = vec![("x".to_string(), VarTy::Nat)];
        let rules = vec![rule("big", "x > 5", "d = 1"), rule("never", "x > x", "e = 1")];
        let f = analyze_rules(&vars, &rules, &StressOpts::default()).unwrap();
        assert!(f.iter().any(|x| matches!(x, RuleFinding::Gap { target, .. } if target == "d")), "{f:?}");
        assert!(f.iter().any(|x| matches!(x, RuleFinding::Dead { rule } if rule == "never")), "{f:?}");
    }
}
