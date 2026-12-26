use anyhow::{Result, ensure};
use xshell::cmd;

use crate::{Backup, Cmd, Ctx};

// Embedded, not looked up on disk: secretspec searches upward from the current
// directory, and `hl` runs outside this repository.
const SECRETSPEC_MANIFEST: &str = include_str!("../../../secretspec.toml");

impl Cmd for Backup {
    fn run(self, ctx: Ctx) -> Result<()> {
        ensure!(
            !cfg!(debug_assertions),
            "Debug builds would back up the fixtures as the latest snapshot; use a release build"
        );
        let sh = ctx.sh;

        let temp = sh.create_temp_dir()?;
        let manifest = temp.path().join("secretspec.toml");
        sh.write_file(&manifest, SECRETSPEC_MANIFEST)?;

        cmd!(
            sh,
            "secretspec run --file {manifest} --profile default -- restic backup ."
        )
        .run_echo()?;
        // Not `--keep-last 1`: a snapshot of a damaged journal would then delete
        // the only good one.
        cmd!(
            sh,
            "secretspec run --file {manifest} --profile default -- restic forget --keep-daily 7 --keep-weekly 5 --keep-monthly 12 --prune"
        )
        .run_echo()?;
        cmd!(
            sh,
            "secretspec run --file {manifest} --profile default -- restic check --read-data"
        )
        .run_echo()?;
        Ok(())
    }
}
