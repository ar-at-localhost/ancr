use std::{fs::read_dir, sync::Arc};

use axum::{
  Json,
  body::Body,
  extract::State,
  http::{Response, StatusCode},
  response::IntoResponse,
};
use serde_json::{Value, json};

use crate::server::base::SrvState;

pub async fn list_hashes(State(srv): State<Arc<SrvState>>) -> Result<Json<Value>, Response<Body>> {
  if !srv.write {
    return Err(StatusCode::EXPECTATION_FAILED.into_response());
  }

  let store_path = srv.store.as_str();
  let dir = read_dir(store_path)
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())?
    .flatten()
    .filter_map(|v| match v.metadata() {
      Ok(m) => {
        if m.is_file() {
          let n = v.file_name();
          let n = n.to_str();

          if let Some(n) = n {
            if n.ends_with(".narinfo") {
              Some(n.replace(".narinfo", ""))
            } else {
              None
            }
          } else {
            None
          }
        } else {
          None
        }
      }
      _ => None,
    })
    .collect::<Vec<String>>();

  Ok(Json(json!({ "hashes": dir })))
}
