# Writing a dialect

A dialect is a small language for one domain, such as pricing rules, puzzles
or ciphers. Dialects are parsed into a shared `Spec`, which the `dsl`, `stress`
and `bridge` commands all understand. The three built-in dialects are the best
models: `crates/tpt-mathica-dsl/src/econ.rs`, `logic.rs` and `crypto.rs`.

## What a dialect does

1. Parse a source file into a `Spec` (variables, rules, properties, definitions).
2. Report syntax errors as `DslError`, which carries a line and column.

The stress engine then searches the variables for counterexamples to the
properties, and reports rule conflicts and gaps. A dialect does not need to
implement any search itself.

## Steps

1. Add a module, for example `crates/tpt-mathica-dsl/src/tax.rs`, that defines
   a unit struct and implements `Dialect`:

   ```rust
   pub struct Tax;

   impl Dialect for Tax {
       fn name(&self) -> &'static str {
           "tax"
       }
       fn parse(&self, src: &str) -> Result<Spec, DslError> {
           // Build a Spec from `src`. Copy the structure of econ.rs.
           todo!()
       }
   }
   ```

2. Register it in `dialect()` and `dialect_for_extension()` in
   `crates/tpt-mathica-dsl/src/lib.rs`, and add its name to the list of names
   that function returns.

3. Add a starter template so users can run `tpt-mathica new tax`. The templates
   are constants in `crates/tpt-mathica-cli/src/new_cmd.rs`.

4. Add a golden test in `crates/tpt-mathica-cli/tests/golden.rs` that runs the
   new example and checks the exit code and key output.

5. Add a test file in `crates/tpt-mathica-dsl/tests/` that parses your examples
   and checks the errors your dialect is expected to report.

## Conventions

- Comments start with `--`.
- Use `let NAME = ...` for definitions. A bare `NAME = ...` is ambiguous with a
  rule target.
- Keep properties to statements the stress engine can evaluate. Anything else is
  reported as not analysed, which is not the same as holding.
- Results from native evaluation are untrusted. Reports flag them, and the
  kernel remains the authority for small witnesses.

## Status

A new dialect is not yet covered by a separate guide to its semantics. The
steps above are the ones the built-in dialects follow, and `econ.rs` is the
smallest complete example.
