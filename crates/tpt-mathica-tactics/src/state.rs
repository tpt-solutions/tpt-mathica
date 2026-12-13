//! Proof state, goals, and the metavariable-based proof reconstruction.

use std::collections::BTreeMap;

use tpt_mathica_kernel::{Context, Prim, RcTerm};

use crate::named::Named;

/// A proof goal: a list of hypotheses (ordered outermost-first) and a target
/// proposition/type to inhabit, tagged with a unique hole id.
#[derive(Debug, Clone)]
pub struct Goal {
    pub context: Vec<(String, Named)>,
    pub target: Named,
    pub hole: usize,
}

impl Goal {
    /// Build the kernel `Context` for this goal (hypothesis types pushed in
    /// outermost-first order so that `lookup(0)` yields the innermost).
    pub fn kernel_context(&self) -> Context {
        let mut ctx = Context::new();
        // Each hypothesis's type may only refer to the hypotheses bound before
        // it, so convert it against exactly that prefix of names.
        let mut env: Vec<String> = Vec::new();
        for (name, ty) in &self.context {
            let k = crate::named::to_kernel(ty, &mut env.clone());
            ctx.push(k);
            env.push(name.clone());
        }
        ctx
    }

    pub fn hyp_type(&self, name: &str) -> Option<&Named> {
        self.context.iter().find(|(n, _)| n == name).map(|(_, t)| t)
    }
}

/// Result of running a tactic.
#[derive(Debug, Clone)]
pub enum TacticResult {
    Success(ProofState),
    Failure(String),
}

/// How a parent proof is assembled from its (already-solved) child proofs.
#[derive(Debug, Clone)]
enum Assembly {
    Lam {
        binder: String,
        dom: Named,
    },
    Apply {
        f: Named,
    },
    NatElim {
        motive: Named,
        major: Named,
        n_name: String,
        ih_name: String,
    },
    Conj {
        a: Named,
        b: Named,
    },
    OrCase {
        a: Named,
        b: Named,
        cod: Named,
        major: Named,
        a_name: String,
        b_name: String,
    },
    Rewrite {
        a_ty: Named,
        motive: Named,
        a: Named,
        b: Named,
        eq: Named,
    },
}

fn assemble(asm: &Assembly, proofs: &[Named]) -> Named {
    match asm {
        Assembly::Lam { binder, dom } => Named::lam(binder, dom.clone(), proofs[0].clone()),
        Assembly::Apply { f } => Named::app(f.clone(), proofs[0].clone()),
        Assembly::NatElim {
            motive,
            major,
            n_name,
            ih_name,
        } => {
            let pn = Named::app(motive.clone(), Named::var(n_name.clone()));
            let step = Named::lam(
                n_name,
                Named::nat(),
                Named::lam(ih_name, pn, proofs[1].clone()),
            );
            let natrec = Named::const_(Prim::NatRec);
            Named::app(
                Named::app(
                    Named::app(Named::app(natrec, motive.clone()), proofs[0].clone()),
                    step,
                ),
                major.clone(),
            )
        }
        Assembly::Conj { a, b } => {
            Named::and_intro(a.clone(), b.clone(), proofs[0].clone(), proofs[1].clone())
        }
        Assembly::OrCase {
            a,
            b,
            cod,
            major,
            a_name,
            b_name,
        } => {
            let f = Named::lam(a_name, a.clone(), proofs[0].clone());
            let g = Named::lam(b_name, b.clone(), proofs[1].clone());
            Named::or_elim(a.clone(), b.clone(), cod.clone(), f, g, major.clone())
        }
        Assembly::Rewrite {
            a_ty,
            motive,
            a,
            b,
            eq,
        } => {
            // The rewrite tactic changes the goal `G` (here `motive a`) into
            // `motive b` by replacing `a` with `b`, and records this assembler so
            // the proof is rebuilt by transport. We need a proof of `motive a`
            // (the original goal) from a proof of `motive b` (the rewritten goal),
            // i.e. `transport A motive b a (sym eq) (proofH)`.
            let transport = Named::const_(Prim::Transport);
            // `sym eq : Eq A b a`  =  transport A (fun z => Eq A z a) a b eq (refl A a)
            let refl_a = Named::refl(a_ty.clone(), a.clone());
            let sym_motive = Named::lam(
                "z",
                a_ty.clone(),
                Named::eq(a_ty.clone(), Named::var("z"), a.clone()),
            );
            // transport A P a b (e : Eq A a b) (pa : P a)  with P z = Eq A z a
            let sym_eq = Named::app(
                Named::app(
                    Named::app(
                        Named::app(
                            Named::app(
                                Named::app(transport.clone(), a_ty.clone()),
                                sym_motive,
                            ),
                            a.clone(),
                        ),
                        b.clone(),
                    ),
                    eq.clone(),
                ),
                refl_a,
            );
            // transport A motive b a (sym_eq : Eq A b a) (proof : motive b)
            Named::app(
                Named::app(
                    Named::app(
                        Named::app(
                            Named::app(
                                Named::app(transport, a_ty.clone()),
                                motive.clone(),
                            ),
                            b.clone(),
                        ),
                        a.clone(),
                    ),
                    sym_eq,
                ),
                proofs[0].clone(),
            )
        }
    }
}

/// The mutable state of an in-progress tactic proof.
#[derive(Debug, Clone)]
pub struct ProofState {
    /// Open leaf goals; `goals[0]` is the focus.
    pub goals: Vec<Goal>,
    holes: BTreeMap<usize, Named>,
    templates: BTreeMap<usize, (Assembly, Vec<usize>)>,
    counter: usize,
}

impl ProofState {
    /// Start a proof of `target` (in an empty context).
    pub fn new(target: Named) -> ProofState {
        let mut st = ProofState {
            goals: Vec::new(),
            holes: BTreeMap::new(),
            templates: BTreeMap::new(),
            counter: 1,
        };
        st.goals.push(Goal {
            context: Vec::new(),
            target,
            hole: 0,
        });
        st
    }

    pub fn focus(&self) -> Option<&Goal> {
        self.goals.first()
    }

    /// If the root hole is solved, return the (closed) proof term.
    pub fn solved_proof(&self) -> Option<Named> {
        self.holes.get(&0).cloned()
    }

    /// If the root hole is solved, return the proof as a kernel term.
    pub fn solved_kernel_proof(&self) -> Option<RcTerm> {
        self.holes.get(&0).map(|n| {
            let mut env = Vec::new();
            crate::named::to_kernel(n, &mut env)
        })
    }

    pub fn is_complete(&self) -> bool {
        self.holes.contains_key(&0)
    }

    fn fresh_hole(&mut self) -> usize {
        let h = self.counter;
        self.counter += 1;
        h
    }

    fn fresh_name(&mut self) -> String {
        let s = format!("__tactic_{}", self.counter);
        self.counter += 1;
        s
    }

    fn add_template(&mut self, parent: usize, asm: Assembly, children: Vec<usize>) {
        self.templates.insert(parent, (asm, children));
    }

    fn solve(&mut self, hole: usize, proof: Named) {
        self.holes.insert(hole, proof);
        self.propagate();
        self.goals.retain(|g| !self.holes.contains_key(&g.hole));
    }

    /// Resolve any templates whose child holes are all solved.
    fn propagate(&mut self) {
        loop {
            let mut progressed = false;
            let mut ready: Vec<(usize, Named)> = Vec::new();
            for (parent, (asm, children)) in &self.templates {
                if children.iter().all(|h| self.holes.contains_key(h)) {
                    let proofs: Vec<Named> =
                        children.iter().map(|h| self.holes[h].clone()).collect();
                    ready.push((*parent, assemble(asm, &proofs)));
                }
            }
            if ready.is_empty() {
                break;
            }
            for (parent, p) in ready {
                self.holes.insert(parent, p);
                self.templates.remove(&parent);
                progressed = true;
            }
            if !progressed {
                break;
            }
        }
    }
}

/// Helper to check a candidate proof against the goal target using the kernel.
pub(crate) fn check_proof(goal: &Goal, proof: &Named) -> Result<(), String> {
    let ctx = goal.kernel_context();
    let mut env: Vec<String> = goal.context.iter().map(|(n, _)| n.clone()).collect();
    let target_k = crate::named::to_kernel(&goal.target, &mut env);
    let proof_k = crate::named::to_kernel(proof, &mut env);
    tpt_mathica_kernel::check(&ctx, &proof_k, &target_k).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------
// Tactic layer (spec §14): `Goal`, `ProofState`, and the `Tactic` trait with
// `intro`, `exact`, `apply`, `assumption`, `rewrite`, `induction`, `cases`,
// `split`.
// ---------------------------------------------------------------------------

use tpt_mathica_kernel::normalize::{def_eq, whnf};
use tpt_mathica_kernel::{infer, Term};

use crate::named::{from_kernel, named_def_eq, replace, subst_name, to_kernel};

impl ProofState {
    /// Run a tactic on the focused goal, returning the resulting state.
    pub fn run(&mut self, tac: &dyn Tactic) -> TacticResult {
        tac.apply(self)
    }

    fn focus_cloned(&self) -> TacticResult {
        match self.focus() {
            Some(g) => TacticResult::Failure(format!("(internal) no focus but tactic ran on hole {}", g.hole)),
            None => TacticResult::Failure("no focused goal".into()),
        }
    }

    /// `intro x`: turn `Pi (x : A) B` into a hypothesis `x : A` and goal `B`
    /// (renaming the binder to `x` so the hypothesis is referenced by `x`).
    pub(crate) fn intro_inner(&mut self, name: &str) -> TacticResult {
        let goal = match self.focus().cloned() {
            Some(g) => g,
            None => return self.focus_cloned(),
        };
        match &goal.target {
            Named::Pi { binder, dom, body } => {
                let body2 =
                    subst_name(body, binder, &Named::var(name.to_string()));
                let h = self.fresh_hole();
                let mut ctx = goal.context.clone();
                ctx.push((name.to_string(), (**dom).clone()));
                self.add_template(
                    goal.hole,
                    Assembly::Lam {
                        binder: name.to_string(),
                        dom: (**dom).clone(),
                    },
                    vec![h],
                );
                self.goals.insert(
                    0,
                    Goal {
                        context: ctx,
                        target: body2,
                        hole: h,
                    },
                );
                TacticResult::Success(self.clone())
            }
            _ => TacticResult::Failure("intro: goal is not a function / implication".into()),
        }
    }

    /// `exact p`: close the goal with a proof term `p` (checked by the kernel).
    pub(crate) fn exact_inner(&mut self, term: &Named) -> TacticResult {
        let goal = match self.focus().cloned() {
            Some(g) => g,
            None => return self.focus_cloned(),
        };
        match check_proof(&goal, term) {
            Ok(()) => {
                self.solve(goal.hole, term.clone());
                TacticResult::Success(self.clone())
            }
            Err(e) => TacticResult::Failure(e),
        }
    }

    /// `assumption`: close the goal if a hypothesis has the goal's type.
    pub(crate) fn assumption_inner(&mut self) -> TacticResult {
        let goal = match self.focus().cloned() {
            Some(g) => g,
            None => return self.focus_cloned(),
        };
        for (name, ty) in &goal.context {
            if named_def_eq(ty, &goal.target) {
                let proof = Named::var(name.clone());
                if check_proof(&goal, &proof).is_ok() {
                    self.solve(goal.hole, proof);
                    return TacticResult::Success(self.clone());
                }
            }
        }
        TacticResult::Failure("assumption: no hypothesis has the goal's type".into())
    }

    /// `apply f`: given `f : A -> B` where the goal is `B`, open a subgoal `A`.
    pub(crate) fn apply_inner(&mut self, f: &Named) -> TacticResult {
        let goal = match self.focus().cloned() {
            Some(g) => g,
            None => return self.focus_cloned(),
        };
        let ctx = goal.kernel_context();
        let mut env: Vec<String> = goal.context.iter().map(|(n, _)| n.clone()).collect();
        let fk = to_kernel(f, &mut env);
        let ty = match infer(&ctx, &fk) {
            Ok(t) => t,
            Err(e) => return TacticResult::Failure(format!("apply: cannot infer function type: {e}")),
        };
        let ty = whnf(&ty);
        let (dom, body) = match ty.as_ref() {
            Term::Pi { dom, body } => (dom.clone(), body.clone()),
            _ => return TacticResult::Failure("apply: argument is not a function".into()),
        };
        let target_k = to_kernel(&goal.target, &mut env);
        // `body` sits under the function's binder, so its free variables are one
        // higher than in the goal's context: lower them before comparing.
        let body_outer = tpt_mathica_kernel::normalize::shift(&body, -1, 0);
        if !def_eq(&body_outer, &target_k) {
            return TacticResult::Failure(
                "apply: function result type does not match the goal".into(),
            );
        }
        let mut counter = 0usize;
        let dom_named = from_kernel(&dom, &mut env, &mut counter);
        let h = self.fresh_hole();
        self.add_template(goal.hole, Assembly::Apply { f: f.clone() }, vec![h]);
        self.goals.insert(
            0,
            Goal {
                context: goal.context.clone(),
                target: dom_named,
                hole: h,
            },
        );
        TacticResult::Success(self.clone())
    }

    /// `split`: turn `And a b` into two subgoals `a` and `b`.
    pub(crate) fn split_inner(&mut self) -> TacticResult {
        let goal = match self.focus().cloned() {
            Some(g) => g,
            None => return self.focus_cloned(),
        };
        match &goal.target {
            Named::And { a, b } => {
                let h0 = self.fresh_hole();
                let h1 = self.fresh_hole();
                self.add_template(
                    goal.hole,
                    Assembly::Conj {
                        a: (**a).clone(),
                        b: (**b).clone(),
                    },
                    vec![h0, h1],
                );
                // Insert `b` first so `a` becomes the focus.
                self.goals.insert(
                    0,
                    Goal {
                        context: goal.context.clone(),
                        target: (**b).clone(),
                        hole: h1,
                    },
                );
                self.goals.insert(
                    0,
                    Goal {
                        context: goal.context.clone(),
                        target: (**a).clone(),
                        hole: h0,
                    },
                );
                TacticResult::Success(self.clone())
            }
            _ => TacticResult::Failure("split: goal is not a conjunction".into()),
        }
    }

    /// `cases h`: given `h : Or a b`, split into subgoals `a -> target` and
    /// `b -> target`.
    pub(crate) fn cases_inner(&mut self, hyp: &str) -> TacticResult {
        let goal = match self.focus().cloned() {
            Some(g) => g,
            None => return self.focus_cloned(),
        };
        let hypty = match goal.hyp_type(hyp) {
            Some(t) => t.clone(),
            None => return TacticResult::Failure(format!("cases: unknown hypothesis '{hyp}'")),
        };
        let (a, b) = match &hypty {
            Named::Or { a, b } => ((**a).clone(), (**b).clone()),
            _ => return TacticResult::Failure("cases: hypothesis is not a disjunction".into()),
        };
        let cod = goal.target.clone();
        let an = self.fresh_name();
        let bn = self.fresh_name();
        let ha = self.fresh_hole();
        let hb = self.fresh_hole();
        self.add_template(
            goal.hole,
            Assembly::OrCase {
                a: a.clone(),
                b: b.clone(),
                cod: cod.clone(),
                major: Named::var(hyp.to_string()),
                a_name: an.clone(),
                b_name: bn.clone(),
            },
            vec![ha, hb],
        );
        self.goals.insert(
            0,
            Goal {
                context: {
                    let mut c = goal.context.clone();
                    c.push((bn.clone(), b.clone()));
                    c
                },
                target: cod.clone(),
                hole: hb,
            },
        );
        self.goals.insert(
            0,
            Goal {
                context: {
                    let mut c = goal.context.clone();
                    c.push((an.clone(), a.clone()));
                    c
                },
                target: cod.clone(),
                hole: ha,
            },
        );
        TacticResult::Success(self.clone())
    }

    /// `induction h n ih`: given `h : Nat`, do natural-number induction on `h`,
    /// naming the step's bound variable `n` and inductive hypothesis `ih`.
    pub(crate) fn induction_inner(
        &mut self,
        hyp: &str,
        n_name: &str,
        ih_name: &str,
    ) -> TacticResult {
        let goal = match self.focus().cloned() {
            Some(g) => g,
            None => return self.focus_cloned(),
        };
        let hypty = match goal.hyp_type(hyp) {
            Some(t) => t.clone(),
            None => return TacticResult::Failure(format!("induction: unknown hypothesis '{hyp}'")),
        };
        if !matches!(hypty, Named::Nat) {
            return TacticResult::Failure("induction: hypothesis is not Nat".into());
        }
        let target = goal.target.clone();
        let k = self.fresh_name();
        let motive = Named::lam(
            &k,
            Named::nat(),
            subst_name(&target, hyp, &Named::var(k.clone())),
        );
        let base_target = subst_name(&target, hyp, &Named::num(0));
        let m = n_name.to_string();
        let ih = ih_name.to_string();
        let p_m = subst_name(&target, hyp, &Named::var(m.clone()));
        let step_target = subst_name(&target, hyp, &Named::succ(Named::var(m.clone())));
        let ha = self.fresh_hole();
        let hb = self.fresh_hole();
        self.add_template(
            goal.hole,
            Assembly::NatElim {
                motive,
                major: Named::var(hyp.to_string()),
                n_name: m.clone(),
                ih_name: ih.clone(),
            },
            vec![ha, hb],
        );
        // Step subgoal (context gains `m : Nat` and `ih : P m`).
        self.goals.insert(
            0,
            Goal {
                context: {
                    let mut c = goal.context.clone();
                    c.push((m.clone(), Named::nat()));
                    c.push((ih.clone(), p_m));
                    c
                },
                target: step_target,
                hole: hb,
            },
        );
        // Base subgoal (focus).
        self.goals.insert(
            0,
            Goal {
                context: goal.context.clone(),
                target: base_target,
                hole: ha,
            },
        );
        TacticResult::Success(self.clone())
    }

    /// `rewrite h`: given `h : Eq A x y`, rewrite every occurrence of `x` by `y`
    /// in the goal, recording the change so the kernel's `transport` rebuilds the
    /// proof once the rewritten goal is solved.
    pub(crate) fn rewrite_inner(&mut self, hyp: &str) -> TacticResult {
        let goal = match self.focus().cloned() {
            Some(g) => g,
            None => return self.focus_cloned(),
        };
        let hypty = match goal.hyp_type(hyp) {
            Some(t) => t.clone(),
            None => return TacticResult::Failure(format!("rewrite: unknown hypothesis '{hyp}'")),
        };
        let (ty, lhs, rhs) = match &hypty {
            Named::Eq { ty, lhs, rhs } => ((**ty).clone(), (**lhs).clone(), (**rhs).clone()),
            _ => return TacticResult::Failure("rewrite: hypothesis is not an equality".into()),
        };
        let target = goal.target.clone();
        let k = self.fresh_name();
        let motive = Named::lam(&k, ty.clone(), replace(&target, &lhs, &Named::var(k.clone())));
        let new_target = replace(&target, &lhs, &rhs);
        let h = self.fresh_hole();
        self.add_template(
            goal.hole,
            Assembly::Rewrite {
                a_ty: ty.clone(),
                motive,
                a: lhs.clone(),
                b: rhs.clone(),
                eq: Named::var(hyp.to_string()),
            },
            vec![h],
        );
        self.goals.insert(
            0,
            Goal {
                context: goal.context.clone(),
                target: new_target,
                hole: h,
            },
        );
        TacticResult::Success(self.clone())
    }
}

/// A proof-building step operating on the focused goal of a `ProofState`.
pub trait Tactic {
    fn apply(&self, st: &mut ProofState) -> TacticResult;
}

/// `intro x`: introduce a hypothesis `x` for a `Pi`/implication goal.
pub struct Intro(pub String);
impl Tactic for Intro {
    fn apply(&self, st: &mut ProofState) -> TacticResult {
        st.intro_inner(&self.0)
    }
}

/// `exact p`: close the goal with proof term `p`.
pub struct Exact(pub Named);
impl Tactic for Exact {
    fn apply(&self, st: &mut ProofState) -> TacticResult {
        st.exact_inner(&self.0)
    }
}

/// `assumption`: close the goal from a hypothesis.
pub struct Assumption;
impl Tactic for Assumption {
    fn apply(&self, st: &mut ProofState) -> TacticResult {
        st.assumption_inner()
    }
}

/// `apply f`: backward-chaining on a function/implication.
pub struct Apply(pub Named);
impl Tactic for Apply {
    fn apply(&self, st: &mut ProofState) -> TacticResult {
        st.apply_inner(&self.0)
    }
}

/// `split`: decompose a conjunction goal.
pub struct Split;
impl Tactic for Split {
    fn apply(&self, st: &mut ProofState) -> TacticResult {
        st.split_inner()
    }
}

/// `cases h`: case analysis on a disjunction hypothesis `h`.
pub struct Cases(pub String);
impl Tactic for Cases {
    fn apply(&self, st: &mut ProofState) -> TacticResult {
        st.cases_inner(&self.0)
    }
}

/// `induction h n ih`: natural-number induction on hypothesis `h : Nat`, with the
/// step's bound variable named `n` and the inductive hypothesis named `ih`.
pub struct Induction {
    pub hyp: String,
    pub n_name: String,
    pub ih_name: String,
}
impl Tactic for Induction {
    fn apply(&self, st: &mut ProofState) -> TacticResult {
        st.induction_inner(&self.hyp, &self.n_name, &self.ih_name)
    }
}

/// `rewrite h`: rewrite by an equality hypothesis `h`.
pub struct Rewrite(pub String);
impl Tactic for Rewrite {
    fn apply(&self, st: &mut ProofState) -> TacticResult {
        st.rewrite_inner(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use tpt_mathica_kernel::{check, Context};
    use tpt_mathica_kernel::term::RcTerm;

    use crate::named::{to_kernel, Named};
    use crate::state::{
        Assumption, Apply, Cases, Exact, Induction, Intro, ProofState, Rewrite, Split, Tactic,
        TacticResult,
    };

    /// Run a sequence of tactics, panicking on the first failure, and return
    /// the (completed) proof state.
    fn run_all(target: Named, tacs: &[&dyn Tactic]) -> ProofState {
        let mut st = ProofState::new(target);
        for t in tacs {
            match st.run(*t) {
                TacticResult::Success(s) => st = s,
                TacticResult::Failure(e) => panic!("tactic failed: {e}"),
            }
        }
        st
    }

    /// Certify the finished proof against the kernel.
    fn kernel_check(target: &Named, proof: &RcTerm) {
        let mut env = Vec::new();
        let t_k = to_kernel(target, &mut env);
        match check(&Context::new(), proof, &t_k) {
            Ok(()) => {}
            Err(e) => {
                eprintln!("PROOF TERM:\n{proof:#?}");
                panic!("kernel rejected the tactic-produced proof: {e}")
            }
        }
    }

    fn prop() -> Named {
        Named::sort(0)
    }

    #[test]
    fn reflexivity() {
        // forall (A : Prop) (a : A), a = a
        let target = Named::pi(
            "A",
            prop(),
            Named::pi(
                "a",
                Named::var("A"),
                Named::eq(Named::var("A"), Named::var("a"), Named::var("a")),
            ),
        );
        let st = run_all(
            target.clone(),
            &[&Intro("A".into()), &Intro("a".into()), &Exact(Named::refl(Named::var("A"), Named::var("a")))],
        );
        assert!(st.is_complete(), "proof should be complete");
        let proof = st.solved_kernel_proof().expect("closed proof");
        kernel_check(&target, &proof);
    }

    #[test]
    fn and_elimination() {
        // forall (A B : Prop) (p : A /\ B), A
        let target = Named::pi(
            "A",
            prop(),
            Named::pi(
                "B",
                prop(),
                Named::pi(
                    "p",
                    Named::and(Named::var("A"), Named::var("B")),
                    Named::var("A"),
                ),
            ),
        );
        let st = run_all(
            target.clone(),
            &[
                &Intro("A".into()),
                &Intro("B".into()),
                &Intro("p".into()),
                &Exact(Named::and_elim_left(
                    Named::var("A"),
                    Named::var("B"),
                    Named::var("p"),
                )),
            ],
        );
        assert!(st.is_complete());
        kernel_check(&target, &st.solved_kernel_proof().unwrap());
    }

    #[test]
    fn induction_nat() {
        // forall (n : nat), n = n
        let target = Named::pi(
            "n",
            Named::nat(),
            Named::eq(Named::nat(), Named::var("n"), Named::var("n")),
        );
        let st = run_all(
            target.clone(),
            &[
                &Intro("n".into()),
                &Induction { hyp: "n".into(), n_name: "m".into(), ih_name: "ih".into() },
                &Exact(Named::refl(Named::nat(), Named::num(0))),
                &Exact(Named::refl(
                    Named::nat(),
                    Named::succ(Named::var("m")),
                )),
            ],
        );
        assert!(st.is_complete(), "induction proof should complete");
        kernel_check(&target, &st.solved_kernel_proof().unwrap());
    }

    #[test]
    fn split_conjunction() {
        // forall (A B : Prop) (a : A) (b : B), A /\ B
        let target = Named::pi(
            "A",
            prop(),
            Named::pi(
                "B",
                prop(),
                Named::pi(
                    "a",
                    Named::var("A"),
                    Named::pi(
                        "b",
                        Named::var("B"),
                        Named::and(Named::var("A"), Named::var("B")),
                    ),
                ),
            ),
        );
        let st = run_all(
            target.clone(),
            &[
                &Intro("A".into()),
                &Intro("B".into()),
                &Intro("a".into()),
                &Intro("b".into()),
                &Split,
                &Exact(Named::var("a")),
                &Exact(Named::var("b")),
            ],
        );
        assert!(st.is_complete());
        kernel_check(&target, &st.solved_kernel_proof().unwrap());
    }

    #[test]
    fn disjunction_intro() {
        // forall (A B : Prop) (a : A), A \/ B
        let target = Named::pi(
            "A",
            prop(),
            Named::pi(
                "B",
                prop(),
                Named::pi(
                    "a",
                    Named::var("A"),
                    Named::or(Named::var("A"), Named::var("B")),
                ),
            ),
        );
        let st = run_all(
            target.clone(),
            &[
                &Intro("A".into()),
                &Intro("B".into()),
                &Intro("a".into()),
                &Exact(Named::or_intro_left(
                    Named::var("A"),
                    Named::var("B"),
                    Named::var("a"),
                )),
            ],
        );
        assert!(st.is_complete());
        kernel_check(&target, &st.solved_kernel_proof().unwrap());
    }

    #[test]
    fn disjunction_cases() {
        // forall (A B C : Prop) (h : A \/ B) (f : A -> C) (g : B -> C), C
        let a = Named::var("A");
        let b = Named::var("B");
        let c = Named::var("C");
        let target = Named::pi(
            "A",
            prop(),
            Named::pi(
                "B",
                prop(),
                Named::pi(
                    "C",
                    prop(),
                    Named::pi(
                        "h",
                        Named::or(a.clone(), b.clone()),
                        Named::pi(
                            "f",
                            Named::pi("__a", a.clone(), c.clone()),
                            Named::pi(
                                "g",
                                Named::pi("__b", b.clone(), c.clone()),
                                c.clone(),
                            ),
                        ),
                    ),
                ),
            ),
        );
        let st = run_all(
            target.clone(),
            &[
                &Intro("A".into()),
                &Intro("B".into()),
                &Intro("C".into()),
                &Intro("h".into()),
                &Intro("f".into()),
                &Intro("g".into()),
                &Cases("h".into()),
                &Apply(Named::var("f")),
                &Assumption,
                &Apply(Named::var("g")),
                &Assumption,
            ],
        );
        assert!(st.is_complete(), "cases + apply + assumption should complete");
        kernel_check(&target, &st.solved_kernel_proof().unwrap());
    }

    #[test]
    fn apply_backward() {
        // forall (A B : Prop), (A -> B) -> A -> B
        let target = Named::pi(
            "A",
            prop(),
            Named::pi(
                "B",
                prop(),
                Named::pi(
                    "f",
                    Named::pi("__a", Named::var("A"), Named::var("B")),
                    Named::pi("a", Named::var("A"), Named::var("B")),
                ),
            ),
        );
        let st = run_all(
            target.clone(),
            &[
                &Intro("A".into()),
                &Intro("B".into()),
                &Intro("f".into()),
                &Intro("a".into()),
                &Apply(Named::var("f")),
                &Exact(Named::var("a")),
            ],
        );
        assert!(st.is_complete());
        kernel_check(&target, &st.solved_kernel_proof().unwrap());
    }

    #[test]
    fn rewrite_by_equality() {
        // forall (A : Prop) (x y : A) (h : x = y), y = x
        let target = Named::pi(
            "A",
            prop(),
            Named::pi(
                "x",
                Named::var("A"),
                Named::pi(
                    "y",
                    Named::var("A"),
                    Named::pi(
                        "h",
                        Named::eq(Named::var("A"), Named::var("x"), Named::var("y")),
                        Named::eq(Named::var("A"), Named::var("y"), Named::var("x")),
                    ),
                ),
            ),
        );
        let st = run_all(
            target.clone(),
            &[
                &Intro("A".into()),
                &Intro("x".into()),
                &Intro("y".into()),
                &Intro("h".into()),
                &Rewrite("h".into()),
                &Exact(Named::refl(Named::var("A"), Named::var("y"))),
            ],
        );
        assert!(st.is_complete(), "rewrite should complete");
        kernel_check(&target, &st.solved_kernel_proof().unwrap());
    }
}
