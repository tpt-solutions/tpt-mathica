//! Surface syntax AST for TPT Mathica declarations and expressions.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    /// Natural division (Lean semantics: `n / 0 = 0`).
    Div,
    /// Natural remainder (Lean semantics: `n % 0 = n`).
    Mod,
    Gt,
    Ge,
    Lt,
    Le,
    Eq,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Exp {
    /// A named variable or constant reference.
    Var(String),
    /// A natural-number literal.
    Num(u64),
    /// `Type` (universe 0).
    Type,
    /// The `Nat` type keyword.
    Nat,
    /// The `Bool` type keyword.
    Bool,
    /// `Fin n` - the finite type with `n` elements (spec section 7.6). Desugared
    /// by the elaborator into a bounded `Nat` domain.
    Fin(u64),
    /// `true`
    True,
    /// `false`
    False,
    /// `forall x : T, body`
    Forall(String, Box<Exp>, Box<Exp>),
    /// `fun x : T => body`
    Fun(String, Box<Exp>, Box<Exp>),
    /// `P -> Q` (non-dependent arrow / implication).
    Arrow(Box<Exp>, Box<Exp>),
    /// `f x` application.
    App(Box<Exp>, Box<Exp>),
    /// Binary operator expression.
    Bin(BinOp, Box<Exp>, Box<Exp>),
    /// `not P`
    Not(Box<Exp>),
    /// `P and Q`
    And(Box<Exp>, Box<Exp>),
    /// `P or Q`
    Or(Box<Exp>, Box<Exp>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decl {
    Theorem {
        name: String,
        ty: Exp,
        body: Exp,
    },
    Definition {
        name: String,
        ty: Exp,
        body: Exp,
    },
    Conjecture {
        name: String,
        ty: Exp,
    },
}

impl std::fmt::Display for BinOp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            BinOp::Add => "+",
            BinOp::Sub => "-",
            BinOp::Mul => "*",
            BinOp::Div => "/",
            BinOp::Mod => "%",
            BinOp::Gt => ">",
            BinOp::Ge => ">=",
            BinOp::Lt => "<",
            BinOp::Le => "<=",
            BinOp::Eq => "=",
        };
        write!(f, "{s}")
    }
}

impl std::fmt::Display for Exp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Exp::Var(x) => write!(f, "{x}"),
            Exp::Num(n) => write!(f, "{n}"),
            Exp::Type => write!(f, "Type"),
            Exp::Nat => write!(f, "nat"),
            Exp::Bool => write!(f, "bool"),
            Exp::Fin(n) => write!(f, "Fin {n}"),
            Exp::True => write!(f, "true"),
            Exp::False => write!(f, "false"),
            Exp::Forall(x, t, b) => write!(f, "forall {x} : {t}, {b}"),
            Exp::Fun(x, t, b) => write!(f, "fun {x} : {t} => {b}"),
            Exp::Arrow(a, b) => write!(f, "({a} -> {b})"),
            Exp::App(a, b) => write!(f, "({a} {b})"),
            Exp::Bin(op, a, b) => write!(f, "({a} {op} {b})"),
            Exp::Not(a) => write!(f, "(not {a})"),
            Exp::And(a, b) => write!(f, "({a} and {b})"),
            Exp::Or(a, b) => write!(f, "({a} or {b})"),
        }
    }
}

impl std::fmt::Display for Decl {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Decl::Theorem { name, ty, body } => write!(f, "theorem {name} : {ty} := {body}"),
            Decl::Definition { name, ty, body } => {
                write!(f, "definition {name} : {ty} := {body}")
            }
            Decl::Conjecture { name, ty } => write!(f, "conjecture {name} : {ty}"),
        }
    }
}
