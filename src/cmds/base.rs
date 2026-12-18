use anyhow::Result;

use crate::cfg::Cfg;

pub trait Cmd: Sized {
  type Args;

  fn create(cfg: Cfg, args: Self::Args) -> Self;
  async fn run(&self) -> Result<&Self>;
}

pub enum UploadStatus {
  Failed,
  Exists,
  Uploaded,
}
