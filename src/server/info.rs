use anyhow::Result;
use axum::{
  Json,
  body::Body,
  extract::{Request, State},
};
use futures::TryFutureExt;
use http_body_util::BodyExt;
use hyper_util::client::legacy::{Client, connect::HttpConnector};
use serde_json::{Value, json};
use std::sync::Arc;

use crate::server::base::{SrvInfo, SrvState};

pub async fn get_server_info(State(srv): State<Arc<SrvState>>) -> Json<Value> {
  let peers = srv
    .peers
    .online(None)
    .into_iter()
    .map(|v| {
      json!({
          "id": v.id.to_string(),
          "alias": v.alias,
          "addr": v.address.unwrap().to_string(),
          "write": v.write,
      })
    })
    .collect::<Vec<_>>();

  Json(json!({
      "alias": srv.alias,
      "addr": srv.address,
      "compression": srv.compression,
      "store": srv.store,
      "peers": peers,
      "write": srv.write,
  }))
}

impl SrvInfo {
  pub async fn fetch(client: Client<HttpConnector, Body>, server: String) -> Result<Self> {
    let info: Self = client
      .request(
        Request::builder()
          .uri(format!("{server}/info"))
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
      .await?;

    Ok(info)
  }
}
