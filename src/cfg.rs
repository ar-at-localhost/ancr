use config::{Config, ConfigError, File};
use serde::Deserialize;

#[derive(Debug, Deserialize, Default)]
pub struct ServerConfig {
  pub addr: Option<String>,
  pub port: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct Cfg {
  pub cache_dir: String,
  pub server: Option<ServerConfig>,
}

impl Cfg {
  pub fn new(path: &str) -> Result<Self, ConfigError> {
    let config = Config::builder()
      .add_source(File::with_name(path))
      .add_source(
        config::Environment::with_prefix("ANCR")
          .separator("_")
          .list_separator(","),
      )
      .build()
      .unwrap();

    config.try_deserialize()
  }
}
