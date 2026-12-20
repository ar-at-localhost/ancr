use std::{fs::exists, path::Path, sync::Arc};

use axum::{
  body::{self, Body},
  extract::State,
  http::{HeaderMap, StatusCode},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use tokio::{
  fs::{OpenOptions, remove_file},
  io::AsyncWriteExt,
};
use tracing::info;

use crate::{
  server::base::{SrvState, get_header},
  store::{base::store_path_parts, narinfo::NarInfo},
};

pub async fn acquire_path(
  State(srv): State<Arc<SrvState>>,
  headers: HeaderMap,
) -> Result<StatusCode, StatusCode> {
  let (name, hash) = get_header(&headers, "x-ancr-name").and_then(|n| {
    match store_path_parts(n.to_string(), "".to_string()) {
      Some(r) => Ok(r),
      None => Err(StatusCode::BAD_REQUEST),
    }
  })?;

  let narinfo_path = Path::new(&srv.store).join(format!("{hash}.narinfo"));

  if exists(&narinfo_path).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)? {
    info!(name, "file already exists.");
    return Err(StatusCode::CONFLICT);
  }

  if !srv.path_lock.write().unwrap().insert(name.to_string()) {
    info!(name, "file already locked.");
    return Err(StatusCode::CONFLICT);
  }

  Ok(StatusCode::OK)
}

pub async fn push_path(
  State(srv): State<Arc<SrvState>>,
  headers: HeaderMap,
  body: Body,
) -> Result<StatusCode, StatusCode> {
  let (name, hash) = get_header(&headers, "x-ancr-name").and_then(|n| {
    match store_path_parts(n.to_string(), "".to_string()) {
      Some(v) => Ok(v),
      None => Err(StatusCode::BAD_REQUEST),
    }
  })?;

  let narinfo_content = get_header(&headers, "x-ancr-nar-info")
    .and_then(|v| STANDARD.decode(v).map_err(|_| StatusCode::BAD_REQUEST))
    .and_then(|v| String::from_utf8(v).map_err(|_| StatusCode::BAD_REQUEST))?;

  let narinfo =
    NarInfo::from_str(narinfo_content.clone(), None).map_err(|_| StatusCode::BAD_REQUEST)?;
  let narinfo_path = Path::new(&srv.store).join(format!("{hash}.narinfo"));
  let ext = narinfo.compression.unwrap().ext();
  let nar_path = Path::new(&srv.store)
    .join("nar")
    .join(format!("{name}.nar{ext}"));

  if !srv.path_lock.read().unwrap().contains(name.as_str()) {
    return Err(StatusCode::CONFLICT);
  }

  let trap = async |e: &str| -> Result<StatusCode, StatusCode> {
    tracing::error!("Error: {e}");
    srv.path_lock.write().unwrap().remove(&name.to_string());
    let _ = remove_file(&narinfo_path).await;
    let _ = remove_file(&nar_path).await;
    Err(StatusCode::INTERNAL_SERVER_ERROR)
  };

  let mut f_narinfo = match OpenOptions::new()
    .write(true)
    .create(true)
    .truncate(true)
    .open(&narinfo_path)
    .await
  {
    Ok(file) => file,
    Err(_) => return trap("creating narinfo file.").await,
  };

  if f_narinfo
    .write_all(narinfo_content.as_bytes())
    .await
    .is_err()
  {
    return trap("writing narinfo file.").await;
  };

  let mut f_nar = match OpenOptions::new()
    .write(true)
    .create(true)
    .truncate(true)
    .open(&nar_path)
    .await
  {
    Ok(file) => file,
    Err(_) => return trap("creating nar file.").await,
  };

  let nar_content = match body::to_bytes(body, usize::MAX).await {
    Ok(bytes) => bytes,
    Err(_) => return trap("reading nar body").await,
  };

  if f_nar.write_all(&nar_content).await.is_err() {
    return trap("writing nar file").await;
  };

  srv.path_lock.write().unwrap().remove(&name.to_string());

  tracing::info!(
    "Saved: {name} [{}] [{}]:",
    narinfo_path.display(),
    nar_path.display(),
  );

  Ok(StatusCode::CREATED)
}
