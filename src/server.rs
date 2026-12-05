use std::{fs::DirBuilder, os::unix::fs::DirBuilderExt, sync::Arc};

use crate::{cfg::Cfg, p2p::PeerRegistry};
use axum::{
  Router,
  body::Body,
  extract::Request,
  http::{HeaderValue, Response, StatusCode},
  response::IntoResponse,
};
use http_body_util::{BodyExt, Full};
use hyper_util::{
  client::legacy::{Client, connect::HttpConnector},
  rt::TokioExecutor,
};
use libp2p::PeerId;
use tower::service_fn;
use tower_http::services::ServeDir;
use tracing::info;

#[derive(Clone, Debug)]
pub struct Srv {
  address: String,
  client: Client<HttpConnector, Body>,
  store: Option<String>,
  peers: PeerRegistry,
}

impl Srv {
  pub fn new(cfg: Cfg, peers: PeerRegistry) -> Self {
    let addr = cfg.server.addr.clone();
    let port = cfg.server.port;

    Self {
      address: format!("{}:{}", addr, port),
      client: Client::builder(TokioExecutor::new()).build_http(),
      store: cfg.server.store,
      peers,
    }
  }

  pub async fn run(&self) -> Result<(), std::io::Error> {
    let srv = Arc::new(self.clone());
    let listener = tokio::net::TcpListener::bind(&self.address).await.unwrap();
    let store = self.store.clone();
    let temp_store = "/tmp/ancr/store".to_string();

    let dir = match store.clone() {
      Some(path) => path.to_string(),
      None => match DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(temp_store.clone())
      {
        Ok(()) => temp_store,
        Err(e) => return Err(e),
      },
    };

    let app = Router::new().nest_service(
      "/store",
      ServeDir::new(dir).not_found_service(service_fn(move |req| {
        let srv = srv.clone();
        handle_store(req, srv.clone())
      })),
    );

    info!("Starting server at: {}", self.address);
    axum::serve(listener, app).await
  }
}

async fn handle_store(
  req: Request<Body>,
  srv: Arc<Srv>,
) -> Result<Response<Body>, std::convert::Infallible> {
  const CALLER: &str = "x-peer-id";

  let caller: Option<PeerId> = req
    .headers()
    .get(CALLER)
    .and_then(|v| v.to_str().ok())
    .and_then(|s| s.parse().ok());

  let self_id = srv.peers.self_id().unwrap().to_string();
  let online = srv.peers.online(caller);
  let (mut parts, _) = req.into_parts();

  for peer in online {
    let path = parts
      .uri
      .path_and_query()
      .map(|p| p.as_str())
      .unwrap_or("/")
      .to_owned();

    let uri = format!("http://{}/store{}", peer.address.unwrap(), path);

    parts.uri = match uri.parse() {
      Ok(uri) => uri,
      Err(_) => continue,
    };

    let _ = parts.headers.insert(
      CALLER,
      HeaderValue::from_str(self_id.clone().as_str()).unwrap(),
    );

    let req = Request::from_parts(parts.clone(), Body::empty());

    let ok = match srv.client.request(req).await {
      Ok(response) => response,
      Err(_) => continue,
    };

    if ok.status().is_success() {
      let (parts, body) = ok.into_parts();

      let bytes = match body.collect().await {
        Ok(c) => c.to_bytes(),
        Err(_) => continue,
      };

      let p = path.to_owned();
      let b = bytes.clone();

      if srv.store.is_some() && p.starts_with("/store") {
        std::thread::spawn(|| std::fs::write(p, b));
      }

      return Ok(Response::from_parts(parts, Body::new(Full::new(bytes))));
    }
  }

  Ok(StatusCode::NOT_FOUND.into_response())
}
