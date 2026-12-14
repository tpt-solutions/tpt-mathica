//! Golden tests for the documented CLI examples. Each test runs the built binary
//! on a file in `examples/` and checks the exit code and the key output lines,
//! so the README and `examples/` cannot drift from the binary unnoticed.

use std::path::PathBuf;
use std::process::{Command, Output};

const BIN: &str = env!("CARGO_BIN_EXE_tpt-mathica");

fn example(rel: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    root.join(rel).to_string_lossy().into_owned()
}

fn run(args: &[&str]) -> Output {
    Command::new(BIN).args(args).output().expect("failed to run tpt-mathica")
}

fn stdout(o: &Output) -> String {
    String::from_utf8_lossy(&o.stdout).into_owned()
}

fn stderr(o: &Output) -> String {
    String::from_utf8_lossy(&o.stderr).into_owned()
}

fn temp_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("tpt-mathica-golden-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

#[test]
fn check_passes_every_arithmetic_example() {
    let o = run(&["check", &example("examples/theorems/arithmetic.tpt")]);
    assert_eq!(o.status.code(), Some(0), "stderr: {}", stderr(&o));
    let out = stdout(&o);
    assert!(out.contains("[OK]   addition  (kernel-checked)"), "{out}");
    assert!(out.contains("[OK]   every_nat_equals_itself"), "{out}");
    assert!(!out.contains("[FAIL]"), "{out}");
}

#[test]
fn check_rejects_wrong_claims_and_stale_definitions() {
    let o = run(&["check", &example("examples/theorems/rejected.tpt")]);
    assert_eq!(o.status.code(), Some(1));
    let err = stderr(&o);
    assert!(err.contains("[FAIL] wrong_sum"), "{err}");
    assert!(err.contains("[FAIL] stale_definition"), "{err}");
    // The definition itself is well-typed; only its use in a proof is wrong.
    assert!(stdout(&o).contains("[OK]   five"), "{}", stdout(&o));
}

#[test]
fn check_records_declarations_in_the_database() {
    let db = temp_path("check.db");
    let _ = std::fs::remove_file(&db);
    let o = run(&[
        "check",
        &example("examples/theorems/rejected.tpt"),
        "--db",
        db.to_str().unwrap(),
    ]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stdout(&o).contains("recorded 5 declaration(s)"), "{}", stdout(&o));
    assert!(db.exists(), "database file was not created");
}

#[test]
fn new_writes_a_template_that_checks() {
    let out = temp_path("starter.tpt");
    let _ = std::fs::remove_file(&out);
    let o = run(&["new", "theorem", "--out", out.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let check = run(&["check", out.to_str().unwrap()]);
    assert_eq!(check.status.code(), Some(0), "{}{}", stdout(&check), stderr(&check));
}

#[test]
fn new_refuses_to_overwrite_without_force() {
    let out = temp_path("keep.tpt");
    std::fs::write(&out, "user work").unwrap();
    let o = run(&["new", "econ", "--out", out.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(1));
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "user work");
}

#[test]
fn new_rejects_unknown_template() {
    let o = run(&["new", "nonsense"]);
    assert_eq!(o.status.code(), Some(2));
}

#[test]
fn stress_finds_the_intended_pricing_violation() {
    let o = run(&["stress", &example("examples/discount.econ"), "--domain", "econ", "--cases", "300"]);
    assert_eq!(o.status.code(), Some(1));
    assert!(stdout(&o).contains("[FAILS]  no_overcharge at"), "{}", stdout(&o));
    assert!(stdout(&o).contains("why: rule `vip`"), "{}", stdout(&o));
    assert!(stdout(&o).contains("why: claim `(discount <= (price * qty))` is false"), "{}", stdout(&o));
}

#[test]
fn stress_solves_the_knights_puzzle() {
    let o = run(&["stress", &example("examples/knights.logic"), "--domain", "logic"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(stdout(&o).contains("A is a knight, B is a knave"), "{}", stdout(&o));
}

#[test]
fn bridge_reports_a_missing_implementation_as_exit_3() {
    // The command does not exist, so the check cannot run. That is not a mismatch.
    let o = run(&[
        "bridge",
        &example("examples/discount.lean"),
        "--fn",
        "net",
        "--exec",
        "definitely-not-a-real-command-tpt-mathica",
        "--cases",
        "5",
    ]);
    assert_eq!(o.status.code(), Some(3), "stdout: {} stderr: {}", stdout(&o), stderr(&o));
}

#[test]
fn lean_import_checks_statements_and_writes_the_library() {
    let lib = temp_path("lib.json");
    let _ = std::fs::remove_file(&lib);
    let o = run(&[
        "lean",
        "import",
        &example("examples/lean_mathlib_sample.json"),
        "--library",
        lib.to_str().unwrap(),
    ]);
    assert_eq!(o.status.code(), Some(0), "{}", stderr(&o));
    let out = stdout(&o);
    assert!(out.contains("[STATEMENT OK] Nat.add_zero"), "{out}");
    assert!(out.contains("3 statement(s) well-formed, 0 raw only"), "{out}");
    assert!(lib.exists());
}

#[test]
fn lean_export_round_trips_through_import() {
    let lib = temp_path("export-lib.json");
    let out_file = temp_path("export-out.json");
    let lib2 = temp_path("export-lib2.json");
    for p in [&lib, &out_file, &lib2] {
        let _ = std::fs::remove_file(p);
    }
    let imported = run(&[
        "lean",
        "import",
        &example("examples/lean_mathlib_sample.json"),
        "--library",
        lib.to_str().unwrap(),
    ]);
    assert_eq!(imported.status.code(), Some(0), "{}", stderr(&imported));

    let exported = run(&[
        "lean",
        "export",
        "--library",
        lib.to_str().unwrap(),
        "--out",
        out_file.to_str().unwrap(),
    ]);
    assert_eq!(exported.status.code(), Some(0), "{}", stderr(&exported));
    assert!(stdout(&exported).contains("Exported 3 lemma(s)"), "{}", stdout(&exported));

    let reimported = run(&[
        "lean",
        "import",
        out_file.to_str().unwrap(),
        "--library",
        lib2.to_str().unwrap(),
    ]);
    assert_eq!(reimported.status.code(), Some(0), "{}", stderr(&reimported));
    assert!(stdout(&reimported).contains("3 statement(s) well-formed"), "{}", stdout(&reimported));
}

#[test]
fn lean_export_rejects_unknown_options() {
    let o = run(&["lean", "export", "--bogus", "x"]);
    assert_eq!(o.status.code(), Some(2));
    assert!(stderr(&o).contains("unknown option: --bogus"), "{}", stderr(&o));
}

#[test]
fn conjecture_finds_a_counterexample_to_a_false_claim() {
    let o = run(&["conjecture", "forall n : nat, n + 0 = n + 1"]);
    assert_eq!(o.status.code(), Some(0));
    assert!(stdout(&o).contains("Found counterexample"), "{}", stdout(&o));
}

#[test]
fn usage_errors_exit_2() {
    assert_eq!(run(&["no-such-command"]).status.code(), Some(2));
    assert_eq!(run(&["check"]).status.code(), Some(2));
}

#[test]
fn check_can_rerun_against_the_same_database() {
    // Names are unique per database. Re-running an unchanged file reuses its rows.
    let db = temp_path("rerun.db");
    let _ = std::fs::remove_file(&db);
    let file = example("examples/theorems/arithmetic.tpt");
    for _ in 0..2 {
        let o = run(&["check", &file, "--db", db.to_str().unwrap()]);
        assert_eq!(o.status.code(), Some(0), "{}{}", stdout(&o), stderr(&o));
    }
}

/// The first Python that actually runs. On Windows `python3` is often a Store
/// alias that fails, so probe both names.
fn python_command() -> Option<&'static str> {
    ["python3", "python"].into_iter().find(|p| {
        Command::new(p)
            .arg("--version")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    })
}

#[test]
fn bridge_reports_the_intended_mismatch_and_the_fixed_version_agrees() {
    let Some(py) = python_command() else {
        eprintln!("skipped: no working Python 3 on PATH");
        return;
    };
    let lean = example("examples/discount.lean");
    let buggy = format!("{py} {}", example("examples/discount.py"));
    let fixed = format!("{py} {}", example("examples/discount_fixed.py"));

    let bad = run(&["bridge", &lean, "--fn", "net", "--exec", &buggy, "--cases", "500"]);
    assert_eq!(bad.status.code(), Some(1), "{}{}", stdout(&bad), stderr(&bad));
    assert!(stdout(&bad).contains("MISMATCH"), "{}", stdout(&bad));

    let good = run(&["bridge", &lean, "--fn", "net", "--exec", &fixed, "--cases", "500"]);
    assert_eq!(good.status.code(), Some(0), "{}{}", stdout(&good), stderr(&good));
}

/// Path to an example binary built alongside the tests. Cargo puts examples in
/// `target/<profile>/examples/`, while this test runs from `target/<profile>/deps/`,
/// so walk up from the test binary until an `examples/` directory holds the file.
fn built_example(name: &str) -> String {
    let exe = std::env::current_exe().expect("test binary path");
    let file = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    exe.ancestors()
        .skip(1)
        .map(|dir| dir.join("examples").join(&file))
        .find(|candidate| candidate.is_file())
        .unwrap_or_else(|| {
            panic!(
                "example `{file}` not found above {}; run `cargo build -p tpt-mathica-cli --examples` first",
                exe.display()
            )
        })
        .to_string_lossy()
        .into_owned()
}

#[test]
fn bridge_without_python_agrees_and_disagrees_as_documented() {
    // The Rust examples need no interpreter. They are built by
    // `cargo build -p tpt-mathica-cli --examples`, which CI runs before this test.
    let lean = example("examples/discount.lean");
    let fixed = built_example("discount_fixed");
    let buggy = built_example("discount_buggy");

    let good = run(&["bridge", &lean, "--fn", "net", "--exec", &fixed, "--cases", "500"]);
    assert_eq!(good.status.code(), Some(0), "{}{}", stdout(&good), stderr(&good));

    let bad = run(&["bridge", &lean, "--fn", "net", "--exec", &buggy, "--cases", "500"]);
    assert_eq!(bad.status.code(), Some(1), "{}{}", stdout(&bad), stderr(&bad));
    assert!(stdout(&bad).contains("minimal input: qty = 2, price = 5"), "{}", stdout(&bad));
}

#[test]
fn mutate_records_candidates_in_the_bank() {
    let db = temp_path("bank-golden.db");
    let _ = std::fs::remove_file(&db);
    let o = run(&["mutate", "forall n : nat, n + 0 = n", "--bound", "16", "--db", db.to_str().unwrap()]);
    assert_eq!(o.status.code(), Some(0), "{}{}", stdout(&o), stderr(&o));
    let list = run(&["bank", "list", "--db", db.to_str().unwrap()]);
    assert_eq!(list.status.code(), Some(0), "{}", stderr(&list));
    let out = stdout(&list);
    assert!(out.contains("forall n : nat, ((n + 0) = n)"), "{out}");
    assert!(out.contains("candidate(s) recorded"), "{out}");
}

// Domain packs (examples/packs): each correct pack holds, and each buggy twin
// fails in the way its comment describes.

#[test]
fn pack_tax_brackets_holds() {
    let o = run(&["stress", &example("examples/packs/tax_brackets.econ")]);
    assert_eq!(o.status.code(), Some(0), "{}", stdout(&o));
    assert!(stdout(&o).contains("no conflicts, gaps, or dead rules"), "{}", stdout(&o));
    assert!(stdout(&o).contains("[HOLDS]  tax_within_income"), "{}", stdout(&o));
}

#[test]
fn pack_tax_brackets_buggy_reports_the_overlap_as_a_conflict() {
    let o = run(&["stress", &example("examples/packs/tax_brackets_buggy.econ")]);
    assert_eq!(o.status.code(), Some(1), "{}", stdout(&o));
    assert!(
        stdout(&o).contains("conflict: rules `none` and `mid` disagree on `tax` at income = 10000"),
        "{}",
        stdout(&o)
    );
}

#[test]
fn pack_unit_conversion_holds() {
    let o = run(&["stress", &example("examples/packs/unit_conversion.econ")]);
    assert_eq!(o.status.code(), Some(0), "{}", stdout(&o));
    assert!(stdout(&o).contains("[HOLDS]  never_overstates"), "{}", stdout(&o));
    assert!(stdout(&o).contains("[HOLDS]  close_to_exact"), "{}", stdout(&o));
}

#[test]
fn pack_unit_conversion_buggy_rounds_up_and_is_caught_at_one_centimetre() {
    let o = run(&["stress", &example("examples/packs/unit_conversion_buggy.econ")]);
    assert_eq!(o.status.code(), Some(1), "{}", stdout(&o));
    assert!(stdout(&o).contains("[FAILS]  never_overstates at cm = 1"), "{}", stdout(&o));
}

#[test]
fn pack_shift_pay_holds() {
    let o = run(&["stress", &example("examples/packs/shift_pay.econ")]);
    assert_eq!(o.status.code(), Some(0), "{}", stdout(&o));
    assert!(stdout(&o).contains("no conflicts, gaps, or dead rules"), "{}", stdout(&o));
    assert!(stdout(&o).contains("[HOLDS]  overtime_is_worth_it"), "{}", stdout(&o));
}
