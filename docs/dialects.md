# Writing a dialect

A dialect is a surface language for one domain, such as pricing rules, puzzles
or ciphers. Every dialect produces the same `Spec`, and the `dsl`, `stress` and
`bridge` commands work on any `Spec`. So a new dialect costs little when it uses
the existing syntax, and more only when it needs new syntax.

## Two routes

**1. Same syntax, new name.** The `econ` dialect is a wrapper around the shared
parser `parse_core` (in `crates/tpt-mathica-dsl/src/lib.rs`). It has no syntax
of its own:

```rust
// crates/tpt-mathica-dsl/src/econ.rs (the whole file, apart from docs)
impl Dialect for Econ {
    fn name(&self) -> &'static str { "econ" }
    fn parse(&self, src: &str) -> Result<Spec, DslError> {
        parse_core(src, "econ")
    }
}
```

A dialect that only needs the same rules, variables and properties, but a
different name or documented domain, is this same short file.

**2. New syntax.** Write a parser that produces a `Spec`. The `logic` dialect
(`logic.rs`) does this: it reads `person` and `says` lines, and builds the
properties itself. Report syntax errors as `DslError`, which carries a line and
column.

## Steps

1. Add a module under `crates/tpt-mathica-dsl/src/`, following `econ.rs` or
   `logic.rs`.

2. Register it in `dialect()` and `dialect_for_extension()` in
   `crates/tpt-mathica-dsl/src/lib.rs`, and add its name to the list of names
   that function returns.

3. Add a starter template in `crates/tpt-mathica-cli/src/new_cmd.rs`, so that
   `tpt-mathica new <name>` works.

4. Add an example under `examples/`, and a golden test in
   `crates/tpt-mathica-cli/tests/golden.rs` that checks its exit code and output.

5. Add tests in `crates/tpt-mathica-dsl/tests/` for the errors the dialect
   should report.

## What the engines do with a Spec

The stress engine searches the variables for counterexamples to each property,
computes rule targets per input, and reports conflicts (two rules disagree) and
gaps. A dialect does not implement any search. Properties must be statements
the engine can evaluate, and anything it cannot evaluate is reported as not
analysed, which is not the same as holding.

## Conventions

- Comments start with `--`.
- Use `let NAME = ...` for definitions. A bare `NAME = ...` is ambiguous with a
  rule target.
- Results from native evaluation are untrusted. Reports say so, and the kernel
  remains the authority for small witnesses.
