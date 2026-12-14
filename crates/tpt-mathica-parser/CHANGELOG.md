# Changelog

All notable changes to `tpt-mathica-parser` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
this crate follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Lexer (`tokenize`) with the `Tok` token type.
- Expression parser `parse_expr` and declaration parser `parse_decls`.
- AST types `Exp`, `Decl`, and `BinOp`.
- Declarations for `conjecture`, `theorem`, and `definition`.
- Binders, function types, and the propositional connectives.
- Crate metadata: description, README, keywords, and categories.
- Line and column in parse errors, for declarations and for lexer errors. Tokens record their start offset.

### Changed

- `Display` for expressions parenthesises implications, so `A -> X and X -> A` no longer reads ambiguously inside conjunctions.
- `fun x => body` is rejected with a message that binders are written `fun x : T, body`.
