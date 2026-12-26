mod backup;
mod flags;
mod ls;
mod new;
mod notify;
mod open;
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
