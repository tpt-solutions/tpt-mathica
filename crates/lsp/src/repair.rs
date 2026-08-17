use std::collections::{HashMap, HashSet};
use kernel::term::{RcTerm, Term};
use parser::ast::{Decl, Exp};
use tower_lsp::lsp_types::Range;
use crate::util::{decl_range_for, full_range};

#[derive(Debug, Clone)]
pub struct RepairSuggestion {
    pub name: String,
    pub range: Range,
    pub message: String,
    pub fix: Option<String>,
    pub caused_by: Vec<String>,
}

pub fn repair(src: &str, prev_src: Option<&str>) -> Vec<RepairSuggestion> {
    let decls = match parser::parse_decls(src) {
        Ok(d) => d,
        Err(_) => return Vec::new(),
    };
    let checked = match elaborator::check_program(src) {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let mut changed_defs: HashSet<String> = HashSet::new();
    if let Some(prev) = prev_src {
        if let (Ok(pdecls), Ok(_)) = (parser::parse_decls(prev), elaborator::check_program(prev)) {
            let mut prev_body: HashMap<String, String> = HashMap::new();
            for d in &pdecls {
                if let Decl::Definition { name, body, .. } = d {
                    prev_body.insert(name.clone(), body.to_string());
                }
            }
            for d in &decls {
                if let Decl::Definition { name, body, .. } = d {
                    match prev_body.get(name) {
                        Some(pb) if pb != &body.to_string() => { changed_defs.insert(name.clone()); }
                        None => { changed_defs.insert(name.clone()); }
                        _ => {}
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    for (i, decl) in decls.iter().enumerate() {
        let Decl::Theorem { name, ty, .. } = decl else { continue; };
        let Err(msg) = &checked[i].1 else { continue; };
        let msg = msg.clone();
        let range = decl_range_for(src, "theorem", name).unwrap_or_else(|| full_range(src));
        let deps = referenced_names(ty);
        let caused: Vec<String> = deps.iter().cloned().filter(|d| changed_defs.contains(d)).collect();
        let globals = globals_up_to(&decls, i);
        let mut suggestion = None;
        if let Ok(t) = elaborator::elaborate_with(&globals, ty) {
            if automation::prove(&t).is_proved() {
                suggestion = Some(RepairSuggestion {
                    name: name.clone(), range: range.clone(),
                    message: format!("Proof of `{}` is broken, but the statement is automatically provable; replace the proof body with an automation-generated term.", name),
                    fix: None, caused_by: caused.clone(),
                });
            } else if let counterexample::SearchOutcome::Counterexample(n) = counterexample::search(&t, 100) {
                let repairs = counterexample::suggest_repairs(ty, 100);
                let fix = repairs.first().map(|e| format!("conjecture {} : {}", name, e));
                let ndisp = n.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", ");
                suggestion = Some(RepairSuggestion {
                    name: name.clone(), range: range.clone(),
                    message: format!("Statement of `{}` is now FALSE (counterexample n = {}). It should be a conjecture, not a theorem. Suggested repair: {}", name, ndisp, repairs.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("; ")),
                    fix, caused_by: caused.clone(),
                });
            }
        }
        let suggestion = suggestion.unwrap_or_else(|| RepairSuggestion {
            name: name.clone(), range: range.clone(),
            message: format!("Proof of `{}` is broken: {}. Review the definitions it depends on: {}", name, msg, deps.join(", ")),
            fix: None, caused_by: caused.clone(),
        });
        out.push(suggestion);
    }
    out
}

fn globals_up_to(decls: &[Decl], upto: usize) -> Vec<(String, RcTerm)> {
    let mut globals: Vec<(String, RcTerm)> = Vec::new();
    for d in decls.iter().take(upto) {
        if let Decl::Definition { name, .. } = d {
            globals.push((name.clone(), Term::sort(kernel::level::Level::zero())));
        }
    }
    globals
}

fn referenced_names(exp: &Exp) -> Vec<String> {
    let mut out = Vec::new();
    collect_vars(exp, &mut out);
    out.sort(); out.dedup(); out
}

fn collect_vars(e: &Exp, out: &mut Vec<String>) {
    match e {
        Exp::Var(x) => out.push(x.clone()),
        Exp::Forall(_, t, b) | Exp::Fun(_, t, b) => { collect_vars(t, out); collect_vars(b, out); }
        Exp::Arrow(a, b) | Exp::App(a, b) | Exp::Bin(_, a, b) | Exp::And(a, b) | Exp::Or(a, b) => { collect_vars(a, out); collect_vars(b, out); }
        Exp::Not(a) => collect_vars(a, out),
        _ => {}
    }
}
