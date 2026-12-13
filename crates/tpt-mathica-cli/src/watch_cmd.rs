//! `tpt-mathica watch <file>`: re-check a file whenever it changes, and print
//! only the declarations whose verdict changed since the last run.
//!
//! Polling the modification time keeps this dependency-free and works the same
//! on Windows, macOS and Linux. The check itself is the shared `check_program`.

use std::collections::HashMap;
use std::process::exit;
use std::thread::sleep;
use std::time::{Duration, SystemTime};

use tpt_mathica_elaborator::Checker;

const POLL: Duration = Duration::from_millis(500);

pub fn cmd_watch(args: &[String]) {
    let Some(path) = args.first() else {
        eprintln!("usage: tpt-mathica watch <file>");
        exit(2);
    };
    let mut last_modified: Option<SystemTime> = None;
    // Declaration name -> whether it passed on the previous run.
    let mut previous: HashMap<String, bool> = HashMap::new();
    let mut first_run = true;
    // Kept across runs, so an edit only rechecks the declarations it affects.
    let mut checker = Checker::new();

    loop {
        let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
        if modified.is_some() && modified != last_modified {
            last_modified = modified;
            run_once(path, &mut checker, &mut previous, first_run);
            first_run = false;
        }
        sleep(POLL);
    }
}

fn run_once(path: &str, checker: &mut Checker, previous: &mut HashMap<String, bool>, first_run: bool) {
    let src = match std::fs::read_to_string(path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("cannot read {path}: {e}");
            return;
        }
    };
    let results = match checker.check(&src) {
        Ok(r) => r,
        Err(e) => {
            // A parse error is shown in full; the previous verdicts stay in force.
            eprintln!("parse error: {e}");
            return;
        }
    };

    let mut current: HashMap<String, bool> = HashMap::new();
    let mut lines = Vec::new();
    for (name, result) in &results {
        let ok = result.is_ok();
        current.insert(name.clone(), ok);
        match (previous.get(name), first_run) {
            (_, true) => lines.push(format!("  {} {name}", if ok { "[OK]  " } else { "[FAIL]" })),
            (Some(&before), false) if before != ok => {
                lines.push(format!(
                    "  {} {name} (was {})",
                    if ok { "[OK]  " } else { "[FAIL]" },
                    if before { "OK" } else { "FAIL" }
                ));
            }
            _ => {}
        }
        if let Err(e) = result {
            lines.push(format!("         {e}"));
        }
    }
    // Declarations removed from the file are reported once.
    for name in previous.keys() {
        if !current.contains_key(name) {
            lines.push(format!("  [GONE] {name}"));
        }
    }

    let passed = current.values().filter(|ok| **ok).count();
    let failed = current.len() - passed;
    if first_run {
        println!("--- {path}: {passed} passed, {failed} failed");
    } else if lines.is_empty() {
        println!("--- {path}: no verdict changes ({passed} passed, {failed} failed)");
    } else {
        println!("--- {path}: {passed} passed, {failed} failed");
    }
    for line in lines {
        println!("{line}");
    }
    *previous = current;
}
