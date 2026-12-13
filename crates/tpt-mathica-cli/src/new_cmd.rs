//! `tpt-mathica new <dialect>`: write a commented starter file.
//!
//! Each template is a file the matching command accepts unchanged, so a new
//! user can run it straight away.

use std::path::Path;
use std::process::exit;

const USAGE: &str = "usage: tpt-mathica new <econ|logic|crypto|theorem> [--out PATH] [--force]";

const ECON: &str = "\
-- Pricing rules. Each rule sets `discount` when its guard holds.
-- Run:  tpt-mathica stress <this file> --domain econ
var qty, price : nat

rule bulk : qty >= 10 => discount = 10
rule vip : price > 500 => discount = 25

-- Properties must hold for every input the stress engine tries.
property discount_bounded : discount <= 25
";

const LOGIC: &str = "\
-- Knights tell the truth; knaves lie. Each statement says what a person says.
-- Run:  tpt-mathica stress <this file> --domain logic
person A, B
A says (A is knave) or (B is knave)
B says A is knave
";

const CRYPTO: &str = "\
-- Toy modular cipher. Calls are juxtaposed: `decrypt (caesar m k) k`.
-- Run:  tpt-mathica stress <this file> --domain crypto
var m, k : nat

def caesar(x, k) = (x + k) % 26
def decrypt(x, k) = (x + 26 - k % 26) % 26

property roundtrip : m < 26 -> decrypt (caesar m k) k = m
";

const THEOREM: &str = "\
// Declarations checked by the kernel: `definition` and `theorem`.
// Run:  tpt-mathica check <this file>
//
// Proofs are term-mode: `refl` proves an equality that holds by computation,
// and `fun x : T, body` introduces a universal. Equalities that need
// induction (such as `forall n : nat, n + 0 = n`) are not provable yet.

definition two : nat := 2

theorem two_is_two : two = 2 := refl
theorem double_two : 2 * 2 = 4 := refl
theorem every_nat_equals_itself : forall n : nat, n = n := fun n : nat, refl
";

/// Each dialect name with its template.
fn template(name: &str) -> Option<&'static str> {
    match name {
        "econ" => Some(ECON),
        "logic" => Some(LOGIC),
        "crypto" => Some(CRYPTO),
        "theorem" => Some(THEOREM),
        _ => None,
    }
}

pub fn cmd_new(args: &[String]) {
    let mut kind: Option<String> = None;
    let mut out: Option<String> = None;
    let mut force = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => {
                let Some(path) = args.get(i + 1) else {
                    eprintln!("--out needs a path");
                    exit(2);
                };
                out = Some(path.clone());
                i += 2;
            }
            "--force" => {
                force = true;
                i += 1;
            }
            other => {
                if kind.is_none() {
                    kind = Some(other.to_string());
                }
                i += 1;
            }
        }
    }
    let Some(kind) = kind else {
        eprintln!("{USAGE}");
        exit(2);
    };
    let Some(text) = template(&kind) else {
        eprintln!("unknown template `{kind}`. {USAGE}");
        exit(2);
    };

    match out {
        None => print!("{text}"),
        Some(path) => {
            // Never overwrite user work without an explicit --force.
            if Path::new(&path).exists() && !force {
                eprintln!("{path} already exists; pass --force to overwrite it");
                exit(1);
            }
            if let Err(e) = std::fs::write(&path, text) {
                eprintln!("cannot write {path}: {e}");
                exit(1);
            }
            println!("wrote {path}");
        }
    }
}
