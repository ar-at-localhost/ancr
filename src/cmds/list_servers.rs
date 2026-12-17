use std::str::from_utf8;

use anyhow::Result;
use bytes::Bytes;
use futures::TryFutureExt;
use http_body_util::BodyExt;

use axum::{body::Body, extract::Request};

use hyper_util::{
  client::legacy::{Client, connect::HttpConnector},
  rt::TokioExecutor,
};

use crate::{cfg::Cfg, cli::ListServersArgs, cmds::base::Cmd, server::base::SrvInfo};

pub struct ListServersCmd {
  args: ListServersArgs,
  client: Client<HttpConnector, Body>,
  port: u16,
}

impl Cmd for ListServersCmd {
  type Args = ListServersArgs;

  fn create(cfg: Cfg, args: ListServersArgs) -> Self {
    ListServersCmd {
      args,
      client: Client::builder(TokioExecutor::new()).build_http(),
      port: cfg.server.port,
    }
  }

  async fn run(&self) -> Result<&Self> {
    let port = self.port;
    let server = self
      .args
      .server
      .clone()
      .unwrap_or(format!("localhost:{port}").to_string());
    let upstream = format!("http://{server}");

    let info: Bytes = self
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
      .and_then(|b| async move { Ok(b.collect().await?.to_bytes()) })
      .await?;

    if self.args.json.unwrap_or(false) {
      println!("{}", from_utf8(&info)?);
    } else {
      let info = serde_json::from_slice::<SrvInfo>(&info)?;

      let write = |this: bool, write: bool, addr: String, alias: String| {
        let ch = if this { "*" } else { "~" };
        if write {
          println!("[{ch}] {addr} {alias}");
        } else {
          println!("({ch}) {addr} {alias}");
        }
      };

      write(true, info.write, upstream, info.alias);
      for peer in info.peers {
        write(true, peer.write, peer.addr, peer.alias);
      }
    };

    Ok(self)
  }
}
