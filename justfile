# Common tasks. Install `just` (https://github.com/casey/just) to use them.

# Run the whole workspace test suite.
test:
    cargo test --workspace --no-fail-fast

# Run the golden tests, which execute every documented example.
examples:
    cargo test -p tpt-mathica-cli --test golden

# Report which external provers are installed and reachable.
provers:
    @for p in eprover vampire z3 cvc5; do \
        if command -v "$p" >/dev/null 2>&1; then echo "found   $p"; else echo "missing $p"; fi; \
    done
    @echo "TPT_EPROVER / TPT_VAMPIRE override the lookup."

# Build the CLI and language server in release mode.
release:
    cargo build --release -p tpt-mathica-cli -p tpt-mathica-lsp
