import * as vscode from "vscode";
import { LanguageClient, LanguageClientOptions, ServerOptions, TransportKind } from "vscode-languageclient/node";

let client: LanguageClient | undefined;

export function activate(_context: vscode.ExtensionContext): void {
    const config = vscode.workspace.getConfiguration("tpt-mathica");
    const command = config.get<string>("serverPath", "tpt-mathica-lsp");

    // The server speaks LSP over stdio. Failing to start is reported, not silent.
    const serverOptions: ServerOptions = { command, args: [], transport: TransportKind.stdio };
    const clientOptions: LanguageClientOptions = {
        documentSelector: [{ scheme: "file", language: "tpt-mathica" }],
    };

    client = new LanguageClient("tpt-mathica", "TPT Mathica", serverOptions, clientOptions);
    client.start().catch((err: unknown) => {
        const msg = err instanceof Error ? err.message : String(err);
        vscode.window.showErrorMessage(
            `TPT Mathica: could not start "${command}". Install tpt-mathica-lsp or set tpt-mathica.serverPath. (${msg})`
        );
    });
}

export function deactivate(): Thenable<void> | undefined {
    return client?.stop();
}
