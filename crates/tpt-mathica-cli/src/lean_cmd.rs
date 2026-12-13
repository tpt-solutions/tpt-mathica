//! `tpt-mathica lean import`: bring a Lean lemma export into the local library.
//!
//! Trust boundary (spec §6): an imported Lean statement is only *checked for
//! well-formedness* by the trusted elaborator here. No Lean proof is accepted,
//! so no lemma gets a kernel-verified proof from this command.

use std::path::Path;
use std::process::exit;

use tpt_mathica_elaborator::check_program;
use tpt_mathica_lean_interop::{
    try_surface, ImportedLemma, LeanLemmaSet, Library, VerificationStatus,
};

const USAGE: &str = "usage: tpt-mathica lean import <lemmas.json> [--library PATH]";

pub fn cmd_lean(args: &[String]) {
    match args.first().map(String::as_str) {
        Some("import") => cmd_import(&args[1..]),
        _ => {
            eprintln!("{USAGE}");
            exit(2);
        }
    }
}

fn cmd_import(args: &[String]) {
    let mut file: Option<String> = None;
    let mut library = "tpt-library.json".to_string();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--library" => {
                let Some(path) = args.get(i + 1) else {
                    eprintln!("--library needs a path");
                    exit(2);
                };
                library = path.clone();
                i += 2;
            }
            other => {
                if file.is_none() {
                    file = Some(other.to_string());
                }
                i += 1;
            }
        }
    }
    let Some(file) = file else {
        eprintln!("{USAGE}");
        exit(2);
    };

    let set = LeanLemmaSet::from_json_file(Path::new(&file)).unwrap_or_else(|e| {
        eprintln!("cannot read {file}: {e}");
        exit(1);
    });
    let lib_path = Path::new(&library);
    let mut lib = Library::load(lib_path).unwrap_or_else(|e| {
        eprintln!("cannot read library {library}: {e}");
        exit(1);
    });

    let (mut checked, mut raw) = (0usize, 0usize);
    for lemma in &set.lemmas {
        let surface = try_surface(&lemma.statement);
        let (status, note) = match &surface {
            None => (
                VerificationStatus::RawOnly,
                Some("statement is outside the supported Lean subset".to_string()),
            ),
            Some(exp) => {
                // The lemma name (e.g. `Nat.add_zero`) is not a valid identifier
                // here, so the statement is checked under a fixed name.
                let src = format!("conjecture lemma : {exp}\n");
                match check_program(&src) {
                    Ok(results) if results.iter().all(|(_, r)| r.is_ok()) => {
                        (VerificationStatus::StatementChecked, None)
                    }
                    Ok(results) => {
                        let err = results
                            .iter()
                            .find_map(|(_, r)| r.clone().err())
                            .unwrap_or_default();
                        (VerificationStatus::RawOnly, Some(err))
                    }
                    Err(e) => (VerificationStatus::RawOnly, Some(e)),
                }
            }
        };

        if status == VerificationStatus::StatementChecked {
            checked += 1;
        } else {
            raw += 1;
        }
        let mut imported = ImportedLemma::from_lean_lemma(
            lemma,
            surface.as_ref().map(|e| e.to_string()),
            status,
        );
        imported.note = note.clone();
        println!(
            "  [{}] {}{}",
            match status {
                VerificationStatus::StatementChecked => "STATEMENT OK",
                _ => "RAW ONLY",
            },
            lemma.name,
            note.map(|n| format!(": {n}")).unwrap_or_default()
        );
        lib.insert(imported);
    }

    lib.save(lib_path).unwrap_or_else(|e| {
        eprintln!("cannot write library {library}: {e}");
        exit(1);
    });
    println!();
    println!(
        "Imported {} lemma(s) into {library}: {checked} statement(s) well-formed, {raw} raw only.",
        set.lemmas.len()
    );
    println!("No Lean proof is accepted: every lemma is unverified until the kernel replays a proof.");
}
