# tpt-mathica-database

The knowledge base for TPT Mathica. It stores theorems, definitions, proofs,
counterexamples, failed proof attempts, dependencies, tags, notation, examples,
and formalization metadata in SQLite.

- **Package:** `tpt-mathica-database` (library name `tpt_mathica_database`)
- **Version:** 0.1.0 (see [CHANGELOG.md](CHANGELOG.md))
- **License:** MIT OR Apache-2.0

## Design

The crate is deliberately storage-only. It does **not** depend on the parser or
the kernel, so any layer (CLI, LSP, conjecture engine) can use it without
creating a dependency cycle. Higher layers serialize their AST and term forms
to text or `serde_json` before persisting them.

Dependencies: `rusqlite` (with the `bundled` feature, so no system SQLite is
required), `serde`, `serde_json`, and `thiserror`.

## Schema

| Type | Purpose |
| --- | --- |
| `Object` | A stored definition, theorem, axiom, or other declaration. `ObjectKind` classifies it |
| `Proof` | A proof for an object. `ProofMethod` records how it was obtained |
| `Counterexample` | A witness that falsifies a conjecture |
| `FailedAttempt` | A record of a proof or search that did not succeed, so it is not repeated blindly |
| `Db` | The handle to the database, with the storage and query methods |
| `DatabaseError` | Errors from storage and serialization |

Dependencies between objects, tags, notation, examples, and formalization
metadata are stored alongside them.

## Opening a database

`Db::open(path)` opens or creates a database file. `Db::in_memory()` opens a
temporary in-memory database with the schema already initialized, which is what
the tests and ephemeral sessions use.

`Db` exposes methods grouped by table, for example:

- Objects: `insert_object`, `get_object`, `list_objects`.
- Proofs: `insert_proof`, `proofs_for`.
- Counterexamples: `insert_counterexample`, `counterexamples_for`.
- Failed attempts: `insert_failed_attempt`, `failed_attempts_for`.
- Dependencies: `insert_dependency`, `dependencies_of`, `dependents_of`.
- Tags and notation: `tag_object`, `tags_of`, `insert_notation`, `list_notation`.
- Metadata: `set_metadata`, `get_metadata`, `set_metadata_json`.

Check `src/lib.rs` for the exact signatures.

## Example

```rust
use std::path::Path;
use tpt_mathica_database::Db;

let db = Db::open(Path::new("mathica.sqlite"))?;
for object in db.list_objects()? {
    println!("{:?}", object);
}
```

The `cli` and `lsp` crates list this crate as a dependency, but they do not yet
call it, so nothing is persisted by their commands today.

## Testing

```sh
cargo test -p tpt-mathica-database
```

The tests use `Db::in_memory()`, so they do not write files.

## License

Dual licensed under either of [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
