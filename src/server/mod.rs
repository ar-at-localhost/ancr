pub mod base;
mod info;
mod list;
mod push;
mod serve;

use crate::{
  cfg::Cfg,
  p2p::PeerRegistry,
  server::{
    base::SrvState,
    info::get_server_info,
    list::list_hashes,
    push::{acquire_path, push_path},
    serve::handle_store,
  },
  store::nar::Nars,
};
use anyhow::Result;
use axum::{
  Router,
  handler::Handler,
  routing::{get, post},
};
use hyper_util::{client::legacy::Client, rt::TokioExecutor};
use std::sync::Arc;
use tower::ServiceBuilder;
use tower_http::services::ServeDir;
use tower_http::trace::TraceLayer;
use tracing::info;

#[derive(Clone)]
pub struct Srv {
  state: Arc<SrvState>,
}

impl Srv {
  pub fn new(cfg: Cfg, peers: PeerRegistry) -> Self {
    let addr = cfg.server.host.clone();
    let port = cfg.server.port;

    Self {
      state: Arc::new(SrvState {
        address: format!("{}:{}", addr, port),
        alias: cfg.p2p.alias,
        client: Client::builder(TokioExecutor::new()).build_http(),
        compression: cfg.cache.compression,
        nars: Nars::default(),
        path_lock: Arc::default(),
        peers,
        store: cfg.cache.store,
        write: cfg.cache.write.unwrap(),
      }),
    }
  }

  pub async fn run(&self) -> Result<(), std::io::Error> {
    let handle_store_state = self.state.clone();
    let state = self.state.clone();

    let listener = tokio::net::TcpListener::bind(state.address.clone())
      .await
      .unwrap();

    let app = Router::new()
      .route("/info", get(get_server_info))
      .route("/list", get(list_hashes))
      .route("/lock", post(acquire_path))
      .route("/push", post(push_path))
      .nest_service(
        "/store",
        ServeDir::new(state.store.clone()).fallback(handle_store.with_state(handle_store_state)),
      )
      .layer(ServiceBuilder::new().layer(TraceLayer::new_for_http()))
      .with_state(self.state.clone());

    info!("Starting server at: {}", state.address);
    axum::serve(listener, app).await
  }
}
