use async_compression::Level;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub enum NarCompressionAlgo {
  #[default]
  #[serde(rename = "xz")]
  XZ,
}

impl NarCompressionAlgo {
  pub fn as_str(&self) -> &'static str {
    match self {
      NarCompressionAlgo::XZ => "xz",
    }
  }

  pub fn ext(&self) -> &'static str {
    match self {
      NarCompressionAlgo::XZ => ".xz",
    }
  }

  pub fn extract(&self) -> (&str, &str) {
    (self.as_str(), self.ext())
  }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub enum NarCompressionLevel {
  #[default]
  #[serde(rename = "best")]
  Best,

  #[serde(rename = "fastest")]
  Fastest,
}

impl NarCompressionLevel {
  pub fn as_str(&self) -> &'static str {
    match self {
      NarCompressionLevel::Best => "best",
      NarCompressionLevel::Fastest => "fastest",
    }
  }

  pub fn to_async_compression_level(&self) -> Level {
    match self {
      NarCompressionLevel::Best => Level::Best,
      NarCompressionLevel::Fastest => Level::Fastest,
    }
  }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct NarCompression {
  pub algo: NarCompressionAlgo,
  pub level: NarCompressionLevel,
}

impl NarCompression {
  pub fn algorithm(&self) -> &'static str {
    self.algo.as_str()
  }

  pub fn ext(&self) -> &'static str {
    self.algo.ext()
  }
}

pub fn store_path_parts(path: String, ext: String) -> Option<(String, String)> {
  const ALPHA_NUMERIC: &str = "0123456789abcdefghijklmnopqrstuvwxyz";
  let p = path.as_str();

  let segment = p.strip_prefix("/nix/store/").unwrap_or(p);
  let fullname = segment.strip_suffix(ext.as_str()).unwrap_or(segment);
  let hash = fullname.split('-').nth(0).unwrap_or("");
  let name = fullname.split('-').nth(1).unwrap_or("");

  if name.len() >= 1 && hash.len() == 32 && hash.chars().all(|c| ALPHA_NUMERIC.contains(c)) {
    Some((String::from(fullname), String::from(hash)))
  } else {
    None
  }
}
