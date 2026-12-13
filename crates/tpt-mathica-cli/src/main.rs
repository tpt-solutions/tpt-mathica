//! `tpt-mathica` command-line interface.

use std::collections::HashSet;
use std::process::exit;

use tpt_mathica_challenge::{parse_challenge, run as run_challenge};
use tpt_mathica_conjecture::{run as run_conjecture, Verdict};
use tpt_mathica_database::{Db, ObjectKind};
use tpt_mathica_elaborator::{check_program, elaborate};
use tpt_mathica_kernel::Provenance;
use tpt_mathica_parser::ast::{Decl, Exp};
use tpt_mathica_parser::{parse_decls, parse_expr};

mod dsl_cmd;
mod lean_cmd;
mod new_cmd;
mod watch_cmd;
mod bank_cmd;

const DEFAULT_BOUND: u64 = 100;

fn real_main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        print_help();
        return;
    }
    match args[0].as_str() {
        "conjecture" => cmd_conjecture(&args[1..]),
        "mutate" => cmd_mutate(&args[1..]),
        "check" => cmd_check(&args[1..]),
        "challenge" => cmd_challenge(&args[1..]),
        "dsl" => dsl_cmd::cmd_dsl(&args[1..]),
        "stress" => dsl_cmd::cmd_stress(&args[1..]),
        "bridge" => dsl_cmd::cmd_bridge(&args[1..]),
        "lean" => lean_cmd::cmd_lean(&args[1..]),
        "new" => new_cmd::cmd_new(&args[1..]),
        "watch" => watch_cmd::cmd_watch(&args[1..]),
        "bank" => bank_cmd::cmd_bank(&args[1..]),
        "--help" | "-h" | "help" => print_help(),
        "--version" | "-V" => println!("tpt-mathica {}", env!("CARGO_PKG_VERSION")),
        other => {
            eprintln!("unknown subcommand: {other}");
            print_help();
            exit(2);
        }
    }
}

fn print_help() {
    println!("tpt-mathica - mathematical reasoning lab");
    println!();
    println!("USAGE:");
    println!("  tpt-mathica check <file> [--db PATH]          type-check declarations and proof bodies");
    println!("  tpt-mathica conjecture <expr> [--random [N]]  search for a counterexample");
    println!("  tpt-mathica mutate <expr> [--bound N] [--db PATH]  generate and classify rewritten variants");
    println!("  tpt-mathica challenge <file> [--bound N]      challenge a claim against its assumptions");
    println!("  tpt-mathica dsl <file> [--domain D]           translate an econ, logic or crypto spec");
    println!("  tpt-mathica stress <file> [--domain D] [--bound N] [--cases N] [--width W]");
    println!("                                                stress-test properties and rules");
    println!("  tpt-mathica bridge <spec.lean> --fn NAME --exec \"CMD\" [--cases N] [--width W] [--timeout MS]");
    println!("                                                differential test of a Lean def against CMD");
    println!("  tpt-mathica lean import <lemmas.json> [--library PATH]");
    println!("  tpt-mathica lean export [--library PATH] [--out FILE]");
    println!("                                                import Lean lemma statements (no proofs accepted)");
    println!("  tpt-mathica bank list --db PATH               list conjectures recorded by mutate --db");
    println!("  tpt-mathica watch <file>                      re-check on save; print only changed verdicts");
    println!("  tpt-mathica new <econ|logic|crypto|theorem> [--out PATH] [--force]");
    println!("                                                write a commented starter file");
    println!("  tpt-mathica --version");
    println!();
    println!("OPTIONS:");
    println!("  --random [N]   randomized property testing for conjecture (N cases, default 256)");
    println!("  --db PATH      record checked declarations and failures in a SQLite database (check)");
    println!("  --bound N      search bound for enumeration (default {DEFAULT_BOUND})");
    println!();
    println!("EXIT CODES:");
    println!("  0  success: everything checked, or no counterexample found");
    println!("  1  a check failed: a declaration, property, or spec mismatch");
    println!("  2  usage error: bad arguments or an unknown command");
    println!("  3  the check could not run: the bridge's implementation or spec could not be executed");
    println!();
    println!("Example files: examples/ (see examples/README.md)");
}

/// Parse `conjecture` arguments into the conjecture expression and any flags.
fn parse_conjecture_args(args: &[String]) -> (String, bool, u32) {
    let mut expr_parts = Vec::new();
    let mut random = false;
    let mut cases: u32 = 256;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--random" => {
                random = true;
                // Optional case count in the next argument.
                if i + 1 < args.len() {
                    if let Ok(n) = args[i + 1].parse::<u32>() {
                        cases = n;
                        i += 1;
                    }
                }
            }
            other => expr_parts.push(other.to_string()),
        }
        i += 1;
    }
    (expr_parts.join(" "), random, cases)
}

fn cmd_conjecture(args: &[String]) {
    let (input, random, cases) = parse_conjecture_args(args);
    let exp = match parse_expr(&input) {
        Ok(e) => e,
        Err(err) => {
            eprintln!("parse error: {err}");
            exit(1);
        }
    };
    let exp = ensure_forall(exp);
    let term = match elaborate(&exp) {
        Ok(t) => t,
        Err(err) => {
            eprintln!("elaboration error: {err}");
            exit(1);
        }
    };

    println!("Searching for counterexample...");
    let outcome = if random {
        println!("  method = randomized property testing (cases = {cases})");
        tpt_mathica_counterexample::proptest_search(&term, cases, None)
    } else {
        println!("  method = bounded exhaustive enumeration (bound = {DEFAULT_BOUND})");
        tpt_mathica_counterexample::search(&term, DEFAULT_BOUND)
    };

    match outcome {
        tpt_mathica_counterexample::SearchOutcome::Counterexample(vals) => {
            let assignment = vals
                .iter()
                .map(|v| v.to_string())
                .collect::<Vec<_>>()
                .join(", ");
            println!();
            println!("Found counterexample: {assignment}");
            println!("  ({})", Provenance::NativeEvaluation);
            if let Some(eval) = tpt_mathica_counterexample::explain(&term, &vals) {
                println!();
                println!("Evaluation:");
                for line in eval.split(';') {
                    println!("  {line}");
                }
            }
            println!();
            println!("Suggested repaired conjecture:");
            let repairs = tpt_mathica_counterexample::suggest_repairs(&exp, DEFAULT_BOUND);
            if repairs.is_empty() {
                // No hypothesis to strengthen, so offer rewritten variants instead: the
                // ones that were proved, or that survived the bounded search.
                let report = run_conjecture(&exp, DEFAULT_BOUND);
                let survivors: Vec<_> = report
                    .candidates
                    .iter()
                    .filter(|c| matches!(c.verdict, Verdict::Proved | Verdict::NoCounterexample { .. }))
                    .take(5)
                    .collect();
                if survivors.is_empty() {
                    println!("  (none found within bound)");
                    println!("  note: no rewritten variant survived the bound either. Try a weaker or different claim.");
                } else {
                    println!("  rewritten variants with no counterexample within the bound (first {}):", survivors.len());
                    for c in survivors {
                        println!("  {}  ({})", c.expr, c.rule.name());
                    }
                    println!("  note: the bounded ones are not proofs. Only [PROVED] variants are certified.");
                }
            } else {
                for r in &repairs {
                    println!("  {r}");
                }
            }
        }
        tpt_mathica_counterexample::SearchOutcome::Exhausted => {
            println!();
            if random {
                println!("No counterexample found in {cases} random cases.");
            } else {
                println!("No counterexample found up to {DEFAULT_BOUND}.");
            }
        }
        tpt_mathica_counterexample::SearchOutcome::Unsupported => {
            println!();
            println!("Could not evaluate this conjecture (unsupported shape).");
        }
    }
}

/// If `exp` is not already a `forall`, wrap it quantifying the single free
/// variable (if exactly one) over `nat`.
fn ensure_forall(exp: Exp) -> Exp {
    if matches!(exp, Exp::Forall(_, _, _)) {
        return exp;
    }
    let free = free_vars(&exp);
    if free.len() == 1 {
        let v = free.into_iter().next().unwrap();
        Exp::Forall(v, Box::new(Exp::Nat), Box::new(exp))
    } else {
        exp
    }
}

fn free_vars(exp: &Exp) -> Vec<String> {
    let mut out = Vec::new();
    let mut bound: HashSet<String> = HashSet::new();
    free_vars_inner(exp, &mut bound, &mut out);
    out.sort();
    out.dedup();
    out
}

fn free_vars_inner(exp: &Exp, bound: &mut HashSet<String>, out: &mut Vec<String>) {
    match exp {
        Exp::Var(x) => {
            if !bound.contains(x) {
                out.push(x.clone());
            }
        }
        Exp::Num(_) | Exp::Type | Exp::Nat | Exp::Bool | Exp::Fin(_) | Exp::True | Exp::False => {}
        Exp::Forall(x, t, b) | Exp::Fun(x, t, b) => {
            free_vars_inner(t, bound, out);
            bound.insert(x.clone());
            free_vars_inner(b, bound, out);
            bound.remove(x);
        }
        Exp::Arrow(a, b)
        | Exp::App(a, b)
        | Exp::Bin(_, a, b)
        | Exp::And(a, b)
        | Exp::Or(a, b) => {
            free_vars_inner(a, bound, out);
            free_vars_inner(b, bound, out);
        }
        Exp::Not(a) => free_vars_inner(a, bound, out),
    }
}

fn cmd_check(args: &[String]) {
    let mut file: Option<String> = None;
    let mut db_path: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--db" => {
                let Some(p) = args.get(i + 1) else {
                    eprintln!("--db needs a path");
                    exit(2);
                };
                db_path = Some(p.clone());
                i += 2;
            }
            other => {
                if file.is_none() {
                    file = Some(other.to_string());
                }
                i += 1;
            }
        }
    }
    let Some(path) = file else {
        eprintln!("check: expected a file path");
        exit(2);
    };
    let path = &path;
    let src = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("cannot read {path}: {err}");
            exit(1);
        }
    };
    // `check_program` is the shared checker (also used by the LSP): it checks
    // theorem proof bodies through the kernel and unfolds earlier definitions.
    let results = match check_program(&src) {
        Ok(r) => r,
        Err(err) => {
            eprintln!("parse error: {err}");
            exit(1);
        }
    };
    let mut ok = true;
    for (name, result) in &results {
        match result {
            Ok(()) => println!("  [OK]   {name}  ({})", Provenance::KernelChecked),
            Err(err) => {
                ok = false;
                eprintln!("  [FAIL] {name}: {err}");
            }
        }
    }
    if let Some(db_path) = db_path {
        if let Err(err) = record_check(&db_path, path, &src, &results) {
            eprintln!("cannot record results in {db_path}: {err}");
            exit(1);
        }
        println!("recorded {} declaration(s) in {db_path}", results.len());
    }
    if !ok {
        exit(1);
    }
}

/// Store each declaration of a checked file, and each failure, in the database.
/// `results` comes from `check_program`, which yields one entry per declaration
/// in source order, so the two lists line up by index.
fn record_check(
    db_path: &str,
    source: &str,
    src: &str,
    results: &[(String, Result<(), String>)],
) -> Result<(), String> {
    let mut db = Db::open(std::path::Path::new(db_path)).map_err(|e| e.to_string())?;
    db.init().map_err(|e| e.to_string())?;
    let decls = parse_decls(src)?;
    for (decl, (_, result)) in decls.iter().zip(results) {
        let (kind, name, statement, body) = match decl {
            Decl::Theorem { name, ty, body } => {
                (ObjectKind::Theorem, name, ty.to_string(), Some(body.to_string()))
            }
            Decl::Definition { name, ty, body } => {
                (ObjectKind::Definition, name, ty.to_string(), Some(body.to_string()))
            }
            Decl::Conjecture { name, ty } => (ObjectKind::Conjecture, name, ty.to_string(), None),
        };
        // Names are unique per database. A re-run of the same declaration reuses
        // its row, so failures accumulate as a history. A changed declaration is
        // an error, because the stored statement would otherwise be stale.
        let id = match db.get_object(name).map_err(|e| e.to_string())? {
            Some(existing) => {
                if existing.statement != statement || existing.body != body {
                    return Err(format!(
                        "`{name}` is already recorded with a different statement or body; use a new --db file or rename it"
                    ));
                }
                existing.id
            }
            None => db
                .insert_object(kind, name, &statement, body.as_deref(), source)
                .map_err(|e| e.to_string())?,
        };
        if let Err(err) = result {
            db.insert_failed_attempt(id, "check", err)
                .map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn cmd_mutate(args: &[String]) {
    let mut bound: u64 = DEFAULT_BOUND;
    let mut db_path: Option<String> = None;
    let mut expr_parts = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--db" => {
                db_path = args.get(i + 1).cloned();
                i += 2;
            }
            "--bound" => {
                if let Some(next) = args.get(i + 1).and_then(|s| s.parse::<u64>().ok()) {
                    bound = next;
                }
                i += 2;
            }
            other => {
                expr_parts.push(other.to_string());
                i += 1;
            }
        }
    }
    let input = expr_parts.join(" ");
    let exp = match parse_expr(&input) {
        Ok(e) => e,
        Err(err) => {
            eprintln!("parse error: {err}");
            exit(1);
        }
    };
    let exp = ensure_forall(exp);

    println!("Generating and classifying mutants (bound = {bound})...");
    let report = run_conjecture(&exp, bound);
    if let Some(path) = &db_path {
        if let Err(e) = bank_cmd::record_report(path, &input, &report, bound) {
            eprintln!("cannot record candidates in {path}: {e}");
            exit(1);
        }
        println!("recorded {} candidate(s) in {path}", report.candidates.len());
    }

    let mut proved = 0;
    let mut disproved = 0;
    let mut survived = 0;
    let mut unknown = 0;
    for c in &report.candidates {
        match &c.verdict {
            Verdict::Proved => proved += 1,
            Verdict::Disproved(vals) => {
                disproved += 1;
                let v = vals.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(", ");
                println!("  [DISPROVED] ({}) {}  <- counterexample: {v}", c.rule.name(), c.expr);
            }
            Verdict::NoCounterexample { bound } => {
                survived += 1;
                println!(
                    "  [NO COUNTEREXAMPLE to {bound}, not proved] ({}) {}",
                    c.rule.name(),
                    c.expr
                );
            }
            Verdict::Unknown => unknown += 1,
        }
    }
    println!();
    println!("Certified proofs ({proved}):");
    for c in report.proved() {
        println!("  [PROVED] ({}) {}  ({})", c.rule.name(), c.expr, Provenance::StructuralProof);
    }
    println!();
    println!(
        "Summary: {} candidates | {} proved | {} no counterexample (bounded, not proved) | {} disproved | {} unknown",
        report.candidates.len(),
        proved,
        survived,
        disproved,
        unknown
    );
}

fn cmd_challenge(args: &[String]) {
    let mut bound: u64 = DEFAULT_BOUND;
    let mut file: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--bound" => {
                if let Some(next) = args.get(i + 1).and_then(|s| s.parse::<u64>().ok()) {
                    bound = next;
                }
                i += 2;
            }
            other => {
                if file.is_none() {
                    file = Some(other.to_string());
                }
                i += 1;
            }
        }
    }
    let Some(path) = file else {
        eprintln!("challenge: expected a file path");
        exit(2);
    };
    let src = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("cannot read {path}: {err}");
            exit(1);
        }
    };
    let ch = match parse_challenge(&src) {
        Ok(c) => c,
        Err(err) => {
            eprintln!("parse error: {err}");
            exit(1);
        }
    };
    // Run on a thread with a large stack: the challenge engine probes the whole
    // domain and the trusted kernel builds unary numerals, whose deep `Rc` chains
    // overflow the default 2 MB stack when bound × bound is large.
    let report = std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(move || run_challenge(&ch, bound))
        .unwrap()
        .join()
        .unwrap();
    println!("{report}");
}

/// Kernel traversals recurse once per numeral level, so bounded searches can
/// exceed the default 1 MB main-thread stack on Windows. Run on a thread with a
/// larger stack.
fn main() {
    let worker = std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(real_main)
        .expect("failed to spawn worker thread");
    if worker.join().is_err() {
        exit(101);
    }
}
