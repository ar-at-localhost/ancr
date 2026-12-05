use libp2p::Multiaddr;
use std::net::Ipv4Addr;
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
