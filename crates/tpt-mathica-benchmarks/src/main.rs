//! Phase 11 benchmarks (spec §17).
//!
//! Lightweight, dependency-free timing harness measuring:
//!   1. Kernel checking speed (and a re-check / incremental latency proxy).
//!   2. Kernel normalization speed on arithmetic terms.
//!   3. Counterexample discovery latency and rate on a battery of false
//!      conjectures (spec §17 target: < 5s for 80% of small cases).
//!
//! Run with: `cargo run -p tpt-mathica-benchmarks --release`.

use std::hint::black_box;
use std::rc::Rc;
use std::time::{Duration, Instant};

use tpt_mathica_kernel::term::{Prim, Term};
use tpt_mathica_kernel::{check, Context};
use tpt_mathica_parser::parse_expr;
use tpt_mathica_elaborator::elaborate;
use tpt_mathica_counterexample::search;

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

fn real_main() {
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
        Term::app(Term::const_(Prim::Add), Term::nat(45)),
        Term::app(Term::app(Term::const_(Prim::Mul), Term::nat(6)), Term::nat(7)),
    );
    let iters = 20_000;
    let d = time_it(iters, || {
        let _ = tpt_mathica_kernel::normalize::normalize(&expr);
    });
    println!(
        "[kernel] normalize(arith) x{iters}: {:.2?} total, {:.1} norm/sec",
        d,
        iters as f64 / d.as_secs_f64()
    );

    // ---------------------------------------------------------------------
    // 3. Counterexample discovery rate & latency
    // ---------------------------------------------------------------------
    // (statement, is_false). True statements are included to check that the
    // search does not report spurious counterexamples.
    let cases: [(&str, bool); 7] = [
        ("forall n : nat, n > 0 -> n * n > n", true),
        ("forall n : nat, n + n = n", true),
        ("forall n : nat, n > 1 -> n * n > n", false),
        ("forall m : nat, forall n : nat, m + n = n + m", false),
        ("forall n : nat, n * 2 > n", true),
        ("forall b : bool, b", true),
        ("forall x : Fin 3, x > 1", true),
    ];
    let bound = 50u64;
    let per_case = 20u32;
    let mut false_found = 0u32;
    let mut false_total = 0u32;
    let mut spurious = 0u32;
    let mut slow = 0u32;
    println!("\n[cex] discovery latency (bound={bound}, {per_case} runs/case):");
    for (src, is_false) in cases {
        let term = elaborate(&parse_expr(src).unwrap()).unwrap();
        let (ok, d) = rate(per_case, || {
            matches!(search(&term, bound), tpt_mathica_counterexample::SearchOutcome::Counterexample(_))
        });
        if is_false {
            false_found += ok;
            false_total += per_case;
        } else {
            spurious += ok;
        }
        let avg = d / per_case;
        if avg > Duration::from_millis(50) {
            slow += 1;
        }
        let label = if is_false { "false" } else { "true " };
        println!(
            "  [{label}] {:>42}  cex found {}/{}  avg {:?}/run",
            src, ok, per_case, avg
        );
    }
    let discovery_rate = false_found as f64 / false_total as f64 * 100.0;
    println!(
        "[cex] discovery rate on false statements: {:.1}% (target: >=80% of small cases)",
        discovery_rate
    );
    println!("[cex] counterexamples reported for true statements: {spurious} (should be 0)");
    println!(
        "[cex] cases averaging >50ms: {}/{} (spec target: <5s for 80%)",
        slow,
        cases.len()
    );

    // ---------------------------------------------------------------------
    // 4. Proof repair success after definition changes
    // ---------------------------------------------------------------------
    // (label, program before, program after, expected blamed definition)
    // `None` means the change must not break any proof.
    let repair_cases: [(&str, &str, &str, Option<&str>); 5] = [
        (
            "c changed, proof uses c",
            "definition c : nat := 3\ntheorem t : c = 3 := refl\n",
            "definition c : nat := 4\ntheorem t : c = 3 := refl\n",
            Some("c"),
        ),
        (
            "c unchanged",
            "definition c : nat := 3\ntheorem t : c = 3 := refl\n",
            "definition c : nat := 3\ntheorem t : c = 3 := refl\n",
            None,
        ),
        (
            "d changed, proof uses only c",
            "definition c : nat := 3\ndefinition d : nat := 5\ntheorem t : c = 3 := refl\n",
            "definition c : nat := 3\ndefinition d : nat := 6\ntheorem t : c = 3 := refl\n",
            None,
        ),
        (
            "two changed, proof uses two",
            "definition two : nat := 2\ntheorem t : two = 2 := refl\n",
            "definition two : nat := 3\ntheorem t : two = 2 := refl\n",
            Some("two"),
        ),
        (
            "base changed, proof uses derived b := a",
            "definition a : nat := 1\ndefinition b : nat := a\ntheorem t : b = 1 := refl\n",
            "definition a : nat := 2\ndefinition b : nat := a\ntheorem t : b = 1 := refl\n",
            Some("a"),
        ),
    ];
    let mut repair_ok = 0u32;
    println!("\n[repair] suggestions after definition changes:");
    for (label, prev, new, blame) in repair_cases {
        let s = tpt_mathica_lsp::repair(new, Some(prev));
        let ok = match blame {
            Some(d) => s.len() == 1 && s[0].caused_by.iter().any(|c| c == d),
            None => s.is_empty(),
        };
        if ok {
            repair_ok += 1;
        }
        println!(
            "  [{}] {label}: {} suggestion(s)",
            if ok { "ok  " } else { "MISS" },
            s.len()
        );
    }
    println!(
        "[repair] success rate: {}/{} ({:.0}%)",
        repair_ok,
        repair_cases.len(),
        repair_ok as f64 / repair_cases.len() as f64 * 100.0
    );

    // ---------------------------------------------------------------------
    // 5. Recheck latency after one edit (whole-program recheck, and cached recheck)
    // ---------------------------------------------------------------------
    // The engine has no incremental cache, so an edit rechecks the program.
    // This measures how that latency grows with program size.
    fn chain_program(n: usize, last: u64) -> String {
        let mut s = String::from("definition d0 : nat := 0\n");
        for i in 1..n {
            s.push_str(&format!("definition d{i} : nat := d{}\n", i - 1));
        }
        s.push_str(&format!("definition last : nat := {last}\n"));
        for i in 0..n {
            s.push_str(&format!("theorem t{i} : d{i} = 0 := refl\n"));
        }
        s
    }
    println!("\n[recheck] whole-program recheck after one edit (5 runs each):");
    for n in [10usize, 50, 100] {
        let before = chain_program(n, 1);
        let after = chain_program(n, 2);
        let mut total = Duration::ZERO;
        for _ in 0..5 {
            let start = Instant::now();
            let r = black_box(tpt_mathica_elaborator::check_program(black_box(&before)));
            let r2 = black_box(tpt_mathica_elaborator::check_program(black_box(&after)));
            total += start.elapsed();
            assert!(r.is_ok() && r2.is_ok());
        }
        println!(
            "  {n:>4} definitions+theorems: avg {:.2}ms per (check + edited recheck)",
            total.as_secs_f64() * 1000.0 / 5.0
        );
    }

    // The same edit, rechecked with a `Checker` that keeps its cache. The edited
    // definition is not used by any theorem, so every theorem is answered from
    // the cache, and only the definitions are elaborated again.
    println!("\n[recheck] incremental (cached) recheck after the same edit (5 runs each):");
    for n in [10usize, 50, 100] {
        let before = chain_program(n, 1);
        let after = chain_program(n, 2);
        let mut checker = tpt_mathica_elaborator::Checker::new();
        assert!(checker.check(&before).is_ok());
        let mut total = Duration::ZERO;
        for _ in 0..5 {
            let start = Instant::now();
            let r = black_box(checker.check(black_box(&after)));
            total += start.elapsed();
            assert!(r.is_ok());
            assert_eq!(checker.last_misses(), 0, "theorems should all be cached");
            // Edit back, so the next run is again an edit of the cached program.
            assert!(checker.check(black_box(&before)).is_ok());
        }
        println!(
            "  {n:>4} definitions+theorems: avg {:.2}ms per edited recheck ({} of {} declarations from cache)",
            total.as_secs_f64() * 1000.0 / 5.0,
            checker.last_hits(),
            n + 1 + n
        );
    }

    println!("\nDone.");
}

/// The counterexample search recurses once per numeral level, so run the
/// harness on a thread with a stack large enough for bound-200 searches.
fn main() {
    let worker = std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(real_main)
        .expect("failed to spawn worker thread");
    if worker.join().is_err() {
        std::process::exit(101);
    }
}
