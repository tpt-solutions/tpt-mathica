//! `tpt-mathica lean import`: bring a Lean lemma export into the local library.
//!
//! Trust boundary (spec §6): an imported Lean statement is only *checked for
//! well-formedness* by the trusted elaborator here. No Lean proof is accepted,
//! so no lemma gets a kernel-verified proof from this command.

use std::path::Path;
use std::process::exit;

use tpt_mathica_elaborator::check_program;
use tpt_mathica_lean_interop::{
    try_surface, ImportedLemma, LeanLemma, LeanLemmaSet, Library, VerificationStatus,
};

const USAGE: &str = "usage: tpt-mathica lean import <lemmas.json> [--library PATH]\n       tpt-mathica lean export [--library PATH] [--out FILE]";

pub fn cmd_lean(args: &[String]) {
    match args.first().map(String::as_str) {
        Some("import") => cmd_import(&args[1..]),
        Some("export") => cmd_export(&args[1..]),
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

/// `tpt-mathica lean export`: write the local library back out in the Lean
/// lemma format that `lean import` reads, so the two commands round-trip.
/// Only the Lean statements are exported. Kernel status is local and is not
/// part of the interchange format.
fn cmd_export(args: &[String]) {
    let mut library = "tpt-library.json".to_string();
    let mut out: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let flag = args[i].as_str();
        if !matches!(flag, "--library" | "--out") {
            eprintln!("unknown option: {flag}");
            eprintln!("{USAGE}");
            exit(2);
        }
        let Some(value) = args.get(i + 1) else {
            eprintln!("{flag} needs a value");
            exit(2);
        };
        if flag == "--library" {
            library = value.clone();
        } else {
            out = Some(value.clone());
        }
        i += 2;
    }

    let lib = Library::load(Path::new(&library)).unwrap_or_else(|e| {
        eprintln!("cannot read library {library}: {e}");
        exit(1);
    });
    let lemmas = lib
        .lemmas
        .iter()
        .map(|l| LeanLemma {
            name: l.name.clone(),
            statement: l.lean_statement.clone(),
            kind: l.kind.clone(),
            source_file: l.source_file.clone(),
            lean_version: None,
        })
        .collect::<Vec<_>>();
    let count = lemmas.len();
    let json = LeanLemmaSet::new(lemmas).to_json().unwrap_or_else(|e| {
        eprintln!("cannot serialise the library: {e}");
        exit(1);
    });

    match out {
        Some(path) => {
            std::fs::write(&path, format!("{json}\n")).unwrap_or_else(|e| {
                eprintln!("cannot write {path}: {e}");
                exit(1);
            });
            println!("Exported {count} lemma(s) from {library} to {path}.");
        }
        None => println!("{json}"),
    }
}
