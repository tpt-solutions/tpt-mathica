//! Plain-text stress reports for a `Spec`. The CLI prints this text, and the
//! browser playground shows the same text, so the two cannot drift apart.

use tpt_mathica_counterexample::stress::{
    analyze_rules, explain_failure, render, stress_claim, RuleFinding, StressOpts, Verdict,
};
use tpt_mathica_counterexample::Val;
use tpt_mathica_kernel::Provenance;

use crate::{logic, Spec};

/// A rendered report, and whether a property failed or two rules conflict.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StressText {
    pub text: String,
    pub failed: bool,
}

/// Stress-test `spec` and render the result. Puzzles (`solve`) are solved and
/// their solutions listed. Other specs report rule findings, then each property.
pub fn stress_text(spec: &Spec, opts: &StressOpts) -> Result<StressText, String> {
    let mut out = String::new();
    let mut failed = false;

    if spec.solve {
        let sols = logic::solve(spec)?;
        if sols.is_empty() {
            out.push_str("no solution: the statements are inconsistent\n");
        } else {
            out.push_str(&format!("{} solution(s):\n", sols.len()));
            for s in &sols {
                let words: Vec<String> = s
                    .iter()
                    .map(|(n, v)| {
                        let role = if *v == Val::Bool(true) { "knight" } else { "knave" };
                        format!("{n} is a {role}")
                    })
                    .collect();
                out.push_str(&format!("  {}\n", words.join(", ")));
            }
        }
        return Ok(StressText { text: out, failed: false });
    }

    if !spec.rules.is_empty() {
        out.push_str("rules:\n");
        let findings = analyze_rules(&spec.vars, &spec.rules, opts).map_err(|e| e.to_string())?;
        if findings.is_empty() {
            out.push_str("  no conflicts, gaps, or dead rules\n");
        } else {
            for f in &findings {
                // Two rules that disagree on the same input are a failure in
                // their own right: the spec has no single value there.
                if matches!(f, RuleFinding::Conflict { .. }) {
                    failed = true;
                }
                out.push_str(&format!("  {}\n", describe_finding(f)));
            }
        }
    }

    out.push_str("properties:\n");
    for p in &spec.properties {
        let r = stress_claim(&p.name, &spec.vars, &spec.rules, &p.claim, opts);
        match &r.verdict {
            Verdict::Holds => out.push_str(&format!(
                "  [HOLDS]  {} ({})\n",
                r.name,
                Provenance::SampledInputs { count: r.cases_run }
            )),
            Verdict::Fails { witness, minimal } => {
                failed = true;
                out.push_str(&format!(
                    "  [FAILS]  {} at {} ({})\n",
                    r.name,
                    render(minimal),
                    Provenance::NativeEvaluation
                ));
                out.push_str(&format!("      first found: {}\n", render(witness)));
                for line in explain_failure(minimal, &spec.rules, &p.claim, opts.width) {
                    out.push_str(&format!("      why: {line}\n"));
                }
            }
            Verdict::Inconclusive(m) => out.push_str(&format!("  [UNKNOWN] {}: {m}\n", r.name)),
        }
        if let Some(o) = &r.overflow {
            out.push_str(&format!(
                "      edge case: overflows {}-bit arithmetic at {}\n",
                opts.width,
                render(o)
            ));
        }
    }
    Ok(StressText { text: out, failed })
}

/// One rule finding, as a line of the report.
pub fn describe_finding(f: &RuleFinding) -> String {
    match f {
        RuleFinding::Conflict { rules, target, witness } => format!(
            "conflict: rules `{}` and `{}` disagree on `{target}` at {}",
            rules.0,
            rules.1,
            render(witness)
        ),
        RuleFinding::Gap { target, witness } => format!(
            "gap: no rule sets `{target}` at {} (it defaults to 0)",
            render(witness)
        ),
        RuleFinding::Dead { rule } => {
            format!("dead rule: `{rule}` never applies within the search budget")
        }
        RuleFinding::Unanalysed { rule, reason } => format!("not analysed: `{rule}`: {reason}"),
    }
}
