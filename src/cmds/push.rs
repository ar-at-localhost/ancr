use anyhow::{Context, Result};
use base64::{Engine, engine::general_purpose::STANDARD};
use futures::TryFutureExt;
use http_body_util::BodyExt;
use std::{collections::HashMap, pin::Pin};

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
  consts::AncrHeaders,
  server::base::SrvInfo,
  store::{
    base::{NarCompression, store_path_parts},
    nar::Nar,
    narinfo::NarInfo,
  },
};

pub struct PushCmd {
  args: PushArgs,
  compression: NarCompression,
  client: Client<HttpConnector, Body>,
  port: u16,
  store: String,
}

type PushTargets<'a> = Pin<Box<dyn Future<Output = Result<HashMap<String, NarInfo>>> + Send + 'a>>;
impl PushCmd {
  fn build_targets<'a>(
    &'a self,
    upstream: &'a str,
    path: String,
    compression: NarCompression,
  ) -> PushTargets<'a> {
    Box::pin(async move {
      let mut refs: HashMap<String, NarInfo> = HashMap::new();

      let mut info = NarInfo::resolve(
        path.clone(),
        Some(self.compression.algo.clone()),
        Some(self.store.clone()),
      )
      .context("Error retrieving path info!")?;

      let narpath = info.path.clone().unwrap();
      let (name, _) = store_path_parts(narpath.clone(), compression.ext().to_string()).unwrap();
      let url = format!("{upstream}/store/{name}.narinfo");
      refs.insert(path.clone(), info.clone());

      let upstream_info: Option<_> = self
        .client
        .request(
          Request::builder()
            .method(Method::GET)
            .uri(url.clone())
            .header(
              AncrHeaders::Query.to_str(),
              HeaderValue::from_str("1").unwrap(),
            )
            .body(Body::empty())
            .unwrap(),
        )
        .err_into::<anyhow::Error>()
        .and_then(|r| async move {
          match r.status() {
            StatusCode::NOT_FOUND => Ok(None),
            s if s.is_success() => Ok(Some(r)),
            s => Err(anyhow::anyhow!("Server error: {s}")),
          }
        })
        .await
        .with_context(|| "Error retrieving NAR info from server:")?;

      if upstream_info.is_some() {
        info.upstreams.push(url.clone());
      }

      for r in info.references {
        let path = format!("/nix/store/{r}");

        if path == narpath {
          continue;
        }

        let child_refs = self
          .build_targets(upstream, path, compression.clone())
          .await?;

        refs.extend(child_refs);
      }

      Ok(refs)
    })
  }
}

impl Cmd for PushCmd {
  type Args = PushArgs;

  fn create(cfg: Cfg, args: PushArgs) -> Self {
    PushCmd {
      args,
      compression: cfg.cache.compression.clone(),
      client: Client::builder(TokioExecutor::new()).build_http(),
      port: cfg.server.port,
      store: cfg.cache.store,
    }
  }

  async fn run(&self) -> Result<&Self> {
    let path = self.args.path.clone();
    let port = self.port;
    let server = self.args.server.clone().unwrap_or("localhost".to_string());
    let upstream = format!("http://{server}:{port}");

    let info: SrvInfo = self
      .client
      .request(
        Request::builder()
          .uri(format!("{upstream}/info"))
          .body(Body::empty())
          .unwrap(),
      )
      .err_into::<anyhow::Error>()
      .and_then(|r| async move {
        let status = r.status();

        if !status.is_success() {
          anyhow::bail!("Unable to reach server, it may be temporarily down.")
        }

        Ok(r.into_body())
      })
      .and_then(|b| async move {
        let bytes = b.collect().await?.to_bytes();
        Ok::<_, anyhow::Error>(serde_json::from_slice::<SrvInfo>(&bytes)?)
      })
      .await?;

    let upstream = format!("http://localhost:{port}");
    println!("Pushing to {}", upstream);

    let refs = self
      .build_targets(&upstream, path.clone(), info.compression.clone())
      .await
      .context("Error retrieving path info!")?;

    if refs.is_empty() {
      println!("No paths to push.");
    }

    for (p, n) in &refs {
      let narinfo = STANDARD.encode(n.to_str()?);
      let nar = Nar::resolve(
        path.to_string(),
        Some(self.compression.clone()),
        Some(self.store.clone()),
      )?;

      let (status, path) = self
        .client
        .request(
          Request::builder()
            .method(Method::POST)
            .uri(format!("{}/push", upstream))
            .header(
              "x-ancr-name",
              HeaderValue::from_str(n.name.clone().unwrap().as_str()).unwrap(),
            )
            .header("x-ancr-nar-info", HeaderValue::from_str(&narinfo).unwrap())
            .header("x-ancr-name", HeaderValue::from_str(p).unwrap())
            .body(Body::from_stream(nar.stream().unwrap()))
            .unwrap(),
        )
        .err_into::<anyhow::Error>()
        .and_then(|r| async move {
          let status = r.status();

          if status.is_success() {
            return Ok(("+", p));
          } else if status == StatusCode::CONFLICT {
            return Ok(("~", p));
          }

          anyhow::bail!("Error upload {p} (Status: {status}).")
        })
        .await?;

      println!("{status} {path}");
    }

    Ok(self)
  }
}
