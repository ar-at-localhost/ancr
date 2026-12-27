# **ancr**

A binary cache server designed for your homelab. It enables your fleet of NixOS machines to share a
binary cache over the LAN.

[READ THE DOCS HERE](https://ar-at-localhost.github.io/ancr).

> [!IMPORTANT]
> **ancr** is an experimental project I started to get my hands dirty with Rust while still building
> something useful. It isn't generated using an LLM. The project is also in its early stages.
> Therefore, you should expect rapid and potentially breaking changes, and not everything will be
> optimal. If you would like to contribute, feel free to open a PR.
---
> [!NOTE]
> Legitimate AI usage is limited to research, documentation, and tests (Rust and Nix). AI agents may
> not fix production bugs, implement features, or refactor application code.

## Features

### Implemented

- ✅ Serve `/nix/store` over HTTP.
  - ✅ Compress binaries to save space and speed up subsequent transfers.
  - ✅ Store served binaries at a specified location, enabling faster subsequent transfers and
  retaining a local copy.
- ✅ Push local paths to any server in the fleet.
- ✅ Automatically discover machines on the same LAN segment.
- ✅ Clean up existing binaries (aka. garbage collection).

### Roadmap

- [ ] Remote upstreams (aka. pull-through).
- [ ] Support additional NAR compression algorithms:
  - [ ] zstd
  - [ ] gzip
- [ ] Optimizations
  - [ ] Compression threshold
  - [ ] Fully async implementation

## Usage

**ancr** is distributed as a NixOS module. Add it to your flake inputs and import the module
into your NixOS configuration.

The following is an example using a NixOS flake:

```nix
{
  inputs = {
    # ... rest of your inputs

    ancr = {
      url = "github:ar-at-localhost/ancr";
      inputs.nixpkgs.follows = "nixpkgs"; # Optional: follow your nixpkgs input
    };
  };

  outputs = { nixpkgs, ancr, ... }: {
    nixosConfigurations.your-host = nixpkgs.lib.nixosSystem {
      system = "x86_64-linux";

      modules = [
        # ... rest of your modules

        ancr.nixosModules.default

        {
          services.ancr = {
            enable = true;

            config = {
              p2p = {
                port = 3001;
              };

              server = {
                host = "0.0.0.0";
                port = 3002;
              };
            };
          };
        }
      ];
    };
  };
}
```

## License

This program is free software: you can redistribute it and/or modify it under the terms of the
GNU General Public License as published by the Free Software Foundation, either version 3 of the
License, or (at your option) any later version.

This program is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without
even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
GNU General Public License for more details.

You should have received a copy of the GNU General Public License along with this program. If not,
see <https://www.gnu.org/licenses/>.
