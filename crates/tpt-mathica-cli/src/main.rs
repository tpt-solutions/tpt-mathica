//! `tpt-mathica` command-line interface.

use std::collections::HashSet;
use std::process::exit;

use tpt_mathica_elaborator::elaborate;
use tpt_mathica_kernel::{infer, Context};
use tpt_mathica_parser::ast::{Decl, Exp};
use tpt_mathica_parser::{parse_decls, parse_expr};
use tpt_mathica_challenge::{parse_challenge, run as run_challenge};
use tpt_mathica_conjecture::{run as run_conjecture, Verdict};

mod dsl_cmd;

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
        "--help" | "-h" => print_help(),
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
    println!("  tpt-mathica conjecture <expr> [--random [N]]   search for a counterexample");
    println!("  tpt-mathica mutate <expr> [--bound N]          generate & classify mutants (spec §7.7, §12)");
    println!("  tpt-mathica check <file>                     type-check declarations");
    println!("  tpt-mathica challenge <file> [--bound N]      challenge a claim against assumptions (spec §8)");
    println!("  tpt-mathica dsl <file> [--domain D]            translate an econ/logic/crypto spec and print it");
    println!("  tpt-mathica stress <file> [--domain D] [--bound N] [--cases N] [--width W]");
    println!("                                                 stress-test properties and rules (exit 1 on failure)");
    println!("  tpt-mathica bridge <spec.lean> --fn NAME --exec \"CMD\" [--cases N] [--width W]");
    println!("                                                 differential test of a Lean def against CMD (exit 1 on mismatch)");
    println!();
    println!("OPTIONS:");
    println!("  --random [N]   use randomized property testing (N cases, default 256)");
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
                println!("  (none found within bound)");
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
    if args.is_empty() {
        eprintln!("check: expected a file path");
        exit(2);
    }
    let path = &args[0];
    let src = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(err) => {
            eprintln!("cannot read {path}: {err}");
            exit(1);
        }
    };
    let decls = match parse_decls(&src) {
        Ok(d) => d,
        Err(err) => {
            eprintln!("parse error: {err}");
            exit(1);
        }
    };
    let mut ctx = Context::new();
    let mut ok = true;
    for decl in &decls {
        if let Err(err) = check_decl(&mut ctx, decl) {
            ok = false;
            eprintln!("  [FAIL] {name}: {err}", name = decl_name(decl));
        } else {
            println!("  [OK]   {name}", name = decl_name(decl));
        }
    }
    if !ok {
        exit(1);
    }
}

fn cmd_mutate(args: &[String]) {
    let mut bound: u64 = DEFAULT_BOUND;
    let mut expr_parts = Vec::new();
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

    let mut proved = 0;
    let mut disproved = 0;
    let mut unknown = 0;
    for c in &report.candidates {
        match &c.verdict {
            Verdict::Proved => proved += 1,
            Verdict::Disproved(vals) => {
                disproved += 1;
                let v = vals.iter().map(|d| d.to_string()).collect::<Vec<_>>().join(", ");
                println!("  [DISPROVED] ({}) {}  <- counterexample: {v}", c.rule.name(), c.expr);
            }
            Verdict::Unknown => unknown += 1,
        }
    }
    // Show the proved mutants compactly (they are the "surviving" repairs).
    println!();
    println!("Provable mutants ({}):", proved);
    for c in report.proved() {
        println!("  [PROVED] ({}) {}", c.rule.name(), c.expr);
    }
    println!();
    println!(
        "Summary: {} candidates | {} proved | {} disproved | {} unknown",
        report.candidates.len(),
        proved,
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

fn decl_name(decl: &Decl) -> &str {
    match decl {
        Decl::Theorem { name, .. } | Decl::Definition { name, .. } | Decl::Conjecture { name, .. } => name,
    }
}

fn check_decl(ctx: &mut Context, decl: &Decl) -> Result<(), String> {
    match decl {
        Decl::Theorem { ty, .. } | Decl::Conjecture { ty, .. } => {
            let t = elaborate(ty)?;
            let inferred = infer(ctx, &t).map_err(|e| e.to_string())?;
            if !matches!(inferred.as_ref(), tpt_mathica_kernel::term::Term::Sort(_)) {
                return Err(format!("statement is not a proposition/type: {inferred:?}"));
            }
            Ok(())
        }
        Decl::Definition { ty, body, .. } => {
            let t_body = elaborate(body)?;
            let inferred = infer(ctx, &t_body).map_err(|e| e.to_string())?;
            let t_ty = elaborate(ty)?;
            if !tpt_mathica_kernel::normalize::def_eq(&inferred, &t_ty) {
                return Err(format!(
                    "definition body has type {inferred:?}, expected {t_ty:?}"
                ));
            }
            Ok(())
        }
    }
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
