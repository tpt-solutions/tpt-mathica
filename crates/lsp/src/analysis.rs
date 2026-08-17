use parser::ast::Decl;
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

pub fn analyze(src: &str) -> Analysis {
    let mut diagnostics = Vec::new();
    let mut decls = Vec::new();
    match elaborator::check_program(src) {
        Err(e) => {
            diagnostics.push(Diag {
                range: localize_parse_error(src, &e),
                severity: Severity::Error,
                message: format!("parse error: {e}"),
                source: "parser",
            });
        }
        Ok(results) => {
            let parsed = match parser::parse_decls(src) {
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
                        range: range.clone(),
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
