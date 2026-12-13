# TPT Mathica for VS Code

Language support for `.tpt` files: diagnostics, hover and goal views, and proof
repair suggestions, provided by the `tpt-mathica-lsp` language server.

## Setup

1. Build or install the server from the repository root:

   ```sh
   cargo install --path crates/tpt-mathica-lsp
   ```

2. Build the extension:

   ```sh
   cd editors/vscode
   npm install
   npm run build
   ```

3. Load it in VS Code with "Developer: Install Extension from Location" and
   choose this folder, or package it with `vsce package`.

If `tpt-mathica-lsp` is not on your `PATH`, set `tpt-mathica.serverPath` to its
full path.

## Status

The client starts the server over stdio and reports a clear error if it cannot
start. The syntax highlighting is a first pass based on the keywords in
`docs/grammar.md`. It has not been tested in an interactive VS Code session yet.
