use anyhow::{Context, Result};
use config::{Config, File};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub enum Compression {
  #[default]
  #[serde(rename = "xz")]
  XZ,
}

impl Compression {
  pub fn as_str(&self) -> &'static str {
    match self {
      Compression::XZ => "xz",
    }
  }

  pub fn ext(&self) -> &'static str {
    match self {
      Compression::XZ => "xz",
    }
  }

  pub fn extract(&self) -> (&str, &str) {
    (self.as_str(), self.ext())
  }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct CacheConfig {
  pub store: String,
  pub compression: Compression,
  pub write: Option<bool>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct ServerConfig {
  pub host: String,
  pub port: u16,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct P2PConfig {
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
      .set_default("server.host", "0.0.0.0")?
      .set_default("server.port", 10001)?
      .set_default("cache.compression", Compression::default().as_str())?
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
