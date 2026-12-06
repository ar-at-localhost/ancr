use libp2p::Multiaddr;
use std::{
  fs::{DirBuilder, OpenOptions},
  io::{self, Write},
  net::Ipv4Addr,
  os::unix::fs::DirBuilderExt,
  path::Path,
};
use tracing::Level;
use tracing_subscriber::{EnvFilter, fmt, layer::SubscriberExt, registry, util::SubscriberInitExt};

pub fn ip4(addr: &Multiaddr) -> Option<Ipv4Addr> {
  addr.iter().find_map(|p| match p {
    libp2p::multiaddr::Protocol::Ip4(ip) => Some(ip),
    _ => None,
  })
}

pub fn init_logging() {
  registry()
    .with(
      EnvFilter::builder()
        .with_default_directive(Level::INFO.into())
        .from_env_lossy()
        .add_directive("tower_http=debug".parse().unwrap()),
    )
    .with(fmt::layer().with_target(true))
    .init();
}

pub fn ensure_dir(path: &Path) -> io::Result<()> {
  match DirBuilder::new().mode(0o700).recursive(true).create(path) {
    Ok(()) => Ok(()),
    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(()),
    Err(e) => Err(e.into()),
  }
}

pub fn ensure_file(path: &Path, contents: &[u8]) -> io::Result<()> {
  match OpenOptions::new().write(true).create_new(true).open(path) {
    Ok(mut f) => f.write_all(contents),
    Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(()),
    Err(e) => Err(e.into()),
  }
}
