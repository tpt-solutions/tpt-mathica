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

/// Tokenize `src`. Equivalent to `tokenize_spanned` without the positions.
pub fn tokenize(src: &str) -> Result<Vec<Tok>, String> {
    tokenize_spanned(src).map(|(toks, _)| toks)
}

/// Tokenize `src`, also returning the character offset where each token starts.
/// The final EOF token gets the offset of the end of input.
pub fn tokenize_spanned(src: &str) -> Result<(Vec<Tok>, Vec<usize>), String> {
    let chars: Vec<char> = src.chars().collect();
    let mut i = 0;
    let n = chars.len();
    let mut toks = Vec::new();
    let mut spans: Vec<usize> = Vec::new();
    // Offset where the iteration that is running started. Tokens pushed during an
    // iteration are backfilled with this offset at the start of the next one.
    let mut span_start = 0usize;

    let is_ident_start = |c: char| c.is_alphabetic() || c == '_';
    let is_ident_cont = |c: char| c.is_alphanumeric() || c == '_' || c == '\'';

    while i < n {
        while spans.len() < toks.len() {
            spans.push(span_start);
        }
        span_start = i;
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
        let (line, col) = line_col(src, i);
        return Err(format!("line {line}, column {col}: unexpected character '{c}'"));
    }
    while spans.len() < toks.len() {
        spans.push(span_start);
    }
    toks.push(Tok::EOF);
    spans.push(n);
    Ok((toks, spans))
}

/// One-based line and column of the character at `index` in `src`.
pub fn line_col(src: &str, index: usize) -> (usize, usize) {
    let mut line = 1;
    let mut col = 1;
    for (i, c) in src.chars().enumerate() {
        if i == index {
            break;
        }
        if c == '\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}
