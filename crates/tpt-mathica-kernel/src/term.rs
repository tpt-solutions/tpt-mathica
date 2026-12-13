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

// `PartialEq`, `Eq`, `Hash` and `Drop` are written by hand (below). The derived
// versions recurse once per `Succ` layer, which overflows the stack on large numerals.
#[derive(Debug, Clone)]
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

// ---------------------------------------------------------------------------
// Numerals are `Succ` chains, so equality, hashing and dropping walk each chain
// in a loop. Everything else recurses only on its own children, as before.

thread_local! {
    /// A shared `Zero`, used to unlink a `Succ` chain without allocating.
    static ZERO: RcTerm = Rc::new(Term::Zero);
}

fn shared_zero() -> RcTerm {
    ZERO.try_with(Rc::clone).unwrap_or_else(|_| Rc::new(Term::Zero))
}

impl PartialEq for Term {
    fn eq(&self, other: &Term) -> bool {
        let (mut a, mut b) = (self, other);
        loop {
            match (a, b) {
                (Term::Succ(x), Term::Succ(y)) => {
                    if Rc::ptr_eq(x, y) {
                        return true;
                    }
                    a = x.as_ref();
                    b = y.as_ref();
                }
                (Term::Succ(_), _) | (_, Term::Succ(_)) => return false,
                _ => return same_head(a, b),
            }
        }
    }
}

impl Eq for Term {}

/// Equality for two terms that are not `Succ` at the top. Children are compared
/// with `==`, so only nesting other than numeral chains recurses.
fn same_head(a: &Term, b: &Term) -> bool {
    use Term::*;
    match (a, b) {
        (Var(i), Var(j)) => i == j,
        (Sort(l), Sort(m)) => l == m,
        (Pi { dom: d1, body: b1 }, Pi { dom: d2, body: b2 })
        | (Lam { dom: d1, body: b1 }, Lam { dom: d2, body: b2 }) => d1 == d2 && b1 == b2,
        (App { f: f1, a: a1 }, App { f: f2, a: a2 }) => f1 == f2 && a1 == a2,
        (Nat, Nat) | (Zero, Zero) => true,
        (Eq { ty: t1, lhs: l1, rhs: r1 }, Eq { ty: t2, lhs: l2, rhs: r2 }) => {
            t1 == t2 && l1 == l2 && r1 == r2
        }
        (Refl { ty: t1, tm: m1 }, Refl { ty: t2, tm: m2 }) => t1 == t2 && m1 == m2,
        (And { a: a1, b: b1 }, And { a: a2, b: b2 }) => a1 == a2 && b1 == b2,
        (Or { a: a1, b: b1 }, Or { a: a2, b: b2 }) => a1 == a2 && b1 == b2,
        (AndIntro { a: a1, b: b1, left: l1, right: r1 }, AndIntro { a: a2, b: b2, left: l2, right: r2 }) => {
            a1 == a2 && b1 == b2 && l1 == l2 && r1 == r2
        }
        (AndElimLeft { a: a1, b: b1, p: p1 }, AndElimLeft { a: a2, b: b2, p: p2 })
        | (AndElimRight { a: a1, b: b1, p: p1 }, AndElimRight { a: a2, b: b2, p: p2 })
        | (OrIntroLeft { a: a1, b: b1, p: p1 }, OrIntroLeft { a: a2, b: b2, p: p2 })
        | (OrIntroRight { a: a1, b: b1, p: p1 }, OrIntroRight { a: a2, b: b2, p: p2 }) => {
            a1 == a2 && b1 == b2 && p1 == p2
        }
        (
            OrElim { a: a1, b: b1, c: c1, f: f1, g: g1, p: p1 },
            OrElim { a: a2, b: b2, c: c2, f: f2, g: g2, p: p2 },
        ) => a1 == a2 && b1 == b2 && c1 == c2 && f1 == f2 && g1 == g2 && p1 == p2,
        (Fin(n), Fin(m)) => n == m,
        (Hole(i), Hole(j)) => i == j,
        (Const(p), Const(q)) => p == q,
        _ => false,
    }
}

impl std::hash::Hash for Term {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        // Count the `Succ` layers, then hash the first non-`Succ` term. Equal
        // terms have the same chain length and equal bases, so they hash equally.
        let mut cur = self;
        let mut layers: u64 = 0;
        while let Term::Succ(x) = cur {
            layers += 1;
            cur = x.as_ref();
        }
        state.write_u64(layers);
        std::mem::discriminant(cur).hash(state);
        hash_fields(cur, state);
    }
}

/// Hash the fields of a non-`Succ` term. Children hash through `Term::hash`.
fn hash_fields<H: std::hash::Hasher>(t: &Term, state: &mut H) {
    use std::hash::Hash;
    use Term::*;
    match t {
        Var(i) => i.hash(state),
        Sort(l) => l.hash(state),
        Pi { dom, body } | Lam { dom, body } => {
            dom.hash(state);
            body.hash(state);
        }
        App { f, a } => {
            f.hash(state);
            a.hash(state);
        }
        Nat | Zero => {}
        Succ(_) => unreachable!("Succ layers are counted, not hashed here"),
        Eq { ty, lhs, rhs } => {
            ty.hash(state);
            lhs.hash(state);
            rhs.hash(state);
        }
        Refl { ty, tm } => {
            ty.hash(state);
            tm.hash(state);
        }
        And { a, b } | Or { a, b } => {
            a.hash(state);
            b.hash(state);
        }
        AndIntro { a, b, left, right } => {
            a.hash(state);
            b.hash(state);
            left.hash(state);
            right.hash(state);
        }
        AndElimLeft { a, b, p }
        | AndElimRight { a, b, p }
        | OrIntroLeft { a, b, p }
        | OrIntroRight { a, b, p } => {
            a.hash(state);
            b.hash(state);
            p.hash(state);
        }
        OrElim { a, b, c, f, g, p } => {
            a.hash(state);
            b.hash(state);
            c.hash(state);
            f.hash(state);
            g.hash(state);
            p.hash(state);
        }
        Fin(n) => n.hash(state),
        Hole(i) => i.hash(state),
        Const(p) => p.hash(state),
    }
}

impl Drop for Term {
    fn drop(&mut self) {
        // Unlink a uniquely owned `Succ` chain one layer at a time, so dropping a
        // large numeral does not recurse once per layer. Shared layers are left
        // to their other owners.
        if let Term::Succ(inner) = self {
            let mut next = std::mem::replace(inner, shared_zero());
            while let Ok(mut layer) = Rc::try_unwrap(next) {
                match &mut layer {
                    Term::Succ(inner) => next = std::mem::replace(inner, shared_zero()),
                    _ => break,
                }
            }
        }
    }
}
