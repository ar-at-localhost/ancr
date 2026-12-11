pub mod base;
pub mod nar;
pub mod narinfo;

use crate::utils::{ensure_dir, ensure_file};
use anyhow::{Context, Ok, Result};
use std::path::Path;

pub fn init(dir: &str) -> Result<&str> {
  let path = Path::new(dir).join("nar");
  ensure_dir(&path).context("Unable to create store.")?;

  ensure_file(
    Path::new(format!("{}/nix-cache-info", dir).as_str()),
    b"StoreDir: /nix/store\nWantMassQuery: 1\nPriority: 10",
  )
  .context("Error initializing store!")?;

  Ok(dir)
}
