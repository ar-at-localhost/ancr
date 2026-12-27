# CLI commands

The `ancr` executable runs the **ancr** service when invoked without a subcommand. The
subcommands inspect peers, push Nix store paths into a cache, and clean caches. Every command
loads configuration as described in the [configuration file reference](configuration-file.md).

Options shown with `<BOOL>` require an explicit `true` or `false` value, such as `--yes true`.
They are not bare flags.

## Global options

```text
ancr [OPTIONS] [COMMAND]
```

- Running `ancr` without a command starts the **ancr** service and keeps running until stopped.
  The NixOS module uses this form for the `ancr` systemd service.
- `-c, --config <CONFIG>` loads a TOML configuration file layered over `/etc/ancr.toml`. It is a
  global option and must come before the subcommand.
- `-h, --help` prints usage help, and `-V, --version` prints the version.

## ancr list-servers

List the local machine and the peers it has discovered. The command is also available as
`ancr ls`.

```bash
ancr ls [OPTIONS]
```

- `-s, --server <ADDRESS>` queries a different server instead of the local one. Pass an address
  without the `http://` prefix, such as `192.168.1.20:10001`. Without this option, the command
  queries `localhost` using `server.port` from the configuration.
- `-j, --json <BOOL>` prints the raw JSON server information instead of the formatted list. Use
  `ancr ls --json true` to enable it.

The formatted list shows each address and alias:

```text
[*] http://localhost:10001 desktop
[*] http://192.168.1.20:10001 laptop
(*) http://192.168.1.30:10001 media
```

Square brackets mark a writable cache, while round brackets mark a read-only peer. The first line
is the local machine, followed by discovered peers.

## ancr push

Push a local Nix store path to a cache. The command is also available as `ancr p`.

```bash
ancr push [OPTIONS] <PATH>
```

`<PATH>` must be an existing Nix store path, such as `/nix/store/...`. By default, the command
pushes the path and the paths it references.

- `-s, --server <ALIAS>` sends the push to the peer with that alias instead of the local machine.
  The local **ancr** service resolves the alias through peer discovery, so the target must be
  running, discovered, and writable. If the option is omitted, the push targets the local cache.
- `-R, --nonrecursive <BOOL>` pushes only the given path and omits its referenced paths when set
  to `true`. The default is `false`.
- `-I, --deps <BOOL>` also pushes build-time dependencies when set to `true`. The default is
  `false`.

The command prints one line per path with a status symbol: `+` for uploaded, `-` for a path the
target already has, and `*` for a failed upload. A final summary reports uploaded, error, and
skipped counts. The number of simultaneous uploads is controlled by
`cache.push_concurrency`.

## ancr cleanup

Remove cached paths from a cache. The command is also available as `ancr c`.

```bash
ancr cleanup [OPTIONS]
```

With no path option, cleanup selects cached paths older than 90 days. If nothing matches, it
prints `No path to be cleaned.` and exits. Cleanup removes files only from the target cache
directory, never from `/nix/store`.

- `-P, --path <PATH>` cleans a specific cached store path instead of paths selected by age. This
  option cannot be combined with `--paths-older-than`.
- `-r, --recursive <BOOL>` with `--path` also removes paths referenced by the given path when set
  to `true`. The default is `false`. This option applies only to `--path`.
- `-O, --paths-older-than <DURATION>` selects paths older than the given duration. Use humantime
  notation such as `30days`, `12hours`, or `90days`. The default when no path is given is
  `90days`.
- `-s, --server <ALIAS>` cleans the cache on the peer with that alias instead of the local
  machine. As with pushing, the local **ancr** service resolves the alias through discovery.
- `-Y, --yes <BOOL>` skips the confirmation prompt when set to `true`. The default is `false`.

Without `--yes true`, cleanup lists the selected paths and asks for confirmation. Enter `Y` to
proceed. Deleted paths print with `-`, failed paths with `*`, and a final summary reports deleted
and failed counts. Cleanup does not check whether another cached path still references a path it
removes, so choose an age or path carefully.

Example cleanup on a peer without the prompt:

```bash
ancr cleanup --server storage --paths-older-than 30days --yes true
```

## Related pages

- [Configuration file reference](configuration-file.md)
- [Cache files and HTTP interface](cache-files-and-http-interface.md)
- [Discover and target servers](../guides/discover-and-target-servers.md)
- [Push and clean up automatically](../guides/automatic-push-and-cleanup.md)
