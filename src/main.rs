mod cfg;
mod cli;
mod cmds;
mod consts;
mod p2p;
mod server;
mod store;
mod utils;

use anyhow::{Context, Result};
use clap::Parser;
use std::fs;
use tracing::{Instrument, info_span};

use crate::{
  cli::{Cli, Commands},
  cmds::{base::Cmd, cleanup::CleanupCmd, list_servers::ListServersCmd, push::PushCmd},
  p2p::{P2P, PeerRegistry},
  server::Srv,
  store::init,
  utils::init_logging,
};

#[tokio::main]
async fn main() -> Result<()> {
  let args = Cli::parse();

  let config_path = args.config.as_ref().map(|p| {
    fs::canonicalize(p)
      .ok()
      .and_then(|c| c.to_str().map(String::from))
      .unwrap_or_else(|| p.clone())
  });

  let cfg = cfg::Cfg::new(config_path.as_deref())
    .context("Error loading config!")
    .unwrap();

  init_logging();

  match &args.command {
    Some(command) => match command {
      Commands::Cleanup(args) => {
        let a = args.clone();
        let cmd = CleanupCmd::create(cfg, a);
        let _ = cmd.run().await?;
      }
      Commands::Push(args) => {
        let a = args.clone();
        let cmd = PushCmd::create(cfg, a);
        let _ = cmd.run().await.context("Error pushing...")?;
      }
      Commands::ListServers(args) => {
        let a = args.clone();
        let cmd = ListServersCmd::create(cfg, a);
        let _ = cmd.run().await.context("Error getting servers info...")?;
      }
    },
    _ => {
      _ = init(cfg.cache.store.as_str())?;
      let registry = PeerRegistry::new();
      let p2p_srv = P2P::new(cfg.clone(), registry.clone());
      let http_srv = Srv::new(cfg.clone(), registry.clone());

      let _ = tokio::join!(
        p2p_srv.run().instrument(info_span!("p2p")),
        http_srv.run().instrument(info_span!("http"))
      );
    }
  }

  Ok(())
}
