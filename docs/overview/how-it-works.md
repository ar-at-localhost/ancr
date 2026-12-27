# How **ancr** works

**ancr** runs as a service on every NixOS machine in the homelab. Each machine keeps its own
cache and works with the other machines running **ancr** as peers. The NixOS module sets up Nix
on each machine to use its own local **ancr** instance, so the machines do not need to be told
about each other's addresses.

## What each machine does

- **Serves a local cache.** Nix on the machine asks its local **ancr** for store paths it wants
  to use. **ancr** returns cached copies when it has them.
- **Uses the local Nix store.** If a path is not in the cache yet, **ancr** can prepare it from
  the machine's own Nix store and optionally keep a copy in the cache for later.
- **Talks to peers.** If the path is not available on the machine, **ancr** asks other machines
  on the local network. If a peer has the path, it is passed back to Nix.
- **Shares paths with peers.** Paths can be pushed into a cache so other machines can use them,
  either on a schedule or manually.

## Following a request

When Nix needs a store path, it asks the local **ancr** instance first:

1. **ancr** checks its cache. If the path is already cached, it is returned.
2. If it is not cached, **ancr** checks the local Nix store. If the path is there, **ancr**
   prepares it and, when cache writing is enabled, saves it in the cache.
3. If the local machine does not have the path either, **ancr** asks online peers on the local
   network and returns the path from a peer that has it.
4. If no machine can provide it, **ancr** reports that the path is missing and Nix continues as
   it normally would, for example by building or downloading the path.

```text
Nix on machine A
      |
      v
ancr on machine A ---- asks peers ----> ancr on machine B
      |                                      |
  local cache                            local cache
  local Nix store                        local Nix store
```

The local machine does not need to know which peer holds a path; its own **ancr** instance finds
the path through the peer network.

## Cache copies and read-only machines

**ancr** keeps a separate cache from the Nix store. With cache writing enabled, paths served from
the local Nix store and paths sent by pushes are saved in the cache for later use. This is the
default.

With cache writing disabled, a machine still runs **ancr** and can serve existing cached paths,
use its local Nix store, and fetch paths from peers. It does not save new files to its cache and
cannot receive pushes; other machines see it as read-only.

## Pushing and cleanup

By default, pushing copies a store path and the paths it depends on into a target cache. The
target can be the local **ancr** instance or another peer in the homelab. Automatic pushing runs at
boot and on a schedule, keeping the machine's current system and dependencies available to the
other machines. Manual pushing and all options are described in the CLI reference.

Cleanup removes copies from the cache directory. It can remove a specific path or paths older than
a given age. It does not remove anything from `/nix/store` on the machine.

## Finding other machines

Each **ancr** instance announces itself and listens for other instances on the same local network
segment. This discovery works automatically; no list of peers needs to be configured. Each peer
is identified by an alias, which defaults to its machine's hostname. Aliases should be unique in
the homelab so commands can choose the intended peer.

The NixOS module opens the required network ports, but machines must be on the same local network
segment for discovery to work. VLANs or networks that block multicast traffic may need extra
configuration.
