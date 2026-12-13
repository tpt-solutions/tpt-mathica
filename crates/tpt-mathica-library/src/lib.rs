//! Small Math Library for TPT Mathica (spec section 7.2, Phase 8).
//!
//! Provides the foundational types and structures: `Nat`, `Bool`, `List`,
//! `Fin`, the logical connectives / quantifiers (`Eq`, `And`, `Or`, `Not`,
//! `Exists`, `Forall`), and the algebraic structures `Monoid`, `Group`,
//! `Ring`. Everything is constructed from, and checked by, the trusted kernel.

use std::rc::Rc;

use tpt_mathica_kernel::level::Level;
use tpt_mathica_kernel::term::{Prim, RcTerm, Term};

// ---------------------------------------------------------------------------
// Named-binder term builder (handles de Bruijn indices)
// ---------------------------------------------------------------------------
/// A small environment that lets us build kernel terms by name instead of
/// manually managing de Bruijn indices.
pub struct Binder {
    names: Vec<String>,
}

impl Default for Binder {
    fn default() -> Self {
        Self::new()
    }
}

impl Binder {
    pub fn new() -> Self {
        Binder { names: Vec::new() }
    }
    fn idx(&self, name: &str) -> u32 {
        for (i, n) in self.names.iter().rev().enumerate() {
            if n == name {
                return i as u32;
            }
        }
        panic!("unbound variable in builder: {}", name);
    }
    pub fn var(&self, name: &str) -> RcTerm {
        Term::var(self.idx(name))
    }
    pub fn typ(&self) -> RcTerm {
        Term::sort(Level::zero())
    }
    pub fn lam(&mut self, name: &str, dom: RcTerm, body: impl FnOnce(&mut Binder) -> RcTerm) -> RcTerm {
        self.names.push(name.to_string());
        let b = body(self);
        self.names.pop();
        Term::lam(dom, b)
    }
    pub fn pi(&mut self, name: &str, dom: RcTerm, body: impl FnOnce(&mut Binder) -> RcTerm) -> RcTerm {
        self.names.push(name.to_string());
        let b = body(self);
        self.names.pop();
        Term::pi(dom, b)
    }
    pub fn sigma(&mut self, name: &str, dom: RcTerm, body: impl FnOnce(&mut Binder) -> RcTerm) -> RcTerm {
        self.names.push(name.to_string());
        let b = body(self);
        self.names.pop();
        // `Sigma A B` takes its family as a lambda `fun (x : A) => B`.
        Term::sigma(dom.clone(), Term::lam(dom, b))
    }
}

fn eq(ty: RcTerm, a: RcTerm, b: RcTerm) -> RcTerm {
    Term::eq(ty, a, b)
}

// ---------------------------------------------------------------------------
// Core types
// ---------------------------------------------------------------------------
/// Non-dependent arrow `dom -> cod`. Both arguments are built in the *outer*
/// context, so the codomain's free variables are lifted under the new binder.
fn arrow(dom: RcTerm, cod: RcTerm) -> RcTerm {
    Term::pi(dom, tpt_mathica_kernel::normalize::shift(&cod, 1, 0))
}

pub fn nat(n: u64) -> RcTerm {
    Term::nat(n)
}
pub fn prop_bool(b: bool) -> RcTerm {
    Term::bool(b)
}
pub fn nat_type() -> RcTerm {
    Rc::new(Term::Nat)
}
pub fn bool_type() -> RcTerm {
    Term::const_(Prim::BoolTy)
}
pub fn list_type(a: RcTerm) -> RcTerm {
    Term::list(a)
}
pub fn fin_type(n: u64) -> RcTerm {
    Term::fin(n)
}

// ---------------------------------------------------------------------------
// Logic: Eq, And, Or, Not, Exists, Forall
// ---------------------------------------------------------------------------
/// Propositional equality `lhs = rhs` at type `ty`.
pub fn equal(ty: RcTerm, lhs: RcTerm, rhs: RcTerm) -> RcTerm {
    Term::eq(ty, lhs, rhs)
}
/// Conjunction of two propositions, as a dependent pair (product type).
pub fn and(p: RcTerm, q: RcTerm) -> RcTerm {
    Term::sigma(p.clone(), Term::lam(p, tpt_mathica_kernel::normalize::shift(&q, 1, 0)))
}
/// Disjunction at the computational (`Bool`) level, used by the counterexample
/// engine's `denote`.
pub fn or(a: RcTerm, b: RcTerm) -> RcTerm {
    Term::app(Term::app(Term::const_(Prim::Or), a), b)
}
/// Negation at the computational (`Bool`) level.
pub fn not(a: RcTerm) -> RcTerm {
    Term::app(Term::const_(Prim::Not), a)
}
/// Existential quantification `Exists (x : A), B x`.
pub fn exists(a_ty: RcTerm, b_ty: RcTerm) -> RcTerm {
    Term::sigma(a_ty, b_ty)
}
/// Universal quantification `Forall (x : A), B x`.
pub fn forall(a_ty: RcTerm, b_ty: RcTerm) -> RcTerm {
    arrow(a_ty, b_ty)
}

// ---------------------------------------------------------------------------
// List functions (defined via the trusted `ListRec` recursor)
// ---------------------------------------------------------------------------
// Every variable is looked up by name at its point of use (`b.var(..)`): a
// captured `RcTerm` from an outer binder would have a stale de Bruijn index
// inside a deeper binder.
pub fn append_term() -> RcTerm {
    let mut b = Binder::new();
    b.lam("A", b.typ(), |b| {
        b.lam("xs", Term::list(b.var("A")), |b| {
            b.lam("ys", Term::list(b.var("A")), |b| {
                let mot = b.lam("_", Term::list(b.var("A")), |b| Term::list(b.var("A")));
                let nil_case = b.var("ys");
                let cons_case = b.lam("hd", b.var("A"), |b| {
                    b.lam("tl", Term::list(b.var("A")), |b| {
                        b.lam("ih", Term::list(b.var("A")), |b| {
                            Term::cons(b.var("A"), b.var("hd"), b.var("ih"))
                        })
                    })
                });
                Term::list_rec(b.var("A"), mot, nil_case, cons_case, b.var("xs"))
            })
        })
    })
}

pub fn length_term() -> RcTerm {
    let mut b = Binder::new();
    b.lam("A", b.typ(), |b| {
        b.lam("xs", Term::list(b.var("A")), |b| {
            let mot = b.lam("_", Term::list(b.var("A")), |_| Rc::new(Term::Nat));
            let nil_case = Term::nat(0);
            let cons_case = b.lam("hd", b.var("A"), |b| {
                b.lam("tl", Term::list(b.var("A")), |b| {
                    b.lam("ih", Rc::new(Term::Nat), |b| Term::succ(b.var("ih")))
                })
            });
            Term::list_rec(b.var("A"), mot, nil_case, cons_case, b.var("xs"))
        })
    })
}

pub fn map_term() -> RcTerm {
    let mut b = Binder::new();
    b.lam("A", b.typ(), |b| {
        b.lam("B", b.typ(), |b| {
            b.lam("f", arrow(b.var("A"), b.var("B")), |b| {
                b.lam("xs", Term::list(b.var("A")), |b| {
                    let mot = b.lam("_", Term::list(b.var("A")), |b| Term::list(b.var("B")));
                    let nil_case = Term::nil(b.var("B"));
                    let cons_case = b.lam("hd", b.var("A"), |b| {
                        b.lam("tl", Term::list(b.var("A")), |b| {
                            b.lam("ih", Term::list(b.var("B")), |b| {
                                Term::cons(
                                    b.var("B"),
                                    Term::app(b.var("f"), b.var("hd")),
                                    b.var("ih"),
                                )
                            })
                        })
                    });
                    Term::list_rec(b.var("A"), mot, nil_case, cons_case, b.var("xs"))
                })
            })
        })
    })
}

pub fn rev_term() -> RcTerm {
    let ap = append_term();
    let mut b = Binder::new();
    b.lam("A", b.typ(), |b| {
        b.lam("xs", Term::list(b.var("A")), |b| {
            let mot = b.lam("_", Term::list(b.var("A")), |b| Term::list(b.var("A")));
            let nil_case = Term::nil(b.var("A"));
            let cons_case = b.lam("hd", b.var("A"), |b| {
                b.lam("tl", Term::list(b.var("A")), |b| {
                    b.lam("ih", Term::list(b.var("A")), |b| {
                        // rev (hd :: tl) = append (rev tl) [hd]
                        let single = Term::cons(b.var("A"), b.var("hd"), Term::nil(b.var("A")));
                        Term::apps(ap.clone(), &[b.var("A"), b.var("ih"), single])
                    })
                })
            });
            Term::list_rec(b.var("A"), mot, nil_case, cons_case, b.var("xs"))
        })
    })
}

// ---------------------------------------------------------------------------
// Natural-number addition (via `NatRec`)
// ---------------------------------------------------------------------------
pub fn add_term() -> RcTerm {
    let mut b = Binder::new();
    b.lam("a", Rc::new(Term::Nat), |b| {
        b.lam("b", Rc::new(Term::Nat), |b| {
            let a = b.var("a");
            let bv = b.var("b");
            let mot = b.lam("_", Rc::new(Term::Nat), |_| Rc::new(Term::Nat));
            let zero_case = bv.clone();
            let succ_case = b.lam("m", Rc::new(Term::Nat), |b| {
                b.lam("ih", Rc::new(Term::Nat), |b| Term::succ(b.var("ih")))
            });
            Term::nat_rec(mot, zero_case, succ_case, a)
        })
    })
}

// ---------------------------------------------------------------------------
// Algebraic structures (bundled Sigma types)
// ---------------------------------------------------------------------------
pub fn monoid_type() -> RcTerm {
    let mut b = Binder::new();
    b.sigma("C", b.typ(), |b| {
        let mul = arrow(b.var("C"), arrow(b.var("C"), b.var("C")));
        b.sigma("m", mul, |b| {
            b.sigma("e", b.var("C"), |b| {
                let left_id = b.pi("x", b.var("C"), |b| {
                    let m_ex = Term::app(Term::app(b.var("m"), b.var("e")), b.var("x"));
                    eq(b.var("C"), m_ex, b.var("x"))
                });
                let assoc = b.pi("x", b.var("C"), |b| {
                    b.pi("y", b.var("C"), |b| {
                        b.pi("z", b.var("C"), |b| {
                            let xy = Term::app(Term::app(b.var("m"), b.var("x")), b.var("y"));
                            let l = Term::app(Term::app(b.var("m"), xy), b.var("z"));
                            let yz = Term::app(Term::app(b.var("m"), b.var("y")), b.var("z"));
                            let r = Term::app(Term::app(b.var("m"), b.var("x")), yz);
                            eq(b.var("C"), l, r)
                        })
                    })
                });
                and(left_id, assoc)
            })
        })
    })
}

pub fn group_type() -> RcTerm {
    let mut b = Binder::new();
    b.sigma("C", b.typ(), |b| {
        let mul = arrow(b.var("C"), arrow(b.var("C"), b.var("C")));
        b.sigma("m", mul, |b| {
            b.sigma("e", b.var("C"), |b| {
                let inv = arrow(b.var("C"), b.var("C"));
                b.sigma("inv", inv, |b| {
                    let left_id = b.pi("x", b.var("C"), |b| {
                        eq(b.var("C"), Term::app(Term::app(b.var("m"), b.var("e")), b.var("x")), b.var("x"))
                    });
                    let assoc = b.pi("x", b.var("C"), |b| {
                        b.pi("y", b.var("C"), |b| {
                            b.pi("z", b.var("C"), |b| {
                                let xy = Term::app(Term::app(b.var("m"), b.var("x")), b.var("y"));
                                let l = Term::app(Term::app(b.var("m"), xy), b.var("z"));
                                let yz = Term::app(Term::app(b.var("m"), b.var("y")), b.var("z"));
                                let r = Term::app(Term::app(b.var("m"), b.var("x")), yz);
                                eq(b.var("C"), l, r)
                            })
                        })
                    });
                    let left_inv = b.pi("x", b.var("C"), |b| {
                        let inv_x = Term::app(b.var("inv"), b.var("x"));
                        eq(b.var("C"), Term::app(Term::app(b.var("m"), inv_x), b.var("x")), b.var("e"))
                    });
                    and(left_id, and(assoc, left_inv))
                })
            })
        })
    })
}

pub fn ring_type() -> RcTerm {
    let mut b = Binder::new();
    b.sigma("C", b.typ(), |b| {
        let add = arrow(b.var("C"), arrow(b.var("C"), b.var("C")));
        b.sigma("add", add, |b| {
            b.sigma("zero", b.var("C"), |b| {
                let neg = arrow(b.var("C"), b.var("C"));
                b.sigma("neg", neg, |b| {
                    let mul = arrow(b.var("C"), arrow(b.var("C"), b.var("C")));
                    b.sigma("mul", mul, |b| {
                        b.sigma("one", b.var("C"), |b| {
                            let add_lid = b.pi("x", b.var("C"), |b| {
                                eq(b.var("C"), Term::app(Term::app(b.var("add"), b.var("zero")), b.var("x")), b.var("x"))
                            });
                            let add_inv = b.pi("x", b.var("C"), |b| {
                                eq(
                                    b.var("C"),
                                    Term::app(Term::app(b.var("add"), Term::app(b.var("neg"), b.var("x"))), b.var("x")),
                                    b.var("zero"),
                                )
                            });
                            let mul_assoc = b.pi("x", b.var("C"), |b| {
                                b.pi("y", b.var("C"), |b| {
                                    b.pi("z", b.var("C"), |b| {
                                        let xy = Term::app(Term::app(b.var("mul"), b.var("x")), b.var("y"));
                                        let l = Term::app(Term::app(b.var("mul"), xy), b.var("z"));
                                        let yz = Term::app(Term::app(b.var("mul"), b.var("y")), b.var("z"));
                                        let r = Term::app(Term::app(b.var("mul"), b.var("x")), yz);
                                        eq(b.var("C"), l, r)
                                    })
                                })
                            });
                            let dist = b.pi("x", b.var("C"), |b| {
                                b.pi("y", b.var("C"), |b| {
                                    b.pi("z", b.var("C"), |b| {
                                        let yz = Term::app(Term::app(b.var("mul"), b.var("y")), b.var("z"));
                                        let lhs = Term::app(Term::app(b.var("mul"), b.var("x")), yz);
                                        let ay = Term::app(Term::app(b.var("add"), b.var("x")), b.var("y"));
                                        let az = Term::app(Term::app(b.var("add"), b.var("x")), b.var("z"));
                                        let rhs = Term::app(Term::app(b.var("add"), ay), az);
                                        eq(b.var("C"), lhs, rhs)
                                    })
                                })
                            });
                            and(add_lid, and(add_inv, and(mul_assoc, dist)))
                        })
                    })
                })
            })
        })
    })
}

// ---------------------------------------------------------------------------
// Tests: every definition/theorem is checked by the trusted kernel.
// ---------------------------------------------------------------------------
#[cfg(test)]
mod tests {
    use super::*;
    use tpt_mathica_kernel::{check, infer};
    use tpt_mathica_kernel::context::Context;

    #[test]
    fn list_append_nil() {
        // forall A, forall ys, append A (nil A) ys = ys
        let mut b = Binder::new();
        let thm = b.pi("A", b.typ(), |b| {
            b.pi("ys", Term::list(b.var("A")), |b| {
                let a = b.var("A");
                let ys = b.var("ys");
                let lhs = Term::app(
                    Term::app(Term::app(append_term(), a.clone()), Term::nil(a.clone())),
                    ys.clone(),
                );
                eq(Term::list(a), lhs, ys)
            })
        });
        let mut bp = Binder::new();
        let proof = bp.lam("A", bp.typ(), |bp| {
            bp.lam("ys", Term::list(bp.var("A")), |bp| {
                let a = bp.var("A");
                let ys = bp.var("ys");
                let lhs = Term::app(
                    Term::app(Term::app(append_term(), a.clone()), Term::nil(a.clone())),
                    ys.clone(),
                );
                Term::refl(Term::list(a), lhs)
            })
        });
        check(&Context::new(), &proof, &thm).expect("append_nil should be accepted by the kernel");
    }

    #[test]
    fn list_append_cons() {
        // forall A, forall hd tl ys, append A (cons A hd tl) ys = cons A hd (append A tl ys)
        let mut b = Binder::new();
        let thm = b.pi("A", b.typ(), |b| {
            b.pi("hd", b.var("A"), |b| {
                b.pi("tl", Term::list(b.var("A")), |b| {
                    b.pi("ys", Term::list(b.var("A")), |b| {
                        let a = b.var("A");
                        let hd = b.var("hd");
                        let tl = b.var("tl");
                        let ys = b.var("ys");
                        let lhs = Term::app(
                            Term::app(
                                Term::app(append_term(), a.clone()),
                                Term::cons(a.clone(), hd.clone(), tl.clone()),
                            ),
                            ys.clone(),
                        );
                        let rhs = Term::cons(
                            a.clone(),
                            hd.clone(),
                            Term::app(
                                Term::app(Term::app(append_term(), a.clone()), tl.clone()),
                                ys.clone(),
                            ),
                        );
                        eq(Term::list(a), lhs, rhs)
                    })
                })
            })
        });
        let mut bp = Binder::new();
        let proof = bp.lam("A", bp.typ(), |bp| {
            bp.lam("hd", bp.var("A"), |bp| {
                bp.lam("tl", Term::list(bp.var("A")), |bp| {
                    bp.lam("ys", Term::list(bp.var("A")), |bp| {
                        let a = bp.var("A");
                        let hd = bp.var("hd");
                        let tl = bp.var("tl");
                        let ys = bp.var("ys");
                        let lhs = Term::app(
                            Term::app(
                                Term::app(append_term(), a.clone()),
                                Term::cons(a.clone(), hd.clone(), tl.clone()),
                            ),
                            ys.clone(),
                        );
                        Term::refl(Term::list(a), lhs)
                    })
                })
            })
        });
        check(&Context::new(), &proof, &thm).expect("append_cons should check");
    }

    #[test]
    fn length_nil() {
        // forall A, length (nil A) = 0
        let mut b = Binder::new();
        let thm = b.pi("A", b.typ(), |b| {
            let a = b.var("A");
            eq(Rc::new(Term::Nat), Term::apps(length_term(), &[a.clone(), Term::nil(a.clone())]), Term::nat(0))
        });
        let mut bp = Binder::new();
        let proof = bp.lam("A", bp.typ(), |bp| {
            let a = bp.var("A");
            Term::refl(Rc::new(Term::Nat), Term::apps(length_term(), &[a.clone(), Term::nil(a.clone())]))
        });
        check(&Context::new(), &proof, &thm).expect("length_nil should check");
    }

    #[test]
    fn nat_add_zero() {
        // forall n, add 0 n = n
        let mut b = Binder::new();
        let thm = b.pi("n", Rc::new(Term::Nat), |b| {
            let n = b.var("n");
            eq(Rc::new(Term::Nat), Term::app(Term::app(add_term(), Term::nat(0)), n.clone()), n)
        });
        let mut bp = Binder::new();
        let proof = bp.lam("n", Rc::new(Term::Nat), |bp| {
            let n = bp.var("n");
            Term::refl(Rc::new(Term::Nat), Term::app(Term::app(add_term(), Term::nat(0)), n.clone()))
        });
        check(&Context::new(), &proof, &thm).expect("add_zero should check");
    }

    #[test]
    fn nat_add_succ() {
        // forall m n, add (S m) n = S (add m n)
        let mut b = Binder::new();
        let thm = b.pi("m", Rc::new(Term::Nat), |b| {
            b.pi("n", Rc::new(Term::Nat), |b| {
                let m = b.var("m");
                let n = b.var("n");
                let lhs = Term::app(Term::app(add_term(), Term::succ(m.clone())), n.clone());
                let rhs = Term::succ(Term::app(Term::app(add_term(), m.clone()), n.clone()));
                eq(Rc::new(Term::Nat), lhs, rhs)
            })
        });
        let mut bp = Binder::new();
        let proof = bp.lam("m", Rc::new(Term::Nat), |bp| {
            bp.lam("n", Rc::new(Term::Nat), |bp| {
                let m = bp.var("m");
                let n = bp.var("n");
                let lhs = Term::app(Term::app(add_term(), Term::succ(m.clone())), n.clone());
                Term::refl(Rc::new(Term::Nat), lhs)
            })
        });
        check(&Context::new(), &proof, &thm).expect("add_succ should check");
    }

    #[test]
    fn structures_are_types() {
        for (name, t) in [("Monoid", monoid_type()), ("Group", group_type()), ("Ring", ring_type())] {
            let ty = infer(&Context::new(), &t).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert!(matches!(ty.as_ref(), Term::Sort(_)), "{name} should be a type");
        }
    }

    #[test]
    fn logic_connectives_form() {
        // Exists and Forall and And should all be constructible and well-typed.
        let a = Rc::new(Term::Nat);
        let exists_t = exists(a.clone(), Term::lam(a.clone(), Rc::new(Term::Nat)));
        assert!(infer(&Context::new(), &exists_t).is_ok());
        let forall_t = forall(a.clone(), Rc::new(Term::Nat));
        assert!(infer(&Context::new(), &forall_t).is_ok());
        let and_t = and(Rc::new(Term::Nat), Rc::new(Term::Nat));
        assert!(infer(&Context::new(), &and_t).is_ok());
    }
}