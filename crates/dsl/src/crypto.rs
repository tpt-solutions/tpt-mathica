//! `crypto` dialect: toy ciphers over naturals, with functions and modular
//! arithmetic.
//!
//! ```text
//! var m, k : nat
//! def caesar(x, k) = (x + k) % 26
//! def decrypt(x, k) = (x + 26 - k % 26) % 26
//! property roundtrip : decrypt (caesar m k) k = m
//! ```
//!
//! Calls use juxtaposition, as in `decrypt (caesar m k) k`. Calls are expanded
//! before the claim is judged.

use crate::{parse_core, Dialect, DslError, Spec};

pub struct Crypto;

impl Dialect for Crypto {
    fn name(&self) -> &'static str {
        "crypto"
    }

    fn parse(&self, src: &str) -> Result<Spec, DslError> {
        parse_core(src, "crypto")
    }
}
