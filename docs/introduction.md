# Introduction

**ancr** is a binary cache server for NixOS homelabs. It lets machines on the same local network
share prebuilt packages and other Nix store paths, so a package built or downloaded on one machine
can be reused by the others.

Rather than a single central cache server, **ancr** is meant to run on every machine in the
homelab. Each machine runs an **ancr** instance that acts as both a cache and a peer: it keeps a
local cache, serves it over the network, finds other **ancr** instances on the LAN, and can ask
them for paths it does not have. The NixOS module also configures Nix on the same machine to use
its local **ancr** instance automatically.

## What **ancr** provides

- Shares prebuilt Nix store paths from a local cache over the local network.
- Compresses cached paths to save disk space and transfer time.
- Remembers paths in a configurable cache directory so they can be served again later.
- Finds other machines running **ancr** on the local network.
- Fetches paths from peers when they are not available locally.
- Pushes paths into a cache, either automatically on a schedule or manually.
- Removes cached paths by path or age, either automatically on a schedule or manually.
- Configures the service, firewall, and Nix settings on each machine through a NixOS module.

## How it is used

Enable `services.ancr` on each NixOS machine in the homelab. Automatic pushing and cleanup are
configured through the same module. The result is a group of peers where every machine uses its
own local cache and can still benefit from paths held by other machines.

Adding a remote **ancr** instance directly as a Nix substituter without running **ancr** on that
machine is possible, but it is not the intended setup. A machine configured only that way does not
take part as a peer and does not benefit from the automatic push and cleanup features.

## Project status and scope

**ancr** is experimental and in early development. Expect rapid changes, including breaking
changes between releases.

**ancr** is intended for trusted local networks. It does not provide authentication, encryption,
or package signing. Remote upstream caches are planned for a future release.
