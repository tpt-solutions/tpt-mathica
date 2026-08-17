//! `tpt-mathica` command-line interface.

use std::collections::HashSet;
use std::process::exit;

use elaborator::elaborate;
use kernel::{infer, Context};
use parser::ast::{Decl, Exp};
use parser::{parse_decls, parse_expr};

const DEFAULT_BOUND: u64 = 100;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        print_help();
        return;
    }
    match args[0].as_str() {
        "conjecture" => cmd_conjecture(&args[1..]),
        "check" => cmd_check(&args[1..]),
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
    println!("  tpt-mathica conjecture <expr>   search for a counterexample to <expr>");
    println!("  tpt-mathica check <file>         type-check declarations in <file>");
}

fn cmd_conjecture(args: &[String]) {
    let input = args.join(" ");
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

    println!("Searching for counterexample (bound = {DEFAULT_BOUND})...");
    match counterexample::search(&term, DEFAULT_BOUND) {
        counterexample::SearchOutcome::Counterexample(n) => {
            println!();
            println!("Found counterexample: n = {n}");
            println!();
            println!("Suggested repaired conjecture:");
            let repairs = counterexample::suggest_repairs(&exp, DEFAULT_BOUND);
            if repairs.is_empty() {
                println!("  (none found within bound)");
            } else {
                for r in &repairs {
                    println!("  {r}");
                }
            }
        }
        counterexample::SearchOutcome::Exhausted => {
            println!();
            println!("No counterexample found up to {DEFAULT_BOUND}.");
        }
        counterexample::SearchOutcome::Unsupported => {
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
        Exp::Num(_) | Exp::Type | Exp::Nat | Exp::Bool | Exp::True | Exp::False => {}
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
            if !matches!(inferred.as_ref(), kernel::term::Term::Sort(_)) {
                return Err(format!("statement is not a proposition/type: {inferred:?}"));
            }
            Ok(())
        }
        Decl::Definition { ty, body, .. } => {
            let t_body = elaborate(body)?;
            let inferred = infer(ctx, &t_body).map_err(|e| e.to_string())?;
            let t_ty = elaborate(ty)?;
            if !kernel::normalize::def_eq(&inferred, &t_ty) {
                return Err(format!(
                    "definition body has type {inferred:?}, expected {t_ty:?}"
                ));
            }
            Ok(())
        }
    }
}

