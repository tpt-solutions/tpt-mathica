# tpt-mathica-parser

Lexer and parser for the TPT Mathica surface syntax. It turns source text for
`conjecture`, `theorem`, and `definition` declarations into the abstract syntax
tree used by every other layer.

- **Package:** `tpt-mathica-parser` (library name `tpt_mathica_parser`)
- **Version:** 0.1.0 (see [CHANGELOG.md](CHANGELOG.md))
- **License:** MIT OR Apache-2.0

## Role in the workspace

The parser is the entry point of the pipeline:

```text
source text -> parser (Exp, Decl) -> elaborator (kernel terms) -> kernel
```

It is the lowest layer in the dependency graph. It depends only on `thiserror`,
so it can be used without the kernel. The DSL translator (`tpt-mathica-dsl`),
the Lean translator (`tpt-mathica-lean-interop`), and the elaborator all target
the `Exp` type produced here.

## Modules

| Module | Contents |
| --- | --- |
| `lexer` | `tokenize` and the `Tok` token type |
| `grammar` | `parse_expr` for a single expression and `parse_decls` for a whole source file |
| `ast` | `Exp`, the expression tree, `Decl`, the declaration type, and `BinOp`, the operator type |

The most-used items are re-exported from the crate root: `Exp`, `Decl`,
`BinOp`, `parse_expr`, and `parse_decls`.

## Example

```rust
use tpt_mathica_parser::{parse_decls, parse_expr};

let e = parse_expr("forall n : nat, n + 0 = n").expect("valid expression");

let decls = parse_decls(
    "definition two : nat := 2\ntheorem t : two = 2 := refl",
)
.expect("valid declarations");
```

Parse errors are returned as `Err(String)` with a message that names the
unexpected token. Errors from `parse_decls` also give the line and column of that
token, in the form `line L, column C: message`. Lexer errors give the same
position.

## Surface syntax

- **Declarations:** `conjecture name : type`, `theorem name : type := body`, and `definition name : type := body`.
- **Keywords:** `forall`, `fun`, `and`, `or`, `not`, `true`, `false`, `nat`, and `bool`, plus `theorem`, `definition`, and `conjecture`.
- **Types:** `nat`, `bool`, and `fin` types, and function types.
- **Propositions:** equality, order comparisons, and the propositional connectives.
- **Arithmetic:** the `BinOp` operators.

The parser does no type checking. A syntactically valid declaration can still
be rejected by the elaborator or the kernel. Every `check` result in the CLI
shows the kernel's verdict for each declaration, marked `[OK]` or `[FAIL]`.

## Testing

```sh
cargo test -p tpt-mathica-parser
```

## License

Dual licensed under either of [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
