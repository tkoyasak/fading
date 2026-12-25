use zed_extension_api as zed;

struct HeadlockExtension;

impl zed::Extension for HeadlockExtension {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        _language_server_id: &zed::LanguageServerId,
        worktree: &zed::Worktree,
    ) -> zed::Result<zed::Command> {
        match worktree.which("headlock") {
            Some(path) => Ok(zed::Command::new(path).arg("ls")),
            None => Err("`headlock` bin not found.".to_string()),
        }
    }
}

zed::register_extension!(HeadlockExtension);
