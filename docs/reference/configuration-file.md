# Configuration file

**ancr** reads its settings from `/etc/ancr.toml` by default. On NixOS, the module generates this
file from `services.ancr.config` and fills in defaults such as the peer alias and ports. The
generated file is replaced on every rebuild, so change `services.ancr.config` in your NixOS
configuration instead of editing `/etc/ancr.toml` by hand.

## How settings are loaded

**ancr** combines settings from several sources. Later sources override values from earlier ones:

1. `/etc/ancr.toml`, if the file exists.
2. A file passed with `--config` or `-c`, if present. This file is layered over
   `/etc/ancr.toml`.
3. Environment variables prefixed with `ANCR_`.
4. Built-in defaults for any value not set by the sources above.

The `--config` option is a global option and comes before the subcommand:

```bash
ancr --config /path/to/ancr.toml ls
```

A file passed with `--config` must exist. The default `/etc/ancr.toml` is optional, and all
commands, including `ls`, `push`, and `cleanup`, load configuration before they run.

## Example file

A complete `/etc/ancr.toml` with all available keys looks like this:

```toml
[p2p]
alias = "nixos-machine"
port = 10000

[server]
host = "0.0.0.0"
port = 10001

[cache]
store = "/var/lib/ancr/store"
write = true
push_concurrency = 1

[cache.compression]
algo = "xz"
level = "best"
```

The same values in a NixOS configuration are set under `services.ancr.config`:

```nix
services.ancr.config = {
  p2p = {
    alias = "nixos-machine";
    port = 10000;
  };

  server = {
    host = "0.0.0.0";
    port = 10001;
  };

  cache = {
    store = "/var/lib/ancr/store";
    write = true;
    push_concurrency = 1;

    compression = {
      algo = "xz";
      level = "best";
    };
  };
};
```

## Peer discovery

- `p2p.alias` is the name used for this machine in peer lists and `server` settings. The NixOS
  module defaults it to `config.networking.hostName`; the binary's own default is an empty
  string. Choose a unique alias for every machine in the homelab.
- `p2p.port` is the TCP port used for peer connections and defaults to `10000`. Discovery
  multicast uses UDP port `5353` in addition to this port.

## HTTP server

- `server.host` is the address the cache HTTP server listens on. It defaults to `0.0.0.0`, which
  accepts connections on all interfaces. Use `127.0.0.1` only if all clients are on the same
  machine.
- `server.port` is the port for the cache HTTP interface and defaults to `10001`. The NixOS module
  configures Nix to use `http://localhost:<server.port>/store` and opens this port in the
  firewall.

## Cache

- `cache.store` is the directory where **ancr** keeps cached paths. It defaults to
  `/var/lib/ancr/store`. The service creates the directory when it starts, and cleanup removes
  files only from this directory.
- `cache.write` controls whether **ancr** saves newly served paths and accepts pushes. It defaults
  to `true`. Set it to `false` for a read-only peer that serves existing cached paths and fetches
  paths from other machines without storing new ones.
- `cache.push_concurrency` is the number of store paths uploaded at the same time during a push.
  It defaults to `1`. Raising it can make large pushes faster while using more network and CPU
  resources.

## Compression

- `cache.compression.algo` selects the compression algorithm for cached NAR files. Only `xz` is
  currently supported, and it is the default.
- `cache.compression.level` selects the compression level. `best` is the default and produces
  smaller files more slowly. `fastest` produces larger files more quickly.

## Environment variables

Every configuration key can be set with an `ANCR_` environment variable. Replace dots with
underscores and use uppercase letters: `p2p.alias` becomes `ANCR_P2P_ALIAS`, and `cache.store`
becomes `ANCR_CACHE_STORE`. Environment variables override values from configuration files and
are useful for wrappers that choose settings at service start.

```bash
ANCR_P2P_ALIAS=storage ANCR_CACHE_WRITE=false ancr ls
```

Boolean values use `true` or `false`. The [NixOS module options](nixos-module-options.md) page
lists the corresponding module options, schedules, and automatic push and cleanup settings. For
the cache layout and HTTP routes, see
[Cache files and HTTP interface](cache-files-and-http-interface.md).
