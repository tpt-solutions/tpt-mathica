//! Bounded exhaustive counterexample search over `Nat` (spec §7.6).
//!
//! A conjecture is an elaborated kernel term of the shape
//! `Pi (x : Nat) (body x)`. We instantiate `x` with successive numerals,
//! normalize, and denote the resulting proposition. A counterexample is a value
//! for which the proposition is false.

use kernel::normalize::{denote, normalize, subst};
use kernel::term::RcTerm;
use kernel::term::Term;

/// Outcome of a bounded counterexample search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SearchOutcome {
    /// A value falsifying the conjecture was found.
    Counterexample(u64),
    /// No counterexample was found up to the search bound.
    Exhausted,
    /// The conjecture could not be evaluated (non-`Nat` domain or unsupported
    /// proposition shape).
    Unsupported,
}

/// Search `term` for a counterexample over `0..=bound`.
pub fn search(term: &RcTerm, bound: u64) -> SearchOutcome {
    let (dom, body) = match term.as_ref() {
        Term::Pi { dom, body } => (dom, body),
        _ => return SearchOutcome::Unsupported,
    };
    if !matches!(dom.as_ref(), Term::Nat) {
        return SearchOutcome::Unsupported;
    }

    for n in 0..=bound {
        let inst = subst(body, &Term::nat(n), 0);
        let prop = normalize(&inst);
        match denote(&prop) {
            Some(true) => continue,
            Some(false) => return SearchOutcome::Counterexample(n),
            None => return SearchOutcome::Unsupported,
        }
    }
    SearchOutcome::Exhausted
}

#[cfg(test)]
mod tests {
    use kernel::normalize::{denote, normalize, subst};
    use kernel::term::Term;
    use elaborator::elaborate;
    use parser::parse_expr;

    #[test]
    fn prim_reduce_sanity() {
        use kernel::term::Prim;
        use kernel::prim::prim_reduce;
        // gt(1, 0) should be true
        let args = vec![Term::nat(1), Term::nat(0)];
        let r = prim_reduce(Prim::Gt, &args).unwrap();
        println!("gt(1,0) = {r:?}");
        assert!(matches!(r.as_ref(), Term::Const(kernel::term::Prim::BTrue)));
    }

    #[test]
    fn normalize_sanity() {
        let t = Term::app(
            Term::app(Term::const_(kernel::term::Prim::Gt), Term::nat(1)),
            Term::nat(0),
        );
        let n = normalize(&t);
        println!("normalize(gt 1 0) = {n:?}");
        assert!(matches!(n.as_ref(), Term::Const(kernel::term::Prim::BTrue)));
    }

    #[test]
    fn debug_conj() {
        let e = parse_expr("forall n : nat, n > 0 -> n * n > n").unwrap();
        let t = elaborate(&e).unwrap();
        if let Term::Pi { dom: _, body } = t.as_ref() {
            for n in 0..=2u64 {
                let inst = subst(body, &Term::nat(n), 0);
                let p = normalize(&inst);
                println!("n={n} INST={p:?} DENOTE={:?}", denote(&p));
            }
        }
    }
}

