//! `tpt-mathica-lsp`: the language server over stdio, for editors such as VS Code.
//!
//! The kernel builds deep unary numerals, so the server runs on a thread with a
//! large stack rather than the default main-thread stack.

fn main() {
    let worker = std::thread::Builder::new()
        .stack_size(256 * 1024 * 1024)
        .spawn(|| {
            tokio::runtime::Builder::new_multi_thread()
                .enable_all()
                .build()
                .expect("failed to start the async runtime")
                .block_on(tpt_mathica_lsp::run_stdio());
        })
        .expect("failed to spawn the server thread");
    if worker.join().is_err() {
        std::process::exit(101);
    }
}
