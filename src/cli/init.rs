use crate::app::shell::ShellType;
use clap::Args;
use clap::builder::{PathBufValueParser, TypedValueParser};
use std::path::PathBuf;

fn init_path() -> impl TypedValueParser<Value = PathBuf> {
    // Anchor paths before generating the script, even for missing files and symlinks.
    PathBufValueParser::new().try_map(std::path::absolute)
}

#[derive(Args)]
pub struct InitCommand {
    /// Shell type
    #[arg(value_enum, ignore_case = true)]
    pub shell: ShellType,

    /// Custom location of the alias catalog file
    #[arg(long, value_parser = init_path())]
    pub catalog: Option<PathBuf>,

    /// Custom location of the aliasmgr configuration file
    #[arg(long, value_parser = init_path())]
    pub config: Option<PathBuf>,

    /// Do not synchronize aliases automatically before each prompt
    #[arg(long, default_value_t = false)]
    pub no_auto_sync: bool,
}
