//! A name-based term representation used while building tactic proofs.
//!
//! Variables are carried by name rather than de Bruijn index. This makes goal
//! transformations (intro, induction, rewrite, ...) trivial: no index surgery
//! is needed because names carry the binding structure. Only at the very end,
//! when a proof is finished, do we convert a closed `Named` term into a kernel
//! `Term` (de Bruijn) via the standard name-to-index elaborator, and let the
//! trusted kernel `check` it.

use std::rc::Rc;

use tpt_mathica_kernel::{Level, Prim, RcTerm, Term};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Named {
    Var(String),
    Sort(u32),
    Pi {
        binder: String,
        dom: Box<Named>,
        body: Box<Named>,
    },
    Lam {
        binder: String,
        dom: Box<Named>,
        body: Box<Named>,
    },
    App {
        f: Box<Named>,
        a: Box<Named>,
    },
    Nat,
    Num(u64),
    Zero,
    Succ(Box<Named>),
    Eq {
        ty: Box<Named>,
        lhs: Box<Named>,
        rhs: Box<Named>,
    },
    Refl {
        ty: Box<Named>,
        tm: Box<Named>,
    },
    And {
        a: Box<Named>,
        b: Box<Named>,
    },
    AndIntro {
        a: Box<Named>,
        b: Box<Named>,
        left: Box<Named>,
        right: Box<Named>,
    },
    AndElimLeft {
        a: Box<Named>,
        b: Box<Named>,
        p: Box<Named>,
    },
    AndElimRight {
        a: Box<Named>,
        b: Box<Named>,
        p: Box<Named>,
    },
    Or {
        a: Box<Named>,
        b: Box<Named>,
    },
    OrIntroLeft {
        a: Box<Named>,
        b: Box<Named>,
        p: Box<Named>,
    },
    OrIntroRight {
        a: Box<Named>,
        b: Box<Named>,
        p: Box<Named>,
    },
    OrElim {
        a: Box<Named>,
        b: Box<Named>,
        c: Box<Named>,
        f: Box<Named>,
        g: Box<Named>,
        p: Box<Named>,
    },
    /// A primitive constant (`NatRec`, `Transport`, `Add`, ...).
    Const(Prim),
    /// Metavariable hole used during proof reconstruction.
    Hole(usize),
}

impl Named {
    pub fn var(s: impl Into<String>) -> Named {
        Named::Var(s.into())
    }
    pub fn sort(u: u32) -> Named {
        Named::Sort(u)
    }
    pub fn pi(binder: &str, dom: Named, body: Named) -> Named {
        Named::Pi {
            binder: binder.into(),
            dom: Box::new(dom),
            body: Box::new(body),
        }
    }
    pub fn lam(binder: &str, dom: Named, body: Named) -> Named {
        Named::Lam {
            binder: binder.into(),
            dom: Box::new(dom),
            body: Box::new(body),
        }
    }
    pub fn app(f: Named, a: Named) -> Named {
        Named::App {
            f: Box::new(f),
            a: Box::new(a),
        }
    }
    pub fn nat() -> Named {
        Named::Nat
    }
    pub fn num(n: u64) -> Named {
        Named::Num(n)
    }
    pub fn succ(t: Named) -> Named {
        Named::Succ(Box::new(t))
    }
    pub fn zero() -> Named {
        Named::Zero
    }
    pub fn eq(ty: Named, lhs: Named, rhs: Named) -> Named {
        Named::Eq {
            ty: Box::new(ty),
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
        }
    }
    pub fn refl(ty: Named, tm: Named) -> Named {
        Named::Refl {
            ty: Box::new(ty),
            tm: Box::new(tm),
        }
    }
    pub fn and(a: Named, b: Named) -> Named {
        Named::And {
            a: Box::new(a),
            b: Box::new(b),
        }
    }
    pub fn and_intro(a: Named, b: Named, left: Named, right: Named) -> Named {
        Named::AndIntro {
            a: Box::new(a),
            b: Box::new(b),
            left: Box::new(left),
            right: Box::new(right),
        }
    }
    pub fn and_elim_left(a: Named, b: Named, p: Named) -> Named {
        Named::AndElimLeft {
            a: Box::new(a),
            b: Box::new(b),
            p: Box::new(p),
        }
    }
    pub fn and_elim_right(a: Named, b: Named, p: Named) -> Named {
        Named::AndElimRight {
            a: Box::new(a),
            b: Box::new(b),
            p: Box::new(p),
        }
    }
    pub fn or(a: Named, b: Named) -> Named {
        Named::Or {
            a: Box::new(a),
            b: Box::new(b),
        }
    }
    pub fn or_intro_left(a: Named, b: Named, p: Named) -> Named {
        Named::OrIntroLeft {
            a: Box::new(a),
            b: Box::new(b),
            p: Box::new(p),
        }
    }
    pub fn or_intro_right(a: Named, b: Named, p: Named) -> Named {
        Named::OrIntroRight {
            a: Box::new(a),
            b: Box::new(b),
            p: Box::new(p),
        }
    }
    pub fn or_elim(a: Named, b: Named, c: Named, f: Named, g: Named, p: Named) -> Named {
        Named::OrElim {
            a: Box::new(a),
            b: Box::new(b),
            c: Box::new(c),
            f: Box::new(f),
            g: Box::new(g),
            p: Box::new(p),
        }
    }
    pub fn const_(p: Prim) -> Named {
        Named::Const(p)
    }
    pub fn hole(id: usize) -> Named {
        Named::Hole(id)
    }
}

/// Convert a `Named` term into a kernel `Term` (de Bruijn), resolving
/// variable names against `env`. The environment convention matches the kernel
/// `Context`: `env` is ordered outermost-first and `lookup(0)` is the last
/// entry, so a name at position `p` (outermost = 0) has de Bruijn index
/// `env.len() - 1 - p`.
pub fn to_kernel(n: &Named, env: &mut Vec<String>) -> RcTerm {
    match n {
        Named::Var(s) => {
            let len = env.len();
            for i in 0..len {
                if env[len - 1 - i] == *s {
                    return Term::var(i as u32);
                }
            }
            panic!("to_kernel: unbound variable {s}");
        }
        Named::Sort(u) => Term::sort(Level(*u)),
        Named::Pi { binder, dom, body } => {
            // The domain is in the *parent* scope; only the body sees the binder.
            let d = to_kernel(dom, env);
            env.push(binder.clone());
            let b = to_kernel(body, env);
            env.pop();
            Term::pi(d, b)
        }
        Named::Lam { binder, dom, body } => {
            let d = to_kernel(dom, env);
            env.push(binder.clone());
            let b = to_kernel(body, env);
            env.pop();
            Term::lam(d, b)
        }
        Named::App { f, a } => Term::app(to_kernel(f, env), to_kernel(a, env)),
        Named::Nat => Rc::new(Term::Nat),
        Named::Num(n) => Term::nat(*n),
        Named::Zero => Rc::new(Term::Zero),
        Named::Succ(x) => Term::succ(to_kernel(x, env)),
        Named::Eq { ty, lhs, rhs } => {
            Term::eq(to_kernel(ty, env), to_kernel(lhs, env), to_kernel(rhs, env))
        }
        Named::Refl { ty, tm } => Term::refl(to_kernel(ty, env), to_kernel(tm, env)),
        Named::And { a, b } => Term::and(to_kernel(a, env), to_kernel(b, env)),
        Named::AndIntro { a, b, left, right } => Term::and_intro(
            to_kernel(a, env),
            to_kernel(b, env),
            to_kernel(left, env),
            to_kernel(right, env),
        ),
        Named::AndElimLeft { a, b, p } => {
            Term::and_elim_left(to_kernel(a, env), to_kernel(b, env), to_kernel(p, env))
        }
        Named::AndElimRight { a, b, p } => {
            Term::and_elim_right(to_kernel(a, env), to_kernel(b, env), to_kernel(p, env))
        }
        Named::Or { a, b } => Term::or(to_kernel(a, env), to_kernel(b, env)),
        Named::OrIntroLeft { a, b, p } => {
            Term::or_intro_left(to_kernel(a, env), to_kernel(b, env), to_kernel(p, env))
        }
        Named::OrIntroRight { a, b, p } => {
            Term::or_intro_right(to_kernel(a, env), to_kernel(b, env), to_kernel(p, env))
        }
        Named::OrElim { a, b, c, f, g, p } => Term::or_elim(
            to_kernel(a, env),
            to_kernel(b, env),
            to_kernel(c, env),
            to_kernel(f, env),
            to_kernel(g, env),
            to_kernel(p, env),
        ),
        Named::Const(p) => Term::const_(*p),
        Named::Hole(id) => Term::hole(*id),
    }
}

/// Inverse conversion, used by tests to build `Named` terms from convenient
/// kernel `Term` builders. Fresh names are generated for binder positions.
pub fn from_kernel(t: &RcTerm, env: &mut Vec<String>, counter: &mut usize) -> Named {
    fn fresh(c: &mut usize) -> String {
        let s = format!("β{c}");
        *c += 1;
        s
    }
    match t.as_ref() {
        Term::Var(i) => Named::Var(env[env.len() - 1 - *i as usize].clone()),
        Term::Sort(l) => Named::Sort(l.0),
        Term::Pi { dom, body } => {
            let b = fresh(counter);
            let d = from_kernel(dom, env, counter);
            env.push(b.clone());
            let bd = from_kernel(body, env, counter);
            env.pop();
            Named::pi(&b, d, bd)
        }
        Term::Lam { dom, body } => {
            let b = fresh(counter);
            let d = from_kernel(dom, env, counter);
            env.push(b.clone());
            let bd = from_kernel(body, env, counter);
            env.pop();
            Named::lam(&b, d, bd)
        }
        Term::App { f, a } => Named::app(from_kernel(f, env, counter), from_kernel(a, env, counter)),
        Term::Nat => Named::Nat,
        Term::Zero => Named::Zero,
        Term::Succ(x) => Named::succ(from_kernel(x, env, counter)),
        Term::Eq { ty, lhs, rhs } => Named::eq(
            from_kernel(ty, env, counter),
            from_kernel(lhs, env, counter),
            from_kernel(rhs, env, counter),
        ),
        Term::Refl { ty, tm } => Named::refl(
            from_kernel(ty, env, counter),
            from_kernel(tm, env, counter),
        ),
        Term::Const(p) => Named::Const(*p),
        Term::And { a, b } => Named::and(from_kernel(a, env, counter), from_kernel(b, env, counter)),
        Term::AndIntro { a, b, left, right } => Named::and_intro(
            from_kernel(a, env, counter),
            from_kernel(b, env, counter),
            from_kernel(left, env, counter),
            from_kernel(right, env, counter),
        ),
        Term::AndElimLeft { a, b, p } => Named::and_elim_left(
            from_kernel(a, env, counter),
            from_kernel(b, env, counter),
            from_kernel(p, env, counter),
        ),
        Term::AndElimRight { a, b, p } => Named::and_elim_right(
            from_kernel(a, env, counter),
            from_kernel(b, env, counter),
            from_kernel(p, env, counter),
        ),
        Term::Or { a, b } => Named::or(from_kernel(a, env, counter), from_kernel(b, env, counter)),
        Term::OrIntroLeft { a, b, p } => Named::or_intro_left(
            from_kernel(a, env, counter),
            from_kernel(b, env, counter),
            from_kernel(p, env, counter),
        ),
        Term::OrIntroRight { a, b, p } => Named::or_intro_right(
            from_kernel(a, env, counter),
            from_kernel(b, env, counter),
            from_kernel(p, env, counter),
        ),
        Term::OrElim { a, b, c, f, g, p } => Named::or_elim(
            from_kernel(a, env, counter),
            from_kernel(b, env, counter),
            from_kernel(c, env, counter),
            from_kernel(f, env, counter),
            from_kernel(g, env, counter),
            from_kernel(p, env, counter),
        ),
        Term::Hole(_) => panic!("from_kernel: unexpected hole"),
        Term::Fin(_) => panic!("from_kernel: unsupported Fin"),
    }
}

/// Definitional equality of two `Named` terms, decided by converting to kernel
/// terms and using the kernel's `def_eq`.
pub fn named_def_eq(a: &Named, b: &Named) -> bool {
    // Pre-seed the environment with every name occurring in either term, so
    // free hypotheses (e.g. `A` in `A -> B`) convert on both sides with the same
    // indices. Inner binders still shadow these names as usual.
    let mut names = Vec::new();
    collect_var_names(a, &mut names);
    collect_var_names(b, &mut names);
    let ka = to_kernel(a, &mut names.clone());
    let kb = to_kernel(b, &mut names.clone());
    tpt_mathica_kernel::normalize::def_eq(&ka, &kb)
}

/// Gather every variable name occurring in `t` (bound or free), without
/// duplicates, in first-occurrence order.
fn collect_var_names(t: &Named, out: &mut Vec<String>) {
    match t {
        Named::Var(s) => {
            if !out.contains(s) {
                out.push(s.clone());
            }
        }
        Named::Pi { dom, body, .. } | Named::Lam { dom, body, .. } => {
            collect_var_names(dom, out);
            collect_var_names(body, out);
        }
        Named::App { f, a } => {
            collect_var_names(f, out);
            collect_var_names(a, out);
        }
        Named::Succ(x) => collect_var_names(x, out),
        Named::Eq { ty, lhs, rhs } => {
            collect_var_names(ty, out);
            collect_var_names(lhs, out);
            collect_var_names(rhs, out);
        }
        Named::Refl { ty, tm } => {
            collect_var_names(ty, out);
            collect_var_names(tm, out);
        }
        Named::And { a, b } | Named::Or { a, b } => {
            collect_var_names(a, out);
            collect_var_names(b, out);
        }
        Named::AndIntro { a, b, left, right } => {
            for x in [a, b, left, right] {
                collect_var_names(x, out);
            }
        }
        Named::AndElimLeft { a, b, p }
        | Named::AndElimRight { a, b, p }
        | Named::OrIntroLeft { a, b, p }
        | Named::OrIntroRight { a, b, p } => {
            for x in [a, b, p] {
                collect_var_names(x, out);
            }
        }
        Named::OrElim { a, b, c, f, g, p } => {
            for x in [a, b, c, f, g, p] {
                collect_var_names(x, out);
            }
        }
        Named::Sort(_) | Named::Nat | Named::Num(_) | Named::Zero | Named::Const(_) | Named::Hole(_) => {}
    }
}

/// Replace every maximal subterm of `t` that is definitionally equal to `pat`
/// with `repl` (a structural clone-and-replace).
pub fn replace(t: &Named, pat: &Named, repl: &Named) -> Named {    if named_def_eq(t, pat) {
        return repl.clone();
    }
    match t {
        Named::Var(_) | Named::Sort(_) | Named::Nat | Named::Num(_) | Named::Zero => t.clone(),
        Named::Pi { binder, dom, body } => {
            Named::pi(binder, replace(dom, pat, repl), replace(body, pat, repl))
        }
        Named::Lam { binder, dom, body } => {
            Named::lam(binder, replace(dom, pat, repl), replace(body, pat, repl))
        }
        Named::App { f, a } => Named::app(replace(f, pat, repl), replace(a, pat, repl)),
        Named::Succ(x) => Named::succ(replace(x, pat, repl)),
        Named::Eq { ty, lhs, rhs } => Named::eq(
            replace(ty, pat, repl),
            replace(lhs, pat, repl),
            replace(rhs, pat, repl),
        ),
        Named::Refl { ty, tm } => Named::refl(replace(ty, pat, repl), replace(tm, pat, repl)),
        Named::And { a, b } => Named::and(replace(a, pat, repl), replace(b, pat, repl)),
        Named::AndIntro { a, b, left, right } => Named::and_intro(
            replace(a, pat, repl),
            replace(b, pat, repl),
            replace(left, pat, repl),
            replace(right, pat, repl),
        ),
        Named::AndElimLeft { a, b, p } => {
            Named::and_elim_left(replace(a, pat, repl), replace(b, pat, repl), replace(p, pat, repl))
        }
        Named::AndElimRight { a, b, p } => {
            Named::and_elim_right(replace(a, pat, repl), replace(b, pat, repl), replace(p, pat, repl))
        }
        Named::Or { a, b } => Named::or(replace(a, pat, repl), replace(b, pat, repl)),
        Named::OrIntroLeft { a, b, p } => {
            Named::or_intro_left(replace(a, pat, repl), replace(b, pat, repl), replace(p, pat, repl))
        }
        Named::OrIntroRight { a, b, p } => {
            Named::or_intro_right(replace(a, pat, repl), replace(b, pat, repl), replace(p, pat, repl))
        }
        Named::OrElim { a, b, c, f, g, p } => Named::or_elim(
            replace(a, pat, repl),
            replace(b, pat, repl),
            replace(c, pat, repl),
            replace(f, pat, repl),
            replace(g, pat, repl),
            replace(p, pat, repl),
        ),
        Named::Const(_) | Named::Hole(_) => t.clone(),
    }
}

/// Substitute the free occurrences of `name` in `t` with the term `repl`. Because
/// `Named` carries binders by name, this is a straightforward capture-avoiding
/// (rename-safe for our globally-unique binder names) traversal: occurrences of
/// `name` under a binder that shadows it are left untouched.
pub fn subst_name(t: &Named, name: &str, repl: &Named) -> Named {
    match t {
        Named::Var(s) if s == name => repl.clone(),
        Named::Var(_) | Named::Sort(_) | Named::Nat | Named::Num(_) | Named::Zero => t.clone(),
        Named::Pi { binder, dom, body } => Named::pi(
            binder,
            subst_name(dom, name, repl),
            if binder == name {
                (**body).clone()
            } else {
                subst_name(body, name, repl)
            },
        ),
        Named::Lam { binder, dom, body } => Named::lam(
            binder,
            subst_name(dom, name, repl),
            if binder == name {
                (**body).clone()
            } else {
                subst_name(body, name, repl)
            },
        ),
        Named::App { f, a } => Named::app(subst_name(f, name, repl), subst_name(a, name, repl)),
        Named::Succ(x) => Named::succ(subst_name(x, name, repl)),
        Named::Eq { ty, lhs, rhs } => Named::eq(
            subst_name(ty, name, repl),
            subst_name(lhs, name, repl),
            subst_name(rhs, name, repl),
        ),
        Named::Refl { ty, tm } => Named::refl(subst_name(ty, name, repl), subst_name(tm, name, repl)),
        Named::And { a, b } => Named::and(subst_name(a, name, repl), subst_name(b, name, repl)),
        Named::AndIntro { a, b, left, right } => Named::and_intro(
            subst_name(a, name, repl),
            subst_name(b, name, repl),
            subst_name(left, name, repl),
            subst_name(right, name, repl),
        ),
        Named::AndElimLeft { a, b, p } => Named::and_elim_left(
            subst_name(a, name, repl),
            subst_name(b, name, repl),
            subst_name(p, name, repl),
        ),
        Named::AndElimRight { a, b, p } => Named::and_elim_right(
            subst_name(a, name, repl),
            subst_name(b, name, repl),
            subst_name(p, name, repl),
        ),
        Named::Or { a, b } => Named::or(subst_name(a, name, repl), subst_name(b, name, repl)),
        Named::OrIntroLeft { a, b, p } => Named::or_intro_left(
            subst_name(a, name, repl),
            subst_name(b, name, repl),
            subst_name(p, name, repl),
        ),
        Named::OrIntroRight { a, b, p } => Named::or_intro_right(
            subst_name(a, name, repl),
            subst_name(b, name, repl),
            subst_name(p, name, repl),
        ),
        Named::OrElim { a, b, c, f, g, p } => Named::or_elim(
            subst_name(a, name, repl),
            subst_name(b, name, repl),
            subst_name(c, name, repl),
            subst_name(f, name, repl),
            subst_name(g, name, repl),
            subst_name(p, name, repl),
        ),
        Named::Const(_) | Named::Hole(_) => t.clone(),
    }
}
