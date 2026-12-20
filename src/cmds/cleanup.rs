use std::io::{self, Write};

use anyhow::bail;
use axum::{body::Body, extract::Request, http::Method};
use futures::StreamExt;
use http_body_util::BodyExt;
use hyper_util::{
  client::legacy::{Client, connect::HttpConnector},
  rt::TokioExecutor,
};

use crate::{
  cfg::Cfg,
  cli::CleanupArgs,
  cmds::base::{Cmd, resolve_upstream},
  server::base::{CleanupListResult, CleanupResult, CleanupResultStatus},
};

pub struct CleanupCmd {
  alias: String,
  args: CleanupArgs,
  client: Client<HttpConnector, Body>,
  port: u16,
}

impl Cmd for CleanupCmd {
  type Args = CleanupArgs;

  fn create(cfg: Cfg, args: CleanupArgs) -> Self {
    Self {
      alias: cfg.p2p.alias,
      args,
      client: Client::builder(TokioExecutor::new()).build_http(),
      port: cfg.server.port,
    }
  }

  async fn run(&self) -> anyhow::Result<&Self> {
    let flag_count = [self.args.path.clone(), self.args.paths_older_than.clone()]
      .iter()
      .filter(|n| n.is_some())
      .count();

    if flag_count > 1 {
      anyhow::bail!("Exactly one of -P/-O can be specified at once.");
    }

    let yes = self.args.yes.unwrap_or_default();
    let recursive = self.args.recursive.unwrap_or_default();
    let path = self.args.path.clone().unwrap_or_default();
    let paths_older_than = self
      .args
      .paths_older_than
      .clone()
      .unwrap_or("90days".to_string());

    let (upstream, _) = resolve_upstream(
      &self.client,
      self.alias.clone(),
      self.args.server.clone(),
      self.port,
    )
    .await?;

    let payload = serde_json::json!({
        "path": path,
        "paths_older_than": paths_older_than,
        "recursive": recursive,
    });

    let req = Request::builder()
      .method(Method::POST)
      .uri(format!("{upstream}/cleanup-list"))
      .header("content-type", "application/json")
      .body(Body::from(serde_json::to_vec(&payload)?))?;

    let resp = self.client.request(req).await?;
    if !resp.status().is_success() {
      let bytes = resp.into_body().collect().await?.to_bytes();
      let text = String::from_utf8_lossy(&bytes);
      bail!("Error constructing cleanup list: {}", text);
    }

    let bytes = resp.into_body().collect().await?.to_bytes();
    let result: CleanupListResult = serde_json::from_slice(&bytes)?;
    let targets = result.targets;
    let len = targets.len();

    if targets.is_empty() {
      println!("No path to be cleaned.");
      return Ok(self);
    }

    if !yes {
      targets.iter().for_each(|i| println!("~ {i}"));

      print!("Above {len} paths will be cleaned. Proceed? (Y/n) ",);

      let _ = io::stdout().flush();
      let mut input = String::new();
      let _ = io::stdin().read_line(&mut input);

      if input.trim() != "Y" {
        bail!("Aborted!");
      }

      print!("\x1B[2J\x1B[H");
      let _ = std::io::stdout().flush();
    }

    println!("Deleting {len} paths");

    let payload = serde_json::json!({
        "paths": targets,
    });

    let req = Request::builder()
      .method(Method::POST)
      .uri(format!("{upstream}/cleanup"))
      .header("content-type", "application/json")
      .body(Body::from(serde_json::to_vec(&payload)?))?;

    let resp = self.client.request(req).await?;
    if !resp.status().is_success() {
      let bytes = resp.into_body().collect().await?.to_bytes();
      let text = String::from_utf8_lossy(&bytes);
      bail!(format!("Error deleting paths: {text}"));
    }

    let mut stream = resp.into_body().into_data_stream();
    let mut buff = Vec::new();
    let (mut oke, mut failee) = (0, 0);

    while let Some(chunk) = stream.next().await {
      buff.extend_from_slice(&chunk?);

      while let Some(pos) = buff.iter().position(|&b| b == b'\n') {
        let line: Vec<u8> = buff.drain(..=pos).collect();
        let result: CleanupResult = serde_json::from_slice(&line[..pos])?;
        let (sign, path) = match result.status {
          CleanupResultStatus::Done => {
            oke += 1;
            ('-', result.path)
          }
          CleanupResultStatus::Failed => {
            failee += 1;
            ('*', result.path)
          }
        };

        println!("{sign} {path}");
      }
    }

    println!("[DONE]  Deleted: {oke}  Delete Failed: {failee}");

    Ok(self)
  }
}
