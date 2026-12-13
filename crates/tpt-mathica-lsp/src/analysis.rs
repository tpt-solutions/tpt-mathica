use std::sync::{Mutex, OnceLock};

use tpt_mathica_elaborator::Checker;
use tpt_mathica_parser::ast::Decl;
use tower_lsp::lsp_types::Range;
use crate::util::{decl_range_for, full_range, offset_to_position};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity { Error, Warning, Info, Hint }

#[derive(Debug, Clone)]
pub struct Diag {
    pub range: Range,
    pub severity: Severity,
    pub message: String,
    pub source: &'static str,
}

#[derive(Debug, Clone)]
pub struct DeclInfo {
    pub name: String,
    pub kind: &'static str,
    pub range: Range,
    pub statement: String,
    pub goal_view: String,
}

#[derive(Debug, Clone)]
pub struct Analysis {
    pub diagnostics: Vec<Diag>,
    pub decls: Vec<DeclInfo>,
}

/// One checker for the whole server, so each edit reuses earlier results. Cache
/// keys depend only on content, so sharing it between documents is safe.
fn checker() -> &'static Mutex<Checker> {
    static CHECKER: OnceLock<Mutex<Checker>> = OnceLock::new();
    CHECKER.get_or_init(|| Mutex::new(Checker::new()))
}

pub fn analyze(src: &str) -> Analysis {
    let mut diagnostics = Vec::new();
    let mut decls = Vec::new();
    let checked = checker().lock().unwrap_or_else(|e| e.into_inner()).check(src);
    match checked {
        Err(e) => {
            diagnostics.push(Diag {
                range: localize_parse_error(src, &e),
                severity: Severity::Error,
                message: format!("parse error: {e}"),
                source: "parser",
            });
        }
        Ok(results) => {
            let parsed = match tpt_mathica_parser::parse_decls(src) {
                Ok(d) => d,
                Err(_) => return Analysis { diagnostics, decls },
            };
            for (i, decl) in parsed.iter().enumerate() {
                let (name, kind) = match decl {
                    Decl::Theorem { name, .. } => (name.clone(), "theorem"),
                    Decl::Definition { name, .. } => (name.clone(), "definition"),
                    Decl::Conjecture { name, .. } => (name.clone(), "conjecture"),
                };
                let range = decl_range_for(src, kind, &name).unwrap_or_else(|| full_range(src));
                if let Err(msg) = &results[i].1 {
                    diagnostics.push(Diag {
                        range,
                        severity: Severity::Error,
                        message: msg.clone(),
                        source: "kernel",
                    });
                }
                decls.push(DeclInfo {
                    name,
                    kind,
                    range,
                    statement: decl.to_string(),
                    goal_view: goal_view(decl),
                });
            }
        }
    }
    Analysis { diagnostics, decls }
}

fn goal_view(decl: &Decl) -> String {
    match decl {
        Decl::Theorem { name, ty, .. } | Decl::Conjecture { name, ty, .. } => {
            format!("Goal ({}):\n{}", name, ty)
        }
        Decl::Definition { name, ty, body, .. } => {
            format!("Definition {} :\n{}\n  := {}", name, ty, body)
        }
    }
}

fn localize_parse_error(src: &str, e: &str) -> Range {
    for tok in e.split_whitespace() {
        let digits: String = tok.chars().filter(|c| c.is_ascii_digit()).collect();
        if let Ok(pos) = digits.parse::<usize>() {
            if pos < src.len() {
                let p = offset_to_position(src, pos);
                return Range { start: p, end: p };
            }
        }
    }
    full_range(src)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_program_has_no_diagnostics() {
        let src = "definition c : nat := 3\ntheorem t : forall n : nat, n = n := fun n : nat, refl\n";
        let a = analyze(src);
        assert!(a.diagnostics.is_empty(), "unexpected: {:?}", a.diagnostics);
        assert_eq!(a.decls.len(), 2);
        assert_eq!(a.decls[1].kind, "theorem");
        assert!(a.decls[1].goal_view.starts_with("Goal (t)"));
    }

    #[test]
    fn parse_error_is_reported_as_parser_diagnostic() {
        let a = analyze("theorem : := ");
        assert_eq!(a.diagnostics.len(), 1);
        assert_eq!(a.diagnostics[0].source, "parser");
        assert_eq!(a.diagnostics[0].severity, Severity::Error);
    }

    #[test]
    fn non_proposition_statement_is_a_kernel_diagnostic() {
        // `c` has type `nat`, so it is not a statement.
        let a = analyze("definition c : nat := 3\ntheorem t : c := true\n");
        let kernel: Vec<_> = a.diagnostics.iter().filter(|d| d.source == "kernel").collect();
        assert_eq!(kernel.len(), 1, "diagnostics: {:?}", a.diagnostics);
        assert_eq!(kernel[0].range.start.line, 1, "diagnostic should point at the theorem");
    }
}
