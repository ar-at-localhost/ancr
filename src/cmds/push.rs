use http_body_util::BodyExt;
use std::collections::HashSet;
use tracing::error;

use anyhow::{Context, Result};
use base64::{Engine, engine::general_purpose::STANDARD};
use futures::{StreamExt, TryFutureExt, stream};

use axum::{
  body::Body,
  extract::Request,
  http::{HeaderValue, Method, StatusCode},
};

use hyper_util::{
  client::legacy::{Client, connect::HttpConnector},
  rt::TokioExecutor,
};

use crate::{
  cfg::Cfg,
  cli::PushArgs,
  cmds::base::{Cmd, UploadStatus},
  server::base::{SrvHashes, SrvInfo},
  store::{
    base::{NarCompression, store_path_parts},
    nar::Nar,
    narinfo::NarInfo,
  },
};

pub struct PushCmd {
  alias: String,
  args: PushArgs,
  concurrency: usize,
  compression: NarCompression,
  client: Client<HttpConnector, Body>,
  port: u16,
  store: String,
}

impl PushCmd {
  async fn lock(&self, upstream: &str, info: &NarInfo) -> Result<bool> {
    let status = self
      .client
      .request(
        Request::builder()
          .method(Method::POST)
          .uri(format!("{upstream}/lock"))
          .header(
            "x-ancr-name",
            HeaderValue::from_str(info.name.clone().unwrap().as_str()).unwrap(),
          )
          .body(Body::empty())
          .unwrap(),
      )
      .err_into::<anyhow::Error>()
      .and_then(|r| async move {
        let status = r.status();

        if status.is_success() {
          return Ok(true);
        }

        Ok(false)
      })
      .await?;

    Ok(status)
  }

  async fn push(
    &self,
    upstream_hashes: &HashSet<String>,
    upstream: &str,
    path: &str,
    info: &NarInfo,
  ) -> Result<UploadStatus> {
    let (_, h) =
      store_path_parts(path.to_string(), String::new()).context("Invalid store path.")?;

    if upstream_hashes.contains(&h) {
      return Ok(UploadStatus::Exists);
    }

    let name = info
      .name
      .as_deref()
      .context("Invalid narinfo, name is missing!")?;

    let narinfo = STANDARD.encode(info.to_str()?);

    if !self.lock(upstream, info).await? {
      return Ok(UploadStatus::Exists);
    }

    let nar = Nar::resolve(
      path.to_string(),
      Some(self.compression.clone()),
      Some(self.store.clone()),
    )?;

    let req = Request::builder()
      .method(Method::POST)
      .uri(format!("{upstream}/push"))
      .header("x-ancr-name", HeaderValue::from_str(name)?)
      .header("x-ancr-nar-info", HeaderValue::from_str(&narinfo)?)
      .body(Body::from_stream(nar.stream().context("no nar stream!")?))?;

    let status = self.client.request(req).await?.status();

    match status {
      s if s.is_success() => Ok(UploadStatus::Uploaded),
      StatusCode::CONFLICT => Ok(UploadStatus::Exists),
      s => anyhow::bail!("Upload of {path} failed (status: {s})"),
    }
  }

  async fn resolve_upstream(&self, server: String) -> Result<(String, SrvInfo), anyhow::Error> {
    let info_result = SrvInfo::fetch(self.client.clone(), server.clone());
    if let Ok(info) = info_result.await {
      return Ok((server, info));
    }

    let port = self.port;
    let info = SrvInfo::fetch(self.client.clone(), format!("http://localhost:{port}")).await?;

    let peer = info
      .peers
      .iter()
      .find(|p| p.alias == server.clone())
      .context("Unable to reach any server.")?;

    let addr = format!("http://{}", peer.addr);
    let info = SrvInfo::fetch(self.client.clone(), addr.clone()).await?;
    Ok((addr, info))
  }

  async fn upstream_hashes(&self, server: String) -> Result<HashSet<String>, anyhow::Error> {
    let hashes: SrvHashes = self
      .client
      .request(
        Request::builder()
          .uri(format!("{server}/list"))
          .body(Body::empty())?,
      )
      .err_into::<anyhow::Error>()
      .and_then(|r| async move {
        let status = r.status();

        if !status.is_success() {
          anyhow::bail!("Unable to reach server, it may be temporarily down.");
        }

        Ok::<_, anyhow::Error>(r.into_body())
      })
      .and_then(|b| async move {
        let bytes = b.collect().await?.to_bytes();
        Ok::<_, anyhow::Error>(serde_json::from_slice(&bytes)?)
      })
      .map_err(|e| {
        error!(server, "Fetching list: {e}");
        e
      })
      .await?;

    Ok(hashes.hashes)
  }
}

impl Cmd for PushCmd {
  type Args = PushArgs;

  fn create(cfg: Cfg, args: PushArgs) -> Self {
    PushCmd {
      alias: cfg.p2p.alias,
      args,
      concurrency: cfg.cache.push_concurrency,
      compression: cfg.cache.compression.clone(),
      client: Client::builder(TokioExecutor::new()).build_http(),
      port: cfg.server.port,
      store: cfg.cache.store,
    }
  }

  async fn run(&self) -> Result<&Self> {
    let alias = self.alias.clone();
    let path = self.args.path.clone();
    let port = self.port;
    let local = format!("http://localhost:{port}");

    let mut server = self.args.server.clone().unwrap_or(local.clone());

    if server == alias {
      server = local;
    };

    let (upstream, info) = self.resolve_upstream(server).await?;

    println!("Pushing {} to {}", path, upstream);
    let (_, hash) = store_path_parts(path.clone(), "".to_string())
      .context(format!("Error parsing path {path}"))
      .unwrap();

    let info = NarInfo::resolve(
      hash,
      Some(info.compression.algo),
      Some(info.store),
      !(self.args.nonrecursive.unwrap_or(false)),
      self.args.deps.unwrap_or(false),
    )
    .await?;

    let upstream = upstream.as_str();
    let upstream_hashes = self.upstream_hashes(upstream.to_string()).await?;
    let mut targets = info.refs.clone();
    targets.push((path, info));

    let mut results = stream::iter(targets.iter())
      .map(|(path, info)| async {
        (
          path.clone(),
          self
            .push(&upstream_hashes, upstream, path, info)
            .await
            .unwrap_or(UploadStatus::Failed),
        )
      })
      .buffer_unordered(self.concurrency);

    let (mut failed, mut skipped, mut uploaded) = (0, 0, 0);
    while let Some((path, status)) = results.next().await {
      let sign = match status {
        UploadStatus::Failed => {
          failed += 1;
          '*'
        }
        UploadStatus::Exists => {
          skipped += 1;
          '-'
        }
        UploadStatus::Uploaded => {
          uploaded += 1;
          '+'
        }
      };

      println!("{sign} {path}");
    }

    println!(
      "[DONE]  Uploaded: {}  Errors:  {}  Already Upstream (Skipped):  {}",
      uploaded, failed, skipped
    );

    Ok(self)
  }
}
