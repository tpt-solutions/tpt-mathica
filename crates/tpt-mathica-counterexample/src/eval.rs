//! Native evaluator for surface expressions (`tpt_mathica_parser::Exp`) over bounded
//! naturals.
//!
//! The kernel represents numerals as unary `Succ` chains, so it cannot handle
//! large values. This evaluator works on machine integers instead. Arithmetic
//! is checked against a bit width (default 64, matching typical
//! implementations), and an intermediate result that does not fit is reported
//! as `EvalError::Overflow`. Results from this module are **untrusted**: they
//! find candidate witnesses quickly, and the kernel (via `search`) remains the
//! authority for small cases.
//!
//! Natural subtraction truncates at zero. Division and remainder follow Lean:
//! `n / 0 = 0` and `n % 0 = n`.

use std::collections::HashMap;
use std::fmt;

use tpt_mathica_parser::ast::{BinOp, Exp};

/// A value of a surface expression.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Val {
    Nat(u128),
    Bool(bool),
}

impl fmt::Display for Val {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Val::Nat(n) => write!(f, "{n}"),
            Val::Bool(b) => write!(f, "{b}"),
        }
    }
}

/// Why evaluation could not produce a value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvalError {
    /// An intermediate result does not fit in the configured bit width.
    Overflow,
    /// A variable has no value in the environment.
    Unbound(String),
    /// The expression form is outside the evaluator's subset.
    Unsupported(String),
    /// An operator was applied to a value of the wrong sort.
    TypeError(String),
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EvalError::Overflow => write!(f, "arithmetic overflow"),
            EvalError::Unbound(x) => write!(f, "unbound variable `{x}`"),
            EvalError::Unsupported(s) => write!(f, "unsupported in native evaluation: {s}"),
            EvalError::TypeError(s) => write!(f, "type error: {s}"),
        }
    }
}

pub type Env = HashMap<String, Val>;

/// Largest natural number representable in `width` bits.
pub fn max_for(width: u32) -> u128 {
    if width >= 128 {
        u128::MAX
    } else {
        (1u128 << width) - 1
    }
}

/// Evaluate `exp` under `env`, with naturals limited to `width` bits.
pub fn eval(exp: &Exp, env: &Env, width: u32) -> Result<Val, EvalError> {
    let max = max_for(width);
    let nat = |e: &Exp| -> Result<u128, EvalError> {
        match eval(e, env, width)? {
            Val::Nat(n) => Ok(n),
            Val::Bool(_) => Err(EvalError::TypeError(format!("expected a number in `{e}`"))),
        }
    };
    let boo = |e: &Exp| -> Result<bool, EvalError> {
        match eval(e, env, width)? {
            Val::Bool(b) => Ok(b),
            Val::Nat(_) => Err(EvalError::TypeError(format!("expected a proposition in `{e}`"))),
        }
    };
    match exp {
        Exp::Var(x) => env.get(x).copied().ok_or_else(|| EvalError::Unbound(x.clone())),
        Exp::Num(n) => {
            let n = *n as u128;
            if n > max {
                Err(EvalError::Overflow)
            } else {
                Ok(Val::Nat(n))
            }
        }
        Exp::True => Ok(Val::Bool(true)),
        Exp::False => Ok(Val::Bool(false)),
        Exp::Not(a) => Ok(Val::Bool(!boo(a)?)),
        Exp::And(a, b) => Ok(Val::Bool(boo(a)? && boo(b)?)),
        Exp::Or(a, b) => Ok(Val::Bool(boo(a)? || boo(b)?)),
        Exp::Arrow(a, b) => Ok(Val::Bool(!boo(a)? || boo(b)?)),
        Exp::Bin(op, a, b) => {
            let x = nat(a)?;
            let y = nat(b)?;
            let r = match op {
                BinOp::Add => x.checked_add(y).ok_or(EvalError::Overflow)?,
                BinOp::Mul => x.checked_mul(y).ok_or(EvalError::Overflow)?,
                BinOp::Sub => x.saturating_sub(y),
                BinOp::Div => x.checked_div(y).unwrap_or(0),
                BinOp::Mod => x.checked_rem(y).unwrap_or(x),
                BinOp::Gt => return Ok(Val::Bool(x > y)),
                BinOp::Ge => return Ok(Val::Bool(x >= y)),
                BinOp::Lt => return Ok(Val::Bool(x < y)),
                BinOp::Le => return Ok(Val::Bool(x <= y)),
                BinOp::Eq => return Ok(Val::Bool(x == y)),
            };
            if r > max {
                Err(EvalError::Overflow)
            } else {
                Ok(Val::Nat(r))
            }
        }
        Exp::Forall(..) | Exp::Fun(..) | Exp::App(..) => {
            Err(EvalError::Unsupported(format!("`{exp}`")))
        }
        Exp::Type | Exp::Nat | Exp::Bool | Exp::Fin(_) => {
            Err(EvalError::Unsupported("a type used as a value".into()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tpt_mathica_parser::parse_expr;

    fn env(pairs: &[(&str, Val)]) -> Env {
        pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    #[test]
    fn arithmetic_and_truncating_sub() {
        let e = parse_expr("x * 3 - 10").unwrap();
        assert_eq!(eval(&e, &env(&[("x", Val::Nat(2))]), 64), Ok(Val::Nat(0)));
        assert_eq!(eval(&e, &env(&[("x", Val::Nat(5))]), 64), Ok(Val::Nat(5)));
    }

    #[test]
    fn lean_division_semantics() {
        let d = parse_expr("x / y").unwrap();
        let m = parse_expr("x % y").unwrap();
        let e = env(&[("x", Val::Nat(7)), ("y", Val::Nat(0))]);
        assert_eq!(eval(&d, &e, 64), Ok(Val::Nat(0)));
        assert_eq!(eval(&m, &e, 64), Ok(Val::Nat(7)));
        let e = env(&[("x", Val::Nat(7)), ("y", Val::Nat(3))]);
        assert_eq!(eval(&d, &e, 64), Ok(Val::Nat(2)));
        assert_eq!(eval(&m, &e, 64), Ok(Val::Nat(1)));
    }

    #[test]
    fn overflow_is_reported_at_width() {
        let e = parse_expr("x * x").unwrap();
        let v = env(&[("x", Val::Nat(1 << 32))]);
        assert_eq!(eval(&e, &v, 64), Err(EvalError::Overflow));
        assert_eq!(eval(&e, &v, 128), Ok(Val::Nat(1 << 64)));
    }

    #[test]
    fn implication_and_comparison() {
        let e = parse_expr("n > 0 -> n * n > n").unwrap();
        assert_eq!(eval(&e, &env(&[("n", Val::Nat(1))]), 64), Ok(Val::Bool(false)));
        assert_eq!(eval(&e, &env(&[("n", Val::Nat(0))]), 64), Ok(Val::Bool(true)));
    }
}
