use clap::{Args, Parser, Subcommand};

#[derive(Parser)]
#[command(version, about, long_about=None)]
#[command(propagate_version = true)]
pub struct Cli {
  #[arg(short, long)]
  pub config: Option<String>,

  #[command(subcommand)]
  pub command: Option<Commands>,
}

#[derive(Subcommand)]
pub enum Commands {
  #[command(visible_alias = "c")]
  /// Cleanup paths on server store
  Cleanup(CleanupArgs),

  #[command(visible_alias = "p")]
  /// Push paths to the server
  Push(PushArgs),

  #[command(visible_alias = "ls")]
  /// List servers
  ListServers(ListServersArgs),
}

#[derive(Args, Clone, Debug)]
pub struct PushArgs {
  /// Push path to the server
  pub path: String,

  #[arg(short = 'I', long)]
  /// Do not push path dependencies recursively
  pub deps: Option<bool>,

  /// Do not push path dependencies recursively
  #[arg(short = 'R', long)]
  pub nonrecursive: Option<bool>,

  /// Server name
  #[arg(short, long)]
  pub server: Option<String>,
}

#[derive(Args, Clone, Debug)]
pub struct CleanupArgs {
  #[arg(short = 'P', long)]
  /// Delete given path on the server
  pub path: Option<String>,

  #[arg(short = 'O', long)]
  /// Delete path older than given timespan
  pub paths_older_than: Option<String>,

  #[arg(short = 'r', long)]
  /// Delete paths recursively.
  /// Applicable for -P only
  pub recursive: Option<bool>,

  #[arg(short = 's', long)]
  /// Server name
  pub server: Option<String>,

  #[arg(short = 'Y', long)]
  /// Assume yes (do not confirm)
  pub yes: Option<bool>,
}

#[derive(Args, Clone, Debug)]
pub struct ListServersArgs {
  /// Server name
  #[arg(short, long)]
  pub server: Option<String>,

  /// output JSON instead
  #[arg(short, long)]
  pub json: Option<bool>,
}
