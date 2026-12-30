use std::path::{Path, PathBuf};

use clap::Args;

use crate::Fail;
use crate::backend::{Backend, EngineKind};
use crate::engine::EngineArgs;

#[derive(Args, Debug, Default)]
pub struct ListArgs {
    /// Config file path (default: auto-discover kazari.config.yaml|.yml|.json in the
    /// working directory); its custom themes and syntax folders are listed too
    #[arg(long, value_name = "PATH")]
    pub config: Option<PathBuf>,

    /// Highlighting backend to list for (overrides the config file's `engine` key; default
    /// irosashi)
    #[arg(long, value_enum)]
    pub engine: Option<EngineKind>,
}

impl ListArgs {
    /// The backend the other commands would build in this folder.
    fn backend(self) -> Result<Backend, Fail> {
        EngineArgs {
            config: self.config,
            engine: self.engine,
            ..Default::default()
        }
        .backend(Path::new("."))
    }
}

pub fn run_themes(args: ListArgs) -> Result<u8, Fail> {
    let mut names = String::new();
    for name in args.backend()?.themes() {
        names.push_str(&name);
        names.push('\n');
    }
    super::print(&names)?;
    Ok(0)
}

pub fn run_languages(args: ListArgs) -> Result<u8, Fail> {
    let mut names = String::new();
    for name in args.backend()?.languages() {
        names.push_str(&name);
        names.push('\n');
    }
    super::print(&names)?;
    Ok(0)
}
