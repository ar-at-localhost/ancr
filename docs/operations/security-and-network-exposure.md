# Security and network exposure

**ancr** is designed for a trusted local network. It has no user accounts, authentication,
authorization, or TLS, and it does not sign or verify Nix packages. Treat every machine and
service that can reach the **ancr** ports as trusted, and keep **ancr** off untrusted networks and
the public internet.

## Trust model

- **No HTTP authentication or TLS.** Every cache route and management endpoint on the HTTP port
  can be used without credentials over plain HTTP.
- **No package signing.** **ancr** does not create signatures and does not validate uploaded
  artifacts. Nix signature checks, when enabled on a client, remain the client's responsibility.
- **Open peer discovery.** Any machine on the local network segment can announce a peer alias and
  appear in `ancr ls`. A machine using a duplicate alias may receive pushes or cleanup requests
  intended for another machine.
- **Read-only is not access control.** Setting `cache.write = false` stops **ancr** from saving
  new copies while serving and makes the CLI refuse to push to that cache. The HTTP `/push` and
  `/cleanup` routes are still reachable without authentication and are not restricted by
  `cache.write`.

## Network ports

| Traffic | Port | Default | Notes |
| --- | --- | --- | --- |
| Cache HTTP and API | TCP | `server.port`, `10001` | Binds to `server.host` (`0.0.0.0`) |
| Peer connections | TCP | `p2p.port`, default `10000` | Listens on all interfaces |
| Peer discovery | UDP | `5353` | Multicast discovery on the local segment |

The NixOS module opens the configured TCP ports and UDP port `5353` in the NixOS firewall on all
interfaces. This makes the cache reachable from the networks attached to the machine. If the host
has an untrusted interface, put **ancr** machines on a trusted VLAN or private network and restrict
the ports with firewall rules or network isolation.

Do not forward these ports from the internet. If machines at different sites need to share a
cache, connect the sites with a trusted VPN or private routed network and allow only the expected
peers. Discovery uses local multicast, so it may not cross VLANs, VPNs, or routers without extra
network configuration.

Setting `server.host = "127.0.0.1"` limits the HTTP listener to local clients, but the P2P listener
still binds all interfaces and other machines can no longer fetch this cache. Use firewall rules
or network separation rather than relying on `server.host` alone.

## What a reachable client can do

Anyone who can reach the HTTP port can:

- **Download cached paths.** The `/store/...` routes serve cached paths and can generate responses
  for paths in the local `/nix/store` when the hash is known, even on a read-only peer.
- **Read metadata.** `/info` returns aliases, addresses, cache configuration, and discovered
  peers. `/list` returns cached path hashes on writable caches.
- **Write to the cache.** `/lock` and `/push` accept uploads. Unauthenticated clients can fill the
  cache disk or place invalid files in the cache. **ancr** does not verify the uploaded NAR against
  its narinfo hash or check signatures.
- **Delete cached paths.** `/cleanup-list` and `/cleanup` can remove entries from the cache
  directory. Cleanup never removes paths from `/nix/store`, but a client on the network can remove
  cached copies and cause other machines to fetch or rebuild them again.
- **Receive or intercept pushes.** Peer aliases are not authenticated. A malicious or misconfigured
  peer on the network can announce an alias and appear as the target of a push or cleanup.

The cache directory can therefore contain copies of paths from `/nix/store`, including internal
packages or other files you expected to stay on one machine. Do not store secrets in `/nix/store`
on a machine whose **ancr** port is reachable by untrusted clients, and keep cached copies in mind
when planning backups and cleanup.

## Package integrity

**ancr** serves narinfo metadata and NAR archives as binary cache content. It does not add
signatures to paths and does not verify that a signed package actually matches a trusted key.
Nix clients still apply their own signature and hash checks, and the original narinfo may include
`Sig:` lines from another cache or signer. Do not disable Nix signature checks or configure a
client to trust a cache on an untrusted network.

## Hardening checklist

- Keep **ancr** machines on a trusted LAN or VLAN, and do not expose their ports to the internet.
- Review the NixOS firewall openings on machines with multiple network interfaces. The module's
  defaults open the **ancr** ports on every interface, so add network-level restrictions if the
  host is reachable from an untrusted network.
- Use a VPN or private routed network for multi-site access instead of port forwarding.
- Use a unique `p2p.alias` for every machine and inspect `ancr ls` if the peer list looks
  unexpected.
- Set `cache.write = false` where you only want to reduce local cache copies. Remember that it is
  not a security boundary; protect the HTTP port with the network instead.
- Clean up old cache paths and monitor free disk space. There is no quota, and a reachable client
  can consume cache space or delete cached paths.
- Treat the host as trusted infrastructure. The NixOS service runs without a dedicated user and
  creates a new cache directory with owner-only permissions, but its contents are exposed over the
  network.

See [Requirements and limitations](../overview/requirements.md), the
[configuration file reference](../reference/configuration-file.md), and
[cache files and HTTP interface](../reference/cache-files-and-http-interface.md) for the relevant
settings and routes.
