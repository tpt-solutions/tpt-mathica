//! Recursive-descent parser over the token stream produced by the lexer.

use crate::ast::*;
use crate::lexer::{line_col, tokenize, tokenize_spanned, Tok};

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.pos]
    }

    fn next(&mut self) -> Tok {
        let t = self.toks[self.pos].clone();
        if self.pos < self.toks.len() - 1 {
            self.pos += 1;
        }
        t
    }

    fn eat(&mut self, t: &Tok) -> bool {
        if self.peek() == t {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, t: &Tok) -> Result<(), String> {
        if self.eat(t) {
            Ok(())
        } else {
            Err(format!("expected {t:?}, found {:?}", self.peek()))
        }
    }

    fn ident(&mut self) -> Result<String, String> {
        match self.next() {
            Tok::Ident(s) => Ok(s),
            other => Err(format!("expected identifier, found {other:?}")),
        }
    }

    /// Parse a full declaration list.
    fn decls(&mut self) -> Result<Vec<Decl>, String> {
        let mut out = Vec::new();
        while *self.peek() != Tok::EOF {
            out.push(self.decl()?);
        }
        Ok(out)
    }

    fn decl(&mut self) -> Result<Decl, String> {
        match self.peek().clone() {
            Tok::Theorem => {
                self.next();
                let name = self.ident()?;
                self.expect(&Tok::Colon)?;
                let ty = self.expr()?;
                self.expect(&Tok::DefEq)?;
                let body = self.expr()?;
                Ok(Decl::Theorem { name, ty, body })
            }
            Tok::Definition => {
                self.next();
                let name = self.ident()?;
                self.expect(&Tok::Colon)?;
                let ty = self.expr()?;
                self.expect(&Tok::DefEq)?;
                let body = self.expr()?;
                Ok(Decl::Definition { name, ty, body })
            }
            Tok::Conjecture => {
                self.next();
                let name = self.ident()?;
                self.expect(&Tok::Colon)?;
                let ty = self.expr()?;
                Ok(Decl::Conjecture { name, ty })
            }
            other => Err(format!("expected a declaration, found {other:?}")),
        }
    }

    fn expr(&mut self) -> Result<Exp, String> {
        self.binder()
    }

    fn binder(&mut self) -> Result<Exp, String> {
        match self.peek().clone() {
            Tok::Forall | Tok::Fun => {
                let k = self.next();
                let x = self.ident()?;
                // A common slip from Lean or Haskell: `fun x => body`.
                if *self.peek() == Tok::Eq {
                    return Err(
                        "binders are written `fun x : T, body`; `=>` is not supported".to_string(),
                    );
                }
                self.expect(&Tok::Colon)?;
                let ty = self.expr()?;
                self.expect(&Tok::Comma)?;
                let body = self.expr()?;
                let inner = match k {
                    Tok::Forall => Exp::Forall(x, Box::new(ty), Box::new(body)),
                    _ => Exp::Fun(x, Box::new(ty), Box::new(body)),
                };
                Ok(inner)
            }
            _ => self.arrow(),
        }
    }

    fn arrow(&mut self) -> Result<Exp, String> {
        let left = self.or_expr()?;
        if self.eat(&Tok::Arrow) {
            let right = self.expr()?;
            Ok(Exp::Arrow(Box::new(left), Box::new(right)))
        } else {
            Ok(left)
        }
    }

    fn or_expr(&mut self) -> Result<Exp, String> {
        let mut left = self.and_expr()?;
        while self.eat(&Tok::Or) {
            let right = self.and_expr()?;
            left = Exp::Or(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn and_expr(&mut self) -> Result<Exp, String> {
        let mut left = self.cmp()?;
        while self.eat(&Tok::And) {
            let right = self.cmp()?;
            left = Exp::And(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn cmp(&mut self) -> Result<Exp, String> {
        let left = self.add()?;
        let op = match self.peek() {
            Tok::Gt => BinOp::Gt,
            Tok::Ge => BinOp::Ge,
            Tok::Lt => BinOp::Lt,
            Tok::Le => BinOp::Le,
            Tok::Eq => BinOp::Eq,
            _ => return Ok(left),
        };
        self.next();
        let right = self.add()?;
        Ok(Exp::Bin(op, Box::new(left), Box::new(right)))
    }

    fn add(&mut self) -> Result<Exp, String> {
        let mut left = self.mul()?;
        loop {
            if self.eat(&Tok::Add) {
                let right = self.mul()?;
                left = Exp::Bin(BinOp::Add, Box::new(left), Box::new(right));
            } else if self.eat(&Tok::Sub) {
                let right = self.mul()?;
                left = Exp::Bin(BinOp::Sub, Box::new(left), Box::new(right));
            } else {
                break;
            }
        }
        Ok(left)
    }

    fn mul(&mut self) -> Result<Exp, String> {
        let mut left = self.app()?;
        loop {
            let op = if self.eat(&Tok::Mul) {
                BinOp::Mul
            } else if self.eat(&Tok::Div) {
                BinOp::Div
            } else if self.eat(&Tok::Mod) {
                BinOp::Mod
            } else {
                break;
            };
            let right = self.app()?;
            left = Exp::Bin(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn app(&mut self) -> Result<Exp, String> {
        let mut left = self.unary()?;
        loop {
            let save = self.pos;
            match self.unary() {
                Ok(right) => left = Exp::App(Box::new(left), Box::new(right)),
                Err(_) => {
                    self.pos = save;
                    break;
                }
            }
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<Exp, String> {
        if self.eat(&Tok::Not) {
            let e = self.unary()?;
            return Ok(Exp::Not(Box::new(e)));
        }
        self.atom()
    }

    fn atom(&mut self) -> Result<Exp, String> {
        let t = self.peek().clone();
        match t {
            Tok::Type => {
                self.next();
                Ok(Exp::Type)
            }
            Tok::Nat => {
                self.next();
                Ok(Exp::Nat)
            }
            Tok::Fin => {
                self.next();
                let n = match self.next() {
                    Tok::Num(v) => v,
                    other => return Err(format!("expected a size after `fin`, found {other:?}")),
                };
                Ok(Exp::Fin(n))
            }
            Tok::Bool => {
                self.next();
                Ok(Exp::Bool)
            }
            Tok::True => {
                self.next();
                Ok(Exp::True)
            }
            Tok::False => {
                self.next();
                Ok(Exp::False)
            }
            Tok::Num(v) => {
                self.next();
                Ok(Exp::Num(v))
            }
            Tok::Ident(s) => {
                self.next();
                Ok(Exp::Var(s))
            }
            Tok::LParen => {
                self.next();
                let e = self.expr()?;
                self.expect(&Tok::RParen)?;
                Ok(e)
            }
            other => Err(format!("unexpected token {other:?} in expression")),
        }
    }
}

/// Parse a file of declarations. Errors give the line and column of the token where
/// parsing failed.
pub fn parse_decls(input: &str) -> Result<Vec<Decl>, String> {
    let (toks, spans) = tokenize_spanned(input)?;
    let mut p = Parser { toks, pos: 0 };
    p.decls().map_err(|msg| {
        let at = spans.get(p.pos).copied().unwrap_or_else(|| input.chars().count());
        let (line, col) = line_col(input, at);
        format!("line {line}, column {col}: {msg}")
    })
}

pub fn parse_expr(input: &str) -> Result<Exp, String> {
    let toks = tokenize(input)?;
    let mut p = Parser { toks, pos: 0 };
    let e = p.expr()?;
    if *p.peek() != Tok::EOF {
        return Err(format!("unexpected trailing token {:?}", p.peek()));
    }
    Ok(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_forall_arrow_mul() {
        let e = parse_expr("forall n : nat, n > 0 -> n * n > n").unwrap();
        match e {
            Exp::Forall(x, ty, body) => {
                assert_eq!(x, "n");
                assert_eq!(*ty, Exp::Nat);
                assert!(matches!(*body, Exp::Arrow(_, _)));
            }
            other => panic!("expected forall, got {:?}", other),
        }
    }

    #[test]
    fn parse_precedence() {
        let e = parse_expr("a + b * c > d").unwrap();
        match e {
            Exp::Bin(BinOp::Gt, l, r) => {
                assert!(matches!(l.as_ref(), Exp::Bin(BinOp::Add, _, _)));
                assert!(matches!(r.as_ref(), Exp::Var(_)));
            }
            other => panic!("expected cmp, got {:?}", other),
        }
    }
}
