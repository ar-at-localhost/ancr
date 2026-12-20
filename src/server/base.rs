use std::{
  collections::HashSet,
  sync::{Arc, RwLock},
};

use axum::{
  body::Body,
  http::{HeaderMap, Response, StatusCode},
  response::IntoResponse,
};
use hyper_util::client::legacy::{Client, connect::HttpConnector};
use serde::{Deserialize, Serialize};

use crate::{
  p2p::PeerRegistry,
  store::{base::NarCompression, nar::Nars},
};

#[derive(Clone)]
pub struct SrvState {
  pub address: String,
  pub alias: String,
  pub client: Client<HttpConnector, Body>,
  pub compression: NarCompression,
  pub nars: Nars,
  pub path_lock: Arc<RwLock<HashSet<String>>>,
  pub peers: PeerRegistry,
  pub store: String,
  pub write: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ServerInfoPeer {
  pub addr: String,
  pub alias: String,
  pub id: String,
  pub write: bool,
}

type SrvInfoPeers = Vec<ServerInfoPeer>;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SrvInfo {
  pub alias: String,
  pub compression: NarCompression,
  pub store: String,
  pub write: bool,
  pub peers: SrvInfoPeers,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SrvHashes {
  pub hashes: HashSet<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CleanupListPayload {
  pub path: String,
  pub paths_older_than: String,
  pub recursive: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CleanupListResult {
  pub targets: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CleanupPayload {
  pub paths: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum CleanupResultStatus {
  Done,
  Failed,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CleanupResult {
  pub path: String,
  pub status: CleanupResultStatus,
  pub err: Option<String>,
}

pub fn get_header<'a>(headers: &'a HeaderMap, k: &str) -> Result<&'a str, StatusCode> {
  headers
    .get(k)
    .and_then(|v| v.to_str().ok())
    .ok_or(StatusCode::BAD_REQUEST)
}

pub fn not_found() -> Response<Body> {
  StatusCode::NOT_FOUND.into_response()
}

pub fn extract_hash(narinfo: &str) -> &str {
  let mut hash = narinfo.strip_prefix("/").unwrap_or(narinfo);
  hash = hash.strip_suffix(".narinfo").unwrap_or(hash);
  hash
}
