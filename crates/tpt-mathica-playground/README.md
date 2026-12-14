# tpt-mathica-playground

A WebAssembly build of the stress checker, used by the browser playground in
[playground/](../../playground/). The module has no JavaScript glue: the page
allocates memory, passes in a dialect and a spec as UTF-8, and reads back the
report.

- **Package:** `tpt-mathica-playground` (not published, `cdylib` only)
- **Version:** 0.1.0 (see [CHANGELOG.md](CHANGELOG.md))
- **License:** MIT OR Apache-2.0

## Exports

| Export | Purpose |
| --- | --- |
| `tm_alloc(n)` | Allocate `n` bytes for input or output |
| `tm_free(ptr, n)` | Free a buffer from `tm_alloc`, or a result of length `n` |
| `tm_stress(...)` | Run the stress checker on a dialect and spec. Returns a result buffer |

A result buffer is laid out as:

```text
byte 0      status: 0 = all properties hold, 1 = a property fails, 2 = error
bytes 1..5  text length as u32, little endian
bytes 5..   UTF-8 report text (or the error message when status is 2)
```

The page frees a result with `tm_free(ptr, 5 + length)`.

## Imports

The only import is `env.tm_host_random`. The page implements it with
`crypto.getRandomValues`, and randomness goes through `getrandom`'s custom
backend. The module therefore needs no `wasm-bindgen`.

## Limits

The browser is single-threaded, so each property is checked on 20,000 cases
rather than the CLI default of 100,000.

## Building and testing

```sh
cargo build -p tpt-mathica-playground --target wasm32-unknown-unknown --release
node --test playground/test/
```

The native unit tests cover the dispatch: a failing econ spec, a puzzle, an
unknown dialect, and a parse error. CI builds the module and runs the Node tests
against its exports.

## License

Dual licensed under either of [MIT](../../LICENSE-MIT) or [Apache-2.0](../../LICENSE-APACHE), at your option.
