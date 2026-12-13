//! `Checker` reuses results for declarations an edit cannot affect. Every
//! cached answer must match a fresh `check_program` on the same source.

use tpt_mathica_elaborator::{check_program, Checker};

const BASE: &str = "\
definition a : nat := 2
definition b : nat := 3
theorem ta : a = 2 := refl
theorem tb : b = 3 := refl
";

fn fresh(src: &str) -> Vec<(String, Result<(), String>)> {
    check_program(src).unwrap()
}

#[test]
fn an_unchanged_program_is_answered_entirely_from_the_cache() {
    let mut c = Checker::new();
    let first = c.check(BASE).unwrap();
    assert_eq!((c.last_hits(), c.last_misses()), (0, 2));
    let second = c.check(BASE).unwrap();
    assert_eq!((c.last_hits(), c.last_misses()), (2, 0));
    assert_eq!(first, second);
    assert_eq!(second, fresh(BASE));
}

#[test]
fn changing_a_definition_rechecks_only_the_declarations_that_use_it() {
    let mut c = Checker::new();
    c.check(BASE).unwrap();

    // `a` changes, so `ta` (which names `a`) must be rechecked and now fails.
    // `tb` does not mention `a`, so it is answered from the cache.
    let edited = BASE.replace("definition a : nat := 2", "definition a : nat := 4");
    let res = c.check(&edited).unwrap();
    assert_eq!((c.last_hits(), c.last_misses()), (1, 1));
    assert_eq!(res, fresh(&edited));
    assert!(res.iter().any(|(n, r)| n == "ta" && r.is_err()));
    assert!(res.iter().any(|(n, r)| n == "tb" && r.is_ok()));
}

#[test]
fn editing_one_theorem_rechecks_only_that_theorem() {
    let mut c = Checker::new();
    c.check(BASE).unwrap();

    let edited = BASE.replace("theorem tb : b = 3 := refl", "theorem tb : b = 3 := refl\ntheorem tc : b = 3 := refl");
    let res = c.check(&edited).unwrap();
    assert_eq!((c.last_hits(), c.last_misses()), (2, 1));
    assert_eq!(res, fresh(&edited));
}

#[test]
fn a_definition_nobody_names_does_not_invalidate_theorems() {
    // This is the benchmark's edit: the last definition changes and no
    // theorem before it mentions it.
    let src = "\
definition d0 : nat := 0
definition last : nat := 1
theorem t0 : d0 = 0 := refl
";
    let mut c = Checker::new();
    c.check(src).unwrap();
    let edited = src.replace("definition last : nat := 1", "definition last : nat := 2");
    let res = c.check(&edited).unwrap();
    assert_eq!((c.last_hits(), c.last_misses()), (1, 0));
    assert_eq!(res, fresh(&edited));
}

#[test]
fn a_name_that_becomes_defined_later_is_not_answered_from_an_older_result() {
    // Before `x` exists, `t` fails with an unbound name. After `x` is defined
    // earlier in the file, the same theorem must be checked again.
    let mut c = Checker::new();
    let without = "theorem t : x = 1 := refl\n";
    let r1 = c.check(without).unwrap();
    assert!(r1[0].1.is_err());

    let with = "definition x : nat := 1\ntheorem t : x = 1 := refl\n";
    let r2 = c.check(with).unwrap();
    assert_eq!(r2, fresh(with));
    assert!(r2[1].1.is_ok(), "{:?}", r2[1].1);
}
