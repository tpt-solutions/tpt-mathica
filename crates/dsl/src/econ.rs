//! `econ` dialect: pricing, discount, and budget rules over naturals.
//!
//! ```text
//! var qty, price : nat
//! rule bulk : qty >= 10 => discount = 10
//! rule vip  : price > 500 => discount = 25
//! property no_overcharge : discount <= price * qty
//! ```
//!
//! Each rule sets a target when its guard holds. A target with no applicable
//! rule is `0`. The stress engine computes targets per input before it
//! judges a property.

use crate::{parse_core, Dialect, DslError, Spec};

pub struct Econ;

impl Dialect for Econ {
    fn name(&self) -> &'static str {
        "econ"
    }

    fn parse(&self, src: &str) -> Result<Spec, DslError> {
        parse_core(src, "econ")
    }
}
