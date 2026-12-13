# tpt-mathica-lsp

The Language Server Protocol backend for TPT Mathica. It reports diagnostics,
shows goal views and hover information, and suggests proof repairs when a
definition changes.

- **Package:** `tpt-mathica-lsp` (library name `tpt_mathica_lsp`)
- **Version:** 0.1.0 (see [CHANGELOG.md](CHANGELOG.md))
- **License:** MIT OR Apache-2.0

## Features

- **Diagnostics.** Parse errors, elaboration errors, and kernel rejections are reported as `Diag` values with a `Severity` of `Error`, `Warning`, `Info`, or `Hint`.
- **Goal state display.** `DeclInfo` carries each declaration's name, kind, statement, and goal view.
- **Hover.** The backend answers hover requests for declarations. The hover handler compiles and is exercised through the server, but it has no direct unit test yet.
- **Proof repair.** After a definition changes, `repair(src, prev_src)` finds theorems that no longer check and blames the changed definition, following dependencies transitively, then returns `RepairSuggestion` values.

## Modules

| Module | Contents |
| --- | --- |
| `analysis` | `analyze`, `Analysis`, `Diag`, `DeclInfo`, `Severity`. Static analysis of a source file |
| `repair` | `repair`, `RepairSuggestion`. Breakage detection and suggested fixes |
| `server` | `Backend`, the `tower-lsp` implementation, and `run_stdio` |
| `util` | Position and range helpers: `offset_to_position`, `position_to_offset`, `position_in_range`, `decl_range_for`, `full_range` |

## Running the server

`run_stdio` serves the Language Server Protocol over stdin and stdout, which is
how editors launch it. The server identifies itself as `tpt-mathica` and reports
the crate version.

Start it from your own launcher by calling `run_stdio`, then point your editor's
language client at that process.

## Example

```rust
use tpt_mathica_lsp::{analyze, repair};

let analysis = analyze(source_text);
for diag in &analysis.diagnostics {
    println!("{:?}: {}", diag.severity, diag.message);
}

let suggestions = repair(new_source, Some(old_source));
```

## Testing

```sh
cargo test -p tpt-mathica-lsp
```

Diagnostics, goal views, and repair are unit-tested. The hover path is the
known gap.

## License

Dual licensed under either of [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
