use anyhow::{Context, Result};
use config::{Config, File};
use serde::Deserialize;

use crate::store::base::{NarCompression, NarCompressionAlgo, NarCompressionLevel};

#[derive(Clone, Debug, Default, Deserialize)]
pub struct CacheConfig {
  pub compression: NarCompression,
  pub push_concurrency: usize,
  pub store: String,
  pub write: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ServerConfig {
  pub host: String,
  pub port: u16,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct P2PConfig {
  pub alias: String,
  pub port: u16,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Cfg {
  pub cache: CacheConfig,
  pub server: ServerConfig,
  pub p2p: P2PConfig,
}

impl Cfg {
  pub fn new(path: Option<&str>) -> Result<Self> {
    let config_builder =
      Config::builder().add_source(File::with_name("/etc/ancr.toml").required(false));

    let config_builder = if let Some(p) = path {
      config_builder.add_source(File::with_name(p))
    } else {
      config_builder
    };

    let config_builder = config_builder
      .add_source(
        config::Environment::with_prefix("ANCR")
          .separator("_")
          .list_separator(","),
      )
      .set_default("p2p.alias", "".to_string())?
      .set_default("p2p.port", 10000)?
      .set_default("server.host", "0.0.0.0")?
      .set_default("server.port", 10001)?
      .set_default("cache.push_concurrency", 1)?
      .set_default(
        "cache.compression.algo",
        NarCompressionAlgo::default().as_str(),
      )?
      .set_default(
        "cache.compression.level",
        NarCompressionLevel::default().as_str(),
      )?
      .set_default("cache.store", "/var/lib/ancr/store")?
      .set_default("cache.write", true)?;

    config_builder
      .build()
      .context("Error loading config!")
      .unwrap()
      .try_deserialize()
      .context("Error loading config!")
  }
}
