use crate::store::nar::Nar;
use std::sync::Arc;

use axum::{
  body::Body,
  extract::{Request, State},
  http::{HeaderValue, Response, StatusCode, header},
  response::IntoResponse,
};
use http_body_util::{BodyExt, Full};
use libp2p::PeerId;

use crate::{
  consts::AncrHeaders,
  server::base::{SrvState, not_found},
  store::narinfo::NarInfo,
};

pub async fn handle_store(
  State(srv): State<Arc<SrvState>>,
  req: Request<Body>,
) -> core::result::Result<Response<Body>, std::convert::Infallible> {
  if req
    .headers()
    .get(AncrHeaders::Query.to_str())
    .is_some_and(|v| !v.is_empty())
  {
    return Ok(not_found());
  }

  const CALLER: &str = "x-peer-id";

  let caller: Option<PeerId> = req
    .headers()
    .get(CALLER)
    .and_then(|v| v.to_str().ok())
    .and_then(|s| s.parse().ok());

  let self_id = srv.peers.self_id().unwrap().to_string();
  let online = srv.peers.online(caller);
  let (mut parts, _) = req.into_parts();
  let url_path = parts
    .uri
    .path_and_query()
    .map(|p| p.as_str())
    .unwrap_or("/")
    .to_owned();

  let self_serve = match url_path.clone() {
    p if p.ends_with(".narinfo") => NarInfo::resolve(
      format!("/nix/store{}", p.strip_suffix(".narinfo").unwrap_or(&p)),
      Some(srv.compression.algo.clone()),
      Some(srv.store.clone()),
      false,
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
    .or_else(|_| Err(not_found())),

    p if p.ends_with(format!(".nar.{}", srv.compression.algorithm()).as_str()) => Nar::resolve(
      format!(
        "/nix/store{}",
        p.strip_suffix(format!(".nar.{}", srv.compression.algorithm()).as_str())
          .unwrap_or(&p)
          .replace("/nar", "")
      ),
      Some(srv.compression.clone()),
      Some(srv.store.clone()),
    )
    .map(|res| {
      let key = res.store_path.clone();
      let nar = Arc::new(res);
      let stream = nar.stream();

      if srv.write {
        srv.nars.write().unwrap().insert(key.clone(), nar.clone());
        let nars = srv.nars.clone();
        let sp = nar.job.path();

        tokio::task::spawn_blocking(move || {
          let _ = nar.write();
          nars.write().unwrap().remove(&key);
        });
      }

      stream
    })
    .map(|stream| {
      if let Some(s) = stream {
        (
          StatusCode::OK,
          [(header::CONTENT_TYPE, "text/x-nix-nar")],
          Body::from_stream(s),
        )
          .into_response()
      } else {
        not_found()
      }
    })
    .or_else(|_| Err(not_found())),
    _ => Err(not_found()),
  };

  if let Ok(resp) = self_serve {
    return Ok(resp);
  }

  if caller.is_none() {
    for peer in online {
      let path = url_path.clone();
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
