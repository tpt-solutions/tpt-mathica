//! Correct implementation of examples/discount.lean, with no Python needed.
//!
//! Build it, then check it against the spec:
//!   cargo build -p tpt-mathica-cli --example discount_fixed
//!   tpt-mathica bridge examples/discount.lean --fn net \
//!     --exec target/debug/examples/discount_fixed --cases 500
//!
//! The bridge passes qty and price as decimal arguments and reads one integer.

fn main() {
    let args: Vec<u128> = std::env::args()
        .skip(1)
        .map(|s| s.parse().expect("arguments are unsigned integers"))
        .collect();
    let (qty, price) = (args[0], args[1]);
    println!("{}", price * qty - price * qty / 10);
}
