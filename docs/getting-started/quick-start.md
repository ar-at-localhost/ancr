# Quick start

This guide sets up **ancr** on the NixOS machines in your homelab. Once enabled on each machine,
every machine uses its own local **ancr** cache and discovers the others on the LAN.

## Add the flake input

Add **ancr** to the flake that defines your NixOS machines:

```nix
{
  inputs = {
    # ... rest of your inputs

    ancr = {
      url = "github:ar-at-localhost/ancr";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };
}
```

## Add the module to every machine

In your flake outputs, add `ancr` to the function arguments and add the module to every NixOS
machine:

```nix
outputs = { nixpkgs, ancr, ... }: {
  nixosConfigurations.desktop = nixpkgs.lib.nixosSystem {
    system = "x86_64-linux"; # or "aarch64-linux"

    modules = [
      ./hosts/desktop
      ancr.nixosModules.default
    ];
  };

  # Add `ancr.nixosModules.default` to every other machine too.
};
```

## Enable the service on every machine

Add these settings to each machine's NixOS configuration:

```nix
{ config, ... }:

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
    };
  };
}
```

The alias uses the machine's hostname so each peer has a unique name. The NixOS module configures
Nix on the machine to use its local **ancr** cache and opens the required firewall ports
automatically.

## Rebuild and verify

Rebuild each machine with its hostname:

```bash
sudo nixos-rebuild switch --flake .#desktop
sudo nixos-rebuild switch --flake .#laptop
```

On any machine, check that the service is running and that peers are visible:

```bash
systemctl status ancr
ancr ls
```

`ancr ls` lists the local machine and the peers it has discovered. The list may be empty apart
from the local machine for a few seconds after boot while discovery runs:

```text
[*] http://localhost:10001 desktop
[*] http://192.168.1.20:10001 laptop
```

The cache is stored in `/var/lib/ancr/store` by default and is created automatically. No extra
Nix client configuration is needed on machines that run this module.

## Next steps

You now have a working **ancr** peer. Choose how caches should be arranged in
[Homelab layouts](../overview/homelab-layouts.md), then enable automatic pushing and cleanup in
[Push and clean up automatically](../guides/automatic-push-and-cleanup.md). Ready-made combinations
are available in [Recipes](../guides/recipes.md).
