//! `dsl`, `stress`, and `bridge` subcommands.

use std::collections::HashMap;

use tpt_mathica_kernel::Provenance;
use std::process::exit;
use std::time::Duration;

use tpt_mathica_bridge::{differential, parse_defs, BridgeOpts, BridgeVerdict, CommandExec};
use tpt_mathica_counterexample::stress::{analyze_rules, render, stress_claim, RuleFinding, StressOpts, Verdict};
use tpt_mathica_dsl::{dialect, dialect_for_extension, Spec};

/// Positional arguments and `--flag value` pairs.
struct Args {
    pos: Vec<String>,
    flags: HashMap<String, String>,
}

fn parse_args(args: &[String]) -> Args {
    let mut pos = Vec::new();
    let mut flags = HashMap::new();
    let mut i = 0;
    while i < args.len() {
        if let Some(name) = args[i].strip_prefix("--") {
            match args.get(i + 1) {
                Some(v) => {
                    flags.insert(name.to_string(), v.clone());
                    i += 2;
                }
                None => {
                    eprintln!("--{name} needs a value");
                    exit(2);
                }
            }
        } else {
            pos.push(args[i].clone());
            i += 1;
        }
    }
    Args { pos, flags }
}

impl Args {
    fn num<T: std::str::FromStr>(&self, name: &str, default: T) -> T {
        match self.flags.get(name) {
            None => default,
            Some(v) => v.parse().unwrap_or_else(|_| {
                eprintln!("--{name}: `{v}` is not a number");
                exit(2)
            }),
        }
    }

    fn file(&self, usage: &str) -> &str {
        match self.pos.first() {
            Some(p) => p,
            None => {
                eprintln!("{usage}");
                exit(2);
            }
        }
    }
}

/// Read and translate a spec file. The dialect comes from `--domain`, or from
/// the file extension when the flag is absent.
fn load_spec(path: &str, flag_domain: Option<&String>) -> Spec {
    let name: String = match flag_domain {
        Some(d) => d.clone(),
        None => match std::path::Path::new(path)
            .extension()
            .and_then(|e| e.to_str())
            .and_then(dialect_for_extension)
        {
            Some(d) => d.to_string(),
            None => {
                eprintln!("cannot infer the dialect of {path}: use --domain econ|logic|crypto");
                exit(2);
            }
        },
    };
    let d = dialect(&name).unwrap_or_else(|| {
        eprintln!("unknown dialect `{name}` (expected econ, logic, or crypto)");
        exit(2);
    });
    let src = std::fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("cannot read {path}: {e}");
        exit(1);
    });
    d.parse(&src).unwrap_or_else(|e| {
        eprintln!("{path}: {e}");
        exit(1);
    })
}

fn stress_opts(a: &Args) -> StressOpts {
    let d = StressOpts::default();
    StressOpts {
        bound: a.num("bound", d.bound),
        cases: a.num("cases", d.cases),
        width: a.num("width", d.width),
        seed: a.num("seed", d.seed),
    }
}

/// `tpt-mathica dsl <file> [--domain D]`: translate and print the spec.
pub fn cmd_dsl(args: &[String]) {
    let a = parse_args(args);
    let path = a.file("dsl: expected a file path");
    let spec = load_spec(path, a.flags.get("domain"));
    println!("dialect: {}", spec.domain);
    if spec.solve {
        println!("puzzle: {} persons, {} statements", spec.vars.len(), spec.properties.len());
        for p in &spec.properties {
            println!("  {}: {}", p.name, p.claim);
        }
        return;
    }
    for (name, ty) in &spec.vars {
        println!("  var {name} : {}", ty_name(*ty));
    }
    for r in &spec.rules {
        println!("  rule {}: {} => {}", r.name, r.guard, r.effect);
    }
    for p in &spec.properties {
        if spec.rules.is_empty() {
            println!("  property {}: {}", p.name, spec.conjecture(p));
        } else {
            println!("  property {}: {}", p.name, p.claim);
        }
    }
}

/// `tpt-mathica stress <file> [--domain D] [--bound N] [--cases N] [--width W]`.
/// Exits with status 1 if a property fails.
pub fn cmd_stress(args: &[String]) {
    let a = parse_args(args);
    let path = a.file("stress: expected a file path");
    let spec = load_spec(path, a.flags.get("domain"));
    let opts = stress_opts(&a);

    if spec.solve {
        match tpt_mathica_dsl::logic::solve(&spec) {
            Ok(sols) if sols.is_empty() => println!("no solution: the statements are inconsistent"),
            Ok(sols) => {
                println!("{} solution(s):", sols.len());
                for s in &sols {
                    let words: Vec<String> = s
                        .iter()
                        .map(|(n, v)| {
                            let role = if *v == tpt_mathica_counterexample::Val::Bool(true) { "knight" } else { "knave" };
                            format!("{n} is a {role}")
                        })
                        .collect();
                    println!("  {}", words.join(", "));
                }
            }
            Err(e) => {
                eprintln!("{path}: {e}");
                exit(1);
            }
        }
        return;
    }

    let mut failed = false;
    if !spec.rules.is_empty() {
        println!("rules:");
        match analyze_rules(&spec.vars, &spec.rules, &opts) {
            Ok(findings) if findings.is_empty() => println!("  no conflicts, gaps, or dead rules"),
            Ok(findings) => {
                for f in &findings {
                    println!("  {}", describe_finding(f));
                }
            }
            Err(e) => {
                eprintln!("{path}: {e}");
                exit(1);
            }
        }
    }

    println!("properties:");
    for p in &spec.properties {
        let r = stress_claim(&p.name, &spec.vars, &spec.rules, &p.claim, &opts);
        match &r.verdict {
            Verdict::Holds => println!("  [HOLDS]  {} ({})", r.name, Provenance::SampledInputs { count: r.cases_run as u64 }),
            Verdict::Fails { witness, minimal } => {
                failed = true;
                println!("  [FAILS]  {} at {} ({})", r.name, render(minimal), Provenance::NativeEvaluation);
                println!("      first found: {}", render(witness));
                for line in tpt_mathica_counterexample::stress::explain_failure(minimal, &spec.rules, &p.claim, opts.width) {
                    println!("      why: {line}");
                }
            }
            Verdict::Inconclusive(m) => println!("  [UNKNOWN] {}: {m}", r.name),
        }
        if let Some(o) = &r.overflow {
            println!(
                "      edge case: overflows {}-bit arithmetic at {}",
                opts.width,
                render(o)
            );
        }
    }
    if failed {
        exit(1);
    }
}

fn ty_name(t: tpt_mathica_counterexample::stress::VarTy) -> &'static str {
    use tpt_mathica_counterexample::stress::VarTy;
    match t {
        VarTy::Nat => "nat",
        VarTy::Bool => "bool",
        VarTy::Fin(_) => "fin",
    }
}

fn describe_finding(f: &RuleFinding) -> String {
    match f {
        RuleFinding::Conflict { rules, target, witness } => format!(
            "conflict: rules `{}` and `{}` disagree on `{target}` at {}",
            rules.0,
            rules.1,
            render(witness)
        ),
        RuleFinding::Gap { target, witness } => format!(
            "gap: no rule sets `{target}` at {} (it defaults to 0)",
            render(witness)
        ),
        RuleFinding::Dead { rule } => {
            format!("dead rule: `{rule}` never applies within the search budget")
        }
        RuleFinding::Unanalysed { rule, reason } => format!("not analysed: `{rule}`: {reason}"),
    }
}

/// `tpt-mathica bridge <spec.lean> --fn NAME --exec "CMD" [--cases N] [--width W] [--timeout MS]`.
/// Exits with status 1 on a mismatch.
pub fn cmd_bridge(args: &[String]) {
    let a = parse_args(args);
    let path = a.file("bridge: expected a spec file path");
    let Some(fname) = a.flags.get("fn") else {
        eprintln!("bridge: --fn NAME is required");
        exit(2);
    };
    let Some(cmdline) = a.flags.get("exec") else {
        eprintln!("bridge: --exec \"COMMAND\" is required");
        exit(2);
    };
    let src = std::fs::read_to_string(path).unwrap_or_else(|e| {
        eprintln!("cannot read {path}: {e}");
        exit(1);
    });
    let defs = parse_defs(&src).unwrap_or_else(|e| {
        eprintln!("{path}: {e}");
        exit(1);
    });
    let Some(f) = defs.iter().find(|d| &d.name == fname) else {
        let names: Vec<&str> = defs.iter().map(|d| d.name.as_str()).collect();
        eprintln!("no `def {fname}` in {path} (found: {})", names.join(", "));
        exit(1);
    };
    let timeout = Duration::from_millis(a.num("timeout", 5000u64));
    let exec = CommandExec::from_command_line(cmdline, timeout).unwrap_or_else(|e| {
        eprintln!("bridge: {e}");
        exit(2);
    });
    let d = BridgeOpts::default();
    let opts = BridgeOpts {
        cases: a.num("cases", d.cases),
        width: a.num("width", d.width),
        bound: a.num("bound", d.bound),
        seed: a.num("seed", d.seed),
    };

    let rep = differential(f, &exec, &opts);
    let skipped = if rep.spec_overflow_skipped > 0 {
        format!(
            ", {} skipped where the spec overflows {}-bit arithmetic",
            rep.spec_overflow_skipped, opts.width
        )
    } else {
        String::new()
    };
    match rep.verdict {
        BridgeVerdict::Agrees => println!(
            "{}: agrees with `{cmdline}` on {} inputs{skipped}",
            rep.function, rep.compared
        ),
        BridgeVerdict::Mismatch { witness, minimal, spec, implementation } => {
            println!("{}: MISMATCH with `{cmdline}`", rep.function);
            println!("  minimal input: {}", tpt_mathica_counterexample::stress::render(&minimal));
            println!("  spec gives {spec}, implementation gives {implementation}");
            println!("  first found: {}", tpt_mathica_counterexample::stress::render(&witness));
            exit(1);
        }
        BridgeVerdict::Failed(msg) => {
            // Exit 3, not 1: the implementation could not be run or the spec could
            // not be evaluated. This is not a disagreement between them.
            eprintln!("{}: could not complete the check: {msg}", rep.function);
            exit(3);
        }
    }
}
