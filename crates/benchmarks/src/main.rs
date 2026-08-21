//! Phase 11 benchmarks (spec §17).
//!
//! Lightweight, dependency-free timing harness measuring:
//!   1. Kernel checking speed (and a re-check / incremental latency proxy).
//!   2. Kernel normalization speed on arithmetic terms.
//!   3. Counterexample discovery latency and rate on a battery of false
//!      conjectures (spec §17 target: < 5s for 80% of small cases).
//!
//! Run with: `cargo run -p benchmarks --release`.

use std::hint::black_box;
use std::rc::Rc;
use std::time::{Duration, Instant};

use kernel::term::{Prim, Term};
use kernel::{check, Context};
use parser::parse_expr;
use elaborator::elaborate;
use counterexample::search;

/// Run `f` `iters` times, returning total elapsed time.
fn time_it(iters: u32, f: impl Fn()) -> Duration {
    let start = Instant::now();
    for _ in 0..iters {
        f();
        black_box(());
    }
    start.elapsed()
}

fn rate(iters: u32, f: impl Fn() -> bool) -> (u32, Duration) {
    let start = Instant::now();
    let mut ok = 0;
    for _ in 0..iters {
        if f() {
            ok += 1;
        }
        black_box(());
    }
    (ok, start.elapsed())
}

fn main() {
    println!("TPT Mathica benchmarks\n{}", "=".repeat(40));

    // ---------------------------------------------------------------------
    // 1. Kernel checking speed
    // ---------------------------------------------------------------------
    let goal_ty = Term::eq(Rc::new(Term::Nat), Term::nat(0), Term::nat(0));
    let proof = Term::refl(Rc::new(Term::Nat), Term::nat(0));
    let ctx = Context::new();
    let iters = 50_000;
    let d = time_it(iters, || {
        check(&ctx, &proof, &goal_ty).expect("kernel check should succeed");
    });
    println!(
        "[kernel] check(refl) x{iters}: {:.2?} total, {:.1} checks/sec",
        d,
        iters as f64 / d.as_secs_f64()
    );

    // ---------------------------------------------------------------------
    // 2. Kernel normalization speed (arithmetic)
    // ---------------------------------------------------------------------
    let expr = Term::app(
        Term::app(Term::const_(Prim::Add), Term::nat(12345)),
        Term::app(Term::app(Term::const_(Prim::Mul), Term::nat(67)), Term::nat(89)),
    );
    let iters = 200_000;
    let d = time_it(iters, || {
        let _ = kernel::normalize::normalize(&expr);
    });
    println!(
        "[kernel] normalize(arith) x{iters}: {:.2?} total, {:.1} norm/sec",
        d,
        iters as f64 / d.as_secs_f64()
    );

    // ---------------------------------------------------------------------
    // 3. Counterexample discovery rate & latency
    // ---------------------------------------------------------------------
    let false_conjectures = [
        "forall n : nat, n > 0 -> n * n > n",
        "forall n : nat, n + n = n",
        "forall n : nat, n > 1 -> n * n > n",
        "forall m : nat, forall n : nat, m + n = n + m", // true -> no cex
        "forall n : nat, n * 2 > n",
        "forall b : bool, b",
        "forall x : Fin 3, x > 1",
    ];
    let bound = 200u64;
    let per_case = 200u32;
    let mut total_ok = 0u32;
    let mut total_iters = 0u32;
    let mut slow = 0u32;
    println!("\n[cex] discovery latency (bound={bound}, {per_case} runs/case):");
    for src in false_conjectures {
        let term = elaborate(&parse_expr(src).unwrap()).unwrap();
        let (ok, d) = rate(per_case, || {
            matches!(search(&term, bound), counterexample::SearchOutcome::Counterexample(_))
        });
        // The `m + n = n + m` case is true, so "ok" (cex found) is intentionally 0.
        total_ok += ok;
        total_iters += per_case;
        let avg = d / per_case;
        if avg > Duration::from_millis(50) {
            slow += 1;
        }
        println!(
            "  {:>42}  cex found {}/{}  avg {:?}/run",
            src, ok, per_case, avg
        );
    }
    let discovery_rate = total_ok as f64 / total_iters as f64 * 100.0;
    println!(
        "[cex] overall discovery rate on false cases: {:.1}% (target: >=80% of small cases)",
        discovery_rate
    );
    println!(
        "[cex] cases averaging >50ms: {}/{} (spec target: <5s for 80%)",
        slow,
        false_conjectures.len()
    );

    println!("\nDone.");
}
