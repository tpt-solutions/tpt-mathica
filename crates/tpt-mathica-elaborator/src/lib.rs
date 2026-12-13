//! Elaboration: turn surface-syntax `Exp` terms into trusted-kernel `Term`s
//! with correct de Bruijn indices, plus helpers for the counterexample engine.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeSet, HashMap};
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use tpt_mathica_kernel::term::{Prim, RcTerm, Term};
use tpt_mathica_kernel::term::Term::*;
use tpt_mathica_kernel::level::Level;
use tpt_mathica_parser::ast::{BinOp, Decl, Exp};

/// Name-resolution environment: the last entry is de Bruijn index 0.
#[derive(Debug, Default)]
struct Env {
    names: Vec<String>,
    /// Top-level definitions, unfolded at their use sites (delta reduction).
    /// Each body is a closed kernel term, so it needs no index shifting.
    defs: Vec<(String, RcTerm)>,
}

impl Env {
    fn push(&mut self, name: &str) -> usize {
        self.names.push(name.to_string());
        self.names.len() - 1
    }

    /// The unfolded body of a top-level definition, if `name` refers to one.
    fn def(&self, name: &str) -> Option<RcTerm> {
        self.defs
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, body)| body.clone())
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
        // Local binders shadow definitions; otherwise a definition unfolds to
        // its body.
        Exp::Var(name) => match env.resolve(name) {
            Ok(i) => Ok(Term::var(i)),
            Err(e) => env.def(name).ok_or(e),
        },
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
                BinOp::Div => Prim::Div,
                BinOp::Mod => Prim::Mod,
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

/// Elaborate `exp` with the given top-level definitions in scope. Each
/// definition is a `(name, closed body)` pair; uses of its name unfold to the
/// body (delta reduction), so the kernel sees the definition's content.
pub fn elaborate_with(defs: &[(String, RcTerm)], exp: &Exp) -> Result<RcTerm, String> {
    let mut env = Env {
        names: Vec::new(),
        defs: defs.to_vec(),
    };
    elab(&mut env, exp)
}

/// One entry per declaration: its name and the outcome of checking it.
pub type CheckResults = Vec<(String, Result<(), String>)>;

/// Type-check a whole program (sequence of declarations). Definitions are
/// unfolded at their use sites, so a later declaration sees the bodies of the
/// earlier definitions. This is the single source of truth used by both the
/// CLI `check` command and the LSP server. Returns, for each declaration, its
/// name paired with `Ok(())` or an error message. The outer `Result` is `Err`
/// only when the source does not parse.
pub fn check_program(src: &str) -> Result<CheckResults, String> {
    Checker::new().check(src)
}

/// The cache is cleared once it holds more results than this.
const MAX_CACHED_RESULTS: usize = 4096;

/// Checks programs and remembers the results of theorems and conjectures, so a
/// re-check after an edit only redoes the declarations the edit can affect.
///
/// A declaration's result depends on its own text and on the earlier definitions
/// it names. Those definitions are already elaborated, and their bodies are part
/// of their terms, so a change in a definition they use also changes the key.
/// Names are collected conservatively, so a shadowing binder can only cause an
/// extra recheck, never a stale result.
#[derive(Debug, Default)]
pub struct Checker {
    cache: HashMap<u64, Result<(), String>>,
    hits: usize,
    misses: usize,
}

impl Checker {
    pub fn new() -> Checker {
        Checker::default()
    }

    /// Declarations answered from the cache in the last `check` call.
    pub fn last_hits(&self) -> usize {
        self.hits
    }

    /// Declarations checked from scratch in the last `check` call.
    pub fn last_misses(&self) -> usize {
        self.misses
    }

    /// Check `src` as `check_program` does, reusing cached results where the key matches.
    pub fn check(&mut self, src: &str) -> Result<CheckResults, String> {
        use tpt_mathica_kernel::normalize::def_eq;
        use tpt_mathica_kernel::{infer, Context};

        // Every edit adds keys and old ones are never read again, so start over
        // when the cache gets large. A cleared cache only costs time.
        if self.cache.len() > MAX_CACHED_RESULTS {
            self.cache.clear();
        }
        let decls = tpt_mathica_parser::parse_decls(src)?;
        let mut defs: Vec<(String, RcTerm)> = Vec::new();
        let ctx = Context::new();
        let mut out: Vec<(String, Result<(), String>)> = Vec::new();
        self.hits = 0;
        self.misses = 0;

        for decl in &decls {
            match decl {
                Decl::Definition { name, ty, body } => {
                    let t_ty = match elaborate_with(&defs, ty) {
                        Ok(t) => t,
                        Err(e) => {
                            out.push((name.clone(), Err(e)));
                            continue;
                        }
                    };
                    let t_body = match elaborate_with(&defs, body) {
                        Ok(t) => t,
                        Err(e) => {
                            out.push((name.clone(), Err(e)));
                            continue;
                        }
                    };
                    let res = (|| {
                        let inferred = infer(&ctx, &t_body).map_err(|e| e.to_string())?;
                        if !def_eq(&inferred, &t_ty) {
                            return Err(format!(
                                "definition body has type {inferred:?}, expected {t_ty:?}"
                            ));
                        }
                        Ok(())
                    })();
                    // The body is unfolded even when it fails to type-check, so one
                    // bad definition does not hide its uses behind unbound names.
                    defs.push((name.clone(), t_body));
                    out.push((name.clone(), res));
                }
                Decl::Theorem { name, .. } | Decl::Conjecture { name, .. } => {
                    let key = cache_key(decl, &defs);
                    let res = if let Some(cached) = self.cache.get(&key) {
                        self.hits += 1;
                        cached.clone()
                    } else {
                        self.misses += 1;
                        let res = check_decl_fresh(&ctx, decl, &defs);
                        self.cache.insert(key, res.clone());
                        res
                    };
                    out.push((name.clone(), res));
                }
            }
        }
        Ok(out)
    }
}

/// Check one theorem or conjecture from scratch, against the earlier definitions.
fn check_decl_fresh(
    ctx: &tpt_mathica_kernel::Context,
    decl: &Decl,
    defs: &[(String, RcTerm)],
) -> Result<(), String> {
    match decl {
        Decl::Theorem { ty, body, .. } => {
            let t = elaborate_with(defs, ty)?;
            check_statement(ctx, &t)?;
            check_theorem_body(defs, body, &to_prop(&t)).map(|_| ())
        }
        Decl::Conjecture { ty, .. } => {
            let t = elaborate_with(defs, ty)?;
            check_statement(ctx, &t)
        }
        Decl::Definition { .. } => unreachable!("definitions are not cached"),
    }
}

/// The cache key for a theorem or conjecture: its text, and the earlier
/// definitions whose names it mentions.
fn cache_key(decl: &Decl, defs: &[(String, RcTerm)]) -> u64 {
    let mut names = BTreeSet::new();
    match decl {
        Decl::Theorem { ty, body, .. } => {
            collect_names(ty, &mut names);
            collect_names(body, &mut names);
        }
        Decl::Conjecture { ty, .. } => collect_names(ty, &mut names),
        Decl::Definition { ty, body, .. } => {
            collect_names(ty, &mut names);
            collect_names(body, &mut names);
        }
    }
    let mut h = DefaultHasher::new();
    format!("{decl:?}").hash(&mut h);
    for (name, term) in defs {
        if names.contains(name) {
            name.hash(&mut h);
            term.hash(&mut h);
        }
    }
    h.finish()
}

/// Every variable name in `e`, including binder names. Collecting too many
/// names is safe, since it only adds definitions to the key.
fn collect_names(e: &Exp, out: &mut BTreeSet<String>) {
    match e {
        Exp::Var(x) => {
            out.insert(x.clone());
        }
        Exp::Num(_) | Exp::Type | Exp::Nat | Exp::Bool | Exp::Fin(_) | Exp::True | Exp::False => {}
        Exp::Forall(x, a, b) | Exp::Fun(x, a, b) => {
            out.insert(x.clone());
            collect_names(a, out);
            collect_names(b, out);
        }
        Exp::Arrow(a, b) | Exp::App(a, b) | Exp::Bin(_, a, b) | Exp::And(a, b) | Exp::Or(a, b) => {
            collect_names(a, out);
            collect_names(b, out);
        }
        Exp::Not(a) => collect_names(a, out),
    }
}

/// Check that `t` is a statement: a type, or a Boolean-valued proposition,
/// possibly under `Pi` binders whose domains are types. Binder domains must be
/// types; the final codomain must be a type (`Sort`) or a `Bool` term.
fn check_statement(ctx: &tpt_mathica_kernel::Context, t: &RcTerm) -> Result<(), String> {
    use tpt_mathica_kernel::infer;
    match t.as_ref() {
        Term::Pi { dom, body } => {
            let dom_ty = infer(ctx, dom).map_err(|e| e.to_string())?;
            if !matches!(dom_ty.as_ref(), Term::Sort(_)) {
                return Err(format!("binder domain is not a type: {dom_ty:?}"));
            }
            let mut inner = ctx.clone();
            inner.push(dom.clone());
            check_statement(&inner, body)
        }
        _ => {
            let ty = infer(ctx, t).map_err(|e| e.to_string())?;
            match ty.as_ref() {
                Term::Sort(_) => Ok(()),
                Term::Const(Prim::BoolTy) => Ok(()),
                _ => Err(format!("statement is not a proposition/type: {ty:?}")),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::check_program;

    #[test]
    fn boolean_and_type_statements_are_accepted() {
        let src = "definition c : nat := 3\n\
                   theorem t1 : forall n : nat, n = n := fun n : nat, refl\n\
                   theorem t2 : forall A : Type, A -> A := fun A : Type, fun a : A, a\n";
        let res = check_program(src).unwrap();
        for (name, r) in &res {
            assert!(r.is_ok(), "{name}: {r:?}");
        }
    }

    #[test]
    fn non_statement_is_rejected() {
        // `c` has type `nat`, which is neither a type nor a proposition.
        let res = check_program("definition c : nat := 3\ntheorem t : c := true\n").unwrap();
        assert!(res[1].1.is_err());
    }
}

// ---------------------------------------------------------------------------
// Term-mode proofs (v1). A theorem body is a surface term checked by the
// kernel against its statement. Supported forms:
//   fun x : T, body   -- introduces a binder for a `Pi` (implication/forall)
//   refl              -- proves an equality whose two sides are definitionally equal
//   <expr>            -- any term whose inferred type matches the expected type
// Boolean equalities (`a = b` on `nat`) are read as kernel `Eq Nat a b`.
// ---------------------------------------------------------------------------

/// Read a Boolean `EqNat a b` as the propositional `Eq Nat a b`, everywhere
/// under `Pi` binders. Other terms are returned unchanged.
pub fn to_prop(t: &RcTerm) -> RcTerm {
    match t.as_ref() {
        Term::Pi { dom, body } => Term::pi(dom.clone(), to_prop(body)),
        _ => match eqnat_parts(t) {
            Some((l, r)) => Term::eq(Rc::new(Nat), l, r),
            None => t.clone(),
        },
    }
}

fn eqnat_parts(t: &RcTerm) -> Option<(RcTerm, RcTerm)> {
    if let Term::App { f, a } = t.as_ref() {
        if let Term::App { f: g, a: l } = f.as_ref() {
            if let Term::Const(Prim::EqNat) = g.as_ref() {
                return Some((l.clone(), a.clone()));
            }
        }
    }
    None
}

/// The type, left side and right side of an equality proposition.
fn eq_parts(t: &RcTerm) -> Option<(RcTerm, RcTerm, RcTerm)> {
    match t.as_ref() {
        Term::Eq { ty, lhs, rhs } => Some((ty.clone(), lhs.clone(), rhs.clone())),
        _ => eqnat_parts(t).map(|(l, r)| (Rc::new(Nat), l, r)),
    }
}

/// Check a surface proof term against an expected kernel type. `env` and `ctx`
/// describe the same binders, innermost last.
fn check_proof(
    env: &mut Env,
    ctx: &mut tpt_mathica_kernel::Context,
    exp: &Exp,
    expected: &RcTerm,
) -> Result<RcTerm, String> {
    use tpt_mathica_kernel::normalize::{def_eq, normalize};
    let want = normalize(expected);
    match exp {
        Exp::Fun(x, dom, body) => {
            let Term::Pi { dom: a, body: b } = want.as_ref() else {
                return Err(format!("`fun` proof: expected a function type, found {want:?}"));
            };
            let dom_t = elab(env, dom)?;
            if !def_eq(&dom_t, a) {
                return Err(format!("`fun` binder type {dom_t:?} does not match {a:?}"));
            }
            env.push(x);
            ctx.push(a.clone());
            let body_t = check_proof(env, ctx, body, b);
            env.pop();
            ctx.pop();
            Ok(Term::lam(a.clone(), body_t?))
        }
        Exp::Var(name) if name == "refl" => {
            let (ty, l, r) = eq_parts(&want)
                .ok_or_else(|| format!("`refl`: expected an equality, found {want:?}"))?;
            if !def_eq(&l, &r) {
                return Err("`refl`: the two sides are not definitionally equal".to_string());
            }
            Ok(Term::refl(ty, l))
        }
        _ => {
            let t = elab(env, exp)?;
            let ty = tpt_mathica_kernel::infer(ctx, &t).map_err(|e| e.to_string())?;
            if !def_eq(&ty, &want) {
                return Err(format!("proof has type {ty:?}, expected {want:?}"));
            }
            Ok(t)
        }
    }
}

/// Check a theorem body against its (elaborated) statement `prop`, returning
/// the kernel proof term. `defs` are the definitions in scope, as in [`check_program`].
pub fn check_theorem_body(
    defs: &[(String, RcTerm)],
    body: &Exp,
    prop: &RcTerm,
) -> Result<RcTerm, String> {
    let ctx = tpt_mathica_kernel::Context::new();
    let mut env = Env {
        names: Vec::new(),
        defs: defs.to_vec(),
    };
    let mut pctx = ctx.clone();
    let proof = check_proof(&mut env, &mut pctx, body, prop)?;
    tpt_mathica_kernel::check(&ctx, &proof, prop).map_err(|e| e.to_string())?;
    Ok(proof)
}

#[cfg(test)]
mod proof_tests {
    use super::check_program;

    #[test]
    fn division_follows_lean_semantics() {
        // 7 / 2 = 3, 7 % 2 = 1, and division or remainder by zero is 0 or n.
        let src = "theorem d1 : 7 / 2 = 3 := refl\n\
                   theorem d2 : 7 % 2 = 1 := refl\n\
                   theorem d3 : 7 / 0 = 0 := refl\n\
                   theorem d4 : 7 % 0 = 7 := refl\n\
                   theorem d5 : 7 / 2 = 4 := refl\n";
        let res = check_program(src).unwrap();
        for (name, r) in &res[..4] {
            assert!(r.is_ok(), "{name}: {r:?}");
        }
        assert!(res[4].1.is_err(), "7 / 2 = 4 must be rejected");
    }

    #[test]
    fn wrong_refl_is_rejected() {
        // `n = n + 1` is false, so `refl` cannot prove it.
        let res = check_program("theorem t : forall n : nat, n = n + 1 := fun n : nat, refl\n")
            .unwrap();
        assert!(res[0].1.is_err(), "expected rejection, got {:?}", res[0].1);
    }

    #[test]
    fn proof_body_must_match_statement_shape() {
        // A `fun` cannot prove an equality.
        let res = check_program("theorem t : forall n : nat, n = n := fun n : nat, fun m : nat, m\n")
            .unwrap();
        assert!(res[0].1.is_err());
    }

    #[test]
    fn theorem_sees_definition_body() {
        // Delta: `two` unfolds to `2`, so `refl` proves `two = 2`.
        let res = check_program("definition two : nat := 2\ntheorem t : two = 2 := refl\n").unwrap();
        assert!(res[1].1.is_ok(), "{:?}", res[1].1);
    }

    #[test]
    fn changing_a_definition_breaks_dependent_proof() {
        let res = check_program("definition c : nat := 4\ntheorem t : c = 3 := refl\n").unwrap();
        assert!(res[1].1.is_err());
    }
}
