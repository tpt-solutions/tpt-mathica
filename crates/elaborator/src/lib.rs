//! Elaboration: turn surface-syntax `Exp` terms into trusted-kernel `Term`s
//! with correct de Bruijn indices, plus helpers for the counterexample engine.

use std::rc::Rc;

use kernel::term::{Prim, RcTerm, Term};
use kernel::term::Term::*;
use kernel::level::Level;
use parser::ast::{BinOp, Decl, Exp};

/// Name-resolution environment: the last entry is de Bruijn index 0.
#[derive(Debug, Default)]
struct Env {
    names: Vec<String>,
}

impl Env {
    fn push(&mut self, name: &str) -> usize {
        self.names.push(name.to_string());
        self.names.len() - 1
    }

    fn pop(&mut self) {
        self.names.pop();
    }

    /// Resolve a name to its de Bruijn index (0 = innermost / most recent binder).
    fn resolve(&self, name: &str) -> Result<u32, String> {
        let len = self.names.len();
        for i in 0..len {
            // `i` counts binders from the top of the stack (most recent first).
            if self.names[len - 1 - i] == name {
                return Ok(i as u32);
            }
        }
        Err(format!("unbound variable: {name}"))
    }
}

/// Elaborate a surface expression into a kernel term.
pub fn elaborate(exp: &Exp) -> Result<RcTerm, String> {
    let mut env = Env::default();
    elab(&mut env, exp)
}

fn elab(env: &mut Env, exp: &Exp) -> Result<RcTerm, String> {
    match exp {
        Exp::Var(name) => {
            let i = env.resolve(name)?;
            Ok(Term::var(i))
        }
        Exp::Num(n) => Ok(Term::nat(*n)),
        Exp::Type => Ok(Term::sort(Level::zero())),
        Exp::Nat => Ok(Rc::new(Nat)),
        Exp::Bool => Ok(Rc::new(Const(Prim::BoolTy))),
        Exp::True => Ok(Rc::new(Const(Prim::BTrue))),
        Exp::False => Ok(Rc::new(Const(Prim::BFalse))),
        // `Fin` only appears as a binder domain (`forall x : Fin k, ...`); the
        // desugaring happens in the `Forall` arm above. As a standalone
        // expression it is meaningless.
        Exp::Fin(_) => Err("`Fin` may only appear as a binder domain".to_string()),
        Exp::Forall(x, ty, body) => {
            // `forall x : Fin k, body` desugars to
            // `forall (x : nat), (x < k) -> body` so the bounded finite domain
            // is handled by the ordinary `Nat` enumeration without extending
            // the kernel (spec §7.6).
            if let Exp::Fin(k) = ty.as_ref() {
                let desugared = Exp::Forall(
                    x.clone(),
                    Box::new(Exp::Nat),
                    Box::new(Exp::Arrow(
                        Box::new(Exp::Bin(
                            BinOp::Lt,
                            Box::new(Exp::Var(x.clone())),
                            Box::new(Exp::Num(*k)),
                        )),
                        body.clone(),
                    )),
                );
                return elab(env, &desugared);
            }
            let ty_t = elab(env, ty)?;
            env.push(x);
            let body_t = elab(env, body)?;
            env.pop();
            Ok(Term::pi(ty_t, body_t))
        }
        Exp::Fun(x, ty, body) => {
            let ty_t = elab(env, ty)?;
            env.push(x);
            let body_t = elab(env, body)?;
            env.pop();
            Ok(Term::lam(ty_t, body_t))
        }
        Exp::Arrow(a, b) => {
            // Non-dependent arrow / implication: `Pi (_ : A) B`.
            // The antecedent `A` is checked in the current scope (variable at
            // its current index); the consequent `B` is checked under the
            // implication's own binder, so its outer variables shift by +1.
            let a_t = elab(env, a)?;
            env.push("_");
            let b_t = elab(env, b)?;
            env.pop();
            Ok(Term::pi(a_t, b_t))
        }
        Exp::App(f, a) => {
            let f_t = elab(env, f)?;
            let a_t = elab(env, a)?;
            Ok(Term::app(f_t, a_t))
        }
        Exp::Not(e) => {
            let e_t = elab(env, e)?;
            Ok(Term::app(Term::const_(Prim::Not), e_t))
        }
        Exp::And(l, r) => {
            let l_t = elab(env, l)?;
            let r_t = elab(env, r)?;
            Ok(Term::app(Term::app(Term::const_(Prim::And), l_t), r_t))
        }
        Exp::Or(l, r) => {
            let l_t = elab(env, l)?;
            let r_t = elab(env, r)?;
            Ok(Term::app(Term::app(Term::const_(Prim::Or), l_t), r_t))
        }
        Exp::Bin(op, l, r) => {
            let l_t = elab(env, l)?;
            let r_t = elab(env, r)?;
            let prim = match op {
                BinOp::Add => Prim::Add,
                BinOp::Sub => Prim::Sub,
                BinOp::Mul => Prim::Mul,
                BinOp::Gt => Prim::Gt,
                BinOp::Ge => Prim::Ge,
                BinOp::Lt => Prim::Lt,
                BinOp::Le => Prim::Le,
                BinOp::Eq => Prim::EqNat,
            };
            Ok(Term::app(Term::app(Term::const_(prim), l_t), r_t))
        }
    }
}

/// Elaborate a declaration. The resulting term is the statement type for
/// theorems/conjectures, or the value for definitions.
pub fn elaborate_decl(decl: &Decl) -> Result<RcTerm, String> {
    match decl {
        Decl::Theorem { ty, .. } | Decl::Conjecture { ty, .. } => elaborate(ty),
        Decl::Definition { body, .. } => elaborate(body),
    }
}

/// Elaborate `exp` with a seeded *global* environment: `globals` maps
/// previously-defined top-level names to their kernel types, in declaration
/// order. A later declaration may thus reference an earlier definition. The
/// global names occupy de Bruijn indices `0..globals.len()` (0 = first), which
/// matches the order in which a kernel `Context` is populated, so elaborated
/// terms type-check against that same context.
pub fn elaborate_with(globals: &[(String, RcTerm)], exp: &Exp) -> Result<RcTerm, String> {
    let mut env = Env::default();
    for (name, _ty) in globals {
        env.push(name);
    }
    elab(&mut env, exp)
}

/// Type-check a whole program (sequence of declarations) under a shared global
/// environment, so later declarations may depend on earlier definitions. This
/// is the single source of truth used by both the CLI `check` command and the
/// LSP server. Returns, for each declaration, its name paired with `Ok(())` or
/// an error message. The outer `Result` is `Err` only when the source does not
/// parse.
pub fn check_program(src: &str) -> Result<Vec<(String, Result<(), String>)>, String> {
    use kernel::{infer, Context};
    use kernel::normalize::def_eq;

    let decls = parser::parse_decls(src)?;
    let mut globals: Vec<(String, RcTerm)> = Vec::new();
    let mut ctx = Context::new();
    let mut out: Vec<(String, Result<(), String>)> = Vec::new();

    for decl in &decls {
        match decl {
            Decl::Definition { name, ty, body } => {
                let t_ty = match elaborate_with(&globals, ty) {
                    Ok(t) => t,
                    Err(e) => {
                        out.push((name.clone(), Err(e)));
                        continue;
                    }
                };
                ctx.push(t_ty.clone());
                globals.push((name.clone(), t_ty.clone()));
                let res = (|| {
                    let t_body = elaborate_with(&globals, body)?;
                    let inferred = infer(&ctx, &t_body).map_err(|e| e.to_string())?;
                    if !def_eq(&inferred, &t_ty) {
                        return Err(format!(
                            "definition body has type {inferred:?}, expected {t_ty:?}"
                        ));
                    }
                    Ok(())
                })();
                out.push((name.clone(), res));
            }
            Decl::Theorem { name, ty, .. } | Decl::Conjecture { name, ty, .. } => {
                let res = (|| {
                    let t = elaborate_with(&globals, ty)?;
                    let inferred = infer(&ctx, &t).map_err(|e| e.to_string())?;
                    if !matches!(inferred.as_ref(), Term::Sort(_)) {
                        return Err(format!(
                            "statement is not a proposition/type: {inferred:?}"
                        ));
                    }
                    Ok(())
                })();
                out.push((name.clone(), res));
            }
        }
    }
    Ok(out)
}
