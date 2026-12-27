# Recipes

These recipes are complete NixOS modules for common homelab arrangements. Each assumes you have
added **ancr** as a flake input and imported `ancr.nixosModules.default` as shown in the
[quick start](../getting-started/quick-start.md). Import one recipe on every machine in the
homelab, or copy its settings into the configuration you already use.

## One storage machine, read-only peers

This declarative setup gives one machine the storage role and makes every other machine a
read-only peer. All machines run the same module, so only the hostname below needs to match the
chosen storage machine.

```nix
{ config, ... }:
let
  storageAlias = "storage";
  isStorage = config.networking.hostName == storageAlias;
in
{
  services.ancr = {
    enable = true;

    config = {
      p2p = {
        alias = config.networking.hostName;
        port = 10000;
      };

      server = {
        host = "0.0.0.0";
        port = 10001;
      };

      cache = {
        store = "/var/lib/ancr/store";
        write = isStorage;
      };
    };

    autoPush = {
      enable = true;
      server = storageAlias;
    };

    autoCleanup = {
      enable = isStorage;
      olderThan = "30days";
      server = storageAlias;
    };
  };
}
```

The machine whose hostname matches `storageAlias` keeps the writable cache and runs cleanup.
Every other machine runs as a read-only peer and pushes its current system to the storage machine.
The storage machine must be online for peers to push to it.

## Cache role from a mounted disk

This setup lets any machine with a writable disk mounted at `/mnt/ancr-cache` take the storage
role. Machines without that mount run as read-only peers. A small wrapper around the `ancr`
executable checks the mount when each service starts and sets the runtime configuration:

- With a writable mount, the machine stores the cache under `/mnt/ancr-cache/store`, enables cache
  writing, and advertises the shared alias `cache`.
- Without a writable mount, the machine uses the local cache path, keeps cache writing disabled,
  and advertises its hostname.

All machines target the alias `cache`, so whichever machine currently has the mount receives
automatic pushes and runs cleanup. Read-only machines skip automatic cleanup.

This recipe uses the **ancr** package from the flake input, so pass it into the machine modules.
In your flake, add `specialArgs = { inherit ancr; };` to each machine's `nixosSystem` call:

```nix
nixosConfigurations.storage = nixpkgs.lib.nixosSystem {
  system = "x86_64-linux";
  specialArgs = { inherit ancr; };
  modules = [
    ./hosts/storage
    ancr.nixosModules.default
    ./ancr-cache.nix
  ];
};
```

Then import this module as `./ancr-cache.nix`:

```nix
{ config, lib, pkgs, ancr, ... }:
let
  cacheMount = "/mnt/ancr-cache";
  cacheStore = "${cacheMount}/store";
  roleAlias = "cache";
  hostName = config.networking.hostName;

  ancrPkg = ancr.packages.${pkgs.stdenv.hostPlatform.system}.default;

  roleCheck = ''
    mount=${lib.escapeShellArg cacheMount}
    export ANCR_CACHE_STORE="/var/lib/ancr/store"
    export ANCR_CACHE_WRITE="false"
    export ANCR_P2P_ALIAS=${lib.escapeShellArg hostName}

    if timeout 2 findmnt -n -o FSTYPE "$mount" 2>/dev/null \
        | grep -qvx autofs \
      && timeout 2 test -w "$mount"; then
      export ANCR_CACHE_STORE=${lib.escapeShellArg cacheStore}
      export ANCR_CACHE_WRITE="true"
      export ANCR_P2P_ALIAS=${lib.escapeShellArg roleAlias}
    fi
  '';

  mkAncrWrapper = guard: pkgs.writeShellApplication {
    name = "ancr";
    runtimeInputs = with pkgs; [ coreutils util-linux ];
    text = ''
      ${roleCheck}
      ${guard}
      exec ${ancrPkg}/bin/ancr "$@"
    '';
  };

  mainWrapper = mkAncrWrapper "";
  cleanupWrapper = mkAncrWrapper ''
    if [ "$ANCR_P2P_ALIAS" != ${lib.escapeShellArg roleAlias} ]; then
      echo "Skipping cleanup: this machine is not the cache host."
      exit 0
    fi
  '';
in
{
  services.ancr = {
    enable = true;

    config = {
      p2p = {
        alias = hostName;
        port = 10000;
      };

      server = {
        host = "0.0.0.0";
        port = 10001;
      };

      cache = {
        store = "/var/lib/ancr/store";
        write = false;
      };
    };

    autoPush = {
      enable = true;
      server = roleAlias;
      gcroots = true;
      package = mainWrapper;
    };

    autoCleanup = {
      enable = true;
      olderThan = "45days";
      server = roleAlias;
      package = cleanupWrapper;
    };
  };

  systemd.services.ancr = {
    wants = lib.mkForce [ "local-fs.target" "network-online.target" ];
    after = lib.mkForce [ "local-fs.target" "network-online.target" ];
    serviceConfig.ExecStart = lib.mkForce "${mainWrapper}/bin/ancr";
  };
}
```

Adjust `cacheMount` and `roleAlias` if you use a different mount point or alias. Only one machine
should have a writable mount and advertise `cache` at a time, because aliases must be unique. The
mount check runs when a service starts, so restart `ancr` after mounting or unmounting the disk;
automatic push and cleanup recheck the mount on their next run. Add `extraPaths` or `buildDeps` to
`autoPush` as described in the automatic push and cleanup guide if you want to push more content.
