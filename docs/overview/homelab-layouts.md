# Homelab layouts

Every NixOS machine in the homelab should run **ancr** and take part as a peer. What changes between
layouts is where cached copies are kept and which machines clean them up.

## Every machine keeps a cache

This is the default and simplest layout. Cache writing is enabled on every machine, so each one
keeps its own copies of the paths it serves and receives.

Automatic pushing sends a machine's system and its dependencies to its own local cache by default.
Automatic cleanup then removes old or unwanted copies from that same cache. Peers can request
paths from each other whenever one of them has a copy.

This spreads disk usage across the homelab and keeps each machine's cached paths available while
that machine is online. It is a good fit when machines have similar storage space and most of them
stay on.

## Shared storage machines

In this layout, a few machines keep the cache copies while the rest run as read-only peers. A
read-only machine still runs **ancr**, still discovers and serves peers, and still uses its local
Nix store. It simply does not save new copies when serving paths.

A read-only machine can still push its system to another peer. Automatic pushing can target a
chosen storage machine by its alias, and automatic cleanup can run there instead. This keeps disk
usage low on smaller machines while still making their systems available to the homelab.

Because the copies live on the storage machine, paths that exist only there cannot be served
while that machine is offline. Machines that still have a path in their local Nix store can serve
it themselves, and further peers can serve as additional storage machines if needed.

## Choosing a layout

| Consideration | Every machine keeps a cache | Shared storage machines |
| --- | --- | --- |
| Disk usage | Spread across the homelab | Concentrated on storage machines |
| Availability | Each online machine serves its cache | Storage machines must be online |
| Typical machines | Desktops and servers with spare disk | Hosts with less disk space |

You can mix the two layouts. Some machines can keep full local caches while others push to a
shared storage machine. In every case, each machine runs **ancr** and participates as a peer; the
[automatic push and cleanup guide](../guides/automatic-push-and-cleanup.md) covers the per-machine
configuration.

For complete example setups, see [Recipes](../guides/recipes.md).
