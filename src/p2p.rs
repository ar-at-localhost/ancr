use anyhow::Result;
use libp2p::futures::StreamExt;
use libp2p::request_response::ProtocolSupport;
use libp2p::{
  PeerId, SwarmBuilder, mdns, noise,
  swarm::{NetworkBehaviour, SwarmEvent},
  tcp, yamux,
};
use libp2p::{StreamProtocol, request_response};
use serde::{Deserialize, Serialize};
use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use std::{collections::HashMap, time::SystemTime};

use crate::cfg::Cfg;
use crate::utils::ip4;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct P2PReq {}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct P2PRep {
  alias: String,
  port: u16,
  write: bool,
}

enum P2PEvent {
  Mdns(mdns::Event),
  RequestResponse(request_response::Event<P2PReq, P2PRep>),
}

impl From<mdns::Event> for P2PEvent {
  fn from(event: mdns::Event) -> Self {
    Self::Mdns(event)
  }
}

impl From<request_response::Event<P2PReq, P2PRep>> for P2PEvent {
  fn from(event: request_response::Event<P2PReq, P2PRep>) -> Self {
    Self::RequestResponse(event)
  }
}

#[derive(NetworkBehaviour)]
#[behaviour(to_swarm = "P2PEvent")]
struct P2PBehavior {
  mdns: mdns::tokio::Behaviour,
  request_response: request_response::cbor::Behaviour<P2PReq, P2PRep>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PeerStatus {
  Online,
  Offline,
}

#[derive(Debug, Clone)]
pub struct Peer {
  pub id: PeerId,
  pub alias: String,
  pub address: Option<SocketAddrV4>,
  pub status: PeerStatus,
  pub last_seen: SystemTime,
  pub write: bool,
}

#[derive(Clone, Debug)]
pub struct PeerRegistry {
  peers: Arc<RwLock<HashMap<PeerId, Peer>>>,
  self_node: Arc<RwLock<Option<PeerId>>>,
}

impl PeerRegistry {
  pub fn new() -> Self {
    Self {
      peers: Arc::default(),
      self_node: Arc::default(),
    }
  }

  pub fn self_id(&self) -> Option<PeerId> {
    *self.self_node.read().unwrap()
  }

  pub fn online(&self, omit: Option<PeerId>) -> Vec<Peer> {
    let Some(self_id) = *self.self_node.read().unwrap() else {
      return Vec::from([]);
    };

    self
      .peers
      .read()
      .unwrap()
      .values()
      .filter(|p| p.id != self_id && Some(p.id) != omit && p.status == PeerStatus::Online)
      .cloned()
      .collect()
  }

  pub fn peer_in(&mut self, id: PeerId) -> Peer {
    let now = SystemTime::now();
    let mut peers = self.peers.write().unwrap();

    match peers.get_mut(&id) {
      Some(peer) => {
        peer.last_seen = now;
        peer.clone()
      }
      None => {
        let peer = Peer {
          id,
          alias: "".to_string(),
          status: PeerStatus::Offline,
          last_seen: now,
          address: None,
          write: false,
        };

        peers.insert(id, peer.clone());
        peer
      }
    }
  }

  pub fn peer_out(&mut self, id: PeerId) -> Option<Peer> {
    let mut peers = self.peers.write().unwrap();

    match peers.get_mut(&id) {
      Some(peer) => {
        peer.status = PeerStatus::Offline;
        Some(peer.clone())
      }
      None => None,
    }
  }

  // configure peej
  pub fn peer_cnfg(&mut self, id: &PeerId, alias: String, addr: Option<SocketAddrV4>, write: bool) {
    let mut peers = self.peers.write().unwrap();

    if let Some(peer) = peers.get_mut(id) {
      peer.alias = alias;
      peer.address = addr;
      peer.write = write;

      peer.status = if addr.unwrap().port() != 0 {
        PeerStatus::Online
      } else {
        PeerStatus::Offline
      };
    }
  }
}

pub struct P2P {
  cfg: Cfg,
  registry: PeerRegistry,
}

impl P2P {
  pub fn new(cfg: Cfg, registry: PeerRegistry) -> Self {
    Self { cfg, registry }
  }

  pub async fn run(mut self) -> Result<()> {
    let mut swarm = SwarmBuilder::with_new_identity()
      .with_tokio()
      .with_tcp(
        tcp::Config::default(),
        noise::Config::new,
        yamux::Config::default,
      )?
      .with_behaviour(|key| {
        Ok(P2PBehavior {
          mdns: mdns::tokio::Behaviour::new(mdns::Config::default(), key.public().to_peer_id())?,
          request_response: request_response::cbor::Behaviour::new(
            [(StreamProtocol::new("/ancr/rr/1"), ProtocolSupport::Full)],
            request_response::Config::default(),
          ),
        })
      })?
      .with_swarm_config(|c| c.with_idle_connection_timeout(Duration::from_secs(30)))
      .build();

    *self.registry.self_node.write().unwrap() = Some(*swarm.local_peer_id());
    swarm.listen_on(format!("/ip4/0.0.0.0/tcp/{}", self.cfg.p2p.port).parse()?)?;
    let mut ips: HashMap<PeerId, Ipv4Addr> = HashMap::new();

    loop {
      match swarm.select_next_some().await {
        // discovered
        SwarmEvent::Behaviour(P2PEvent::Mdns(mdns::Event::Discovered(list))) => {
          for (peer, addr) in list {
            let ip = ip4(&addr);
            let has_ip = ip.is_some();

            let address = if has_ip {
              format!("@{}", SocketAddrV4::new(ip.unwrap(), 0))
            } else {
              "".to_string()
            };

            let peer_in = self.registry.peer_in(peer);
            let tag = if peer_in.status == PeerStatus::Offline {
              "+"
            } else {
              "~"
            };

            if has_ip && peer_in.status == PeerStatus::Offline {
              ips.insert(peer, ip.unwrap());

              swarm
                .behaviour_mut()
                .request_response
                .send_request(&peer, P2PReq {});
            }

            println!("{tag} {peer}{address}")
          }
        }

        // messages (exchange)
        SwarmEvent::Behaviour(P2PEvent::RequestResponse(request_response::Event::Message {
          peer,
          message,
          ..
        })) => match message {
          request_response::Message::Request { channel, .. } => {
            let _ = swarm.behaviour_mut().request_response.send_response(
              channel,
              P2PRep {
                alias: self.cfg.p2p.alias.clone(),
                port: self.cfg.server.port,
                write: self.cfg.cache.write.unwrap_or(false),
              },
            );
          }
          request_response::Message::Response { response, .. } => {
            if let Some(ip) = ips.get(&peer) {
              let http = SocketAddrV4::new(*ip, response.port);
              self
                .registry
                .peer_cnfg(&peer, response.alias, Some(http), response.write);
              println!("~ {peer}@{http}")
            }
          }
        },

        // disconnected
        SwarmEvent::Behaviour(P2PEvent::Mdns(mdns::Event::Expired(list))) => {
          for (peer, _) in list {
            if let Some(peer) = self.registry.peer_out(peer) {
              println!(
                "- {}@{}",
                peer.id,
                peer
                  .address
                  .map(|v| v.to_string())
                  .unwrap_or("-".to_string())
              )
            }
          }
        }

        _ => {}
      }
    }
  }
}
