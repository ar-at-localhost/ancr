use std::path::Path;

use anyhow::{Context, Ok, Result};

use crate::utils::{ensure_dir, ensure_file};

pub fn init(dir: &str) -> Result<&str> {
  ensure_dir(Path::new(dir))?;

  ensure_file(
    Path::new(format!("{}/nix-cache-info", dir).as_str()),
    b"StoreDir: /nix/store\nWantMassQuery: 1\nPriority: 10",
  )
  .context("Error initializing store!")?;

  Ok(dir)
}
