# Push and clean up automatically

**ancr** can keep caches maintained automatically with systemd timers. Automatic push sends each
machine's current system and selected extra paths into a cache, and automatic cleanup removes
cached paths older than a chosen age. Both are configured through the NixOS module and run at boot
and on a schedule.

## Push automatically

Enable automatic pushing in the machine's NixOS configuration:

```nix
services.ancr.autoPush.enable = true;
```

By default, this pushes `/run/current-system` and its dependencies to the machine's own local
cache. Cache writing is enabled by default, so no further cache setting is needed. Other machines
can then fetch those paths from this peer.

Automatic pushing runs when the machine boots and then on a systemd timer that defaults to
`daily`. Changes made while the machine is running are not pushed until the next scheduled run,
the next boot, or a manual push.

### Choose a schedule

Set `schedule` to change when the push timer runs after boot:

```nix
services.ancr.autoPush = {
  enable = true;
  schedule = "weekly";
};
```

`schedule` accepts a systemd calendar expression such as `daily`, `weekly`, or
`"*-*-* 03:00:00"`, or a list of expressions. The default is `daily`. The job still runs once at
boot regardless of the schedule.

### Push to another machine

To send a machine's paths to a different peer, set `server` to that peer's alias. The alias is
usually the target machine's hostname:

```nix
services.ancr.autoPush = {
  enable = true;
  server = "storage";
};
```

The target peer must have cache writing enabled. The pushing machine does not need cache writing
enabled when `server` is set; it can be a read-only peer. If cache writing is disabled and
`server` is left unset, the NixOS configuration fails validation.

### Push extra paths

These optional settings select more content to push:

```nix
services.ancr.autoPush = {
  enable = true;

  defaultPath = "/run/current-system";

  extraPaths = ''
    ${pkgs.hello}
    ${pkgs.ripgrep}
  '';

  buildDeps = true;
  gcroots = true;
};
```

- `defaultPath` is the main path pushed by each automatic run. It defaults to
  `/run/current-system`, the active NixOS system. Symlinks are resolved before pushing.
- `extraPaths` adds more paths, one per line. You can also set it to a package that runs and
  prints one store path per line.
- `buildDeps` also pushes build-time dependencies, making more packages available at the cost of
  using more cache space.
- `gcroots` pushes all garbage collection roots under `/nix/var/nix/gcroots`.

### Generate extra paths dynamically

Use a plain `extraPaths` string when the paths are known when you write the configuration. Set
`extraPaths` to a package instead when the list needs to be produced from current system state
whenever push runs. For example, another tool may write a list of paths to a file, or a script may
select paths from symlinks or profiles that change between rebuilds.

The package's executable runs whenever automatic push runs. It must print one store path per
line; blank lines are ignored, symlinks are resolved, and paths outside `/nix/store` are skipped.

This example reads paths from a file that can be updated without rebuilding NixOS:

```nix
extraPaths = pkgs.writeShellScriptBin "ancr-extra-paths" ''
  if [ -f /etc/ancr-extra-paths ]; then
    cat /etc/ancr-extra-paths
  fi
'';
```

The file is read on each automatic run, so changes take effect at the next scheduled run or reboot
without rebuilding NixOS.

## Clean up automatically

Enable automatic cleanup to remove old cache entries at boot and on a schedule:

```nix
services.ancr.autoCleanup.enable = true;
```

By default, cleanup runs when the machine boots and then daily, removing cached paths older than
90 days from the local cache. If automatic push is also enabled, push runs before cleanup. Cleanup
removes files only from the **ancr** cache directory, never from `/nix/store`.

### Choose an age, schedule, and target

```nix
services.ancr.autoCleanup = {
  enable = true;
  olderThan = "30days";
  schedule = "weekly";
  server = "storage";
};
```

- `olderThan` sets the minimum age of paths to remove. It uses a duration such as `30days` or
  `180days`. The default is `90days`.
- `schedule` sets when the cleanup timer runs after boot. It uses the same systemd calendar
  expressions as automatic push and also defaults to `daily`. Cleanup still runs once at boot.
- `server` optionally sets the peer alias whose cache should be cleaned. When omitted, the local
  machine's cache is cleaned.

For a shared storage machine, run cleanup on that machine or point `server` at it. Cleanup does
not check whether another cached path still depends on a path it removes, so choose an age that
keeps the dependencies your machines need.

## Checking automatic jobs

Each job runs as a systemd service triggered by a timer, and its output is recorded in the
journal:

```bash
journalctl -u ancr-auto-push
journalctl -u ancr-auto-cleanup
```

You can also inspect when the timers last ran and when they will run next:

```bash
systemctl list-timers 'ancr-auto-*'
```

If a run fails, the error is recorded in the journal and future runs continue as scheduled. To
push or clean up immediately instead of waiting for the next run, see the CLI commands reference.
