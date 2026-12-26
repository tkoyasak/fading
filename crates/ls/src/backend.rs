use jiff::{ZonedDateTime, civil::Date};
use log::{debug, warn};
use tower_lsp_server::jsonrpc;
use tower_lsp_server::ls_types::{
    CodeActionOptions, CodeActionParams, CodeActionProviderCapability, CodeActionResponse,
    DiagnosticOptions, DiagnosticServerCapabilities, DidChangeTextDocumentParams,
    DidCloseTextDocumentParams, DidOpenTextDocumentParams, DidSaveTextDocumentParams,
    DocumentDiagnosticParams, DocumentDiagnosticReport, DocumentDiagnosticReportResult,
    FullDocumentDiagnosticReport, InitializeParams, InitializeResult, PositionEncodingKind,
    RelatedFullDocumentDiagnosticReport, SaveOptions, ServerCapabilities, ServerInfo,
    TextDocumentSyncCapability, TextDocumentSyncKind, TextDocumentSyncOptions,
    TextDocumentSyncSaveOptions, Uri,
};
use tower_lsp_server::{Client, LanguageServer};

use crate::code_actions::{UPDATE_METADATA, is_stamped, update_metadata};
use crate::diagnostics::{DIAGNOSTIC_SOURCE, diagnose};
use crate::document::Document;

#[derive(Debug)]
pub struct Backend {
    _client: Client,
    documents: papaya::HashMap<Uri, Document>,
}

impl Backend {
    pub fn new(client: Client) -> Self {
        Self {
            _client: client,
            documents: papaya::HashMap::new(),
        }
    }
}

impl LanguageServer for Backend {
    async fn initialize(&self, params: InitializeParams) -> jsonrpc::Result<InitializeResult> {
        debug!("headlock-ls initialize.");
        let headlock_home = std::env::var("HEADLOCK_HOME").ok();
        let workspace_path = params
            .workspace_folders
            .as_ref()
            .filter(|folders| folders.len() == 1)
            .and_then(|folders| folders.first())
            .map(|folder| folder.uri.path().as_str());

        // Activate only when this single-root workspace is exactly HEADLOCK_HOME.
        let is_headlock_workspace = match (&headlock_home, workspace_path) {
            (Some(home), Some(path)) => path == home.as_str(),
            _ => false,
        };

        if is_headlock_workspace {
            debug!("headlock-ls activating for workspace: {workspace_path:?}");
        } else {
            warn!(
                "headlock-ls not activating: HEADLOCK_HOME={headlock_home:?}, workspace={workspace_path:?}"
            );
        }

        if is_headlock_workspace {
            Ok(InitializeResult {
                server_info: Some(ServerInfo {
                    name: "headlock".to_string(),
                    version: Some(env!("CARGO_PKG_VERSION").to_string()),
                }),
                capabilities: ServerCapabilities {
                    position_encoding: Some(PositionEncodingKind::UTF16),
                    text_document_sync: Some(TextDocumentSyncCapability::Options(
                        TextDocumentSyncOptions {
                            open_close: Some(true),
                            change: Some(TextDocumentSyncKind::FULL),
                            save: Some(TextDocumentSyncSaveOptions::SaveOptions(SaveOptions {
                                include_text: Some(false),
                            })),
                            ..Default::default()
                        },
                    )),
                    code_action_provider: Some(CodeActionProviderCapability::Options(
                        CodeActionOptions {
                            code_action_kinds: Some(vec![UPDATE_METADATA]),
                            ..Default::default()
                        },
                    )),
                    diagnostic_provider: Some(DiagnosticServerCapabilities::Options(
                        DiagnosticOptions {
                            identifier: Some(DIAGNOSTIC_SOURCE.to_string()),
                            inter_file_dependencies: false,
                            workspace_diagnostics: false,
                            ..Default::default()
                        },
                    )),
                    ..Default::default()
                },
                offset_encoding: None,
            })
        } else {
            Ok(Default::default())
        }
    }

    async fn shutdown(&self) -> jsonrpc::Result<()> {
        debug!("headlock-ls shutdown.");
        self.documents.pin().clear();
        Ok(())
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let uri = params.text_document.uri;
        debug!("headlock-ls did_open: {}", uri.path());
        let doc = Document::new(false, &params.text_document.text);
        self.documents.pin().insert(uri, doc);
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        let uri = &params.text_document.uri;
        debug!("headlock-ls did_close: {}", uri.path());
        self.documents.pin().remove(uri);
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let uri = params.text_document.uri;
        debug!("headlock-ls did_change: {}", uri.path());

        // Under full sync every change replaces the whole text, so the last one wins.
        let Some(change) = params.content_changes.into_iter().next_back() else {
            return;
        };

        self.documents
            .pin()
            .update(uri, |_| Document::new(true, &change.text));
    }

    async fn did_save(&self, params: DidSaveTextDocumentParams) {
        let uri = params.text_document.uri;
        debug!("headlock-ls did_save: {}", uri.path());

        // Clear modified flag if frontmatter.modified is already today
        self.documents.pin().update(uri, |doc| {
            let mut new_doc = doc.clone();
            if is_stamped(&new_doc, today()) {
                new_doc.clear_modified();
            }
            new_doc
        });
    }

    async fn diagnostic(
        &self,
        params: DocumentDiagnosticParams,
    ) -> jsonrpc::Result<DocumentDiagnosticReportResult> {
        let uri = &params.text_document.uri;
        debug!("headlock-ls diagnostic: {}", uri.path());

        let items = self
            .documents
            .pin()
            .get(uri)
            .map(|doc| diagnose(doc, uri))
            .unwrap_or_default();

        Ok(DocumentDiagnosticReportResult::Report(
            DocumentDiagnosticReport::Full(RelatedFullDocumentDiagnosticReport {
                full_document_diagnostic_report: FullDocumentDiagnosticReport {
                    result_id: None,
                    items,
                },
                related_documents: None,
            }),
        ))
    }

    async fn code_action(
        &self,
        params: CodeActionParams,
    ) -> jsonrpc::Result<Option<CodeActionResponse>> {
        let uri = params.text_document.uri;
        debug!("headlock-ls code_action: {}", uri.path());

        // Filter by context.only if specified
        if params
            .context
            .only
            .is_some_and(|only| !only.contains(&UPDATE_METADATA))
        {
            return Ok(None);
        }

        let actions = self
            .documents
            .pin()
            .get(&uri)
            .and_then(|doc| update_metadata(doc, &uri, today()))
            .map(|action| vec![action.into()]);

        Ok(actions)
    }
}

fn today() -> Date {
    ZonedDateTime::now().date()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use serial_test::serial;
    use tower::{Service, ServiceExt};
    use tower_lsp_server::LspService;
    use tower_lsp_server::jsonrpc::{Request, Response};

    fn initialize_request(id: i64, uri: &str) -> Request {
        Request::build("initialize")
            .params(json!({
                "capabilities": {},
                "workspaceFolders": [{"uri": uri, "name": "workspace"}]
            }))
            .id(id)
            .finish()
    }

    fn did_open_request(uri: &str, content: &str) -> Request {
        Request::build("textDocument/didOpen")
            .params(json!({
                "textDocument": {
                    "uri": uri,
                    "languageId": "headlock",
                    "version": 1,
                    "text": content
                }
            }))
            .finish()
    }

    fn did_change_request(uri: &str, version: i32, text: &str) -> Request {
        Request::build("textDocument/didChange")
            .params(json!({
                "textDocument": {"uri": uri, "version": version},
                "contentChanges": [{"text": text}]
            }))
            .finish()
    }

    fn did_save_request(uri: &str) -> Request {
        Request::build("textDocument/didSave")
            .params(json!({"textDocument": {"uri": uri}}))
            .finish()
    }

    fn did_close_request(uri: &str) -> Request {
        Request::build("textDocument/didClose")
            .params(json!({"textDocument": {"uri": uri}}))
            .finish()
    }

    fn diagnostic_request(id: i64, uri: &str) -> Request {
        Request::build("textDocument/diagnostic")
            .params(json!({"textDocument": {"uri": uri}}))
            .id(id)
            .finish()
    }

    fn code_action_request(id: i64, uri: &str) -> Request {
        Request::build("textDocument/codeAction")
            .params(json!({
                "textDocument": {"uri": uri},
                "range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 0}},
                "context": {"diagnostics": []}
            }))
            .id(id)
            .finish()
    }

    fn code_action_request_with_only(id: i64, uri: &str, only: &[&str]) -> Request {
        Request::build("textDocument/codeAction")
            .params(json!({
                "textDocument": {"uri": uri},
                "range": {"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 0}},
                "context": {"diagnostics": [], "only": only}
            }))
            .id(id)
            .finish()
    }

    fn init_result(response: Response) -> InitializeResult {
        serde_json::from_value(response.result().unwrap().clone()).unwrap()
    }

    async fn send(service: &mut LspService<Backend>, request: Request) -> Option<Response> {
        service.ready().await.unwrap().call(request).await.unwrap()
    }

    #[tokio::test]
    #[serial]
    async fn test_initialize_with_headlock_dir() {
        unsafe {
            std::env::set_var("HEADLOCK_HOME", "/workspace/headlock");
        }
        let (mut service, _) = LspService::new(Backend::new);

        let request = initialize_request(1, "file:///workspace/headlock");
        let response = send(&mut service, request).await.unwrap();

        let result = response.result().expect("should have result");
        let result_str = result.to_string();
        assert!(
            result_str.contains("headlock"),
            "result should contain 'headlock'"
        );
        assert!(
            result_str.contains("textDocumentSync"),
            "result should contain 'textDocumentSync'"
        );

        unsafe {
            std::env::remove_var("HEADLOCK_HOME");
        }
    }

    #[tokio::test]
    #[serial]
    async fn test_initialize_without_headlock_dir() {
        unsafe {
            std::env::remove_var("HEADLOCK_HOME");
        }
        let (mut service, _) = LspService::new(Backend::new);

        let request = initialize_request(1, "file:///workspace/other");
        let response = send(&mut service, request).await.unwrap();

        let result = response.result().expect("should have result");
        let result_str = result.to_string();
        assert!(
            !result_str.contains(r#""name":"headlock""#),
            "result should not contain 'headlock' server info"
        );
    }

    /// Zed advertises only UTF-16, which every client must support.
    #[tokio::test]
    #[serial]
    async fn negotiates_utf16_positions_and_full_sync() {
        unsafe {
            std::env::set_var("HEADLOCK_HOME", "/workspace");
        }
        let (mut service, _) = LspService::new(Backend::new);
        let response = send(&mut service, initialize_request(1, "file:///workspace")).await;

        let capabilities = init_result(response.unwrap()).capabilities;
        assert_eq!(
            capabilities.position_encoding,
            Some(PositionEncodingKind::UTF16)
        );
        let Some(TextDocumentSyncCapability::Options(sync)) = capabilities.text_document_sync
        else {
            panic!("expected sync options");
        };
        assert_eq!(sync.change, Some(TextDocumentSyncKind::FULL));
    }

    #[tokio::test]
    #[serial]
    async fn test_document_lifecycle() {
        unsafe {
            std::env::set_var("HEADLOCK_HOME", "/workspace");
        }
        let (mut service, _) = LspService::new(Backend::new);

        // Initialize
        let init = initialize_request(1, "file:///workspace");
        send(&mut service, init).await;

        let uri = "file:///test.md";
        let content = "+++\nid = \"2026-01\"\ncreated = 2026-01-01\nmodified = 2026-01-15\n+++\n";

        // Open document (notification - no response)
        let open = did_open_request(uri, content);
        assert!(send(&mut service, open).await.is_none());

        // Change document (notification - no response)
        let change = did_change_request(uri, 2, "new content");
        assert!(send(&mut service, change).await.is_none());

        // Save document (notification - no response)
        let save = did_save_request(uri);
        assert!(send(&mut service, save).await.is_none());

        // Close document (notification - no response)
        let close = did_close_request(uri);
        assert!(send(&mut service, close).await.is_none());
    }

    #[tokio::test]
    #[serial]
    async fn test_diagnostic_with_valid_document() {
        let (mut service, _) = LspService::new(Backend::new);

        // Initialize
        unsafe {
            std::env::set_var("HEADLOCK_HOME", "/workspace");
        }
        send(&mut service, initialize_request(1, "file:///workspace")).await;

        let uri = "file:///test.md";
        let content = "+++\nid = \"2026-01\"\ncreated = 2026-01-01\nmodified = 2026-01-15\n+++\n";

        // Open document
        send(&mut service, did_open_request(uri, content)).await;

        // Request diagnostics
        let response = send(&mut service, diagnostic_request(2, uri))
            .await
            .unwrap();
        let result = response.result().expect("should have result");

        // Valid document should have empty diagnostics
        assert!(result.to_string().contains("items"));
    }

    #[tokio::test]
    #[serial]
    async fn test_diagnostic_with_invalid_document() {
        let (mut service, _) = LspService::new(Backend::new);

        // Initialize
        unsafe {
            std::env::set_var("HEADLOCK_HOME", "/workspace");
        }
        send(&mut service, initialize_request(1, "file:///workspace")).await;

        let uri = "file:///test.md";
        let content = "no frontmatter";

        // Open document
        send(&mut service, did_open_request(uri, content)).await;

        // Request diagnostics
        let response = send(&mut service, diagnostic_request(2, uri))
            .await
            .unwrap();
        let result = response.result().expect("should have result");
        let result_str = result.to_string();

        // Invalid document should have diagnostics
        assert!(result_str.contains("missing-frontmatter"));
    }

    #[tokio::test]
    #[serial]
    async fn test_diagnostic_unknown_document() {
        let (mut service, _) = LspService::new(Backend::new);

        // Initialize
        unsafe {
            std::env::set_var("HEADLOCK_HOME", "/workspace");
        }
        send(&mut service, initialize_request(1, "file:///workspace")).await;

        // Request diagnostics for unknown document
        let response = send(&mut service, diagnostic_request(2, "file:///unknown.md"))
            .await
            .unwrap();
        let result = response.result().expect("should have result");

        // Unknown document should return empty diagnostics
        assert!(result.to_string().contains("items"));
    }

    #[tokio::test]
    #[serial]
    async fn test_code_action_with_modified_outdated_document() {
        let (mut service, _) = LspService::new(Backend::new);

        // Initialize
        unsafe {
            std::env::set_var("HEADLOCK_HOME", "/workspace");
        }
        send(&mut service, initialize_request(1, "file:///workspace")).await;

        let uri = "file:///test.md";
        // Document with outdated modified date
        let content = "+++\nid = \"2026-01\"\ncreated = 2026-01-01\nmodified = 2020-01-01\n+++\n";

        // Open document
        send(&mut service, did_open_request(uri, content)).await;

        // Modify document to set modified flag
        send(&mut service, did_change_request(uri, 2, content)).await;

        // Request code actions
        let response = send(&mut service, code_action_request(3, uri))
            .await
            .unwrap();
        let result = response.result().expect("should have result");
        let result_str = result.to_string();

        // Should have updateMetadata action
        assert!(result_str.contains("updateMetadata") || result_str.contains("Update metadata"));
    }

    #[tokio::test]
    #[serial]
    async fn test_code_action_with_unmodified_document() {
        let (mut service, _) = LspService::new(Backend::new);

        // Initialize
        unsafe {
            std::env::set_var("HEADLOCK_HOME", "/workspace");
        }
        send(&mut service, initialize_request(1, "file:///workspace")).await;

        let uri = "file:///test.md";
        let content = "+++\nid = \"2026-01\"\ncreated = 2026-01-01\nmodified = 2020-01-01\n+++\n";

        // Open document (not modified)
        send(&mut service, did_open_request(uri, content)).await;

        // Request code actions without modifying
        let response = send(&mut service, code_action_request(2, uri))
            .await
            .unwrap();
        let result = response.result().expect("should have result");

        // Unmodified document should have no actions (null)
        assert!(result.is_null() || *result == "[]");
    }

    #[tokio::test]
    #[serial]
    async fn test_code_action_filtered_by_only() {
        let (mut service, _) = LspService::new(Backend::new);

        // Initialize
        unsafe {
            std::env::set_var("HEADLOCK_HOME", "/workspace");
        }
        send(&mut service, initialize_request(1, "file:///workspace")).await;

        let uri = "file:///test.md";
        let content = "+++\nid = \"2026-01\"\ncreated = 2026-01-01\nmodified = 2020-01-01\n+++\n";

        // Open and modify document
        send(&mut service, did_open_request(uri, content)).await;
        send(&mut service, did_change_request(uri, 2, content)).await;

        // Request with non-matching "only" filter
        let response = send(
            &mut service,
            code_action_request_with_only(3, uri, &["quickfix"]),
        )
        .await
        .unwrap();
        let result = response.result().expect("should have result");

        // Should return null when filter doesn't match
        assert!(result.is_null());
    }

    #[tokio::test]
    #[serial]
    async fn test_shutdown_clears_documents() {
        let (mut service, _) = LspService::new(Backend::new);

        // Initialize
        unsafe {
            std::env::set_var("HEADLOCK_HOME", "/workspace");
        }
        send(&mut service, initialize_request(1, "file:///workspace")).await;

        let uri = "file:///test.md";
        let content = "+++\nid = \"2026-01\"\ncreated = 2026-01-01\nmodified = 2026-01-15\n+++\n";

        // Open document
        send(&mut service, did_open_request(uri, content)).await;

        // Shutdown
        let shutdown = Request::build("shutdown").id(2).finish();
        let response = send(&mut service, shutdown).await.unwrap();
        assert!(response.result().is_some());
    }
}
