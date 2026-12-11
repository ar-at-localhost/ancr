use std::{io::ErrorKind::AlreadyExists, path::Path, sync::Arc};

use axum::{
  body::{self, Body},
  extract::State,
  http::{HeaderMap, StatusCode},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use tokio::{fs::OpenOptions, io::AsyncWriteExt, join};

use crate::{
  server::base::{SrvState, get_header},
  store::{base::valid_name, narinfo::NarInfo},
};

pub async fn push_path(
  State(srv): State<Arc<SrvState>>,
  headers: HeaderMap,
  body: Body,
) -> Result<StatusCode, StatusCode> {
  let name = get_header(&headers, "x-ancr-name")
    .and_then(|n| valid_name(n).then_some(n).ok_or(StatusCode::BAD_REQUEST))?;
  let narinfo_content = get_header(&headers, "x-ancr-nar-info")
    .and_then(|v| STANDARD.decode(v).map_err(|_| StatusCode::BAD_REQUEST))
    .and_then(|v| String::from_utf8(v).map_err(|_| StatusCode::BAD_REQUEST))?;

  let narinfo = NarInfo::from_str(narinfo_content.clone()).map_err(|_| StatusCode::BAD_REQUEST)?;
  let narinfo_path = Path::new(&srv.store).join(format!("{name}.narinfo"));
  println!("{}", narinfo_path.to_str().unwrap());

  let mut f_narinfo = OpenOptions::new()
    .create_new(true)
    .write(true)
    .open(&narinfo_path)
    .await
    .map_err(|e| match e.kind() {
      AlreadyExists => StatusCode::CONFLICT,
      _ => StatusCode::INTERNAL_SERVER_ERROR,
    })?;

  if f_narinfo
    .write_all(narinfo_content.as_bytes())
    .await
    .is_err()
  {
    let _ = tokio::fs::remove_file(&narinfo_path).await;
    return Err(StatusCode::INTERNAL_SERVER_ERROR);
  };

  let ext = narinfo.compression.unwrap().ext();
  let nar_path = Path::new(&srv.store)
    .join("nar")
    .join(format!("{name}.nar{ext}"));
  println!("{}", nar_path.to_str().unwrap());

  let mut f_nar = OpenOptions::new()
    .create_new(true)
    .write(true)
    .open(&nar_path)
    .await
    .map_err(|e| match e.kind() {
      AlreadyExists => StatusCode::CONFLICT,
      _ => StatusCode::INTERNAL_SERVER_ERROR,
    })?;

  let nar_content = body::to_bytes(body, usize::MAX)
    .await
    .map_err(|_| StatusCode::BAD_REQUEST)?;

  if f_nar.write_all(&nar_content).await.is_err() {
    let _ = join!(
      tokio::fs::remove_file(&narinfo_path),
      tokio::fs::remove_file(&nar_path)
    );

    return Err(StatusCode::INTERNAL_SERVER_ERROR);
  };

  Ok(StatusCode::CREATED)
}
