use anyhow::{Context, Result};
use config::{Config, File};
use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ServerConfig {
  pub addr: String,
  pub port: u16,
  pub store: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct P2PConfig {
  pub port: u16,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Cfg {
  pub server: ServerConfig,
  pub p2p: P2PConfig,
}

impl Cfg {
  pub fn new(path: Option<&str>) -> Result<Self> {
    let config_builder =
      Config::builder().add_source(File::with_name("/etc/ancr.toml").required(false));

    let config_builder = if path.is_some() {
      config_builder.add_source(File::with_name(path.unwrap()))
    } else {
      config_builder
    };

    let config_builder = config_builder
      .add_source(
        config::Environment::with_prefix("ANCR")
          .separator("_")
          .list_separator(","),
      )
      .set_default("p2p.port", 10000)?
      .set_default("server.addr", "0.0.0.0")?
      .set_default("server.port", 10001)?
      .set_default("server.store", "/var/lib/ancr/store")?;

    config_builder
      .build()
      .context("Error loading config!")
      .unwrap()
      .try_deserialize()
      .context("Error loading config!")
  }
}
