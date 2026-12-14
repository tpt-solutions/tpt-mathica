//! Independent checker for TSTP refutations from external provers (Phase 3,
//! "checking TSTP steps").
//!
//! The checker re-verifies the clause-level inferences of a proof from the
//! clauses they cite. It never trusts a rule name. A step is accepted only when
//! its conclusion is a *weakening* of a clause the premises provably yield:
//!
//! * a premise itself (after a substitution), i.e. subsumption;
//! * a factor of one premise;
//! * a binary resolvent of two premises;
//! * a one-step demodulant, rewriting one premise with a unit equality premise
//!   in either orientation.
//!
//! Each of these is a sound consequence of its premises, and a weakening of a
//! sound consequence is still sound, so an accepted step is valid whenever its
//! premises are. Any other inference (superposition, equality resolution, ...)
//! is reported as unverified rather than accepted.
//!
//! **Trust boundary.** `cnf_transformation` steps (clausification of the input
//! FOF) are taken as trusted leaves; the checker does not re-clausify the
//! problem. Everything derived from those leaves is checked.

use std::collections::HashMap;

use crate::atp::TstpStep;

/// A first-order term. Variables are uppercase-initial TPTP names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Term {
    Var(String),
    Fun(String, Vec<Term>),
}

/// An atomic formula: a predicate application or an equality.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Atom {
    Pred(String, Vec<Term>),
    Eq(Term, Term),
}

/// A literal: an atom with a polarity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lit {
    pub neg: bool,
    pub atom: Atom,
}

/// A disjunction of literals, implicitly universally quantified over its
/// variables. The empty clause is `$false`.
pub type Clause = Vec<Lit>;

/// Clauses wider than this are reported as unverified, to bound the search.
const MAX_LITS: usize = 12;

type Subst = HashMap<String, Term>;

// ---------------------------------------------------------------------------
// Clause parsing
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    Id(String),
    Sym(&'static str),
}

fn is_id_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

fn tokenize(s: &str) -> Option<Vec<Tok>> {
    let cs: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if is_id_char(c) || (c == '-' && cs.get(i + 1).is_some_and(|d| d.is_ascii_digit())) {
            let start = i;
            i += 1;
            while i < cs.len() && is_id_char(cs[i]) {
                i += 1;
            }
            out.push(Tok::Id(cs[start..i].iter().collect()));
            continue;
        }
        let two: String = cs[i..(i + 2).min(cs.len())].iter().collect();
        if two == "!=" {
            out.push(Tok::Sym("!="));
            i += 2;
            continue;
        }
        let sym = match c {
            '(' => "(",
            ')' => ")",
            '[' => "[",
            ']' => "]",
            ',' => ",",
            ':' => ":",
            '!' => "!",
            '~' => "~",
            '|' => "|",
            '=' => "=",
            // `&`, `=>`, `?`, and anything else are outside the clause fragment.
            _ => return None,
        };
        out.push(Tok::Sym(sym));
        i += 1;
    }
    Some(out)
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
}

impl Parser {
    fn eat(&mut self, s: &str) -> bool {
        if let Some(Tok::Sym(x)) = self.toks.get(self.pos) {
            if *x == s {
                self.pos += 1;
                return true;
            }
        }
        false
    }

    fn expect(&mut self, s: &str) -> Option<()> {
        if self.eat(s) {
            Some(())
        } else {
            None
        }
    }

    /// `disj := unit ('|' unit)*`
    fn disj(&mut self) -> Option<Clause> {
        let mut out = self.unit()?;
        while self.eat("|") {
            out.extend(self.unit()?);
        }
        Some(out)
    }

    /// A parenthesised disjunction, a quantified unit, a negated unit, or an atom.
    fn unit(&mut self) -> Option<Clause> {
        if self.eat("(") {
            let c = self.disj()?;
            self.expect(")")?;
            return Some(c);
        }
        if self.eat("!") {
            // Quantifiers are dropped: clause variables are implicitly universal.
            self.quant_vars()?;
            self.expect(":")?;
            return self.unit();
        }
        if self.eat("~") {
            let mut inner = self.unit()?;
            if inner.len() != 1 {
                return None;
            }
            inner[0].neg = !inner[0].neg;
            return Some(inner);
        }
        if let Some(Tok::Id(id)) = self.toks.get(self.pos) {
            if id == "$false" {
                self.pos += 1;
                return Some(Vec::new());
            }
            if id == "$true" {
                return None;
            }
        }
        let lhs = self.term()?;
        if self.eat("=") {
            let rhs = self.term()?;
            return Some(vec![Lit { neg: false, atom: Atom::Eq(lhs, rhs) }]);
        }
        if self.eat("!=") {
            let rhs = self.term()?;
            return Some(vec![Lit { neg: true, atom: Atom::Eq(lhs, rhs) }]);
        }
        match lhs {
            Term::Fun(name, args) => Some(vec![Lit { neg: false, atom: Atom::Pred(name, args) }]),
            Term::Var(_) => None,
        }
    }

    /// `'[' Var (':' Type)? (',' ...)* ']'`
    fn quant_vars(&mut self) -> Option<()> {
        self.expect("[")?;
        loop {
            match self.toks.get(self.pos) {
                Some(Tok::Id(_)) => self.pos += 1,
                _ => return None,
            }
            if self.eat(":") {
                match self.toks.get(self.pos) {
                    Some(Tok::Id(_)) => self.pos += 1,
                    _ => return None,
                }
            }
            if !self.eat(",") {
                break;
            }
        }
        self.expect("]")
    }

    fn term(&mut self) -> Option<Term> {
        let name = match self.toks.get(self.pos)? {
            Tok::Id(s) => s.clone(),
            Tok::Sym(_) => return None,
        };
        self.pos += 1;
        if self.eat("(") {
            let mut args = vec![self.term()?];
            while self.eat(",") {
                args.push(self.term()?);
            }
            self.expect(")")?;
            return Some(Term::Fun(name, args));
        }
        if name.starts_with(|c: char| c.is_ascii_uppercase()) {
            Some(Term::Var(name))
        } else {
            Some(Term::Fun(name, Vec::new()))
        }
    }
}

/// Parse one TPTP clause such as `(! [X0] : (~nat(X0) | add(X0,zero) = X0))`.
/// Returns `None` for anything outside the clause fragment (quantified
/// existentials, `&`, `=>`, `$true`, ...). `$false` is the empty clause.
pub fn parse_clause(src: &str) -> Option<Clause> {
    let mut p = Parser { toks: tokenize(src)?, pos: 0 };
    let c = p.disj()?;
    if p.pos != p.toks.len() {
        return None;
    }
    Some(c)
}

// ---------------------------------------------------------------------------
// Terms, substitutions, unification, matching
// ---------------------------------------------------------------------------

fn rename_term(t: &Term, k: usize) -> Term {
    match t {
        Term::Var(v) => Term::Var(format!("{v}#{k}")),
        Term::Fun(f, args) => Term::Fun(f.clone(), args.iter().map(|a| rename_term(a, k)).collect()),
    }
}

fn rename_clause(c: &Clause, k: usize) -> Clause {
    c.iter()
        .map(|l| Lit {
            neg: l.neg,
            atom: match &l.atom {
                Atom::Pred(f, args) => Atom::Pred(f.clone(), args.iter().map(|a| rename_term(a, k)).collect()),
                Atom::Eq(a, b) => Atom::Eq(rename_term(a, k), rename_term(b, k)),
            },
        })
        .collect()
}

fn apply(t: &Term, s: &Subst) -> Term {
    match t {
        Term::Var(v) => match s.get(v) {
            Some(u) => apply(u, s),
            None => t.clone(),
        },
        Term::Fun(f, args) => Term::Fun(f.clone(), args.iter().map(|a| apply(a, s)).collect()),
    }
}

fn apply_clause(c: &Clause, s: &Subst) -> Clause {
    c.iter()
        .map(|l| Lit {
            neg: l.neg,
            atom: match &l.atom {
                Atom::Pred(f, args) => Atom::Pred(f.clone(), args.iter().map(|a| apply(a, s)).collect()),
                Atom::Eq(a, b) => Atom::Eq(apply(a, s), apply(b, s)),
            },
        })
        .collect()
}

fn occurs(v: &str, t: &Term) -> bool {
    match t {
        Term::Var(x) => x == v,
        Term::Fun(_, args) => args.iter().any(|a| occurs(v, a)),
    }
}

fn unify(a: &Term, b: &Term, s: &mut Subst) -> bool {
    let a = apply(a, s);
    let b = apply(b, s);
    match (&a, &b) {
        (Term::Var(x), Term::Var(y)) if x == y => true,
        (Term::Var(x), _) => bind(x, &b, s),
        (_, Term::Var(y)) => bind(y, &a, s),
        (Term::Fun(f, fa), Term::Fun(g, ga)) => {
            f == g && fa.len() == ga.len() && fa.iter().zip(ga).all(|(x, y)| unify(x, y, s))
        }
    }
}

fn bind(v: &str, t: &Term, s: &mut Subst) -> bool {
    if occurs(v, t) {
        return false;
    }
    s.insert(v.to_string(), t.clone());
    true
}

/// All most-general unifiers of two atoms. Equalities are tried in both
/// orientations, since `a = b` and `b = a` are the same literal.
fn unify_atoms(a: &Atom, b: &Atom) -> Vec<Subst> {
    let mut out = Vec::new();
    match (a, b) {
        (Atom::Pred(f, fa), Atom::Pred(g, ga)) => {
            if f == g && fa.len() == ga.len() {
                let mut s = Subst::new();
                if fa.iter().zip(ga).all(|(x, y)| unify(x, y, &mut s)) {
                    out.push(s);
                }
            }
        }
        (Atom::Eq(l1, r1), Atom::Eq(l2, r2)) => {
            for (x, y) in [(l2, r2), (r2, l2)] {
                let mut s = Subst::new();
                if unify(l1, x, &mut s) && unify(r1, y, &mut s) {
                    out.push(s);
                }
            }
        }
        _ => {}
    }
    out
}

/// One-way matching: pattern variables bind, target variables are rigid
/// (they only match themselves, and the caller renames them to constants).
fn match_term(p: &Term, t: &Term, th: &mut Subst) -> bool {
    match p {
        Term::Var(v) => match th.get(v) {
            Some(bound) => bound == t,
            None => {
                th.insert(v.clone(), t.clone());
                true
            }
        },
        Term::Fun(f, pa) => match t {
            Term::Fun(g, ta) => f == g && pa.len() == ta.len() && pa.iter().zip(ta).all(|(x, y)| match_term(x, y, th)),
            Term::Var(_) => false,
        },
    }
}

fn match_lit(p: &Lit, t: &Lit, th: &Subst) -> Vec<Subst> {
    let mut out = Vec::new();
    if p.neg != t.neg {
        return out;
    }
    match (&p.atom, &t.atom) {
        (Atom::Pred(f, pa), Atom::Pred(g, ta)) => {
            let mut s = th.clone();
            if f == g && pa.len() == ta.len() && pa.iter().zip(ta).all(|(x, y)| match_term(x, y, &mut s)) {
                out.push(s);
            }
        }
        (Atom::Eq(l, r), Atom::Eq(a, b)) => {
            for (x, y) in [(a, b), (b, a)] {
                let mut s = th.clone();
                if match_term(l, x, &mut s) && match_term(r, y, &mut s) {
                    out.push(s);
                }
            }
        }
        _ => {}
    }
    out
}

fn rigid_term(t: &Term) -> Term {
    match t {
        Term::Var(v) => Term::Fun(format!("!{v}"), Vec::new()),
        Term::Fun(f, args) => Term::Fun(f.clone(), args.iter().map(rigid_term).collect()),
    }
}

fn rigid_clause(c: &Clause) -> Clause {
    c.iter()
        .map(|l| Lit {
            neg: l.neg,
            atom: match &l.atom {
                Atom::Pred(f, args) => Atom::Pred(f.clone(), args.iter().map(rigid_term).collect()),
                Atom::Eq(a, b) => Atom::Eq(rigid_term(a), rigid_term(b)),
            },
        })
        .collect()
}

/// `r` covers `s` when some substitution maps every literal of `r` onto a
/// literal of `s`. Then `s` is implied by `r`, because `s` is at least as
/// weak as an instance of `r`.
fn covers(r: &Clause, s: &Clause) -> bool {
    let rs = rigid_clause(s);
    cover_from(r, 0, &rs, Subst::new())
}

fn cover_from(r: &Clause, i: usize, s: &Clause, th: Subst) -> bool {
    if i == r.len() {
        return true;
    }
    for lit in s {
        for th2 in match_lit(&r[i], lit, &th) {
            if cover_from(r, i + 1, s, th2) {
                return true;
            }
        }
    }
    false
}

// ---------------------------------------------------------------------------
// Inference candidates
// ---------------------------------------------------------------------------

fn without(c: &Clause, skip: usize) -> Clause {
    c.iter().enumerate().filter(|(k, _)| *k != skip).map(|(_, l)| l.clone()).collect()
}

/// Binary resolvents of `p` and `q`. Both clauses must be renamed apart.
fn resolvents(p: &Clause, q: &Clause, out: &mut Vec<Clause>) {
    for (i, a) in p.iter().enumerate() {
        for (j, b) in q.iter().enumerate() {
            if a.neg == b.neg {
                continue;
            }
            for s in unify_atoms(&a.atom, &b.atom) {
                let mut r = without(p, i);
                r.extend(without(q, j));
                out.push(apply_clause(&r, &s));
            }
        }
    }
}

/// Factors of `p`: two same-sign literals unified, one of them dropped.
fn factors(p: &Clause, out: &mut Vec<Clause>) {
    for i in 0..p.len() {
        for j in (i + 1)..p.len() {
            if p[i].neg != p[j].neg {
                continue;
            }
            for s in unify_atoms(&p[i].atom, &p[j].atom) {
                out.push(apply_clause(&without(p, j), &s));
            }
        }
    }
}

/// Every term that `t` rewrites to in one step with `lhs -> rhs`.
fn rewrite_once(t: &Term, lhs: &Term, rhs: &Term, out: &mut Vec<Term>) {
    let mut th = Subst::new();
    if match_term(lhs, t, &mut th) {
        let mut rhs_vars = Vec::new();
        collect_vars(rhs, &mut rhs_vars);
        if rhs_vars.iter().all(|v| th.contains_key(v)) {
            out.push(apply(rhs, &th));
        }
    }
    if let Term::Fun(f, args) = t {
        for k in 0..args.len() {
            let mut inner = Vec::new();
            rewrite_once(&args[k], lhs, rhs, &mut inner);
            for nt in inner {
                let mut na = args.clone();
                na[k] = nt;
                out.push(Term::Fun(f.clone(), na));
            }
        }
    }
}

fn collect_vars(t: &Term, out: &mut Vec<String>) {
    match t {
        Term::Var(v) => out.push(v.clone()),
        Term::Fun(_, args) => args.iter().for_each(|a| collect_vars(a, out)),
    }
}

fn with_atom(c: &Clause, i: usize, atom: Atom) -> Clause {
    let mut out = c.clone();
    out[i].atom = atom;
    out
}

/// One-step demodulants of `p` by `e`, where `e` is a unit positive equality.
fn demodulants(p: &Clause, e: &Clause, out: &mut Vec<Clause>) {
    let [Lit { neg: false, atom: Atom::Eq(l, r) }] = e.as_slice() else {
        return;
    };
    for (lhs, rhs) in [(l, r), (r, l)] {
        // A bare-variable left side would rewrite everything; refuse it.
        if matches!(lhs, Term::Var(_)) {
            continue;
        }
        for (i, lit) in p.iter().enumerate() {
            match &lit.atom {
                Atom::Pred(f, args) => {
                    for k in 0..args.len() {
                        let mut rew = Vec::new();
                        rewrite_once(&args[k], lhs, rhs, &mut rew);
                        for nt in rew {
                            let mut na = args.clone();
                            na[k] = nt;
                            out.push(with_atom(p, i, Atom::Pred(f.clone(), na)));
                        }
                    }
                }
                Atom::Eq(a, b) => {
                    let mut rew = Vec::new();
                    rewrite_once(a, lhs, rhs, &mut rew);
                    for nt in rew {
                        out.push(with_atom(p, i, Atom::Eq(nt, b.clone())));
                    }
                    let mut rew = Vec::new();
                    rewrite_once(b, lhs, rhs, &mut rew);
                    for nt in rew {
                        out.push(with_atom(p, i, Atom::Eq(a.clone(), nt)));
                    }
                }
            }
        }
    }
}

/// Whether `concl` follows from `parents` by one of the accepted rules.
fn derives(parents: &[Clause], concl: &Clause) -> bool {
    let renamed: Vec<Clause> = parents.iter().enumerate().map(|(k, c)| rename_clause(c, k)).collect();
    let mut cands: Vec<Clause> = Vec::new();
    for c in &renamed {
        factors(c, &mut cands);
        cands.push(c.clone());
    }
    if let [p, q] = renamed.as_slice() {
        resolvents(p, q, &mut cands);
        demodulants(p, q, &mut cands);
        demodulants(q, p, &mut cands);
    }
    cands.iter().any(|r| covers(r, concl))
}

// ---------------------------------------------------------------------------
// Refutation check
// ---------------------------------------------------------------------------

/// Result of checking a TSTP derivation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofCheck {
    /// The empty clause was derived and every step it depends on was verified.
    pub refuted: bool,
    /// Number of clause-level inferences verified from their premises.
    pub verified_inferences: usize,
    /// Number of `cnf_transformation` leaves taken on trust.
    pub trusted_leaves: usize,
    /// Steps in the derivation of `$false` that could not be verified, as
    /// `name (rule)`. Empty when `refuted` is true.
    pub unverified: Vec<String>,
}

/// Split `inference(rule, [...], [parent, ...])` into the rule name and the
/// parent step names. The parent list is the last bracketed group.
fn parse_inference(src: &str) -> Option<(String, Vec<String>)> {
    let src = src.trim();
    let rest = src.strip_prefix("inference(")?;
    let rule = rest.split(',').next()?.trim().to_string();
    let open = src.rfind('[')?;
    let close = src.rfind(']')?;
    if close < open {
        return None;
    }
    let names = src[open + 1..close]
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    Some((rule, names))
}

/// Verify the clause-level derivation of `steps` (in prover output order).
///
/// Clausification steps (`cnf_transformation`) are trusted leaves. Each other
/// step is verified against its parents. Steps that are not clause-level are
/// ignored; if one is cited by a clause-level step, that step is unverified.
pub fn check_refutation(steps: &[TstpStep]) -> ProofCheck {
    let n = steps.len();
    let index: HashMap<&str, usize> = steps.iter().enumerate().map(|(i, s)| (s.name.as_str(), i)).collect();

    let mut clauses: Vec<Option<Clause>> = vec![None; n];
    let mut rules: Vec<Option<String>> = vec![None; n];
    let mut parents_of: Vec<Vec<usize>> = vec![Vec::new(); n];
    let mut trusted = 0;
    let mut verified = 0;

    for (i, st) in steps.iter().enumerate() {
        let Some(src) = st.source.as_deref() else {
            continue;
        };
        let Some((rule, parent_names)) = parse_inference(src) else {
            continue;
        };
        // Only earlier steps may be parents, which keeps the derivation acyclic.
        let parents: Vec<usize> = parent_names
            .iter()
            .filter_map(|nm| index.get(nm.as_str()).copied().filter(|&j| j < i))
            .collect();
        parents_of[i] = parents.clone();
        let concl = parse_clause(&st.formula);
        rules[i] = Some(rule.clone());

        if rule == "cnf_transformation" {
            if let Some(c) = concl {
                clauses[i] = Some(c);
                trusted += 1;
            }
            continue;
        }

        let premises: Option<Vec<Clause>> = (parents.len() == parent_names.len() && !parents.is_empty())
            .then(|| parents.iter().map(|&j| clauses[j].clone()).collect::<Option<Vec<_>>>())
            .flatten();
        if let (Some(pc), Some(c)) = (premises, concl) {
            let small = pc.len() <= 2 && c.len() <= MAX_LITS && pc.iter().all(|p| p.len() <= MAX_LITS);
            if small && derives(&pc, &c) {
                clauses[i] = Some(c);
                verified += 1;
            }
        }
    }

    // The derivation of every `$false` step, whether or not it verified.
    let empties: Vec<usize> = (0..n)
        .filter(|&i| parse_clause(&steps[i].formula).is_some_and(|c| c.is_empty()))
        .collect();
    let refuted = empties.iter().any(|&i| clauses[i].as_ref().is_some_and(|c| c.is_empty()));

    let mut in_closure = vec![false; n];
    let mut stack = empties;
    while let Some(i) = stack.pop() {
        if in_closure[i] {
            continue;
        }
        in_closure[i] = true;
        // Clausification leaves are trusted, so their FOF ancestry is not walked.
        if rules[i].as_deref() == Some("cnf_transformation") {
            continue;
        }
        stack.extend(parents_of[i].iter().copied());
    }
    let unverified = (0..n)
        .filter(|&i| in_closure[i] && clauses[i].is_none())
        .filter_map(|i| {
            let rule = rules[i].as_deref()?;
            (rule != "cnf_transformation").then(|| format!("{} ({rule})", steps[i].name))
        })
        .collect();

    ProofCheck {
        refuted,
        verified_inferences: verified,
        trusted_leaves: trusted,
        unverified,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atp::proof_steps;

    const T1_PROOF: &str = include_str!("../tests/fixtures/vampire_nat_t1.tstp");
    const EQ2_PROOF: &str = include_str!("../tests/fixtures/vampire_nat_eq2.tstp");

    fn clause(src: &str) -> Clause {
        parse_clause(src).unwrap_or_else(|| panic!("not a clause: {src}"))
    }

    #[test]
    fn parses_quantified_disjunction_and_empty_clause() {
        let c = clause("(! [X0] : (~nat(X0) | add(X0,zero) = X0))");
        assert_eq!(c.len(), 2);
        assert!(c[0].neg);
        assert!(!c[1].neg);
        assert!(clause("$false").is_empty());
    }

    #[test]
    fn disequality_is_a_negative_equality() {
        let c = clause("add(sK0,s(zero)) != s(sK0)");
        assert_eq!(c.len(), 1);
        assert!(c[0].neg);
        assert!(matches!(c[0].atom, Atom::Eq(_, _)));
    }

    #[test]
    fn rejects_formulas_outside_clause_fragment() {
        assert!(parse_clause("! [X0] : (nat(X0) => nat(s(X0)))").is_none());
        assert!(parse_clause("nat(zero) & nat(s(zero))").is_none());
        assert!(parse_clause("? [X0] : nat(X0)").is_none());
    }

    fn step(name: &str, formula: &str, source: &str) -> TstpStep {
        TstpStep {
            language: "fof".into(),
            name: name.into(),
            role: "plain".into(),
            formula: formula.into(),
            source: Some(source.into()),
        }
    }

    #[test]
    fn resolution_step_is_verified_and_unsound_one_is_not() {
        // Leaves p = ~q(X0) | r(X0) and u = q(c). Resolving gives r(c), which
        // verifies. A second step claiming $false from r(c) and q(c) does not.
        let steps = vec![
            step("p", "(~q(X0) | r(X0))", "inference(cnf_transformation,[],[a])"),
            step("u", "q(c)", "inference(cnf_transformation,[],[a])"),
            step("g", "r(c)", "inference(resolution,[],[p,u])"),
            step("h", "$false", "inference(resolution,[],[g,u])"),
        ];
        let c = check_refutation(&steps);
        assert!(!c.refuted);
        assert_eq!(c.verified_inferences, 1);
        assert_eq!(c.unverified, vec!["h (resolution)".to_string()]);
    }

    #[test]
    fn subsumption_weakening_is_accepted() {
        // p(X) implies p(a) | q(b): an instance of the premise, weakened.
        let parents = vec![clause("p(X)")];
        assert!(derives(&parents, &clause("p(a) | q(b)")));
        // It does not imply q(a) on its own.
        assert!(!derives(&parents, &clause("q(a)")));
    }

    #[test]
    fn factoring_is_verified() {
        let parents = vec![clause("p(X) | p(a)")];
        assert!(derives(&parents, &clause("p(a)")));
    }

    #[test]
    fn unsound_conclusion_is_rejected() {
        // p(a) | r(X) does not imply q(a), and no resolvent of it with itself
        // is empty, so nothing about q may be derived.
        let parents = vec![clause("p(a) | r(X)")];
        assert!(!derives(&parents, &clause("q(a)")));
    }

    #[test]
    fn empty_clause_implies_anything() {
        // p(a) and ~p(X) are contradictory, so the empty clause is derivable and
        // then any conclusion is a valid weakening of it.
        let parents = vec![clause("p(a)"), clause("~p(X)")];
        assert!(derives(&parents, &clause("$false")));
        assert!(derives(&parents, &clause("q(a)")));
    }

    #[test]
    fn vampire_nat_proof_is_checked() {
        let steps = proof_steps(T1_PROOF);
        let c = check_refutation(&steps);
        assert!(c.refuted, "unverified: {:?}", c.unverified);
        assert!(c.verified_inferences >= 4);
        assert!(c.trusted_leaves >= 4);
        assert!(c.unverified.is_empty(), "unverified: {:?}", c.unverified);
    }

    #[test]
    fn vampire_equality_proof_is_checked() {
        let steps = proof_steps(EQ2_PROOF);
        let c = check_refutation(&steps);
        assert!(c.refuted, "unverified: {:?}", c.unverified);
    }

    #[test]
    fn tampered_proof_is_not_accepted() {
        // Change the conclusion of the first resolvent so it no longer follows.
        // Normalise line endings first: a Windows checkout with autocrlf turns
        // the fixture's "\n" into "\r\n", which would hide the tamper target.
        let fixture = T1_PROOF.replace("\r\n", "\n");
        let tampered = fixture.replace(
            "sK0 = add(sK0,zero)),\n  inference(resolution",
            "sK0 = add(sK0,s(zero))),\n  inference(resolution",
        );
        assert_ne!(tampered, fixture, "tamper target not found in fixture");
        let c = check_refutation(&proof_steps(&tampered));
        assert!(!c.refuted);
        assert!(!c.unverified.is_empty());
    }
}
