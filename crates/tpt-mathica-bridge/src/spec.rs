//! Read `def NAME (x : Nat) (y : Nat) : Nat := BODY` lines into executable specs.

use tpt_mathica_parser::ast::Exp;

/// A named function over `Nat` parameters, with a body in the surface syntax.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecFn {
    pub name: String,
    pub params: Vec<String>,
    pub body: Exp,
}

/// Parse every `def` line in `src`. Blank lines, `--` comments, and other
/// lines are ignored. Errors name the line.
pub fn parse_defs(src: &str) -> Result<Vec<SpecFn>, String> {
    let mut out = Vec::new();
    for (idx, raw) in src.lines().enumerate() {
        let line = match raw.find("--") {
            Some(i) => &raw[..i],
            None => raw,
        }
        .trim();
        if !line.starts_with("def ") {
            continue;
        }
        out.push(parse_def(line).map_err(|e| format!("line {}: {e}", idx + 1))?);
    }
    Ok(out)
}

/// Parse one `def` line.
pub fn parse_def(line: &str) -> Result<SpecFn, String> {
    let rest = line
        .strip_prefix("def ")
        .ok_or("expected `def NAME (params) : Nat := BODY`")?
        .trim_start();
    let name_end = rest
        .find(|c: char| c.is_whitespace() || c == '(')
        .unwrap_or(rest.len());
    let name = rest[..name_end].to_string();
    if name.is_empty() {
        return Err("missing function name".into());
    }

    let mut params = Vec::new();
    let mut cur = rest[name_end..].trim_start();
    while let Some(group) = cur.strip_prefix('(') {
        let end = group.find(')').ok_or("unclosed parameter group")?;
        let (names, ty) = group[..end]
            .split_once(':')
            .ok_or("parameter group must have the form `(x y : Nat)`")?;
        if ty.trim() != "Nat" {
            return Err(format!("parameter type `{}` is not supported (only Nat)", ty.trim()));
        }
        params.extend(names.split_whitespace().map(String::from));
        cur = group[end + 1..].trim_start();
    }

    let (ret, body) = cur
        .strip_prefix(':')
        .and_then(|r| r.split_once(":="))
        .ok_or("expected `: Nat := BODY` after the parameters")?;
    if ret.trim() != "Nat" {
        return Err(format!("return type `{}` is not supported (only Nat)", ret.trim()));
    }
    let body = tpt_mathica_lean_interop::lean_to_exp(body.trim())
        .map_err(|e| format!("unsupported body `{}`: {e}", body.trim()))?;
    Ok(SpecFn { name, params, body })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_params_and_body() {
        let f = parse_def("def net (qty price : Nat) : Nat := price * qty - price * qty / 10").unwrap();
        assert_eq!(f.name, "net");
        assert_eq!(f.params, vec!["qty", "price"]);
        assert_eq!(f.body.to_string(), "((price * qty) - ((price * qty) / 10))");
    }

    #[test]
    fn rejects_non_nat_types() {
        assert!(parse_def("def f (x : Int) : Nat := x").is_err());
    }
}
