use std::rc::Rc;

pub type RcTerm = Rc<Term>;

/// Primitive constants with built-in computation and proposition semantics.
/// Used by both the kernel evaluator and the counterexample engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Prim {
    /// `Bool : Type 0`
    BoolTy,
    /// `true : Bool`
    BTrue,
    /// `false : Bool`
    BFalse,
    /// `add : Nat -> Nat -> Nat`
    Add,
    /// `mul : Nat -> Nat -> Nat`
    Mul,
    /// `sub : Nat -> Nat -> Nat`
    Sub,
    /// `div : Nat -> Nat -> Nat` (Lean semantics: `n / 0 = 0`).
    Div,
    /// `mod : Nat -> Nat -> Nat` (Lean semantics: `n % 0 = n`).
    Mod,
    /// `gt : Nat -> Nat -> Bool`
    Gt,
    /// `ge : Nat -> Nat -> Bool`
    Ge,
    /// `lt : Nat -> Nat -> Bool`
    Lt,
    /// `le : Nat -> Nat -> Bool`
    Le,
    /// `and : Bool -> Bool -> Bool`
    And,
    /// `or : Bool -> Bool -> Bool`
    Or,
    /// `not : Bool -> Bool`
    Not,
    /// `eqNat : Nat -> Nat -> Bool`
    EqNat,
    /// `NatRec : (P : Nat -> Type) -> P 0 -> ((n : Nat) -> P n -> P (succ n)) -> (n : Nat) -> P n`
    NatRec,
    /// `transport : (A : Type) -> (P : A -> Type) -> (a b : A) -> Eq A a b -> P a -> P b`
    Transport,
    /// `Sigma : (A : Type) -> (A -> Type) -> Type` (dependent pair type).
    SigmaTy,
    /// `List : Type -> Type`
    ListTy,
    /// `nil : (A : Type) -> List A`
    Nil,
    /// `cons : (A : Type) -> A -> List A -> List A`
    Cons,
    /// `ListRec : (A : Type) -> (P : List A -> Type) -> P (nil A) ->
    ///   ((hd : A) -> (tl : List A) -> P tl -> P (cons A hd tl)) -> (xs : List A) -> P xs`
    ListRec,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Term {
    /// de Bruijn index (0 = innermost binder)
    Var(u32),
    /// Sort / universe: `Type u : Type (u+1)`
    Sort(crate::level::Level),
    /// Dependent function type: `(x : dom) -> body`
    Pi { dom: RcTerm, body: RcTerm },
    /// Lambda abstraction: `fun (x : dom) => body`
    Lam { dom: RcTerm, body: RcTerm },
    /// Application: `f a`
    App { f: RcTerm, a: RcTerm },
    /// The type of natural numbers: `Nat : Type 0`
    Nat,
    /// Zero: `0 : Nat`
    Zero,
    /// Successor: `succ n : Nat`
    Succ(RcTerm),
    /// Equality type: `Eq A a b : Type 0`
    Eq { ty: RcTerm, lhs: RcTerm, rhs: RcTerm },
    /// Reflexivity: `refl : Eq A a a`
    Refl { ty: RcTerm, tm: RcTerm },
    /// Conjunction as a proposition: `And A B : Prop` (non-dependent product of
    /// two propositions). The proof term is `AndIntro`.
    And { a: RcTerm, b: RcTerm },
    /// Conjunction proof: `AndIntro A B left right : And A B`.
    AndIntro { a: RcTerm, b: RcTerm, left: RcTerm, right: RcTerm },
    /// Left projection: `AndElimLeft A B p : A`.
    AndElimLeft { a: RcTerm, b: RcTerm, p: RcTerm },
    /// Right projection: `AndElimRight A B p : B`.
    AndElimRight { a: RcTerm, b: RcTerm, p: RcTerm },
    /// Disjunction as a proposition: `Or A B : Prop`.
    Or { a: RcTerm, b: RcTerm },
    /// Left injection: `OrIntroLeft A B p : Or A B`.
    OrIntroLeft { a: RcTerm, b: RcTerm, p: RcTerm },
    /// Right injection: `OrIntroRight A B p : Or A B`.
    OrIntroRight { a: RcTerm, b: RcTerm, p: RcTerm },
    /// Disjunction elimination: `OrElim A B C f g p : C`.
    OrElim {
        a: RcTerm,
        b: RcTerm,
        c: RcTerm,
        f: RcTerm,
        g: RcTerm,
        p: RcTerm,
    },
    /// Finite type with `n` elements (`Fin n : Type 0`). Desugared by the
    /// elaborator into a bounded `Nat` domain, so it is mostly a marker here.
    Fin(u64),
    /// A metavariable hole used during tactic proof reconstruction. Always
    /// eliminated (solved) before a proof reaches the trusted `check`.
    Hole(usize),
    /// Built-in primitive constant.
    Const(Prim),
}

impl Term {
    pub fn var(i: u32) -> RcTerm {
        Rc::new(Term::Var(i))
    }
    pub fn sort(l: crate::level::Level) -> RcTerm {
        Rc::new(Term::Sort(l))
    }
    pub fn pi(dom: RcTerm, body: RcTerm) -> RcTerm {
        Rc::new(Term::Pi { dom, body })
    }
    pub fn lam(dom: RcTerm, body: RcTerm) -> RcTerm {
        Rc::new(Term::Lam { dom, body })
    }
    pub fn app(f: RcTerm, a: RcTerm) -> RcTerm {
        Rc::new(Term::App { f, a })
    }
    pub fn succ(t: RcTerm) -> RcTerm {
        Rc::new(Term::Succ(t))
    }
    pub fn eq(ty: RcTerm, lhs: RcTerm, rhs: RcTerm) -> RcTerm {
        Rc::new(Term::Eq { ty, lhs, rhs })
    }
    pub fn refl(ty: RcTerm, tm: RcTerm) -> RcTerm {
        Rc::new(Term::Refl { ty, tm })
    }
    pub fn const_(p: Prim) -> RcTerm {
        Rc::new(Term::Const(p))
    }

    // --- Logical connectives (propositions) ---

    pub fn and(a: RcTerm, b: RcTerm) -> RcTerm {
        Rc::new(Term::And { a, b })
    }
    pub fn and_intro(a: RcTerm, b: RcTerm, left: RcTerm, right: RcTerm) -> RcTerm {
        Rc::new(Term::AndIntro { a, b, left, right })
    }
    pub fn and_elim_left(a: RcTerm, b: RcTerm, p: RcTerm) -> RcTerm {
        Rc::new(Term::AndElimLeft { a, b, p })
    }
    pub fn and_elim_right(a: RcTerm, b: RcTerm, p: RcTerm) -> RcTerm {
        Rc::new(Term::AndElimRight { a, b, p })
    }
    pub fn or(a: RcTerm, b: RcTerm) -> RcTerm {
        Rc::new(Term::Or { a, b })
    }
    pub fn or_intro_left(a: RcTerm, b: RcTerm, p: RcTerm) -> RcTerm {
        Rc::new(Term::OrIntroLeft { a, b, p })
    }
    pub fn or_intro_right(a: RcTerm, b: RcTerm, p: RcTerm) -> RcTerm {
        Rc::new(Term::OrIntroRight { a, b, p })
    }
    pub fn or_elim(
        a: RcTerm,
        b: RcTerm,
        c: RcTerm,
        f: RcTerm,
        g: RcTerm,
        p: RcTerm,
    ) -> RcTerm {
        Rc::new(Term::OrElim { a, b, c, f, g, p })
    }
    pub fn fin(n: u64) -> RcTerm {
        Rc::new(Term::Fin(n))
    }
    pub fn hole(id: usize) -> RcTerm {
        Rc::new(Term::Hole(id))
    }

    /// The natural number `n` as a term.
    pub fn nat(n: u64) -> RcTerm {
        let mut t = Rc::new(Term::Zero);
        for _ in 0..n {
            t = Rc::new(Term::Succ(t));
        }
        t
    }

    /// Read a closed term as a natural number, if it is a numeral.
    /// Iterative to avoid deep recursion on large unary numerals.
    pub fn as_nat(t: &RcTerm) -> Option<u64> {
        let mut n: u64 = 0;
        let mut cur = t;
        loop {
            match cur.as_ref() {
                Term::Zero => return Some(n),
                Term::Succ(x) => {
                    n += 1;
                    cur = x;
                }
                _ => return None,
            }
        }
    }

    pub fn bool(b: bool) -> RcTerm {
        Rc::new(Term::Const(if b { Prim::BTrue } else { Prim::BFalse }))
    }

    /// Apply a head term to a list of arguments, left to right.
    pub fn apps(head: RcTerm, args: &[RcTerm]) -> RcTerm {
        args.iter().fold(head, |f, a| Term::app(f, a.clone()))
    }

    // --- Dependent pairs and lists (primitive-backed) ---

    /// `Sigma A B`, where `B` is a function `A -> Type` (a lambda term).
    pub fn sigma(a: RcTerm, b: RcTerm) -> RcTerm {
        Term::apps(Term::const_(Prim::SigmaTy), &[a, b])
    }
    /// `List A`
    pub fn list(a: RcTerm) -> RcTerm {
        Term::app(Term::const_(Prim::ListTy), a)
    }
    /// `nil A`
    pub fn nil(a: RcTerm) -> RcTerm {
        Term::app(Term::const_(Prim::Nil), a)
    }
    /// `cons A hd tl`
    pub fn cons(a: RcTerm, hd: RcTerm, tl: RcTerm) -> RcTerm {
        Term::apps(Term::const_(Prim::Cons), &[a, hd, tl])
    }
    /// `ListRec A P z s xs`
    pub fn list_rec(a: RcTerm, mot: RcTerm, nil_case: RcTerm, cons_case: RcTerm, xs: RcTerm) -> RcTerm {
        Term::apps(Term::const_(Prim::ListRec), &[a, mot, nil_case, cons_case, xs])
    }
    /// `NatRec P z s n`
    pub fn nat_rec(mot: RcTerm, zero_case: RcTerm, succ_case: RcTerm, n: RcTerm) -> RcTerm {
        Term::apps(Term::const_(Prim::NatRec), &[mot, zero_case, succ_case, n])
    }
}
