use std::path::PathBuf;

use tower_lsp_server::{LspService, Server};

mod backend;
mod code_actions;
mod diagnostics;
mod document;
mod lint;
mod position;

pub fn run() -> std::io::Result<()> {
    tokio::runtime::Runtime::new()?.block_on(serve());
    Ok(())
}

async fn serve() {
    env_logger::init();

    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();

    let home = std::env::var_os("HEADLOCK_HOME").map(PathBuf::from);
    let (service, socket) = LspService::new(|client| backend::Backend::new(client, home));

    Server::new(stdin, stdout, socket).serve(service).await;
}
