//! C-ABI entry points for the browser playground (`playground/index.html`).
//!
//! The module has no JavaScript glue. The page allocates memory with
//! `tm_alloc`, copies UTF-8 into it, calls `tm_stress`, and reads back a
//! result buffer laid out as:
//!
//! ```text
//! byte 0      status: 0 = all properties hold, 1 = a property fails, 2 = error
//! bytes 1..5  text length as u32, little endian
//! bytes 5..   UTF-8 report text (or the error message when status is 2)
//! ```
//!
//! The page frees the result with `tm_free(ptr, 5 + length)`.

use tpt_mathica_counterexample::stress::StressOpts;
use tpt_mathica_dsl::{dialect, report::stress_text};

/// Cases per property. The browser is single-threaded, so the search stays
/// well below the CLI default of 100 000.
const BROWSER_CASES: u64 = 20_000;

fn alloc_bytes(n: usize) -> *mut u8 {
    let b: Box<[u8]> = vec![0u8; n.max(1)].into_boxed_slice();
    Box::into_raw(b) as *mut u8
}

/// # Safety
/// `ptr` must come from `tm_alloc(n)` (or a `tm_stress` result of length `n`)
/// and must not be used afterwards.
unsafe fn free_bytes(ptr: *mut u8, n: usize) {
    let slice = std::ptr::slice_from_raw_parts_mut(ptr, n.max(1));
    drop(unsafe { Box::from_raw(slice) });
}

/// Allocate `n` bytes for the host to write into.
#[unsafe(no_mangle)]
pub extern "C" fn tm_alloc(n: usize) -> *mut u8 {
    alloc_bytes(n)
}

/// Free a buffer from `tm_alloc`, or a result from `tm_stress` (length `5 + text length`).
///
/// # Safety
/// `ptr` and `n` must match an earlier allocation and be passed exactly once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tm_free(ptr: *mut u8, n: usize) {
    unsafe { free_bytes(ptr, n) }
}

/// Stress-test the source text `src` written in the dialect `dialect`
/// (`econ`, `logic` or `crypto`). Returns a result buffer; see the module docs.
///
/// # Safety
/// `dialect` and `src` must point to `dialect_len` and `src_len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn tm_stress(
    dialect_ptr: *const u8,
    dialect_len: usize,
    src_ptr: *const u8,
    src_len: usize,
) -> *mut u8 {
    let dialect_name = unsafe { std::slice::from_raw_parts(dialect_ptr, dialect_len) };
    let src = unsafe { std::slice::from_raw_parts(src_ptr, src_len) };
    let (status, text) = run(dialect_name, src);

    let mut buf = Vec::with_capacity(5 + text.len());
    buf.push(status);
    buf.extend_from_slice(&(text.len() as u32).to_le_bytes());
    buf.extend_from_slice(text.as_bytes());
    Box::into_raw(buf.into_boxed_slice()) as *mut u8
}

fn run(dialect_name: &[u8], src: &[u8]) -> (u8, String) {
    let name = match std::str::from_utf8(dialect_name) {
        Ok(n) => n,
        Err(_) => return (2, "dialect name is not UTF-8".to_string()),
    };
    let source = match std::str::from_utf8(src) {
        Ok(s) => s,
        Err(_) => return (2, "source is not UTF-8".to_string()),
    };
    let Some(d) = dialect(name) else {
        return (2, format!("unknown dialect `{name}` (expected econ, logic, or crypto)"));
    };
    let spec = match d.parse(source) {
        Ok(spec) => spec,
        Err(e) => return (2, e.to_string()),
    };
    let opts = StressOpts { cases: BROWSER_CASES, ..StressOpts::default() };
    match stress_text(&spec, &opts) {
        Ok(report) => (if report.failed { 1 } else { 0 }, report.text),
        Err(e) => (2, e),
    }
}

// getrandom (pulled in by proptest) asks for its wasm randomness through this
// symbol, because .cargo/config.toml selects the `custom` backend. The page
// provides `tm_host_random` as an import from module `env`.
#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    fn tm_host_random(ptr: *mut u8, len: usize);
}

/// # Safety
/// Called by getrandom with a writable buffer of `len` bytes.
#[cfg(target_arch = "wasm32")]
#[unsafe(no_mangle)]
pub unsafe extern "Rust" fn __getrandom_v03_custom(
    dest: *mut u8,
    len: usize,
) -> Result<(), getrandom::Error> {
    unsafe { tm_host_random(dest, len) };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::run;

    #[test]
    fn failing_econ_spec_reports_status_one() {
        let src = "var qty, price : nat\n\
                   rule vip : price > 500 => discount = 25\n\
                   property no_overcharge : discount <= price * qty\n";
        let (status, text) = run(b"econ", src.as_bytes());
        assert_eq!(status, 1);
        assert!(text.contains("[FAILS]  no_overcharge"), "{text}");
    }

    #[test]
    fn puzzle_reports_its_solution() {
        let src = "person A, B\nA says (A is knave) or (B is knave)\nB says A is knave\n";
        let (status, text) = run(b"logic", src.as_bytes());
        assert_eq!(status, 0);
        assert!(text.contains("A is a knight, B is a knave"), "{text}");
    }

    #[test]
    fn unknown_dialect_and_parse_errors_are_status_two() {
        assert_eq!(run(b"nope", b"").0, 2);
        let (status, text) = run(b"econ", b"var x : nat\nproperty p : x +\n");
        assert_eq!(status, 2);
        assert!(text.contains("line 2"), "{text}");
    }
}
