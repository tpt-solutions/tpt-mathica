//! Intentionally wrong implementation of examples/discount.lean, with no Python
//! needed. It applies the bulk discount per unit price instead of to the total,
//! the same bug as examples/discount.py.
//!
//!   cargo build -p tpt-mathica-cli --example discount_buggy
//!   tpt-mathica bridge examples/discount.lean --fn net \
//!     --exec target/debug/examples/discount_buggy --cases 500

fn main() {
    let args: Vec<u128> = std::env::args()
        .skip(1)
        .map(|s| s.parse().expect("arguments are unsigned integers"))
        .collect();
    let (qty, price) = (args[0], args[1]);
    println!("{}", price * qty - (price / 10) * qty);
}
