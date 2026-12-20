use std::{
  collections::HashMap,
  fs,
  path::{Path, PathBuf},
  thread,
  time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail};
use futures::{StreamExt, stream};
use serde::{Deserialize, Serialize};
use serde_json::from_str;
use tokio::fs::read_dir;

use crate::store::base::{NarCompressionAlgo, get_build_deps, store_path_parts};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ContentAddress {
  hash: String,
  method: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NarInfo {
  // source: Nix
  pub ca: Option<ContentAddress>,
  pub compression: Option<NarCompressionAlgo>,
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
  pub url: Option<String>,
  pub version: u8,

  // source: App
  pub hash: Option<String>,
  pub local_store: Option<String>,
  #[serde(default)]
  pub refs: Vec<(String, NarInfo)>,
  pub path: Option<String>,
  pub name: Option<String>,
  #[serde(default)]
  pub upstreams: Vec<String>,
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
    Ok(self)
  }

  pub fn to_str(&self) -> Result<String> {
    let _ = self.validate()?;
    let c = self.compression.clone().unwrap();
    let (cname, cext) = c.extract();

    Ok(format!(
      "StorePath: {}
URL: /store/nar/{}.nar{cext}
Compression: {cname}
NarHash: {}
NarSize: {}
References: {}
RegistrationTime: {}
Deriver: {}
{}",
      self.path.clone().unwrap(),
      self.name.clone().unwrap(),
      self.nar_hash,
      self.nar_size,
      self.references.join(" "),
      self.registration_time,
      self
        .deriver
        .clone()
        .unwrap_or(String::from("unknown-deriver")),
      self
        .signatures
        .iter()
        .map(|s| format!("Sig: {s}\n"))
        .collect::<String>()
    ))
  }

  pub fn from_str(info: String, registration_time: Option<u64>) -> Result<NarInfo> {
    let lines = info.split("\n");
    let rt = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .unwrap_or_default()
      .as_secs();

    let mut info = NarInfo {
      ca: None,
      compression: None,
      deriver: None,
      nar_hash: "".to_string(),
      nar_size: 0,
      references: Vec::new(),
      registration_time: registration_time.unwrap_or(rt),
      signatures: Vec::new(),
      store_dir: "/nix/store".to_string(),
      ultimate: false,
      url: None,
      version: 2,

      hash: None,
      local_store: None,
      name: None,
      path: None,
      refs: Vec::new(),
      upstreams: Vec::new(),
    };

    for line in lines {
      let parts = line.split(":");
      let key = parts.clone().nth(0).unwrap_or("").trim();
      let value = parts.clone().nth(1).unwrap_or("").trim();

      match key {
        "StorePath" => info.store_dir = value.to_string(),
        "Compression" => info.compression = NarCompressionAlgo::from_str(value),
        "Deriver" => info.deriver = Some(value.to_string()),
        "NarHash" => info.nar_hash = value.to_string(),
        "NarSize" => info.nar_size = value.parse().ok().unwrap_or(0),
        "References" => info.references.extend(
          value
            .split_whitespace()
            .map(String::from)
            .collect::<Vec<String>>(),
        ),
        "RegistrationTime" => info.registration_time = value.parse::<u64>().unwrap_or(rt),
        "Sig" => info.signatures.push(value.to_string()),
        "URL" => info.url = Some(value.to_string()),
        _ => {}
      }
    }

    Ok(info)
  }

  pub async fn from_file(path: PathBuf) -> Result<NarInfo, anyhow::Error> {
    let content = tokio::fs::read_to_string(&path).await?;
    let mtime = tokio::fs::metadata(path)
      .await?
      .modified()?
      .duration_since(UNIX_EPOCH)
      .unwrap_or_default()
      .as_secs();

    Self::from_str(content, Some(mtime))
  }

  pub async fn resolve(
    hash: String,
    compression: Option<NarCompressionAlgo>,
    local_store: Option<String>,
    recursive: bool,
    include_build_deps: bool,
  ) -> Result<NarInfo> {
    let pf = format!("{hash}-");
    let mut dir = read_dir("/nix/store").await?;
    let mut name = None;

    while let Some(e) = dir.next_entry().await? {
      if let Ok(f) = e.file_name().into_string()
        && f.starts_with(&pf)
      {
        name = Some(f);
        break;
      }
    }

    let name = name.context("No matching path found!")?;
    let path = format!("/nix/store/{name}");
    let mut cmd = tokio::process::Command::new("nix");

    cmd
      .arg("path-info")
      .arg("--offline")
      .arg("--json")
      .arg("--json-format")
      .arg("2");

    if recursive {
      cmd.arg("--recursive");
    }

    let output = cmd
      .arg(path.as_str())
      .output()
      .await
      .context("failed to spawn 'nix'")?;

    if !output.status.success() {
      bail!(
        "Error obtaining path info: {}",
        String::from_utf8_lossy(&output.stderr).trim()
      );
    }

    let cmd_out = String::from_utf8(output.stdout)?;
    let mut path_info = from_str::<NixPathInfo>(cmd_out.as_str())?;

    let mut entry = path_info
      .info
      .remove(name.as_str())
      .context("Path is not present in nix output!")?
      .with_context(|| format!("{hash} is not valid in local Nix store."))?;

    entry.fill(
      path.clone(),
      name.clone(),
      hash.clone(),
      compression.clone(),
      local_store.clone(),
    );

    if recursive {
      entry.refs = path_info
        .info
        .into_iter()
        .filter_map(|(k, v)| v.map(|n| (k, n)))
        .map(|(k, mut v)| {
          let path = format!("/nix/store/{}", k);
          let (name, hash) = store_path_parts(path.clone(), "".to_string()).unwrap();
          v.fill(
            path.clone(),
            name,
            hash,
            compression.clone(),
            local_store.clone(),
          );
          (path, v)
        })
        .collect();
    }

    if include_build_deps {
      let mut drvs: Vec<String> = entry
        .refs
        .iter()
        .filter_map(|i| {
          if i.0.ends_with(".drv") {
            Some(i.0.clone())
          } else {
            None
          }
        })
        .collect();

      if entry
        .deriver
        .as_deref()
        .is_some_and(|v| v != "unknown-deriver")
      {
        drvs.push(format!("/nix/store/{}", entry.deriver.clone().unwrap()));
      }

      let mut stream = stream::iter(drvs)
        .map(|drv| async move { get_build_deps(drv.to_string()).await })
        // TODO: Manage concurrency
        .buffer_unordered(4);

      while let Some(next) = stream.next().await {
        let next = match next {
          Ok(n) => n,
          Err(_) => {
            continue;
          }
        };

        let infos: Vec<(String, NarInfo)> = next
          .iter()
          .filter_map(|r| {
            let mut info = entry.clone();
            let (name, hash) = store_path_parts(r.to_string(), String::new())
              .unwrap_or((String::new(), String::new()));

            if hash.is_empty() {
              return None;
            }

            info.refs = Vec::new();
            info.fill(
              r.to_string(),
              name,
              hash,
              compression.clone(),
              local_store.clone(),
            );

            Some((r.to_string(), info))
          })
          .collect::<Vec<(String, NarInfo)>>();

        entry.refs.extend(infos);
      }

      entry.refs.extend(Vec::new());
    }

    Ok(entry)
  }

  pub async fn resolve_nar_path(path: PathBuf) -> Result<(String, NarInfo), anyhow::Error> {
    let narinfo = NarInfo::from_file(path).await?;
    let url = narinfo.url.clone().unwrap_or_default();
    anyhow::ensure!(!url.is_empty(), "Narinfo is missing NAR URL");
    Ok((url, narinfo))
  }

  // pub async fn resolve_nar_path_stripped(path: PathBuf) -> Result<String, anyhow::Error> {
  //   let (url, narinfo) = Self::resolve_nar_path(path).await?;
  //   let mut url = url.strip_prefix("/store/nar/").unwrap_or(url.as_str());
  //   url = url
  //     .strip_suffix(narinfo.compression.unwrap_or_default().ext())
  //     .unwrap_or(url);
  //   url = url.strip_suffix(".nar").unwrap_or(url);
  //   Ok(url.to_string())
  // }

  pub fn write(&self) {
    let info = self.clone();

    let _ = thread::Builder::new().spawn(move || {
      let s = info.to_str();
      let msg = NarInfo::vm("local_store");

      let path = info.path.unwrap().replace(
        info.store_dir.as_str(),
        info.local_store.expect(msg.as_str()).as_str(),
      );

      if let Ok(contents) = s {
        let _ = fs::write(
          Path::new(format!("{}.narinfo", path).as_str()),
          contents.as_bytes(),
        );
      }
    });
  }

  fn fill(
    &mut self,
    path: String,
    name: String,
    hash: String,
    compression: Option<NarCompressionAlgo>,
    local_store: Option<String>,
  ) -> &mut NarInfo {
    self.compression = compression;
    self.local_store = local_store;
    self.hash = Some(hash);
    self.name = Some(name);
    self.path = Some(path);

    if self.registration_time == 0 {
      self.registration_time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    }

    self
  }
}

pub type NixNarInfo = HashMap<String, Option<NarInfo>>;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct NixPathInfo {
  pub info: NixNarInfo,
}
