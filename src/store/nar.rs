use std::{
  collections::HashMap,
  fs::{self, OpenOptions, create_dir_all},
  io::{Cursor, Write},
  path::Path,
  sync::{
    Arc, Mutex, RwLock,
    atomic::{AtomicBool, AtomicUsize, Ordering},
  },
  task::Poll,
  time::Duration,
};

use anyhow::{Context, Result};
use async_compression::tokio::bufread::XzEncoder;
use bytes::Bytes;
use futures::{StreamExt, TryStreamExt, io, stream};
use tokio_util::io::ReaderStream;
use tracing::{error, info};

use crate::store::base::{NarCompression, NarCompressionAlgo};

pub struct Nar {
  pub job: Arc<NarWriteJob>,
  pub job_streamed: Arc<AtomicBool>,
}

impl Nar {
  pub fn resolve(
    store_path: String,
    compression: Option<NarCompression>,
    local_store: Option<String>,
  ) -> Result<Self> {
    let sp = store_path.clone();
    let compression = compression.clone().unwrap();
    let level = compression.level.clone();

    let status = std::process::Command::new("nix")
      .args(["path-info", "--offline", store_path.as_str()])
      .stdout(std::process::Stdio::null())
      .stderr(std::process::Stdio::null())
      .status()?;

    if !status.success() {
      return Err(io::Error::other(format!("store path not available: {store_path}")).into());
    }

    let bytes: NarWriteStream = match compression.algo {
      NarCompressionAlgo::XZ => stream::once(async move {
        let cmd = tokio::process::Command::new("nix")
          .arg("store")
          .arg("dump-path")
          .arg("--offline")
          .arg(sp.as_str())
          .output()
          .await?;

        if !cmd.status.success() {
          return Err(io::Error::other(format!("Error resolving NAR {sp}.")));
        }

        Ok(ReaderStream::new(XzEncoder::with_quality(
          Cursor::new(cmd.stdout),
          level.to_async_compression_level(),
        )))
      })
      .try_flatten()
      .boxed(),
    };

    Ok(Nar {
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
      job_streamed: Arc::new(AtomicBool::new(false)),
    })
  }

  pub fn stream(&self) -> Option<NarWriteStream> {
    if self.job_streamed.swap(true, Ordering::Acquire) {
      return Some(self.job.stream_new());
    }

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
    let path = self._path.clone();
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
        Err(e) => {
          *status.lock().unwrap() = NarWriteStatus::Failed;
          let bytes = written.clone().load(Ordering::Relaxed);

          error!(
            path,
            "Error streaming nar after writing {bytes} bytes, {:?}", e
          );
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

  pub fn stream_new(&self) -> NarWriteStream {
    const MAX_CHUNK: usize = 64 * 1024;
    let bytes = self._bytes.clone();
    let status = self.status.clone();

    let stream = stream::unfold(
      (bytes, status, 0usize, false),
      |(bytes, status, mut pos, term)| async move {
        if term {
          return None;
        }

        loop {
          let (done, failed) = {
            let s = status.lock().unwrap();
            (
              matches!(*s, NarWriteStatus::Done),
              matches!(*s, NarWriteStatus::Failed),
            )
          };

          let chunk = {
            let buf = bytes.read().unwrap();
            if buf.len() > pos {
              let end = buf.len().min(pos + MAX_CHUNK);
              Some(Bytes::copy_from_slice(&buf[pos..end]))
            } else {
              None
            }
          };

          if let Some(chunk) = chunk {
            pos += chunk.len();
            return Some((Ok(chunk), (bytes, status, pos, false)));
          }

          if failed {
            let err = io::Error::other(format!("Stream failed after {pos} bytes"));
            return Some((Err(err), (bytes, status, pos, true)));
          }

          if done {
            return None;
          }

          tokio::time::sleep(Duration::from_millis(5)).await
        }
      },
    );

    Box::pin(stream)
  }

  pub fn write(&self) -> Result<&Self> {
    let mut written = 0;
    let path = self.path();
    let tmp_path = format!("{path}.tmp");

    let p = Path::new(&path);
    if let Some(parent) = p.parent() {
      create_dir_all(parent).context(format!("Error creating dir {}", parent.display()))?;
    }

    let mut out = OpenOptions::new()
      .write(true)
      .create_new(true)
      .truncate(true)
      .open(&tmp_path)
      .context(format!("Error opening file {tmp_path}"))?;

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
        anyhow::bail!("Stream failed after {written} bytes ({tmp_path}).");
      }

      if done {
        break;
      }

      std::thread::sleep(std::time::Duration::from_millis(5));
    }

    out.flush().context(format!("Error flushing {tmp_path}!"))?;

    fs::rename(&tmp_path, &path)
      .context(format!("Error renaming {tmp_path} to {path}"))
      .map(move |_| {
        tracing::info!(path, "created nar:");
        self
      })
  }

  pub fn path(&self) -> String {
    self._path.clone()
  }
}

pub type Nars = Arc<RwLock<HashMap<String, Arc<Nar>>>>;
