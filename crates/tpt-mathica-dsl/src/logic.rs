//! `logic` dialect: knights-and-knaves puzzles.
//!
//! ```text
//! person A, B, C
//! A says B is knave
//! B says (A is knight) and (C is knave)
//! C says not (A is knave)
//! ```
//!
//! Each `NAME says SENTENCE` line means "NAME is a knight if and only if
//! SENTENCE is true". A person is a knight (`true`) or a knave (`false`). The
//! puzzle is solved by checking all `2^n` assignments with the native
//! evaluator, which gives every solution exactly.

use tpt_mathica_counterexample::{eval, Assignment, Env, Val};
use tpt_mathica_parser::ast::Exp;

use crate::{Dialect, DslError, Property, Spec};

pub struct Logic;

/// Largest number of persons the solver will enumerate.
pub const MAX_PERSONS: usize = 20;

impl Dialect for Logic {
    fn name(&self) -> &'static str {
        "logic"
    }

    fn parse(&self, src: &str) -> Result<Spec, DslError> {
        parse_logic(src)
    }
}

fn parse_logic(src: &str) -> Result<Spec, DslError> {
    let mut spec = Spec {
        domain: "logic",
        solve: true,
        ..Default::default()
    };
    for (idx, raw) in src.lines().enumerate() {
        let line = idx + 1;
        let text = match raw.find("--") {
            Some(i) => &raw[..i],
            None => raw,
        }
        .trim();
        if text.is_empty() {
            continue;
        }
        let err = |message: String| DslError { line, col: 1, message };

        if let Some(rest) = text.strip_prefix("person ") {
            for name in rest.split(',').map(str::trim) {
                if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    return Err(err(format!("invalid person name `{name}`")));
                }
                if spec.vars.iter().any(|(n, _)| n == name) {
                    return Err(err(format!("`{name}` is already declared")));
                }
                spec.vars.push((name.to_string(), tpt_mathica_counterexample::VarTy::Bool));
            }
            continue;
        }

        let (speaker, sentence) = text
            .split_once(" says ")
            .ok_or_else(|| err("expected `person ...` or `NAME says SENTENCE`".into()))?;
        let speaker = speaker.trim();
        let toks = tokenize(sentence);
        let mut p = SentParser { toks, i: 0 };
        let body = p.or().map_err(err)?;
        if p.i != p.toks.len() {
            return Err(err(format!("unexpected `{}` in sentence", p.toks[p.i])));
        }
        // NAME is a knight iff the sentence holds.
        let claim = Exp::And(
            Box::new(Exp::Arrow(Box::new(Exp::Var(speaker.to_string())), Box::new(body.clone()))),
            Box::new(Exp::Arrow(Box::new(body), Box::new(Exp::Var(speaker.to_string())))),
        );
        spec.properties.push(Property {
            name: format!("statement {}", spec.properties.len() + 1),
            claim,
            line,
        });
    }
    // Speakers and names in sentences must be declared persons.
    let persons: std::collections::BTreeSet<String> =
        spec.vars.iter().map(|(n, _)| n.clone()).collect();
    for p in &spec.properties {
        let mut used = std::collections::BTreeSet::new();
        crate::var_names(&p.claim, &mut used);
        if let Some(bad) = used.iter().find(|n| !persons.contains(*n)) {
            return Err(DslError {
                line: p.line,
                col: 1,
                message: format!("`{bad}` is not a declared person"),
            });
        }
    }
    Ok(spec)
}

fn tokenize(s: &str) -> Vec<String> {
    s.replace('(', " ( ")
        .replace(')', " ) ")
        .split_whitespace()
        .map(String::from)
        .collect()
}

/// Recursive descent over `or` / `and` / `not` / `NAME is knight|knave`.
struct SentParser {
    toks: Vec<String>,
    i: usize,
}

impl SentParser {
    fn peek(&self) -> Option<&str> {
        self.toks.get(self.i).map(String::as_str)
    }

    fn next(&mut self) -> Option<String> {
        let t = self.toks.get(self.i).cloned();
        self.i += 1;
        t
    }

    fn or(&mut self) -> Result<Exp, String> {
        let mut l = self.and()?;
        while self.peek() == Some("or") {
            self.i += 1;
            l = Exp::Or(Box::new(l), Box::new(self.and()?));
        }
        Ok(l)
    }

    fn and(&mut self) -> Result<Exp, String> {
        let mut l = self.not()?;
        while self.peek() == Some("and") {
            self.i += 1;
            l = Exp::And(Box::new(l), Box::new(self.not()?));
        }
        Ok(l)
    }

    fn not(&mut self) -> Result<Exp, String> {
        if self.peek() == Some("not") {
            self.i += 1;
            return Ok(Exp::Not(Box::new(self.not()?)));
        }
        self.atom()
    }

    fn atom(&mut self) -> Result<Exp, String> {
        if self.peek() == Some("(") {
            self.i += 1;
            let e = self.or()?;
            return match self.next().as_deref() {
                Some(")") => Ok(e),
                _ => Err("expected `)`".into()),
            };
        }
        let name = self.next().ok_or("unexpected end of sentence")?;
        if self.next().as_deref() != Some("is") {
            return Err(format!("expected `is` after `{name}`"));
        }
        match self.next().as_deref() {
            Some("knight") => Ok(Exp::Var(name)),
            Some("knave") => Ok(Exp::Not(Box::new(Exp::Var(name)))),
            other => Err(format!("expected `knight` or `knave`, found `{}`", other.unwrap_or("end"))),
        }
    }
}

/// All solutions: assignments of knight (`true`) and knave (`false`) that
/// satisfy every statement.
pub fn solve(spec: &Spec) -> Result<Vec<Assignment>, String> {
    let n = spec.vars.len();
    if n > MAX_PERSONS {
        return Err(format!("too many persons ({n}); the limit is {MAX_PERSONS}"));
    }
    let mut solutions = Vec::new();
    for mask in 0u64..(1u64 << n) {
        let assignment: Assignment = spec
            .vars
            .iter()
            .enumerate()
            .map(|(i, (name, _))| (name.clone(), Val::Bool(mask & (1 << i) != 0)))
            .collect();
        let env: Env = assignment.iter().cloned().collect();
        let mut all = true;
        for p in &spec.properties {
            match eval(&p.claim, &env, 64) {
                Ok(Val::Bool(true)) => {}
                Ok(_) => {
                    all = false;
                    break;
                }
                Err(e) => return Err(e.to_string()),
            }
        }
        if all {
            solutions.push(assignment);
        }
    }
    Ok(solutions)
}
