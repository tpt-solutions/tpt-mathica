//! DSL translator: small domain-specific languages compiled to the surface
//! syntax (`tpt_mathica_parser::Exp`) that the counterexample engine and the kernel
//! already understand.
//!
//! Every dialect shares one line-oriented core:
//!
//! ```text
//! var qty, price : nat          -- declare quantified variables
//! let total = price * qty       -- inlined wherever it is used
//! def f(x, y) = x + y           -- function, called by juxtaposition: f a b
//! rule bulk : qty >= 10 => discount = 10   -- guard => target = expression
//! property name : claim         -- a claim over the declared variables
//! ```
//!
//! Dialects differ in vocabulary and in what a `Spec` means. `econ` and
//! `crypto` produce properties over the core. `logic` produces constraints
//! (knights and knaves) that are solved rather than falsified.

pub mod crypto;
pub mod econ;
pub mod logic;
pub mod report;

use std::collections::{BTreeSet, HashMap};
use std::fmt;

use tpt_mathica_counterexample::{RuleSpec, VarTy};
use tpt_mathica_parser::ast::{BinOp, Exp};
use tpt_mathica_parser::parse_expr;

/// A translation error with a 1-based source location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DslError {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

impl fmt::Display for DslError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}, column {}: {}", self.line, self.col, self.message)
    }
}

impl std::error::Error for DslError {}

/// A named claim. Its free variables are the spec's variables and rule targets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Property {
    pub name: String,
    pub claim: Exp,
    pub line: usize,
}

/// A translated specification, independent of the dialect it came from.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Spec {
    pub domain: &'static str,
    pub vars: Vec<(String, VarTy)>,
    pub rules: Vec<RuleSpec>,
    pub properties: Vec<Property>,
    /// `true` for puzzles: properties are constraints to solve, not claims to
    /// falsify.
    pub solve: bool,
}

impl Spec {
    /// The closed conjecture `forall vars, claim` for a property. This is a
    /// valid kernel statement only when no rule target appears in the claim.
    pub fn conjecture(&self, p: &Property) -> Exp {
        self.vars.iter().rev().fold(p.claim.clone(), |body, (x, t)| {
            Exp::Forall(x.clone(), Box::new(ty_exp(*t)), Box::new(body))
        })
    }

    /// Names that a claim may refer to: variables plus rule targets.
    pub fn declared_names(&self) -> BTreeSet<String> {
        let mut out: BTreeSet<String> = self.vars.iter().map(|(n, _)| n.clone()).collect();
        for r in &self.rules {
            if let Some((t, _)) = target_of(&r.effect) {
                out.insert(t.to_string());
            }
        }
        out
    }
}

fn ty_exp(t: VarTy) -> Exp {
    match t {
        VarTy::Nat => Exp::Nat,
        VarTy::Bool => Exp::Bool,
        VarTy::Fin(n) => Exp::Fin(n),
    }
}

/// `target = expression` → `target`.
pub fn target_of(effect: &Exp) -> Option<(&str, &Exp)> {
    match effect {
        Exp::Bin(BinOp::Eq, l, r) => match l.as_ref() {
            Exp::Var(t) => Some((t.as_str(), r.as_ref())),
            _ => None,
        },
        _ => None,
    }
}

/// A dialect: a surface language that translates to a [`Spec`].
pub trait Dialect {
    fn name(&self) -> &'static str;
    fn parse(&self, src: &str) -> Result<Spec, DslError>;
}

/// Look up a dialect by name.
pub fn dialect(name: &str) -> Option<Box<dyn Dialect>> {
    match name {
        "econ" => Some(Box::new(econ::Econ)),
        "logic" => Some(Box::new(logic::Logic)),
        "crypto" => Some(Box::new(crypto::Crypto)),
        _ => None,
    }
}

/// Dialect name for a file extension (`discount.econ` → `econ`).
pub fn dialect_for_extension(ext: &str) -> Option<&'static str> {
    match ext {
        "econ" => Some("econ"),
        "logic" => Some("logic"),
        "crypto" => Some("crypto"),
        _ => None,
    }
}

/// Names of all dialects.
pub const DIALECTS: &[&str] = &["econ", "logic", "crypto"];

// ---------------------------------------------------------------------------
// Shared core
// ---------------------------------------------------------------------------

/// `let` bindings and `def` functions, applied to every expression as it is read.
#[derive(Default)]
pub(crate) struct Defs {
    lets: HashMap<String, Exp>,
    funs: HashMap<String, (Vec<String>, Exp)>,
}

impl Defs {
    /// Expand function calls, then inline `let` bindings.
    pub(crate) fn expand(&self, e: &Exp) -> Result<Exp, String> {
        let e = self.expand_calls(e)?;
        Ok(subst_vars(&e, &self.lets))
    }

    fn expand_calls(&self, e: &Exp) -> Result<Exp, String> {
        if let Exp::App(..) = e {
            let (head, args) = spine(e);
            let args = args
                .iter()
                .map(|a| self.expand_calls(a))
                .collect::<Result<Vec<_>, _>>()?;
            if let Exp::Var(f) = &head {
                if let Some((params, body)) = self.funs.get(f) {
                    if params.len() != args.len() {
                        return Err(format!(
                            "`{f}` takes {} argument(s), but {} were given",
                            params.len(),
                            args.len()
                        ));
                    }
                    let map: HashMap<String, Exp> =
                        params.iter().cloned().zip(args).collect();
                    return Ok(subst_vars(body, &map));
                }
            }
            let mut out = self.expand_calls(&head)?;
            for a in args {
                out = Exp::App(Box::new(out), Box::new(a));
            }
            return Ok(out);
        }
        map_children(e, &mut |c| self.expand_calls(c))
    }
}

/// Split an application spine `f a1 .. an` into `(f, [a1, .., an])`.
fn spine(e: &Exp) -> (Exp, Vec<Exp>) {
    let mut args = Vec::new();
    let mut cur = e;
    while let Exp::App(f, a) = cur {
        args.push((**a).clone());
        cur = f;
    }
    args.reverse();
    (cur.clone(), args)
}

/// Replace variables by expressions.
pub(crate) fn subst_vars(e: &Exp, map: &HashMap<String, Exp>) -> Exp {
    if let Exp::Var(x) = e {
        return map.get(x).cloned().unwrap_or_else(|| e.clone());
    }
    map_children(e, &mut |c| Ok(subst_vars(c, map))).expect("substitution cannot fail")
}

/// Rebuild `e` with `f` applied to each immediate subexpression.
pub(crate) fn map_children(
    e: &Exp,
    f: &mut dyn FnMut(&Exp) -> Result<Exp, String>,
) -> Result<Exp, String> {
    Ok(match e {
        Exp::Var(_)
        | Exp::Num(_)
        | Exp::Type
        | Exp::Nat
        | Exp::Bool
        | Exp::Fin(_)
        | Exp::True
        | Exp::False => e.clone(),
        Exp::Forall(x, t, b) => Exp::Forall(x.clone(), Box::new(f(t)?), Box::new(f(b)?)),
        Exp::Fun(x, t, b) => Exp::Fun(x.clone(), Box::new(f(t)?), Box::new(f(b)?)),
        Exp::Arrow(a, b) => Exp::Arrow(Box::new(f(a)?), Box::new(f(b)?)),
        Exp::App(a, b) => Exp::App(Box::new(f(a)?), Box::new(f(b)?)),
        Exp::Bin(op, a, b) => Exp::Bin(*op, Box::new(f(a)?), Box::new(f(b)?)),
        Exp::Not(a) => Exp::Not(Box::new(f(a)?)),
        Exp::And(a, b) => Exp::And(Box::new(f(a)?), Box::new(f(b)?)),
        Exp::Or(a, b) => Exp::Or(Box::new(f(a)?), Box::new(f(b)?)),
    })
}

/// Every variable name that occurs in `e`.
pub(crate) fn var_names(e: &Exp, out: &mut BTreeSet<String>) {
    if let Exp::Var(x) = e {
        out.insert(x.clone());
        return;
    }
    let _ = map_children(e, &mut |c| {
        var_names(c, out);
        Ok(c.clone())
    });
}

fn parse_type(s: &str) -> Result<VarTy, String> {
    let s = s.trim();
    match s {
        "nat" => Ok(VarTy::Nat),
        "bool" => Ok(VarTy::Bool),
        _ => match s.strip_prefix("fin ").or_else(|| s.strip_prefix("Fin ")) {
            Some(n) => n
                .trim()
                .parse::<u64>()
                .map(VarTy::Fin)
                .map_err(|_| format!("invalid Fin bound `{n}`")),
            None => Err(format!("unknown type `{s}` (expected nat, bool, or fin N)")),
        },
    }
}

fn is_ident(s: &str) -> bool {
    let mut chars = s.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '\'')
}

fn strip_comment(line: &str) -> &str {
    match line.find("--") {
        Some(i) => &line[..i],
        None => line,
    }
}

/// Check that every property refers only to declared names.
pub(crate) fn validate_properties(spec: &Spec) -> Result<(), DslError> {
    let declared = spec.declared_names();
    for p in &spec.properties {
        let mut used = BTreeSet::new();
        var_names(&p.claim, &mut used);
        if let Some(bad) = used.iter().find(|n| !declared.contains(*n)) {
            return Err(DslError {
                line: p.line,
                col: 1,
                message: format!("property `{}` uses undeclared name `{bad}`", p.name),
            });
        }
    }
    Ok(())
}

/// Parse the shared core. `domain` is recorded on the resulting [`Spec`].
pub(crate) fn parse_core(src: &str, domain: &'static str) -> Result<Spec, DslError> {
    let mut spec = Spec {
        domain,
        ..Default::default()
    };
    let mut defs = Defs::default();

    for (idx, raw) in src.lines().enumerate() {
        let line = idx + 1;
        let text = strip_comment(raw).trim();
        if text.is_empty() {
            continue;
        }
        let err = |message: String| DslError { line, col: 1, message };
        let (kw, rest) = match text.split_once(char::is_whitespace) {
            Some((k, r)) => (k, r.trim()),
            None => (text, ""),
        };

        match kw {
            "var" => {
                let (names, ty) = rest
                    .split_once(':')
                    .ok_or_else(|| err("expected `var NAME, ... : TYPE`".into()))?;
                let ty = parse_type(ty).map_err(err)?;
                for name in names.split(',').map(str::trim) {
                    if !is_ident(name) {
                        return Err(err(format!("invalid variable name `{name}`")));
                    }
                    if spec.vars.iter().any(|(n, _)| n == name) || defs.lets.contains_key(name) {
                        return Err(err(format!("`{name}` is already declared")));
                    }
                    spec.vars.push((name.to_string(), ty));
                }
            }
            "let" => {
                let (name, body) = rest
                    .split_once('=')
                    .ok_or_else(|| err("expected `let NAME = EXPRESSION`".into()))?;
                let name = name.trim();
                if !is_ident(name) {
                    return Err(err(format!("invalid name `{name}`")));
                }
                if spec.vars.iter().any(|(n, _)| n == name) {
                    return Err(err(format!("`{name}` is already a variable")));
                }
                let e = parse_expr(body).map_err(err)?;
                let e = defs.expand(&e).map_err(err)?;
                defs.lets.insert(name.to_string(), e);
            }
            "def" => {
                let (head, body) = rest
                    .split_once('=')
                    .ok_or_else(|| err("expected `def NAME(params) = EXPRESSION`".into()))?;
                let (name, params) = head
                    .trim()
                    .strip_suffix(')')
                    .and_then(|h| h.split_once('('))
                    .ok_or_else(|| err("expected `def NAME(params) = EXPRESSION`".into()))?;
                let name = name.trim();
                let params: Vec<String> = params
                    .split(',')
                    .map(str::trim)
                    .filter(|p| !p.is_empty())
                    .map(String::from)
                    .collect();
                if !is_ident(name) || params.iter().any(|p| !is_ident(p)) {
                    return Err(err(format!("invalid definition `{name}`")));
                }
                let e = parse_expr(body).map_err(err)?;
                let e = defs.expand(&e).map_err(err)?;
                defs.funs.insert(name.to_string(), (params, e));
            }
            "rule" => {
                let (name, body) = rest
                    .split_once(':')
                    .ok_or_else(|| err("expected `rule NAME : GUARD => TARGET = EXPRESSION`".into()))?;
                let (guard, effect) = body
                    .split_once("=>")
                    .ok_or_else(|| err("expected `=>` between guard and effect".into()))?;
                let guard = defs
                    .expand(&parse_expr(guard).map_err(err)?)
                    .map_err(err)?;
                let effect = defs
                    .expand(&parse_expr(effect).map_err(err)?)
                    .map_err(err)?;
                if target_of(&effect).is_none() {
                    return Err(err("the effect must have the form `target = expression`".into()));
                }
                spec.rules.push(RuleSpec {
                    name: name.trim().to_string(),
                    guard,
                    effect,
                });
            }
            "property" => {
                let (name, body) = rest
                    .split_once(':')
                    .ok_or_else(|| err("expected `property NAME : CLAIM`".into()))?;
                let claim = defs
                    .expand(&parse_expr(body).map_err(err)?)
                    .map_err(err)?;
                spec.properties.push(Property {
                    name: name.trim().to_string(),
                    claim,
                    line,
                });
            }
            other => return Err(err(format!("unknown declaration `{other}`"))),
        }
    }
    validate_properties(&spec)?;
    Ok(spec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn let_is_inlined_and_def_is_called_by_juxtaposition() {
        let src = "var a : nat\n\
                   def twice(x) = x + x\n\
                   let t = twice a\n\
                   property p : t = a + a";
        let spec = parse_core(src, "test").unwrap();
        assert_eq!(spec.properties[0].claim.to_string(), "((a + a) = (a + a))");
    }

    #[test]
    fn undeclared_name_is_located() {
        let src = "var a : nat\nproperty p : a = b";
        let e = parse_core(src, "test").unwrap_err();
        assert_eq!(e.line, 2);
        assert!(e.message.contains("undeclared name `b`"), "{e}");
    }

    #[test]
    fn bad_rule_effect_is_rejected() {
        let e = parse_core("var a : nat\nrule r : a > 0 => a + 1", "test").unwrap_err();
        assert_eq!(e.line, 2);
        assert!(e.message.contains("target = expression"), "{e}");
    }
}
