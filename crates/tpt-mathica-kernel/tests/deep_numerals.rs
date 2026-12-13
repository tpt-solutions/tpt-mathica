//! Large unary numerals are chains of `Succ`. Dropping, comparing and hashing a
//! chain must not recurse once per layer, so these tests run on a thread with a
//! small stack. Before the fix, each test overflowed that stack and aborted.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use tpt_mathica_kernel::normalize::{def_eq, normalize};
use tpt_mathica_kernel::term::{RcTerm, Term};
use tpt_mathica_kernel::{check, infer, Context, KernelError};

/// Layers per numeral. The recursive versions needed far more than 16 MB for this.
const DEPTH: u64 = 200_000;
/// Deliberately small, so that per-layer recursion would overflow.
const SMALL_STACK: usize = 16 * 1024 * 1024;

fn on_small_stack<F: FnOnce() + Send + 'static>(f: F) {
    std::thread::Builder::new()
        .stack_size(SMALL_STACK)
        .spawn(f)
        .expect("spawn")
        .join()
        .expect("thread panicked");
}

#[test]
fn dropping_a_deep_numeral_does_not_overflow() {
    on_small_stack(|| {
        let t = Term::nat(DEPTH);
        assert_eq!(Term::as_nat(&t), Some(DEPTH));
        drop(t);
    });
}

#[test]
fn comparing_deep_numerals_does_not_overflow() {
    on_small_stack(|| {
        let a = Term::nat(DEPTH);
        let b = Term::nat(DEPTH);
        assert!(a == b);
        assert!(a != Term::nat(DEPTH + 1));
        assert!(a != Term::nat(DEPTH - 1));
        // A numeral is never equal to a non-numeral with the same top layer.
        let wrapped: RcTerm = Rc::new(Term::Succ(Rc::new(Term::Nat)));
        assert!(*wrapped != *Term::nat(1));
    });
}

#[test]
fn hashing_deep_numerals_does_not_overflow_and_agrees_with_equality() {
    on_small_stack(|| {
        let digest = |t: &RcTerm| {
            let mut h = DefaultHasher::new();
            t.as_ref().hash(&mut h);
            h.finish()
        };
        let a = Term::nat(DEPTH);
        let b = Term::nat(DEPTH);
        assert_eq!(digest(&a), digest(&b));
        assert_ne!(digest(&a), digest(&Term::nat(DEPTH + 1)));
    });
}

#[test]
fn small_numerals_behave_as_before() {
    assert!(Term::nat(3) == Term::nat(3));
    assert!(Term::nat(3) != Term::nat(4));
    assert_eq!(Term::as_nat(&Term::nat(0)), Some(0));
    let mut h1 = DefaultHasher::new();
    Term::nat(5).hash(&mut h1);
    let mut h2 = DefaultHasher::new();
    Term::nat(5).hash(&mut h2);
    assert_eq!(h1.finish(), h2.finish());
}

#[test]
fn typing_a_deep_numeral_does_not_overflow() {
    on_small_stack(|| {
        let ctx = Context::new();
        let n = Term::nat(DEPTH);
        assert!(matches!(infer(&ctx, &n), Ok(t) if *t == Term::Nat));
        check(&ctx, &n, &Rc::new(Term::Nat)).expect("a numeral has type Nat");
    });
}

#[test]
fn ill_typed_chains_are_still_rejected() {
    on_small_stack(|| {
        let ctx = Context::new();
        // `succ (succ Nat)`: the base is a type, not a `Nat`, so the chain is rejected.
        let mut bad = Rc::new(Term::Nat);
        for _ in 0..DEPTH {
            bad = Term::succ(bad);
        }
        assert_eq!(infer(&ctx, &bad).err(), Some(KernelError::InvalidSucc));
    });
}

#[test]
fn normalizing_and_comparing_deep_numerals_does_not_overflow() {
    on_small_stack(|| {
        let a = Term::nat(DEPTH);
        let b = Term::nat(DEPTH);
        assert!(def_eq(&a, &b));
        assert!(!def_eq(&a, &Term::nat(DEPTH + 1)));
        assert_eq!(Term::as_nat(&normalize(&a)), Some(DEPTH));
    });
}
