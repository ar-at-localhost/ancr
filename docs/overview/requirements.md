# Requirements and limitations

**ancr** is intended for a homelab of NixOS machines on a trusted local network. Before setting it
up, check that the machines and network meet the requirements below.

## Requirements

- **NixOS machines.** **ancr** is distributed as a NixOS module. The examples in this book use
  NixOS flakes. Packages are provided for `x86_64-linux` and `aarch64-linux`.
- **A local network.** Machines that should share paths need to reach each other over the LAN.
  Automatic discovery also needs multicast traffic, so machines on the same network segment work
  best.
- **Network discovery allowed.** The NixOS module opens the required firewall ports, but your
  network equipment must not block local discovery. Guest Wi-Fi isolation, some VLAN setups, and
  routers that filter multicast traffic can prevent peers from finding each other.
- **Disk space for the cache.** Each machine with cache writing enabled keeps copies of paths in
  its cache directory. The default is `/var/lib/ancr/store`, and a different location can be
  configured if needed. Cleanup helps keep this space under control.

## Limitations

- **Trusted LAN only.** **ancr** does not provide authentication or encryption, and it does not
  sign packages. Its cache and management functions should only be reachable from a trusted
  local network. Do not expose it directly to the internet or an untrusted network.
- **Compression is xz only.** The cache currently compresses archives with xz. Support for zstd
  and gzip is planned for a future release.
- **Early development.** **ancr** is experimental, so expect changes between releases, including
  changes that may require adjusting your configuration.
