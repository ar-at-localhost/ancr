use crate::{server::base::extract_hash, store::nar::Nar};
use std::sync::Arc;

use axum::{
  body::Body,
  extract::{Request, State},
  http::{HeaderName, HeaderValue, Response, StatusCode, header},
  response::IntoResponse,
};
use http_body_util::{BodyExt, Full};
use libp2p::PeerId;
use tracing::{error, info};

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
      extract_hash(p.as_str()).to_string(),
      Some(srv.compression.algo.clone()),
      Some(srv.store.clone()),
      false,
      false,
    )
    .await
    .map(|res| {
      if srv.write {
        res.write();
      }

      res.to_str()
    })
    .and_then(|i| i)
    .map(|i| {
      (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/x-nix-narinfo")],
        i,
      )
        .into_response()
    })
    .map_err(|e| {
      error!("p = {}, error = {}", p, e);
      not_found()
    }),

    p if p.ends_with(format!(".nar.{}", srv.compression.algorithm()).as_str()) => {
      Ok::<_, anyhow::Error>(format!(
        "/nix/store{}",
        p.strip_suffix(format!(".nar.{}", srv.compression.algorithm()).as_str())
          .unwrap_or(&p)
          .replace("/nar", "")
      ))
      .and_then(|p| {
        let mut reuse = 0;
        let mut nars = srv.nars.write().unwrap();

        let nar = if let Some(nar) = nars.get(&p) {
          reuse = 1;
          nar.clone()
        } else {
          let key = p.clone();
          let nar = Nar::resolve(p, Some(srv.compression.clone()), Some(srv.store.clone()))
            .map(Arc::new)?;
          nars.insert(key.clone(), nar.clone());

          if srv.write {
            let nars = srv.nars.clone();
            let nar = nar.clone();

            tokio::task::spawn_blocking(move || {
              let _ = nar.write();
              nars.write().unwrap().remove(&key);
            });
          }

          nar
        };

        let stream = nar.stream().unwrap();

        Ok(
          (
            StatusCode::OK,
            [
              (header::CONTENT_TYPE, "text/x-nix-nar"),
              (
                HeaderName::from_static("x-ancr-nar-reuse"),
                reuse.to_string().as_str(),
              ),
            ],
            Body::from_stream(stream),
          )
            .into_response(),
        )
      })
      .map_err(|e| {
        error!("p = {}, error = {}", p, e);
        not_found()
      })
    }
    _ => Err(not_found()),
  };

  if let Ok(resp) = self_serve {
    return Ok(resp);
  }

  if caller.is_none() {
    info!(
      "Trying to serve {url_path} from any of {} peers.",
      online.len()
    );

    for peer in online {
      let path = url_path.clone();
      let uri = format!("http://{}/store{}", peer.address.unwrap(), path);
      info!("Trying to serve from {uri}",);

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
        Err(e) => {
          error!(path, uri, "error retrieving from peer {:?}", e);
          continue;
        }
      };

      if ok.status().is_success() {
        info!(path, uri, "retrieving from peer");
        let (parts, body) = ok.into_parts();

        let bytes = match body.collect().await {
          Ok(c) => c.to_bytes(),
          Err(e) => {
            error!(path, uri, "body error reading from peer {:?}", e);
            continue;
          }
        };

        return Ok(Response::from_parts(parts, Body::new(Full::new(bytes))));
      } else {
        error!(path, uri, "returned {}", ok.status());
        continue;
      }
    }
  }

  Ok(not_found())
}
