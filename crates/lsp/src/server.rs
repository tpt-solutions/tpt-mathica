use std::collections::HashMap;
use tokio::sync::Mutex;
use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer, LspService, Server};
use crate::analysis::{analyze, Diag, Severity};
use crate::repair::repair;
use crate::util::position_in_range;

pub struct Backend {
    client: Client,
    docs: Mutex<HashMap<Url, String>>,
}

#[tower_lsp::async_trait]
impl LanguageServer for Backend {
    async fn initialize(&self, _: InitializeParams) -> Result<InitializeResult> {
        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
                code_action_provider: Some(CodeActionProviderCapability::Simple(true)),
                ..Default::default()
            },
            server_info: Some(ServerInfo {
                name: "tpt-mathica".to_string(),
                version: Some(env!("CARGO_PKG_VERSION").to_string()),
            }),
        })
    }

    async fn initialized(&self, _: InitializedParams) {
        self.client.log_message(MessageType::INFO, "tpt-mathica LSP initialized").await;
    }

    async fn shutdown(&self) -> Result<()> { Ok(()) }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let uri = params.text_document.uri;
        let text = params.text_document.text;
        self.docs.lock().await.insert(uri.clone(), text.clone());
        self.publish(&uri, &text).await;
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let uri = params.text_document.uri;
        let text = params.content_changes.into_iter().next().map(|c| c.text).unwrap_or_default();
        self.docs.lock().await.insert(uri.clone(), text.clone());
        self.publish(&uri, &text).await;
    }

    async fn hover(&self, params: HoverParams) -> Result<Option<Hover>> {
        let uri = params.text_document_position_params.text_document.uri;
        let docs = self.docs.lock().await;
        let Some(src) = docs.get(&uri) else { return Ok(None); };
        let pos = params.text_document_position_params.position;
        let a = analyze(src);
        for d in &a.decls {
            if position_in_range(&d.range, pos) {
                let mut value = format!("**{}** `{}`\n\n```\n{}\n```", d.kind, d.name, d.statement);
                if !d.goal_view.is_empty() {
                    value.push_str(&format!("\n\n{}", d.goal_view));
                }
                return Ok(Some(Hover {
                    contents: HoverContents::Markup(MarkupContent { kind: MarkupKind::Markdown, value }),
                    range: Some(d.range.clone()),
                }));
            }
        }
        Ok(None)
    }

    async fn code_action(&self, params: CodeActionParams) -> Result<Option<CodeActionResponse>> {
        let uri = params.text_document.uri;
        let docs = self.docs.lock().await;
        let Some(src) = docs.get(&uri) else { return Ok(None); };
        let suggestions = repair(src, None);
        let mut actions = Vec::new();
        for s in suggestions {
            if let Some(fix) = s.fix {
                let edit = WorkspaceEdit {
                    changes: Some(HashMap::from([(uri.clone(), vec![TextEdit { range: s.range.clone(), new_text: fix }])])),
                    ..Default::default()
                };
                actions.push(CodeActionOrCommand::CodeAction(CodeAction {
                    title: format!("Repair `{}` (convert to conjecture)", s.name),
                    kind: Some(CodeActionKind::QUICKFIX),
                    edit: Some(edit),
                    ..Default::default()
                }));
            } else {
                actions.push(CodeActionOrCommand::CodeAction(CodeAction {
                    title: format!("Note: {}", s.message),
                    kind: Some(CodeActionKind::from("info")),
                    ..Default::default()
                }));
            }
        }
        Ok(Some(actions))
    }
}

impl Backend {
    async fn publish(&self, uri: &Url, src: &str) {
        let a = analyze(src);
        let diags = a.diagnostics.iter().map(diagnostic).collect::<Vec<_>>();
        self.client.publish_diagnostics(uri.clone(), diags, None).await;
    }
}

fn diagnostic(d: &Diag) -> Diagnostic {
    Diagnostic {
        range: d.range.clone(),
        severity: Some(match d.severity {
            Severity::Error => DiagnosticSeverity::ERROR,
            Severity::Warning => DiagnosticSeverity::WARNING,
            Severity::Info => DiagnosticSeverity::INFORMATION,
            Severity::Hint => DiagnosticSeverity::HINT,
        }),
        source: Some(d.source.to_string()),
        message: d.message.clone(),
        ..Default::default()
    }
}

pub async fn run_stdio() {
    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();
    let (service, socket) = LspService::new(|client| Backend {
        client,
        docs: Mutex::new(HashMap::new()),
    });
    Server::new(stdin, stdout, socket).serve(service).await;
}
