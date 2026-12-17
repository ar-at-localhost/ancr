use anyhow::{Context, Result};
use base64::{Engine, engine::general_purpose::STANDARD};
use futures::TryFutureExt;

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
  cmds::base::Cmd,
  server::base::SrvInfo,
  store::{
    base::{NarCompression, store_path_parts},
    nar::Nar,
    narinfo::NarInfo,
  },
};

pub struct PushCmd {
  alias: String,
  args: PushArgs,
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

  async fn push(&self, upstream: &str, path: &str, info: &NarInfo) -> Result<()> {
    let narinfo = STANDARD.encode(info.to_str()?);

    let nar = Nar::resolve(
      path.to_string(),
      Some(self.compression.clone()),
      Some(self.store.clone()),
    )?;

    let (status, path) = if self.lock(upstream, info).await? {
      self
        .client
        .request(
          Request::builder()
            .method(Method::POST)
            .uri(format!("{upstream}/push"))
            .header(
              "x-ancr-name",
              HeaderValue::from_str(info.name.clone().unwrap().as_str()).unwrap(),
            )
            .header("x-ancr-nar-info", HeaderValue::from_str(&narinfo).unwrap())
            .body(Body::from_stream(nar.stream().unwrap()))
            .unwrap(),
        )
        .err_into::<anyhow::Error>()
        .and_then(|r| async move {
          let status = r.status();

          if status.is_success() {
            return Ok(("+", path));
          } else if status == StatusCode::CONFLICT {
            return Ok(("~", path));
          }

          anyhow::bail!("Error upload {path} (Status: {status}).")
        })
        .await?
    } else {
      ("~", path)
    };

    println!("{status} {path}");
    Ok(())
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
}

impl Cmd for PushCmd {
  type Args = PushArgs;

  fn create(cfg: Cfg, args: PushArgs) -> Self {
    PushCmd {
      alias: cfg.p2p.alias,
      args,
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

    println!("Pushing to {}", upstream);
    let (_, hash) = store_path_parts(path.clone(), "".to_string()).unwrap();

    let info = NarInfo::resolve(
      hash,
      Some(info.compression.algo),
      Some(info.store),
      !(self.args.nonrecursive.unwrap_or(false)),
    )?;

    let upstream = upstream.as_str();

    for (p, n) in &info.refs {
      self.push(upstream, p.as_str(), n).await?;
    }

    self.push(upstream, &path, &info).await?;
    Ok(self)
  }
}
