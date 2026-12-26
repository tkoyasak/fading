use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use jiff::{ZonedDateTime, civil::Date};
use tower_lsp_server::jsonrpc;
use tower_lsp_server::ls_types::{
    CodeActionKind, CodeActionOptions, CodeActionParams, CodeActionProviderCapability,
    CodeActionResponse, DiagnosticOptions, DiagnosticServerCapabilities,
    DidChangeTextDocumentParams, DidCloseTextDocumentParams, DidOpenTextDocumentParams,
    DidSaveTextDocumentParams, DocumentDiagnosticParams, DocumentDiagnosticReport,
    DocumentDiagnosticReportResult, FullDocumentDiagnosticReport, InitializeParams,
    InitializeResult, PositionEncodingKind, RelatedFullDocumentDiagnosticReport, SaveOptions,
    ServerCapabilities, ServerInfo, TextDocumentSyncCapability, TextDocumentSyncKind,
    TextDocumentSyncOptions, TextDocumentSyncSaveOptions, Uri, WorkspaceFolder,
};
use tower_lsp_server::{Client, LanguageServer};
use tracing::{debug, warn};

use crate::code_actions::{UPDATE_METADATA, is_stamped, update_metadata};
use crate::diagnostics::{DIAGNOSTIC_SOURCE, diagnose};
use crate::document::Document;

#[derive(Debug)]
pub struct Backend {
    _client: Client,
    home: Option<PathBuf>,
    documents: Mutex<HashMap<Uri, Document>>,
}

impl Backend {
    pub fn new(client: Client, home: Option<PathBuf>) -> Self {
        Self {
            _client: client,
            home,
            documents: Mutex::default(),
        }
    }

    fn documents(&self) -> MutexGuard<'_, HashMap<Uri, Document>> {
        self.documents.lock().unwrap()
    }

    /// Whether the client opened `HEADLOCK_HOME` as its only workspace folder.
    fn is_home(&self, folders: &[WorkspaceFolder]) -> bool {
        let (Some(home), [folder]) = (&self.home, folders) else {
            return false;
        };
        folder
            .uri
            .to_file_path()
            .is_some_and(|root| canonical(&root) == canonical(home))
    }
}

impl LanguageServer for Backend {
    async fn initialize(&self, params: InitializeParams) -> jsonrpc::Result<InitializeResult> {
        debug!("headlock-ls initialize.");
        let folders = params.workspace_folders.unwrap_or_default();

        if !self.is_home(&folders) {
            warn!(
                "headlock-ls not activating: HEADLOCK_HOME={:?}, workspace={folders:?}",
                self.home
            );
            return Ok(InitializeResult::default());
        }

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
    }

    async fn shutdown(&self) -> jsonrpc::Result<()> {
        debug!("headlock-ls shutdown.");
        self.documents().clear();
        Ok(())
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let uri = params.text_document.uri;
        debug!("headlock-ls did_open: {}", uri.path());
        let doc = Document {
            text: params.text_document.text,
            edited: false,
        };
        self.documents().insert(uri, doc);
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        let uri = &params.text_document.uri;
        debug!("headlock-ls did_close: {}", uri.path());
        self.documents().remove(uri);
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let uri = params.text_document.uri;
        debug!("headlock-ls did_change: {}", uri.path());

        // Under full sync every change replaces the whole text, so the last one wins.
        let Some(change) = params.content_changes.into_iter().next_back() else {
            return;
        };

        if let Some(doc) = self.documents().get_mut(&uri) {
            doc.text = change.text;
            doc.edited = true;
        }
    }

    async fn did_save(&self, params: DidSaveTextDocumentParams) {
        let uri = params.text_document.uri;
        debug!("headlock-ls did_save: {}", uri.path());

        if let Some(doc) = self.documents().get_mut(&uri)
            && is_stamped(&doc.text, today())
        {
            doc.edited = false;
        }
    }

    async fn diagnostic(
        &self,
        params: DocumentDiagnosticParams,
    ) -> jsonrpc::Result<DocumentDiagnosticReportResult> {
        let uri = &params.text_document.uri;
        debug!("headlock-ls diagnostic: {}", uri.path());

        let items = self
            .documents()
            .get(uri)
            .map(|doc| diagnose(&doc.text, uri))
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

        if params
            .context
            .only
            .is_some_and(|only| !only.iter().any(|kind| includes(kind, &UPDATE_METADATA)))
        {
            return Ok(None);
        }

        let actions = self
            .documents()
            .get(&uri)
            .and_then(|doc| update_metadata(doc, &uri, today()))
            .map(|action| vec![action.into()]);

        Ok(actions)
    }
}

/// Kinds are hierarchical, so `source` also includes `source.updateMetadata`.
fn includes(requested: &CodeActionKind, kind: &CodeActionKind) -> bool {
    kind.as_str()
        .strip_prefix(requested.as_str())
        .is_some_and(|rest| {
            requested == &CodeActionKind::EMPTY || rest.is_empty() || rest.starts_with('.')
        })
}

/// Resolves symlinks and letter case, which a client may spell differently.
fn canonical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

fn today() -> Date {
    ZonedDateTime::now().date()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Serialize, de::DeserializeOwned};
    use serde_json::json;
    use tower::{Service, ServiceExt};
    use tower_lsp_server::LspService;
    use tower_lsp_server::jsonrpc::Request;
    use tower_lsp_server::ls_types::{CodeActionOrCommand, NumberOrString, Position};

    const URI: &str = "file:///home/entries/2026-01.md";
    const VALID: &str = "+++\nid = \"2026-01\"\ncreated = 2026-01-01\nmodified = 2026-01-15\n+++\n";

    /// Drives the server with the messages an editor sends.
    struct Editor {
        service: LspService<Backend>,
        next_id: i64,
    }

    impl Editor {
        fn new(home: Option<&str>) -> Self {
            let home = home.map(PathBuf::from);
            let (service, _) = LspService::new(|client| Backend::new(client, home));
            Self {
                service,
                next_id: 1,
            }
        }

        async fn start() -> Self {
            let mut editor = Self::new(Some("/home"));
            assert!(editor.activates(&["file:///home"]).await);
            editor
        }

        async fn initialize(&mut self, roots: &[&str]) -> InitializeResult {
            let folders: Vec<_> = roots
                .iter()
                .map(|uri| json!({"uri": uri, "name": "workspace"}))
                .collect();
            self.request(
                "initialize",
                json!({"capabilities": {}, "workspaceFolders": folders}),
            )
            .await
        }

        async fn activates(&mut self, roots: &[&str]) -> bool {
            self.initialize(roots).await.server_info.is_some()
        }

        async fn open(&mut self, text: &str) {
            let document =
                json!({"uri": URI, "languageId": "markdown", "version": 1, "text": text});
            self.notify("textDocument/didOpen", json!({"textDocument": document}))
                .await;
        }

        async fn change(&mut self, text: &str) {
            self.notify(
                "textDocument/didChange",
                json!({"textDocument": {"uri": URI, "version": 2}, "contentChanges": [{"text": text}]}),
            )
            .await;
        }

        async fn save(&mut self) {
            self.notify(
                "textDocument/didSave",
                json!({"textDocument": {"uri": URI}}),
            )
            .await;
        }

        async fn close(&mut self) {
            self.notify(
                "textDocument/didClose",
                json!({"textDocument": {"uri": URI}}),
            )
            .await;
        }

        async fn diagnostic_codes(&mut self) -> Vec<String> {
            let report: DocumentDiagnosticReportResult = self
                .request(
                    "textDocument/diagnostic",
                    json!({"textDocument": {"uri": URI}}),
                )
                .await;
            let DocumentDiagnosticReportResult::Report(DocumentDiagnosticReport::Full(report)) =
                report
            else {
                panic!("expected a full report");
            };
            report
                .full_document_diagnostic_report
                .items
                .into_iter()
                .map(|item| match item.code {
                    Some(NumberOrString::String(code)) => code,
                    code => panic!("unexpected code: {code:?}"),
                })
                .collect()
        }

        async fn action_titles(&mut self, only: Option<&[&str]>) -> Vec<String> {
            let mut context = json!({"diagnostics": []});
            if let Some(only) = only {
                context["only"] = json!(only);
            }
            let start = Position::new(0, 0);
            let actions: Option<CodeActionResponse> = self
                .request(
                    "textDocument/codeAction",
                    json!({
                        "textDocument": {"uri": URI},
                        "range": {"start": start, "end": start},
                        "context": context,
                    }),
                )
                .await;
            actions
                .unwrap_or_default()
                .into_iter()
                .map(|action| match action {
                    CodeActionOrCommand::CodeAction(action) => action.title,
                    CodeActionOrCommand::Command(command) => panic!("unexpected {command:?}"),
                })
                .collect()
        }

        async fn request<T: DeserializeOwned>(
            &mut self,
            method: &'static str,
            params: impl Serialize,
        ) -> T {
            let request = Request::build(method)
                .params(json!(params))
                .id(self.next_id)
                .finish();
            self.next_id += 1;
            let response = self.service.ready().await.unwrap().call(request).await;
            let response = response.unwrap().expect("a request gets a response");
            serde_json::from_value(response.result().expect("a result").clone()).unwrap()
        }

        async fn notify(&mut self, method: &'static str, params: impl Serialize) {
            let request = Request::build(method).params(json!(params)).finish();
            let response = self.service.ready().await.unwrap().call(request).await;
            assert!(response.unwrap().is_none());
        }
    }

    #[tokio::test]
    async fn activates_for_any_spelling_of_home() {
        for (home, root) in [
            ("/home", "file:///home"),
            ("/home/", "file:///home"),
            ("/home", "file:///home/"),
            ("/my notes", "file:///my%20notes"),
            ("/日記", "file:///%E6%97%A5%E8%A8%98"),
        ] {
            assert!(
                Editor::new(Some(home)).activates(&[root]).await,
                "{home} {root}"
            );
        }
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn activates_when_home_is_a_symlink() {
        let dir = std::env::temp_dir().join(format!("headlock-ls-{}", std::process::id()));
        let (target, link) = (dir.join("target"), dir.join("link"));
        std::fs::create_dir_all(&target).unwrap();
        std::os::unix::fs::symlink(&target, &link).unwrap();

        let root = Uri::from_file_path(&target).unwrap();
        let active = Editor::new(link.to_str()).activates(&[root.as_str()]).await;

        std::fs::remove_dir_all(&dir).unwrap();
        assert!(active);
    }

    #[tokio::test]
    async fn stays_inactive_outside_home() {
        for (home, roots) in [
            (None, &["file:///home"][..]),
            (Some("/home"), &["file:///other"]),
            (Some("/home"), &["file:///home/entries"]),
            (Some("/home"), &["file:///home", "file:///other"]),
            (Some("/home"), &[]),
        ] {
            assert!(
                !Editor::new(home).activates(roots).await,
                "{home:?} {roots:?}"
            );
        }
    }

    /// Zed advertises only UTF-16, which every client must support.
    #[tokio::test]
    async fn negotiates_utf16_positions_and_full_sync() {
        let result = Editor::new(Some("/home"))
            .initialize(&["file:///home"])
            .await;

        assert_eq!(
            result.capabilities.position_encoding,
            Some(PositionEncodingKind::UTF16)
        );
        let Some(TextDocumentSyncCapability::Options(sync)) =
            result.capabilities.text_document_sync
        else {
            panic!("expected sync options");
        };
        assert_eq!(sync.change, Some(TextDocumentSyncKind::FULL));
    }

    #[tokio::test]
    async fn diagnostics_follow_the_open_text() {
        let mut editor = Editor::start().await;
        assert!(editor.diagnostic_codes().await.is_empty());

        editor.open(VALID).await;
        assert!(editor.diagnostic_codes().await.is_empty());

        editor.change("no frontmatter").await;
        assert_eq!(editor.diagnostic_codes().await, ["missing-frontmatter"]);

        editor.close().await;
        assert!(editor.diagnostic_codes().await.is_empty());
    }

    #[tokio::test]
    async fn update_metadata_is_offered_only_after_an_edit() {
        let mut editor = Editor::start().await;
        editor.open(VALID).await;
        assert!(editor.action_titles(None).await.is_empty());

        editor.change(VALID).await;
        assert_eq!(editor.action_titles(None).await, ["Update metadata"]);
    }

    #[tokio::test]
    async fn saving_an_unstamped_edit_keeps_the_action() {
        let mut editor = Editor::start().await;
        editor.open(VALID).await;
        editor.change(VALID).await;
        editor.save().await;
        assert_eq!(editor.action_titles(None).await, ["Update metadata"]);
    }

    #[tokio::test]
    async fn update_metadata_respects_the_requested_kinds() {
        let mut editor = Editor::start().await;
        editor.open(VALID).await;
        editor.change(VALID).await;

        for (only, offered) in [
            ("", true),
            ("source", true),
            ("source.updateMetadata", true),
            ("source.updateMetadata.headlock", true),
            ("source.update", false),
            ("source.updateMetadata.headlock.other", false),
            ("quickfix", false),
        ] {
            let titles = editor.action_titles(Some(&[only])).await;
            assert_eq!(!titles.is_empty(), offered, "{only}");
        }
    }
}
