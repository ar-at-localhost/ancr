use std::{
  collections::HashMap,
  fs::{self, OpenOptions},
  io::{Cursor, Write},
  path::Path,
  process::Command,
  sync::{
    Arc, Mutex, RwLock,
    atomic::{AtomicUsize, Ordering},
  },
  thread,
};

use anyhow::{Context, Result, anyhow};
use async_compression::tokio::bufread::XzEncoder;
use bytes::Bytes;
use futures::{StreamExt, stream};
use serde::{Deserialize, Serialize};
use serde_json::from_str;
use tokio_util::io::ReaderStream;
use tracing::info;

use crate::{cfg::Compression, store::utils::store_path_parts};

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
  pub compression: Option<Compression>,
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
URL: nar/{}.nar.{cext}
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
    compression: Option<Compression>,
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

pub struct Nar {
  job: Arc<Mutex<NarWriteJob>>,
  pub compression: Option<Compression>,
  pub store_path: String,
  pub local_store: Option<String>,
}

impl Nar {
  pub fn resolve(
    path: String,
    compression: Option<Compression>,
    local_store: Option<String>,
  ) -> Result<Self> {
    let cmd = Command::new("nix")
      .arg("store")
      .arg("dump-path")
      .arg(path.as_str())
      .output()
      .context("Error obtaining path-info.")?;

    if !cmd.status.success() {
      return Err(anyhow!("Error obtaining path info."));
    }

    let bytes: NarWriteStream = match compression.clone().unwrap() {
      Compression::XZ => ReaderStream::new(XzEncoder::new(Cursor::new(cmd.stdout))).boxed(),
    };

    return Ok(Nar {
      compression: compression.clone(),
      job: Arc::new(Mutex::new(NarWriteJob::from_stream(
        format!(
          "{}.nar.{}",
          path.replace("/nix/store", local_store.clone().unwrap().as_str()),
          compression.clone().unwrap().ext()
        ),
        bytes,
      ))),
      local_store,
      store_path: path,
    });
  }

  pub fn stream(&self) -> Option<NarWriteStream> {
    self.job.lock().unwrap().stream()
  }

  pub fn write(&self) -> Result<&NarWriteJob> {
    let result = self.job.lock().unwrap().write();

    if let Err(e) = &result {
      info!("Error writing NAR {:#}.", e);
    }

    result
  }
}

pub type NarWriteStream = futures::stream::BoxStream<'static, std::io::Result<Bytes>>;

pub enum NarWriteStatus {
  Done,
  Failed,
  Pending,
}

pub struct NarWriteJob {
  _stream: Mutex<Option<NarWriteStream>>,
  _bytes: Arc<RwLock<Vec<u8>>>,
  _path: String,
  size: Arc<AtomicUsize>,
  status: Arc<Mutex<NarWriteStatus>>,
  written: Arc<AtomicUsize>,
}

impl NarWriteJob {
  pub fn from_stream(path: String, stream: NarWriteStream) -> Self {
    Self {
      _bytes: Arc::default(),
      _path: path,
      _stream: Mutex::new(Some(stream)),
      size: Arc::new(AtomicUsize::new(0)),
      status: Arc::new(Mutex::new(NarWriteStatus::Pending)),
      written: Arc::new(AtomicUsize::new(0)),
    }
  }

  pub fn stream(&self) -> Option<NarWriteStream> {
    let inner = self._stream.lock().unwrap().take()?;
    let bytes = self._bytes.clone();
    let bytes_end = self._bytes.clone();
    let size = self.size.clone();
    let status = self.status.clone();
    let status_end = self.status.clone();
    let written = self.written.clone();

    Some(
      inner
        .inspect(move |n| {
          match n {
            Ok(b) => {
              bytes.write().unwrap().extend_from_slice(b);
              written.fetch_add(b.len(), Ordering::Relaxed);
            }
            Err(_) => {
              *status.lock().unwrap() = NarWriteStatus::Failed;
            }
          };
        })
        .chain(
          stream::once(async move {
            let mut s = status_end.lock().unwrap();
            size.store(bytes_end.read().unwrap().len(), Ordering::Relaxed);

            if !matches!(*s, NarWriteStatus::Failed) {
              *s = NarWriteStatus::Done;
            }
          })
          .filter_map(|_| async { None::<std::io::Result<Bytes>> }),
        )
        .boxed(),
    )
  }

  pub fn write(&self) -> Result<&Self> {
    let mut written = 0;
    let path = self.path();

    let mut out = OpenOptions::new()
      .write(true)
      .create(true)
      .open(&path)
      .context(format!("Error opening file {path}"))?;

    loop {
      let bytes = self._bytes.clone();

      let (done, failed) = {
        let s = self.status.lock().unwrap();
        (
          matches!(*s, NarWriteStatus::Done),
          matches!(*s, NarWriteStatus::Failed),
        )
      };

      let chunk: Vec<u8> = {
        let buf = bytes.read().unwrap();
        if buf.len() > written {
          buf[written..].to_vec()
        } else {
          Vec::new()
        }
      };

      if !chunk.is_empty() {
        dbg!("Chunk:", chunk.len());
        out.write_all(&chunk)?;
        written += chunk.len();
        continue;
      }

      if failed {
        anyhow::bail!("Stream failed after {written} bytes ({path}).");
      }

      if done {
        break;
      }

      dbg!("Empty Chunk");
      std::thread::sleep(std::time::Duration::from_millis(5));
    }

    out
      .flush()
      .context(format!("Error flushing {path}!"))
      .map(move |_| self)
  }

  pub fn bytes(&self) -> Vec<u8> {
    self._bytes.clone().read().unwrap().to_vec()
  }

  pub fn path(&self) -> String {
    self._path.clone()
  }
}

pub type Nars = Arc<RwLock<HashMap<String, Arc<Nar>>>>;
