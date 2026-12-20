use anyhow::{Context, Result};
use axum::body::Body;
use hyper_util::client::legacy::{Client, connect::HttpConnector};

use crate::{cfg::Cfg, server::base::SrvInfo};

pub trait Cmd: Sized {
  type Args;

  fn create(cfg: Cfg, args: Self::Args) -> Self;
  async fn run(&self) -> Result<&Self>;
}

pub enum UploadStatus {
  Failed,
  Exists,
  Uploaded,
}

pub async fn resolve_upstream(
  client: &Client<HttpConnector, Body>,
  alias: String,
  server: Option<String>,
  port: u16,
) -> Result<(String, SrvInfo), anyhow::Error> {
  let local = format!("http://localhost:{port}");

  let srv = match server {
    Some(v) if v.is_empty() || v == alias => local,
    Some(v) => v,
    None => local,
  };

  let info_result = SrvInfo::fetch(client.clone(), srv.clone());
  if let Ok(info) = info_result.await {
    return Ok((srv, info));
  }

  let addr = format!("http://localhost:{port}");
  let info = SrvInfo::fetch(client.clone(), addr.clone())
    .await
    .context(format!("could not reach server {addr}"))?;

  let peer = info
    .peers
    .iter()
    .find(|p| p.alias == srv)
    .context(format!("Unable to reach server {srv}"))?;

  let addr = format!("http://{}", peer.addr);
  let info = SrvInfo::fetch(client.clone(), addr.clone()).await?;
  Ok((addr, info))
}
