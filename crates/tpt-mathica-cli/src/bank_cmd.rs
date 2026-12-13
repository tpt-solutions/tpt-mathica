//! The conjecture bank: `mutate --db PATH` records every candidate and its
//! verdict, and `bank list --db PATH` shows what has been recorded.
//!
//! Each candidate is one conjecture object, named by a hash of its text, so the
//! same statement reached from different seeds shares one object. Every run adds
//! its verdict to that object's history.

use std::path::Path;
use std::process::exit;

use tpt_mathica_conjecture::{Report, Verdict};
use tpt_mathica_database::{Db, ObjectKind, ProofMethod};

/// Stable name for a candidate: FNV-1a over its text, so names survive reruns.
fn candidate_name(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("cand-{hash:016x}")
}

/// Record each candidate of `report` under the seed `seed_text`.
pub fn record_report(db_path: &str, seed_text: &str, report: &Report, bound: u64) -> Result<(), String> {
    let mut db = Db::open(Path::new(db_path)).map_err(|e| e.to_string())?;
    db.init().map_err(|e| e.to_string())?;
    let source = format!("mutate: {seed_text}");
    for c in &report.candidates {
        let text = c.expr.to_string();
        let name = candidate_name(&text);
        let id = match db.get_object(&name).map_err(|e| e.to_string())? {
            Some(existing) => existing.id,
            None => db
                .insert_object(ObjectKind::Conjecture, &name, &text, None, &source)
                .map_err(|e| e.to_string())?,
        };
        match &c.verdict {
            Verdict::Proved => {
                db.insert_proof(id, ProofMethod::Automation, "structural prover", "certified")
                    .map_err(|e| e.to_string())?;
            }
            Verdict::Disproved(vals) => {
                let example = vals.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", ");
                db.insert_counterexample(id, Some(bound as i64), &example, None)
                    .map_err(|e| e.to_string())?;
            }
            Verdict::NoCounterexample { bound: b } => {
                db.insert_failed_attempt(id, "bounded search", &format!("no counterexample up to {b}; not proved"))
                    .map_err(|e| e.to_string())?;
            }
            Verdict::Unknown => {
                db.insert_failed_attempt(id, "automation", "not decided by the available automation")
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

/// `tpt-mathica bank list --db PATH`: one line per recorded candidate, with the
/// number of recorded proofs, counterexamples and failed attempts.
pub fn cmd_bank(args: &[String]) {
    if args.first().map(String::as_str) != Some("list") {
        eprintln!("usage: tpt-mathica bank list --db PATH");
        exit(2);
    }
    let mut db_path: Option<String> = None;
    let mut i = 1;
    while i < args.len() {
        if args[i] == "--db" {
            db_path = args.get(i + 1).cloned();
            i += 2;
        } else {
            i += 1;
        }
    }
    let Some(db_path) = db_path else {
        eprintln!("bank list: --db PATH is required");
        exit(2);
    };
    let db = Db::open(Path::new(&db_path)).unwrap_or_else(|e| {
        eprintln!("cannot open {db_path}: {e}");
        exit(1);
    });
    let objects = db.list_objects().unwrap_or_else(|e| {
        eprintln!("cannot read {db_path}: {e}");
        exit(1);
    });
    let mut shown = 0;
    for obj in objects.iter().filter(|o| o.source.starts_with("mutate:")) {
        let proofs = db.proofs_for(obj.id).map(|v| v.len()).unwrap_or(0);
        let cex = db.counterexamples_for(obj.id).map(|v| v.len()).unwrap_or(0);
        let fails = db.failed_attempts_for(obj.id).map(|v| v.len()).unwrap_or(0);
        println!(
            "{}  {}  [proofs {proofs}, counterexamples {cex}, failed {fails}]",
            obj.name, obj.statement
        );
        shown += 1;
    }
    println!("{shown} candidate(s) recorded in {db_path}");
}
