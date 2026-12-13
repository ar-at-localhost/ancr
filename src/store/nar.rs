use std::{
  collections::HashMap,
  fs::{OpenOptions, create_dir_all},
  io::{Cursor, Write},
  path::Path,
  process::Command,
  sync::{
    Arc, Mutex, RwLock,
    atomic::{AtomicUsize, Ordering},
  },
  task::Poll,
};

use anyhow::{Context, Result, bail};
use async_compression::tokio::bufread::XzEncoder;
use bytes::Bytes;
use futures::{StreamExt, stream};
use tokio_util::io::ReaderStream;
use tracing::info;

use crate::store::base::{NarCompression, NarCompressionAlgo};

pub struct Nar {
  pub job: Arc<NarWriteJob>,
  pub compression: Option<NarCompression>,
  pub store_path: String,
  pub local_store: Option<String>,
}

impl Nar {
  pub fn resolve(
    store_path: String,
    compression: Option<NarCompression>,
    local_store: Option<String>,
  ) -> Result<Self> {
    let cmd = Command::new("nix")
      .arg("store")
      .arg("dump-path")
      .arg("--offline")
      .arg(store_path.as_str())
      .output()
      .context("Error obtaining path-info.")?;

    if !cmd.status.success() {
      bail!("Error resolving NAR {store_path}.");
    }

    let compression = compression.clone().unwrap();

    let bytes: NarWriteStream = match compression.algo {
      NarCompressionAlgo::XZ => ReaderStream::new(XzEncoder::with_quality(
        Cursor::new(cmd.stdout),
        compression.level.to_async_compression_level(),
      ))
      .boxed(),
    };

    Ok(Nar {
      compression: Some(compression.clone()),
      job: Arc::new(NarWriteJob::from_stream(
        bytes,
        format!(
          "{}.nar{}",
          store_path.replace(
            "/nix/store",
            format!("{}/nar", local_store.clone().unwrap()).as_str()
          ),
          compression.clone().ext()
        ),
      )),
      local_store,
      store_path,
    })
  }

  pub fn stream(&self) -> Option<NarWriteStream> {
    self.job.stream()
  }

  pub fn write(&self) -> Result<&NarWriteJob> {
    let result = self.job.write();

    if let Err(e) = &result {
      info!("Error writing NAR {:#}.", e);
    }

    result
  }
}

pub type NarWriteStream = futures::stream::BoxStream<'static, std::io::Result<Bytes>>;

#[derive(Clone, Debug)]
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
  pub fn from_stream(stream: NarWriteStream, dest: String) -> Self {
    Self {
      _bytes: Arc::default(),
      _path: dest,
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

    let mut inner = inner.inspect(move |n| {
      match n {
        Ok(b) => {
          bytes.write().unwrap().extend_from_slice(b);
          written.fetch_add(b.len(), Ordering::Relaxed);
        }
        Err(_) => {
          *status.lock().unwrap() = NarWriteStatus::Failed;
        }
      };
    });

    let mut finalized = false;

    Some(
      stream::poll_fn(move |cx| match inner.poll_next_unpin(cx) {
        Poll::Ready(None) => {
          if finalized {
            return Poll::Ready(None);
          }

          finalized = true;
          let mut s = status_end.lock().unwrap();
          size.store(bytes_end.read().unwrap().len(), Ordering::Relaxed);

          if !matches!(*s, NarWriteStatus::Failed) {
            *s = NarWriteStatus::Done;
          }

          Poll::Ready(None)
        }

        other => other,
      })
      .boxed(),
    )
  }

  pub fn write(&self) -> Result<&Self> {
    let mut written = 0;
    let path = self.path();

    let p = Path::new(&path);
    if let Some(parent) = p.parent() {
      create_dir_all(parent).context(format!("Error creating dir {}", parent.display()))?;
    }

    let mut out = OpenOptions::new()
      .write(true)
      .create_new(true)
      .truncate(true)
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
