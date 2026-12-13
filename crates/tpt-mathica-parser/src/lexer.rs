//! Tokenizer for the surface language.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tok {
    Ident(String),
    Num(u64),
    Type,
    Nat,
    Bool,
    Fin,
    True,
    False,
    Forall,
    Fun,
    Arrow, // ->
    And,
    Or,
    Not,
    Eq,    // =
    Gt,
    Ge,
    Lt,
    Le,
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    LParen,
    RParen,
    Colon,    // :
    Comma,    // ,
    DefEq,    // :=
    Theorem,
    Definition,
    Conjecture,
    EOF,
}

pub fn tokenize(src: &str) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    let n = chars.len();
    let mut toks = Vec::new();

    let is_ident_start = |c: char| c.is_alphabetic() || c == '_';
    let is_ident_cont = |c: char| c.is_alphanumeric() || c == '_' || c == '\'';

    while i < n {
        let c = chars[i];
        // whitespace
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        // comments
        if c == '/' && i + 1 < n && chars[i + 1] == '/' {
            i += 2;
            while i < n && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '/' && i + 1 < n && chars[i + 1] == '*' {
            i += 2;
            while i + 1 < n && !(chars[i] == '*' && chars[i + 1] == '/') {
                i += 1;
            }
            i += 2;
            continue;
        }
        // two-char tokens
        if c == ':' && i + 1 < n && chars[i + 1] == '=' {
            toks.push(Tok::DefEq);
            i += 2;
            continue;
        }
        if c == '-' && i + 1 < n && chars[i + 1] == '>' {
            toks.push(Tok::Arrow);
            i += 2;
            continue;
        }
        if c == '>' && i + 1 < n && chars[i + 1] == '=' {
            toks.push(Tok::Ge);
            i += 2;
            continue;
        }
        if c == '<' && i + 1 < n && chars[i + 1] == '=' {
            toks.push(Tok::Le);
            i += 2;
            continue;
        }
        // single-char tokens
        match c {
            '(' => {
                toks.push(Tok::LParen);
                i += 1;
            }
            ')' => {
                toks.push(Tok::RParen);
                i += 1;
            }
            ':' => {
                toks.push(Tok::Colon);
                i += 1;
            }
            ',' => {
                toks.push(Tok::Comma);
                i += 1;
            }
            '+' => {
                toks.push(Tok::Add);
                i += 1;
            }
            '-' => {
                toks.push(Tok::Sub);
                i += 1;
            }
            '*' => {
                toks.push(Tok::Mul);
                i += 1;
            }
            '/' => {
                toks.push(Tok::Div);
                i += 1;
            }
            '%' => {
                toks.push(Tok::Mod);
                i += 1;
            }
            '>' => {
                toks.push(Tok::Gt);
                i += 1;
            }
            '<' => {
                toks.push(Tok::Lt);
                i += 1;
            }
            '=' => {
                toks.push(Tok::Eq);
                i += 1;
            }
            _ => {}
        }
        if matches!(c, '(' | ')' | ':' | ',' | '+' | '-' | '*' | '/' | '%' | '>' | '<' | '=') {
            continue;
        }
        // numbers
        if c.is_ascii_digit() {
            let start = i;
            while i < n && chars[i].is_ascii_digit() {
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            let v: u64 = s.parse().map_err(|_| format!("invalid number {s}"))?;
            toks.push(Tok::Num(v));
            continue;
        }
        // identifiers / keywords
        if is_ident_start(c) {
            let start = i;
            while i < n && is_ident_cont(chars[i]) {
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            let tok = match s.as_str() {
                "Type" => Tok::Type,
                "nat" => Tok::Nat,
                "bool" => Tok::Bool,
                "fin" | "Fin" => Tok::Fin,
                "true" => Tok::True,
                "false" => Tok::False,
                "forall" => Tok::Forall,
                "fun" => Tok::Fun,
                "and" => Tok::And,
                "or" => Tok::Or,
                "not" => Tok::Not,
                "theorem" => Tok::Theorem,
                "definition" => Tok::Definition,
                "conjecture" => Tok::Conjecture,
                _ => Tok::Ident(s),
            };
            toks.push(tok);
            continue;
        }
        return Err(format!("unexpected character '{c}' at position {i}"));
    }
    toks.push(Tok::EOF);
    Ok(toks)
}
