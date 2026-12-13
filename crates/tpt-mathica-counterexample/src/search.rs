//! Bounded exhaustive counterexample search over `Nat`, `Bool`, and small
//! finite types (spec section 7.6).
//!
//! A conjecture is an elaborated kernel term of the shape
//! `Pi (x : Dom) (body x)`, possibly nested. Each binder's domain must be one
//! of:
//! - `Nat`              -> enumerate `0..=bound`
//! - `Bool` (`BoolTy`)  -> enumerate `true`, `false`
//! - `Fin n`            -> desugared by the elaborator into
//!   `forall (x : nat), (x < n) -> body`, so it is searched as a bounded `Nat`
//!   domain without extending the kernel.
//!
//! We instantiate the binders with the Cartesian product of their domains,
//! normalize the resulting proposition, and denote it. A counterexample is a
//! list of domain values (one per binder) for which the proposition is false.

use tpt_mathica_kernel::normalize::{denote, normalize, subst};
use tpt_mathica_kernel::term::RcTerm;
use tpt_mathica_kernel::term::Term;
use tpt_mathica_kernel::term::Term::*;

/// A concrete value drawn from one of the supported domains.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DomValue {
    Nat(u64),
    Bool(bool),
}

impl std::fmt::Display for DomValue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DomValue::Nat(n) => write!(f, "{n}"),
            DomValue::Bool(b) => write!(f, "{b}"),
        }
    }
}

/// Outcome of a bounded counterexample search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchOutcome {
    /// A tuple of values (one per binder) falsifying the conjecture.
    Counterexample(Vec<DomValue>),
    /// No counterexample was found up to the search bound.
    Exhausted,
    /// The conjecture could not be evaluated (unsupported domain or proposition
    /// shape).
    Unsupported,
}

/// Enumerate the test values for a domain term, or `None` if unsupported.
fn domain_values(dom: &RcTerm, bound: u64) -> Option<Vec<DomValue>> {
    match dom.as_ref() {
        Nat => Some((0..=bound).map(DomValue::Nat).collect()),
        Const(tpt_mathica_kernel::term::Prim::BoolTy) => {
            Some(vec![DomValue::Bool(true), DomValue::Bool(false)])
        }
        _ => None,
    }
}

/// Instantiate the leading binders of `term` with `values`, returning a closed
/// proposition. Each successive value substitutes de Bruijn index 0 (the
/// substitution shifts inner binders down by one).
fn instantiate(term: &RcTerm, values: &[DomValue]) -> RcTerm {
    let mut cur = term.clone();
    for v in values {
        let val = match v {
            DomValue::Nat(n) => Term::nat(*n),
            DomValue::Bool(b) => Term::bool(*b),
        };
        // Strip one outer binder and substitute its value into the body.
        cur = match cur.as_ref() {
            Pi { body, .. } => subst(body, &val, 0),
            _ => subst(&cur, &val, 0),
        };
    }
    cur
}

enum Step {
    Counterexample(Vec<DomValue>),
    Exhausted,
    Unsupported,
}

fn search_inner(term: &RcTerm, bound: u64, prefix: &mut Vec<DomValue>) -> Step {
    match term.as_ref() {
        Pi { dom, body } => {
            if let Some(values) = domain_values(dom, bound) {
                for v in values {
                    let val = match &v {
                        DomValue::Nat(n) => Term::nat(*n),
                        DomValue::Bool(b) => Term::bool(*b),
                    };
                    let inst = subst(body, &val, 0);
                    prefix.push(v);
                    match search_inner(&inst, bound, prefix) {
                        Step::Counterexample(c) => return Step::Counterexample(c),
                        Step::Unsupported => return Step::Unsupported,
                        Step::Exhausted => {}
                    }
                    prefix.pop();
                }
                Step::Exhausted
            } else {
                // The domain is not a concrete enumerable type, so this is a
                // propositional implication `dom -> body`. Denote the whole
                // (ground, after outer enumeration) proposition: `false` means
                // the hypothesis holds and the consequent fails, i.e. a
                // counterexample; `true` means this instance is satisfied.
                match denote(term) {
                    Some(true) => Step::Exhausted,
                    Some(false) => Step::Counterexample(prefix.clone()),
                    None => Step::Unsupported,
                }
            }
        }
        _ => match denote(term) {
            Some(true) => Step::Exhausted,
            Some(false) => Step::Counterexample(prefix.clone()),
            None => Step::Unsupported,
        },
    }
}

/// Search `term` for a counterexample within `0..=bound` for `Nat` binders
/// (and `true`/`false` for `Bool` binders).
pub fn search(term: &RcTerm, bound: u64) -> SearchOutcome {
    let mut prefix = Vec::new();
    match search_inner(term, bound, &mut prefix) {
        Step::Counterexample(c) => SearchOutcome::Counterexample(c),
        Step::Exhausted => SearchOutcome::Exhausted,
        Step::Unsupported => SearchOutcome::Unsupported,
    }
}

/// Produce a human-readable evaluation of a falsified conjecture at a given
/// counterexample (spec section 13). Returns `None` when the proposition is too
/// complex to render.
pub fn explain(term: &RcTerm, values: &[DomValue]) -> Option<String> {
    // Do not normalize the whole proposition first: that would collapse the
    // comparisons to bare truth values before they can be rendered.
    explain_term(&instantiate(term, values))
}

fn explain_term(t: &RcTerm) -> Option<String> {
    // Comparisons are rendered from the *unnormalized* term so the operands
    // stay readable (`1 > 0`) rather than collapsing to a bare truth value.
    match t.as_ref() {
        Pi { dom, body } => {
            // Implication / arrow: "<hypothesis>; <consequent>"
            let d = explain_term(dom)?;
            let b = explain_term(body)?;
            Some(format!("{d}; {b}"))
        }
        App { .. } => explain_app(t),
        _ => {
            let n = normalize(t);
            match n.as_ref() {
                Const(tpt_mathica_kernel::term::Prim::BTrue) => Some("true".to_string()),
                Const(tpt_mathica_kernel::term::Prim::BFalse) => Some("false".to_string()),
                _ => None,
            }
        }
    }
}

fn explain_app(t: &RcTerm) -> Option<String> {
    let (head, args) = collect_app(t);
    let truth = denote(t)?;
    let rendered: Vec<String> = args.iter().map(render_val).collect::<Option<_>>()?;
    let sym = match head.as_ref() {
        Const(tpt_mathica_kernel::term::Prim::Gt) => ">",
        Const(tpt_mathica_kernel::term::Prim::Ge) => ">=",
        Const(tpt_mathica_kernel::term::Prim::Lt) => "<",
        Const(tpt_mathica_kernel::term::Prim::Le) => "<=",
        Const(tpt_mathica_kernel::term::Prim::EqNat) => "=",
        _ => return None,
    };
    if rendered.len() != 2 {
        return None;
    }
    let s = format!("({} {} {}) is {}", rendered[0], sym, rendered[1], truth);
    Some(s)
}

/// Collect a function-application spine: `f a1 a2 ... an` -> (f, [a1..an]).
fn collect_app(t: &RcTerm) -> (RcTerm, Vec<RcTerm>) {
    let mut args = Vec::new();
    let mut cur = t.clone();
    while let App { f, a } = cur.as_ref() {
        args.push(a.clone());
        cur = f.clone();
    }
    args.reverse();
    (cur, args)
}

/// Render a closed term as a displayable value (`nat` numeral or `bool`).
fn render_val(t: &RcTerm) -> Option<String> {
    let t = normalize(t);
    match t.as_ref() {
        Const(tpt_mathica_kernel::term::Prim::BTrue) => Some("true".to_string()),
        Const(tpt_mathica_kernel::term::Prim::BFalse) => Some("false".to_string()),
        _ => Term::as_nat(&t).map(|n| n.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use crate::explain;
    use crate::search::{search, DomValue, SearchOutcome};
    use tpt_mathica_elaborator::elaborate;
    use tpt_mathica_parser::parse_expr;

    #[test]
    fn nat_counterexample() {
        // forall n : nat, n > 0 -> n * n > n   fails at n = 1
        let e = parse_expr("forall n : nat, n > 0 -> n * n > n").unwrap();
        let t = elaborate(&e).unwrap();
        match search(&t, 100) {
            SearchOutcome::Counterexample(v) => {
                assert_eq!(v, vec![DomValue::Nat(1)]);
            }
            other => panic!("expected counterexample, got {other:?}"),
        }
    }

    #[test]
    fn bool_domain_tautology() {
        // forall b : bool, b or (not b)  -- always true
        let e = parse_expr("forall b : bool, b or (not b)").unwrap();
        let t = elaborate(&e).unwrap();
        assert!(matches!(search(&t, 0), SearchOutcome::Exhausted));
    }

    #[test]
    fn bool_domain_counterexample() {
        // forall b : bool, b  -- false at b = false
        let e = parse_expr("forall b : bool, b").unwrap();
        let t = elaborate(&e).unwrap();
        match search(&t, 0) {
            SearchOutcome::Counterexample(v) => {
                assert_eq!(v, vec![DomValue::Bool(false)]);
            }
            other => panic!("expected counterexample, got {other:?}"),
        }
    }

    #[test]
    fn fin_domain_counterexample() {
        // forall x : Fin 3, x > 1  -- false at x = 0 and x = 1
        let e = parse_expr("forall x : Fin 3, x > 1").unwrap();
        let t = elaborate(&e).unwrap();
        match search(&t, 100) {
            SearchOutcome::Counterexample(v) => {
                assert!(matches!(v[0], DomValue::Nat(0) | DomValue::Nat(1)));
            }
            other => panic!("expected counterexample, got {other:?}"),
        }
    }

    #[test]
    fn explain_sanity() {
        let e = parse_expr("forall n : nat, n > 0 -> n * n > n").unwrap();
        let t = elaborate(&e).unwrap();
        let s = explain(&t, &[DomValue::Nat(1)]).unwrap();
        assert!(s.contains("1 > 0"), "got: {s}");
        assert!(s.contains("false"), "got: {s}");
    }
}// touch_marker_abc
