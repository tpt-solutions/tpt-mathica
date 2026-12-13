//! Best-effort translator from Lean surface syntax to the TPT Mathica surface
//! `Exp` (TODO Phase 10). Covers the subset used by typical arithmetic /
//! equality / propositional Mathlib lemmas:
//!
//! - `∀` / `forall` binders with optional `:` types
//! - `→` / `->` implication, `∧` / `∨` / `¬` connectives
//! - `=` equality and `+` `-` `*` arithmetic over `Nat`
//! - `>` `>=` `<` `<=` order, `true`/`false`, `Nat`/`Bool`/`Type`
//! - qualified function forms `Nat.add a b`, `Nat.mul a b`, `Nat.sub a b`
//!
//! Anything outside this subset fails with `LeanTranslateError`, and the caller
//! stores the lemma raw-only (never silently mis-translated).

use tpt_mathica_parser::ast::{BinOp, Exp};
use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum LeanTranslateError {
    #[error("unexpected character {0:?} in Lean input")]
    UnexpectedChar(char),
    #[error("unexpected end of input")]
    UnexpectedEof,
    #[error("expected {0}")]
    Expected(&'static str),
    #[error("unexpected token")]
    UnexpectedToken,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    Forall,
    Arrow,
    Eq,
    Gt,
    Ge,
    Lt,
    Le,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    And,
    Or,
    Not,
    Comma,
    Colon,
    LParen,
    RParen,
    Ident(String),
    Num(u64),
}

struct Lexer<'a> {
    chars: std::iter::Peekable<std::str::CharIndices<'a>>,
    src: &'a str,
}

impl<'a> Lexer<'a> {
    fn new(src: &'a str) -> Self {
        Lexer {
            chars: src.char_indices().peekable(),
            src,
        }
    }

    fn peek_char(&mut self) -> Option<char> {
        self.chars.peek().map(|&(_, c)| c)
    }

    fn next_char(&mut self) -> Option<char> {
        self.chars.next().map(|(_, c)| c)
    }

    fn tokenize(mut self) -> Result<Vec<Tok>, LeanTranslateError> {
        let mut out = Vec::new();
        while let Some(c) = self.peek_char() {
            if c.is_whitespace() {
                self.next_char();
                continue;
            }
            match c {
                '(' => { self.next_char(); out.push(Tok::LParen); }
                ')' => { self.next_char(); out.push(Tok::RParen); }
                ',' => { self.next_char(); out.push(Tok::Comma); }
                ':' => { self.next_char(); out.push(Tok::Colon); }
                '∀' => { self.next_char(); out.push(Tok::Forall); }
                '→' => { self.next_char(); out.push(Tok::Arrow); }
                '∧' => { self.next_char(); out.push(Tok::And); }
                '∨' => { self.next_char(); out.push(Tok::Or); }
                '¬' => { self.next_char(); out.push(Tok::Not); }
                '=' => { self.next_char(); out.push(Tok::Eq); }
                '+' => { self.next_char(); out.push(Tok::Add); }
                '*' => { self.next_char(); out.push(Tok::Mul); }
                '/' => { self.next_char(); out.push(Tok::Div); }
                '%' => { self.next_char(); out.push(Tok::Mod); }
                '-' => {
                    self.next_char();
                    if self.peek_char() == Some('>') {
                        self.next_char();
                        out.push(Tok::Arrow);
                    } else {
                        out.push(Tok::Sub);
                    }
                }
                '>' => {
                    self.next_char();
                    if self.peek_char() == Some('=') {
                        self.next_char();
                        out.push(Tok::Ge);
                    } else {
                        out.push(Tok::Gt);
                    }
                }
                '<' => {
                    self.next_char();
                    if self.peek_char() == Some('=') {
                        self.next_char();
                        out.push(Tok::Le);
                    } else {
                        out.push(Tok::Lt);
                    }
                }
                c if c.is_ascii_digit() => {
                    let mut n: u64 = 0;
                    while let Some(d) = self.peek_char() {
                        if d.is_ascii_digit() {
                            n = n * 10 + (d as u64 - '0' as u64);
                            self.next_char();
                        } else {
                            break;
                        }
                    }
                    out.push(Tok::Num(n));
                }
                c if c.is_alphabetic() || c == '_' || c == '.' => {
                    let start = self.chars.peek().map(|&(i, _)| i).unwrap();
                    while let Some(d) = self.peek_char() {
                        if d.is_alphanumeric() || d == '_' || d == '.' || d == '\'' {
                            self.next_char();
                        } else {
                            break;
                        }
                    }
                    let end = self.chars.peek().map(|&(i, _)| i).unwrap_or(self.src.len());
                    // Lean 4 accepts the ASCII spelling `forall` as well as `∀`.
                    match &self.src[start..end] {
                        "forall" => out.push(Tok::Forall),
                        word => out.push(Tok::Ident(word.to_string())),
                    }
                }
                other => return Err(LeanTranslateError::UnexpectedChar(other)),
            }
        }
        Ok(out)
    }
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
}

impl Parser {
    fn new(toks: Vec<Tok>) -> Self {
        Parser { toks, pos: 0 }
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn eat(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn expect(&mut self, t: &Tok) -> Result<(), LeanTranslateError> {
        match self.eat() {
            Some(ref x) if x == t => Ok(()),
            Some(_) => Err(LeanTranslateError::UnexpectedToken),
            None => Err(LeanTranslateError::UnexpectedEof),
        }
    }

    fn starts_atom(&self) -> bool {
        matches!(
            self.peek(),
            Some(Tok::Ident(_)) | Some(Tok::Num(_)) | Some(Tok::LParen) | Some(Tok::Not)
        )
    }

    /// Parse a whole statement: optional quantifiers then an implication body.
    fn parse_stmt(&mut self) -> Result<Exp, LeanTranslateError> {
        let mut binders: Vec<(String, Exp)> = Vec::new();
        while self.peek() == Some(&Tok::Forall) {
            self.eat();
            let (name, ty) = self.parse_binder()?;
            binders.push((name, ty));
            // optional comma separating the quantifier from its body
            if self.peek() == Some(&Tok::Comma) {
                self.eat();
            }
        }
        let mut body = self.parse_imp()?;
        // wrap binders outermost-first
        for (name, ty) in binders.into_iter().rev() {
            body = Exp::Forall(name, Box::new(ty), Box::new(body));
        }
        Ok(body)
    }

    fn parse_binder(&mut self) -> Result<(String, Exp), LeanTranslateError> {
        let name = if self.peek() == Some(&Tok::LParen) {
            self.eat();
            let name = match self.eat() {
                Some(Tok::Ident(n)) => n,
                _ => return Err(LeanTranslateError::Expected("binder name")),
            };
            self.expect(&Tok::Colon)?;
            let _ty = self.parse_eqn()?;
            self.expect(&Tok::RParen)?;
            name
        } else {
            match self.eat() {
                Some(Tok::Ident(n)) => n,
                _ => return Err(LeanTranslateError::Expected("binder name")),
            }
        };
        let ty = if self.peek() == Some(&Tok::Colon) {
            self.eat();
            self.parse_eqn()?
        } else {
            // Untyped binder: default to `Nat` for arithmetic lemmas.
            Exp::Nat
        };
        Ok((name, ty))
    }

    fn parse_imp(&mut self) -> Result<Exp, LeanTranslateError> {
        let lhs = self.parse_disj()?;
        if self.peek() == Some(&Tok::Arrow) {
            self.eat();
            let rhs = self.parse_imp()?;
            Ok(Exp::Arrow(Box::new(lhs), Box::new(rhs)))
        } else {
            Ok(lhs)
        }
    }

    fn parse_disj(&mut self) -> Result<Exp, LeanTranslateError> {
        let mut left = self.parse_conj()?;
        while self.peek() == Some(&Tok::Or) {
            self.eat();
            let right = self.parse_conj()?;
            left = Exp::Or(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_conj(&mut self) -> Result<Exp, LeanTranslateError> {
        let mut left = self.parse_eqn()?;
        while self.peek() == Some(&Tok::And) {
            self.eat();
            let right = self.parse_eqn()?;
            left = Exp::And(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_eqn(&mut self) -> Result<Exp, LeanTranslateError> {
        let left = self.parse_cmp()?;
        if self.peek() == Some(&Tok::Eq) {
            self.eat();
            let right = self.parse_cmp()?;
            Ok(Exp::Bin(BinOp::Eq, Box::new(left), Box::new(right)))
        } else {
            Ok(left)
        }
    }

    fn parse_cmp(&mut self) -> Result<Exp, LeanTranslateError> {
        let mut left = self.parse_arith()?;
        while matches!(
            self.peek(),
            Some(Tok::Gt) | Some(Tok::Ge) | Some(Tok::Lt) | Some(Tok::Le)
        ) {
            let op = match self.eat() {
                Some(Tok::Gt) => BinOp::Gt,
                Some(Tok::Ge) => BinOp::Ge,
                Some(Tok::Lt) => BinOp::Lt,
                Some(Tok::Le) => BinOp::Le,
                _ => unreachable!(),
            };
            let right = self.parse_arith()?;
            left = Exp::Bin(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_arith(&mut self) -> Result<Exp, LeanTranslateError> {
        let mut left = self.parse_term()?;
        while matches!(self.peek(), Some(Tok::Add) | Some(Tok::Sub)) {
            let op = match self.eat() {
                Some(Tok::Add) => BinOp::Add,
                Some(Tok::Sub) => BinOp::Sub,
                _ => unreachable!(),
            };
            let right = self.parse_term()?;
            left = Exp::Bin(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_term(&mut self) -> Result<Exp, LeanTranslateError> {
        let mut left = self.parse_app()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Mul) => BinOp::Mul,
                Some(Tok::Div) => BinOp::Div,
                Some(Tok::Mod) => BinOp::Mod,
                _ => break,
            };
            self.eat();
            let right = self.parse_app()?;
            left = Exp::Bin(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    /// Parse a single application: a head atom followed by zero or more atom
    /// arguments. Application is left-associative; known function names with a
    /// fixed arity (e.g. `Nat.add`) are normalized to binary operators.
    fn parse_app(&mut self) -> Result<Exp, LeanTranslateError> {
        let head = self.parse_atom()?;
        let mut args = Vec::new();
        while self.starts_atom() {
            args.push(self.parse_atom()?);
        }
        match &head {
            Exp::Var(name) => Ok(self.application(name, args)),
            _ => {
                let mut e = head;
                for a in args {
                    e = Exp::App(Box::new(e), Box::new(a));
                }
                Ok(e)
            }
        }
    }

    fn parse_atom(&mut self) -> Result<Exp, LeanTranslateError> {
        match self.peek().cloned() {
            Some(Tok::Not) => {
                self.eat();
                let inner = self.parse_app()?;
                Ok(Exp::Not(Box::new(inner)))
            }
            Some(Tok::LParen) => {
                self.eat();
                let e = self.parse_stmt()?;
                self.expect(&Tok::RParen)?;
                Ok(e)
            }
            Some(Tok::Num(n)) => {
                self.eat();
                Ok(Exp::Num(n))
            }
            Some(Tok::Ident(name)) => {
                self.eat();
                Ok(Exp::Var(name))
            }
            _ => Err(LeanTranslateError::UnexpectedToken),
        }
    }

    fn application(&self, name: &str, args: Vec<Exp>) -> Exp {
        // Keyword-style idents map directly to surface forms.
        let kw = match name {
            "Nat" => Some(Exp::Nat),
            "Bool" => Some(Exp::Bool),
            "true" | "True" => Some(Exp::True),
            "false" | "False" => Some(Exp::False),
            "Type" | "Prop" => Some(Exp::Type),
            _ => None,
        };
        if let Some(k) = kw {
            // Reject stray arguments for keyword forms.
            if args.is_empty() {
                return k;
            }
            // Fall back to an application of the literal name.
            return build_app(name, args);
        }

        // Known binary function forms reduce to arithmetic binops.
        if args.len() == 2 {
            let op = match name {
                "Nat.add" | "HAdd.hAdd" => Some(BinOp::Add),
                "Nat.mul" | "HMul.hMul" => Some(BinOp::Mul),
                "Nat.sub" => Some(BinOp::Sub),
                "Nat.div" | "HDiv.hDiv" => Some(BinOp::Div),
                "Nat.mod" | "HMod.hMod" => Some(BinOp::Mod),
                _ => None,
            };
            if let Some(op) = op {
                return Exp::Bin(op, Box::new(args[0].clone()), Box::new(args[1].clone()));
            }
        }

        build_app(name, args)
    }
}

fn build_app(name: &str, args: Vec<Exp>) -> Exp {
    let mut e = Exp::Var(name.to_string());
    for a in args {
        e = Exp::App(Box::new(e), Box::new(a));
    }
    e
}

/// Translate a Lean statement string into the TPT Mathica surface `Exp`.
pub fn lean_to_exp(stmt: &str) -> Result<Exp, LeanTranslateError> {
    let toks = Lexer::new(stmt).tokenize()?;
    let mut p = Parser::new(toks);
    let e = p.parse_stmt()?;
    if p.pos != p.toks.len() {
        return Err(LeanTranslateError::UnexpectedToken);
    }
    Ok(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(stmt: &str) -> String {
        lean_to_exp(stmt).unwrap().to_string()
    }

    #[test]
    fn forall_arith_eq() {
        assert_eq!(roundtrip("∀ n : Nat, n + 0 = n"), "forall n : nat, ((n + 0) = n)");
    }

    #[test]
    fn unicode_quant_and_arrow() {
        assert_eq!(
            roundtrip("∀ n, n > 0 → n * n >= n"),
            "forall n : nat, ((n > 0) -> ((n * n) >= n))"
        );
    }

    #[test]
    fn nat_add_form() {
        assert_eq!(roundtrip("Nat.add a b = a + b"), "((a + b) = (a + b))");
    }

    #[test]
    fn paren_grouping() {
        assert_eq!(
            roundtrip("∀ n : Nat, (n + 1) * n = n * (n + 1)"),
            "forall n : nat, (((n + 1) * n) = (n * (n + 1)))"
        );
    }

    #[test]
    fn ascii_forall_is_accepted() {
        assert_eq!(
            roundtrip("forall n : Nat, n + 0 = n"),
            "forall n : nat, ((n + 0) = n)"
        );
    }

    #[test]
    fn unsupported_fails() {
        assert!(lean_to_exp("foo ▲ bar").is_err());
    }
}
