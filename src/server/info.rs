use std::sync::Arc;

use axum::{Json, extract::State};
use serde_json::{Value, json};

use crate::server::base::SrvState;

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
