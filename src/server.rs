use crate::{
  cfg::{Cfg, Compression},
  p2p::PeerRegistry,
  store::nars::{Nar, NarInfo, NarWrites},
};
use anyhow::Result;
use axum::{
  Router,
  body::Body,
  extract::Request,
  http::{HeaderValue, Response, StatusCode, header},
  response::IntoResponse,
};
use http_body_util::{BodyExt, Full};
use hyper_util::{
  client::legacy::{Client, connect::HttpConnector},
  rt::TokioExecutor,
};
use libp2p::PeerId;
use std::sync::Arc;
use tower::service_fn;
use tower_http::services::ServeDir;
use tracing::info;

#[derive(Clone, Debug)]
pub struct Srv {
  address: String,
  client: Client<HttpConnector, Body>,
  compression: Compression,
  nar_writes: NarWrites,
  peers: PeerRegistry,
  store: String,
  write: bool,
}

impl Srv {
  pub fn new(cfg: Cfg, peers: PeerRegistry) -> Self {
    let addr = cfg.server.host.clone();
    let port = cfg.server.port;

    Self {
      address: format!("{}:{}", addr, port),
      client: Client::builder(TokioExecutor::new()).build_http(),
      compression: cfg.cache.compression,
      nar_writes: NarWrites::default(),
      peers,
      store: cfg.cache.store,
      write: cfg.cache.write.unwrap(),
    }
  }

  pub async fn run(&self) -> Result<(), std::io::Error> {
    let srv = Arc::new(self.clone());
    let listener = tokio::net::TcpListener::bind(&self.address).await.unwrap();
    let store = self.store.clone();

    let app = Router::new().nest_service(
      "/store",
      ServeDir::new(store).not_found_service(service_fn(move |req| {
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
) -> core::result::Result<Response<Body>, std::convert::Infallible> {
  const CALLER: &str = "x-peer-id";

  let caller: Option<PeerId> = req
    .headers()
    .get(CALLER)
    .and_then(|v| v.to_str().ok())
    .and_then(|s| s.parse().ok());

  let self_id = srv.peers.self_id().unwrap().to_string();
  let online = srv.peers.online(caller);
  let (mut parts, _) = req.into_parts();
  let path = parts
    .uri
    .path_and_query()
    .map(|p| p.as_str())
    .unwrap_or("/")
    .to_owned();

  let self_serve = match path.clone() {
    p if p.ends_with(".narinfo") => NarInfo::resolve(
      format!("/nix/store{}", p.strip_suffix(".narinfo").unwrap_or(&p)),
      Some(srv.compression.clone()),
      Some(srv.store.clone()),
    )
    .and_then(|res| {
      if srv.write {
        res.write();
      }
      Ok(res.to_str())
    })
    .map(|i| {
      (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/x-nix-narinfo")],
        i.unwrap(),
      )
        .into_response()
    })
    .or_else(|e| {
      let _ = dbg!(e);
      Err(not_found())
    }),

    p if p.ends_with(".nar") => Nar::resolve(
      format!("/nix/store{}", p.strip_suffix(".nar").unwrap_or(&p)),
      Some(srv.compression.clone()),
      Some(srv.store.clone()),
    )
    .and_then(|res| {
      if srv.write {
        info!(res.store_path, "Storing NAR");

        if let Ok(jobs) = srv.nar_writes.try_read() {
          if let Some(job) = jobs.get(&res.store_path) {
            info!(res.store_path, "NAR write job exists.");
            return Ok(job.clone().bytes());
          }
        }

        if let Ok(mut jobs) = srv.nar_writes.try_write() {
          info!(res.store_path, "Creating NAR write job.");
          let job = Arc::new(res.create_write_job());
          let key = res.store_path.clone();
          jobs.insert(key.clone(), job.clone());
          job.write().ok();
          jobs.remove(&key);
        }
      }

      Ok(res.bytes())
    })
    .map(|i| {
      (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/x-nix-narinfo")],
        i,
      )
        .into_response()
    })
    .or_else(|e| {
      let _ = dbg!(e);
      Err(not_found())
    }),
    _ => Err(not_found()),
  };

  if let Ok(resp) = self_serve {
    return Ok(resp);
  } else {
    let _ = dbg!(self_serve);
  }

  if caller.is_none() {
    for peer in online {
      let path = path.clone();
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

        return Ok(Response::from_parts(parts, Body::new(Full::new(bytes))));
      }
    }
  }

  Ok(not_found())
}

fn not_found() -> Response<Body> {
  StatusCode::NOT_FOUND.into_response()
}
