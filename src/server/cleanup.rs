use std::{
  collections::HashSet,
  path::{Path, PathBuf},
  sync::Arc,
  time::{SystemTime, UNIX_EPOCH},
};

use axum::{
  Json,
  body::Body,
  extract::State,
  http::{Response, StatusCode},
};
use futures::{StreamExt, join, stream};
use serde_json::{Value, json};

use crate::{
  server::base::{
    CleanupListPayload, CleanupPayload, CleanupResult, CleanupResultStatus, SrvState,
  },
  store::{base::store_path_parts, narinfo::NarInfo},
};

async fn build_target(
  store: &str,
  path: &str,
  recursive: bool,
) -> Result<Vec<String>, anyhow::Error> {
  let mut targets: Vec<String> = Vec::new();
  let parts = store_path_parts(path.to_string(), String::new());

  if let Some((name, hash)) = parts {
    let local_path = format!("{store}/{hash}.narinfo");
    let path = Path::new(local_path.as_str());
    let err = std::io::Error::other("File does not exists, or not accessible");
    let exists = path.try_exists().unwrap();

    if !exists {
      return Err(err.into());
    }

    if recursive {
      let narinfo = NarInfo::from_file(path.into()).await?;
      for r in narinfo.references {
        targets.push(r);
      }
    }

    targets.push(name);
    return Ok(targets);
  }

  Err(std::io::Error::other("Path does not look valid store path!").into())
}

pub async fn cleanup_list(
  State(srv): State<Arc<SrvState>>,
  Json(payload): Json<CleanupListPayload>,
) -> Result<Json<Value>, StatusCode> {
  let store = srv.store.clone();
  let mut targets: HashSet<String> = HashSet::new();

  if !payload.path.is_empty() {
    if let Ok(t) = build_target(&store, &payload.path, payload.recursive).await {
      targets.extend(t);
    }
  } else {
    let now = SystemTime::now()
      .duration_since(UNIX_EPOCH)
      .unwrap_or_default()
      .as_secs();
    let duration = humantime::parse_duration(&payload.paths_older_than)
      .map_err(|_| StatusCode::BAD_REQUEST)?
      .as_secs();

    let dir = tokio::fs::read_dir(store).await;

    if let Ok(mut d) = dir {
      while let Some(e) = d
        .next_entry()
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
      {
        let ft = e
          .file_type()
          .await
          .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;

        if !ft.is_file() || !e.file_name().to_string_lossy().ends_with(".narinfo") {
          continue;
        }

        let narinfo = NarInfo::from_file(e.path()).await;

        if narinfo.is_err() {
          continue;
        }

        let ni = narinfo.unwrap();

        let age = if ni.registration_time != 0 {
          now.saturating_sub(ni.registration_time)
        } else {
          SystemTime::now()
            .duration_since(
              e.metadata()
                .await
                .map(|m| m.modified())
                .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
                .unwrap(),
            )
            .unwrap_or_default()
            .as_secs()
        };

        if age > duration {
          let url = ni.url.clone().unwrap_or_default();

          if url.is_empty() {
            continue;
          }

          let mut url = url.strip_prefix("/store/nar/").unwrap_or(url.as_str());
          url = url
            .strip_suffix(ni.compression.unwrap_or_default().ext())
            .unwrap_or(url);
          url = url.strip_suffix(".nar").unwrap_or(url);
          targets.insert(url.to_string());
        }
      }
    }
  }

  Ok(Json(json!({
    "targets": targets
  })))
}

pub async fn cleanup(
  State(srv): State<Arc<SrvState>>,
  Json(payload): Json<CleanupPayload>,
) -> Response<Body> {
  let targets: HashSet<String> = payload.paths.iter().cloned().collect();

  let stream = stream::iter(targets).then(move |n| {
    let srv = Arc::clone(&srv);

    async move {
      let result = if let Some((hash, _)) = n.split_once("-")
        && !hash.is_empty()
        && let Ok((url, _)) = NarInfo::resolve_nar_path(PathBuf::from(format!(
          "{}/{}.narinfo",
          srv.store.clone(),
          hash
        )))
        .await
      {
        let narinfo_path = format!("{}/{hash}.narinfo", srv.store.clone());
        let nar_path = url.replace("/store", &srv.store.clone());
        let _ = tokio::fs::try_exists(&narinfo_path).await.unwrap();
        let _ = tokio::fs::try_exists(&nar_path).await.unwrap();
        let _ = join!(
          tokio::fs::remove_file(&narinfo_path),
          tokio::fs::remove_file(&nar_path)
        );

        CleanupResult {
          path: n.clone(),
          status: CleanupResultStatus::Done,
          err: None,
        }
      } else {
        CleanupResult {
          path: n.clone(),
          status: CleanupResultStatus::Failed,
          err: Some(format!("Invalid path {n}")),
        }
      };

      let mut bytes = serde_json::to_vec(&result).unwrap();
      bytes.push(b'\n');
      Ok::<_, std::io::Error>(bytes)
    }
  });

  Response::builder()
    .header("content-type", "application/x-ndjson")
    .body(Body::from_stream(stream))
    .unwrap()
}
