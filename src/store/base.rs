use std::collections::HashSet;

use anyhow::Result;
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

  pub fn from_str(value: &str) -> Option<NarCompressionAlgo> {
    match value {
      "xz" => Some(NarCompressionAlgo::XZ),
      _ => None,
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

const NIX32: &[u8] = b"0123456789abcdfghijklmnpqrsvwxyz";

pub fn valid_name(n: &str) -> bool {
  !n.is_empty()
    && n.len() <= 255
    && !n.starts_with('.')
    && n
      .bytes()
      .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'=' | b'+'))
}

// pub fn valid_hash(hash: &str) -> bool {
//   hash.len() == 32 && hash.bytes().all(|b| NIX32.contains(&b))
// }

pub fn store_path_parts(path: String, ext: String) -> Option<(String, String)> {
  let p = path.as_str();

  let segment = p.strip_prefix("/nix/store/").unwrap_or(p);
  let fullname = segment.strip_suffix(ext.as_str()).unwrap_or(segment);
  let (hash, name) = fullname.split_once('-')?;

  if hash.len() == 32 && hash.bytes().all(|b| NIX32.contains(&b)) && valid_name(name) {
    Some((String::from(fullname), String::from(hash)))
  } else {
    None
  }
}

pub async fn get_build_deps(drv: String) -> Result<HashSet<String>> {
  let _ = tokio::fs::try_exists(&drv).await?;

  let out = tokio::process::Command::new("nix-store")
    .args(["-q", "-R", "--include-outputs", drv.as_str()])
    .output()
    .await?;

  anyhow::ensure!(
    out.status.success(),
    "`nix-store -qR --include-outputs {drv}` failed: {}",
    String::from_utf8_lossy(&out.stderr)
  );

  Ok(
    String::from_utf8(out.stdout)?
      .lines()
      .filter(|p| !p.is_empty() && !p.ends_with(".drv"))
      .map(str::to_owned)
      .collect(),
  )
}
