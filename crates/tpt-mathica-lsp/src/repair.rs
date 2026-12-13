use std::collections::{HashMap, HashSet};
use tpt_mathica_kernel::term::RcTerm;
use tpt_mathica_parser::ast::{Decl, Exp};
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
    let decls = match tpt_mathica_parser::parse_decls(src) {
        Ok(d) => d,
        Err(_) => return Vec::new(),
    };
    let checked = match tpt_mathica_elaborator::check_program(src) {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    let mut changed_defs: HashSet<String> = HashSet::new();
    if let Some(prev) = prev_src {
        if let (Ok(pdecls), Ok(_)) = (tpt_mathica_parser::parse_decls(prev), tpt_mathica_elaborator::check_program(prev)) {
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
        let Decl::Theorem { name, ty, body } = decl else { continue; };
        let Err(msg) = &checked[i].1 else { continue; };
        let msg = msg.clone();
        let range = decl_range_for(src, "theorem", name).unwrap_or_else(|| full_range(src));
        let deps = referenced_names(ty);
        let reach = reachable_defs(&decls, &[ty, body]);
        let mut caused: Vec<String> = reach.iter().filter(|d| changed_defs.contains(*d)).cloned().collect();
        caused.sort();
        let globals = globals_up_to(&decls, i);
        let mut suggestion = None;
        if let Ok(t) = tpt_mathica_elaborator::elaborate_with(&globals, ty) {
            if tpt_mathica_automation::prove(&t).is_proved() {
                suggestion = Some(RepairSuggestion {
                    name: name.clone(), range,
                    message: format!("Proof of `{}` is broken, but the statement is automatically provable; replace the proof body with an automation-generated term.", name),
                    fix: None, caused_by: caused.clone(),
                });
            } else if let tpt_mathica_counterexample::SearchOutcome::Counterexample(n) = tpt_mathica_counterexample::search(&t, 100) {
                let repairs = tpt_mathica_counterexample::suggest_repairs(ty, 100);
                let fix = repairs.first().map(|e| format!("conjecture {} : {}", name, e));
                let ndisp = n.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", ");
                suggestion = Some(RepairSuggestion {
                    name: name.clone(), range,
                    message: format!("Statement of `{}` is now FALSE (counterexample n = {}). It should be a conjecture, not a theorem. Suggested repair: {}", name, ndisp, repairs.iter().map(|e| e.to_string()).collect::<Vec<_>>().join("; ")),
                    fix, caused_by: caused.clone(),
                });
            }
        }
        let suggestion = suggestion.unwrap_or_else(|| RepairSuggestion {
            name: name.clone(), range,
            message: format!("Proof of `{}` is broken: {}. Review the definitions it depends on: {}", name, msg, deps.join(", ")),
            fix: None, caused_by: caused.clone(),
        });
        out.push(suggestion);
    }
    out
}

/// The definitions declared before `upto`, with their elaborated (unfolded)
/// bodies. Definitions whose bodies fail to elaborate are left out.
fn globals_up_to(decls: &[Decl], upto: usize) -> Vec<(String, RcTerm)> {
    let mut defs: Vec<(String, RcTerm)> = Vec::new();
    for d in decls.iter().take(upto) {
        if let Decl::Definition { name, body, .. } = d {
            if let Ok(t) = tpt_mathica_elaborator::elaborate_with(&defs, body) {
                defs.push((name.clone(), t));
            }
        }
    }
    defs
}

/// Every definition reachable from `roots`, following names through the bodies
/// of definitions (a definition change can break a proof indirectly).
fn reachable_defs(decls: &[Decl], roots: &[&Exp]) -> HashSet<String> {
    let bodies: HashMap<&str, &Exp> = decls
        .iter()
        .filter_map(|d| match d {
            Decl::Definition { name, body, .. } => Some((name.as_str(), body)),
            _ => None,
        })
        .collect();
    let mut stack: Vec<String> = Vec::new();
    for r in roots {
        collect_vars(r, &mut stack);
    }
    let mut seen: HashSet<String> = HashSet::new();
    while let Some(n) = stack.pop() {
        if seen.insert(n.clone()) {
            if let Some(b) = bodies.get(n.as_str()) {
                collect_vars(b, &mut stack);
            }
        }
    }
    seen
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_program_needs_no_repair() {
        let src = "definition c : nat := 3\ntheorem t : forall n : nat, n = n := fun n : nat, refl\n";
        assert!(repair(src, None).is_empty());
    }

    #[test]
    fn unparseable_program_needs_no_repair() {
        assert!(repair("theorem : := ", None).is_empty());
    }

    #[test]
    fn broken_proof_gets_a_suggestion() {
        // The body is a function, not a proof of an equality.
        let src = "theorem t : forall n : nat, n = n := fun n : nat, fun m : nat, m\n";
        let s = repair(src, None);
        assert_eq!(s.len(), 1, "suggestions: {s:?}");
        assert_eq!(s[0].name, "t");
        assert!(s[0].message.contains("broken") || s[0].message.contains("automatically"), "{}", s[0].message);
    }

    #[test]
    fn changed_definition_breaks_proof_and_is_blamed() {
        let prev = "definition c : nat := 3\ntheorem t : c = 3 := refl\n";
        assert!(repair(prev, None).is_empty(), "unchanged program must be clean");
        let src = "definition c : nat := 4\ntheorem t : c = 3 := refl\n";
        let s = repair(src, Some(prev));
        assert_eq!(s.len(), 1, "suggestions: {s:?}");
        assert_eq!(s[0].name, "t");
        assert!(s[0].caused_by.contains(&"c".to_string()), "caused_by: {:?}", s[0].caused_by);
    }
}
