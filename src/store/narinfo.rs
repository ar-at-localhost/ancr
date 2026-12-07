use std::{
  collections::HashMap,
  fs::{self},
  path::Path,
  process::Command,
  thread,
};

use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};
use serde_json::from_str;

use crate::store::base::{NarCompressionAlgo, store_path_parts};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NarInfo {
  pub ca: Option<String>,
  pub deriver: Option<String>,
  pub nar_hash: String,
  pub nar_size: u64,
  pub references: Vec<String>,
  pub registration_time: u64,
  #[serde(default)]
  pub signatures: Vec<String>,
  pub store_dir: String,
  #[serde(default)]
  pub ultimate: bool,
  pub version: u8,

  pub path: Option<String>,
  pub hash: Option<String>,
  pub compression: Option<NarCompressionAlgo>,
  pub local_store: Option<String>,
}

impl NarInfo {
  fn vm(key: &str) -> String {
    format!("narinfo: {key} is missing.")
  }

  pub fn validate(&self) -> Result<&Self> {
    let s = self;
    s.hash.clone().context(NarInfo::vm("hash"))?;
    s.local_store.clone().context(NarInfo::vm("local_path"))?;
    s.compression.clone().context(NarInfo::vm("compression"))?;
    s.path.clone().context(NarInfo::vm("path"))?;
    Ok(&self)
  }

  pub fn to_str(&self) -> Result<String> {
    let _ = self.validate()?;
    let c = self.compression.clone().unwrap();
    let (cname, cext) = c.extract();

    Ok(format!(
      "StorePath: {}
URL: /store/nar/{}.nar.{cext}
Compression: {cname}
NarHash: {}
NarSize: {}
References: {}
Deriver: {}
{}",
      self.path.clone().unwrap(),
      self.hash.clone().unwrap(),
      self.nar_hash,
      self.nar_size,
      self.references.join(" "),
      self
        .deriver
        .clone()
        .unwrap_or(String::from("unknown-deriver")),
      self
        .signatures
        .iter()
        .map(|s| format!("Sig: {s}"))
        .collect::<Vec<_>>()
        .join("\n")
    ))
  }

  pub fn resolve(
    path: String,
    compression: Option<NarCompressionAlgo>,
    local_store: Option<String>,
  ) -> Result<NarInfo> {
    let cmd = Command::new("nix")
      .arg("path-info")
      .arg("--json")
      .arg("--json-format")
      .arg("2")
      .arg(path.as_str())
      .output()
      .context("Error obtaining path-info.")?;

    if !cmd.status.success() {
      return Err(anyhow!("Error obtaining path info."));
    }

    let cmd_out = String::from_utf8(cmd.stdout)?;
    let path_info = from_str::<NixPathInfo>(cmd_out.as_str())?;
    let info = path_info.info.context("Invalid or missing path info.")?;
    let (name, hash) = store_path_parts(path.clone(), String::from(".narinfo"))
      .context("Invalid path!")
      .unwrap();

    let entry = info
      .get(name.as_str())
      .context("Invalid or missing path info.")?;

    let mut out = entry.clone();
    out.path = Some(path.clone());
    out.hash = Some(hash.clone());
    out.compression = compression;
    out.local_store = local_store;
    return Ok(out);
  }

  pub fn write(&self) {
    let info = self.clone();

    let _ = thread::Builder::new().spawn(move || {
      let s = info.to_str();
      let path = info.path.unwrap().replace(
        info.store_dir.as_str(),
        info
          .local_store
          .expect(NarInfo::vm("local_store").as_str())
          .as_str(),
      );

      match s {
        Ok(cotnents) => {
          let _ = fs::write(
            Path::new(format!("{}.narinfo", path).as_str()),
            cotnents.as_bytes(),
          );
        }
        _ => {}
      }
    });
  }
}

pub type NixNarInfo = HashMap<String, NarInfo>;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct NixPathInfo {
  pub info: Option<NixNarInfo>,
}
