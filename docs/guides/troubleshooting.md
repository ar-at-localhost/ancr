# Troubleshooting

This page covers common problems with **ancr** on a homelab. Start by checking the service and
job logs, then use the sections below to narrow down the problem.

## Check the logs

The main service runs as `ancr`, and the automatic jobs run as `ancr-auto-push` and
`ancr-auto-cleanup`. View their status and recent output with:

```bash
systemctl status ancr
journalctl -u ancr
journalctl -u ancr-auto-push
journalctl -u ancr-auto-cleanup
```

You can also inspect the automatic job timers and their next run times:

```bash
systemctl list-timers 'ancr-auto-*'
```

Log messages from the service include cache saves, peer discovery attempts, and requests served
from other machines. Errors from push, cleanup, or startup usually appear here first.

## The service does not start

Check `systemctl status ancr` and `journalctl -u ancr` for the error. Common causes are a port
already in use and an invalid configuration value.

- If another program is using the configured port, change `p2p.port` or `server.port` in
  `services.ancr.config`. The defaults are `10000` for peer discovery and `10001` for the cache
  server.
- If the configuration is rejected, check the values under `services.ancr.config` against the
  configuration file reference. The module writes the generated file to `/etc/ancr.toml`.
- Confirm that `services.ancr.enable = true` is present on the machine and that the configuration
  was rebuilt and switched after the change.

## Peers do not appear in ancr ls

If `ancr ls` shows only the local machine, the machines are not discovering each other. Check:

- Both machines have **ancr** enabled and `systemctl status ancr` reports the service is active.
- The machines are on the same local network segment. Discovery uses multicast, which is often
  blocked between VLANs, guest Wi-Fi networks, or isolated network ports.
- The NixOS firewall permits the ports opened by the module. The default setup allows TCP ports
  `10000` and `10001` and UDP port `5353`; a custom firewall rule or an upstream router can still
  block them.
- Each machine has a unique alias. If two machines use the same alias, targeting that alias is
  ambiguous.

Allow a few seconds after boot for discovery to finish before assuming a peer is missing.

## A target server cannot be reached

When a push or cleanup command reports that it cannot reach a server, check the alias on the
machine running the command:

```bash
ancr ls
```

The target alias must appear in the list and the target machine must be online. A typo in
`server` or `--server` also produces an unreachable-server error.

For automatic push, the target must have cache writing enabled. In `ancr ls`, square brackets
mark a writable cache and round brackets mark a read-only peer. Pushing to a read-only peer fails
even though the machine is online.

If NixOS rejects the configuration with `Auto push requires cache writing to be enabled`, either
set `services.ancr.config.cache.write = true` or set `services.ancr.autoPush.server` to a writable
peer's alias.

## Automatic push or cleanup is not running

First confirm that the feature is enabled and inspect its timer and log:

```bash
systemctl list-timers 'ancr-auto-push.timer'
journalctl -u ancr-auto-push
```

Use `ancr-auto-cleanup` for cleanup instead. Automatic jobs run once at boot and then follow
their `schedule`, which defaults to `daily`. A failed run is logged but does not stop future timer
runs.

If a job runs but does nothing useful:

- For cleanup, `No path to be cleaned.` is normal when no cached path is older than `olderThan`.
  Lower the age if you expect something to be removed.
- For push, check that the custom wrapper or `server` setting points at a writable target and that
  the target is discovered. If you use a custom `extraPaths` script package, check its log output
  for errors.
- Cleanup only removes files from the **ancr** cache directory. It never removes paths from
  `/nix/store`.

## A path is missing from the cache

A machine's cache only contains paths that have been pushed or served with cache writing enabled.
Nix falls back to building or downloading a path when no cache provides it, so a missing cache
entry does not always look like an error.

Check what automatic push is configured to include:

- By default, it pushes `/run/current-system` and its dependencies.
- `buildDeps = true` adds build-time dependencies, and `extraPaths` adds specific paths.
- `gcroots = true` adds all garbage collection roots.
- If automatic push is enabled, changes made after boot are pushed at the next scheduled run, the
  next boot, or a manual push.

The target must also have cache writing enabled. If a path is still missing, try the manual push
command on the machine that has the path and inspect its output and the target's log.

## Cache disk usage is high

Cached files live in the cache directory, which defaults to `/var/lib/ancr/store`. Run cleanup
manually with a suitable age or inspect the automatic cleanup log. Remember that cleanup checks
path age only and does not protect paths that another cached path depends on, so shorten the age
only when the machines can tolerate older cached paths disappearing.
