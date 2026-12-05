mod cfg;

use anyhow::{Context, Result};
use clap::Parser;
use std::{env, fs, path::PathBuf};

#[derive(Parser, Debug)]
#[command(version, about, long_about=None)]
struct Args {
  #[arg(short, long, default_value = "~/.config/ancr.toml")]
  config: String,
}

fn main() -> Result<()> {
  let args = Args::parse();

  let config_path = if args.config.starts_with('~') {
    let home = env::var_os("HOME").expect("Error finding home directory.");
    PathBuf::from(home).join(&args.config[2..])
  } else {
    PathBuf::from(args.config)
  };

  let config_path =
    fs::canonicalize(config_path).expect("Error looking for config, does it exist?");

  let cfg = cfg::Cfg::new(
    config_path
      .to_str()
      .context("Error loading config!")
      .unwrap(),
  )
  .context("Error loading config!")
  .unwrap();

  println!("> ancr");
  println!("> Config: {}", config_path.display());
  println!("> Cache directory: {}", cfg.cache_dir);

  let server = cfg.server.unwrap_or_default();
  let addr = server.addr.unwrap_or("127.0.0.1".to_string());
  let port = server.port.unwrap_or(8080);
  println!("> Server Address: {}", addr);
  println!("> Server Port: {}", port);

  Ok(())
}
