# Discover and target servers

**ancr** machines find each other automatically on the local network. Each machine has an alias,
and commands and settings use that alias to choose which machine to push to or clean up. You do
not need to maintain a list of peer addresses.

## Set an alias

An alias identifies a machine in the homelab. The NixOS module defaults it to the machine's
hostname, but you can set it explicitly:

```nix
services.ancr.config.p2p.alias = "storage";
```

Use a unique alias for every machine. If two machines share an alias, a command or setting that
targets that alias may reach either one.

## See discovered machines

On any machine running **ancr**, list the local machine and the peers it has discovered:

```bash
ancr ls
```

The local machine always appears in the list. Other machines appear after discovery finds them,
which can take a few seconds after boot:

```text
[*] http://localhost:10001 desktop
[*] http://192.168.1.20:10001 laptop
(*) http://192.168.1.30:10001 media
```

Each line shows an address and the machine's alias. Square brackets indicate a cache with writing
enabled, while round brackets indicate a read-only peer. A read-only peer still takes part in
discovery and can serve paths, but it cannot receive pushes.

## Target another machine

Set `server` to the alias of the machine that should receive a push or run cleanup. For example,
to push to a storage machine automatically:

```nix
services.ancr.autoPush = {
  enable = true;
  server = "storage";
};
```

The local **ancr** instance resolves the alias through discovery and sends the request to that
peer. The target must be online and discovered when the job runs. Using the alias instead of a
fixed IP address means the target can change address without updating every machine.

CLI commands accept the same alias through `--server`:

```bash
ancr push --server storage /nix/store/...
ancr cleanup --server storage --paths-older-than 30days
```

When `server` or `--server` is omitted, the command targets the local machine. Pushing and cleanup
also require the target cache to have writing enabled.

## When a peer is not discovered

If `ancr ls` does not show another machine that is running **ancr**, check these points:

- Both machines are on the same local network segment and can reach each other.
- Multicast traffic is allowed. Guest Wi-Fi isolation, some VLAN setups, and routers that block
  multicast can prevent discovery.
- The alias is spelled correctly and is not duplicated in the list.
- The target machine is running and its **ancr** service is active.

The NixOS module opens the ports **ancr** needs on each machine. Network firewalls or equipment
between machines can still block them; the [requirements page](../overview/requirements.md) covers
the network expectations in more detail.
