mod backup;
mod crypto;
mod flags;
mod ls;
mod new;
mod notify;
mod open;
mod r2;
mod stats;

use flags::*;

pub struct Ctx {
    pub sh: xshell::Shell,
}

impl Ctx {
    fn new() -> anyhow::Result<Self> {
        let sh = xshell::Shell::new()?;
        let home = if cfg!(debug_assertions) {
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures").to_string()
        } else {
            sh.var("HEADLOCK_HOME")?
        };
        let sh = sh.with_current_dir(home);
        Ok(Self { sh })
    }

    pub fn cf_account_id(&self) -> anyhow::Result<String> {
        Ok(self.sh.var("HEADLOCK_CLI_CF_ACCOUNT_ID")?)
    }

    pub fn r2_bucket(&self) -> anyhow::Result<String> {
        Ok(self.sh.var("HEADLOCK_CLI_R2_BUCKET")?)
    }

    pub fn r2_access_key_id(&self) -> anyhow::Result<String> {
        Ok(self.sh.var("HEADLOCK_CLI_R2_ACCESS_KEY_ID")?)
    }

    pub fn r2_secret_access_key(&self) -> anyhow::Result<String> {
        Ok(self.sh.var("HEADLOCK_CLI_R2_SECRET_ACCESS_KEY")?)
    }

    pub fn encryption_key(&self) -> anyhow::Result<String> {
        Ok(self.sh.var("HEADLOCK_CLI_ENCRYPTION_KEY")?)
    }
}

pub trait Cmd {
    fn run(self, ctx: Ctx) -> anyhow::Result<()>;
}

fn cmd_run() -> anyhow::Result<()> {
    let ctx = Ctx::new()?;
    let flags = Hl::from_env()?;
    match flags.subcommand {
        HlCmd::Open(open) => open.run(ctx),
        HlCmd::New(new) => new.run(ctx),
        HlCmd::Stats(stats) => stats.run(ctx),
        HlCmd::Get(get) => get.run(ctx),
        HlCmd::Put(put) => put.run(ctx),
        HlCmd::Notify(notify) => notify.run(ctx),
        HlCmd::Backup(backup) => backup.run(ctx),
        HlCmd::Ls(ls) => ls.run(ctx),
    }
}

fn main() {
    if let Err(err) = cmd_run() {
        eprintln!("error: {err:?}");
        std::process::exit(1);
    }
}
