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
        Exp::Forall(x, ty, body) => {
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
