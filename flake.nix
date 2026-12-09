{
  description = "ancr - a binary cache server for homelabs";

  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs?rev=dab2ff97572741985ab6e95f6384f300dfc5e82b";
  };

  outputs = {self, ...} @ inputs: let
    inherit (inputs.nixpkgs) lib;

    supportedSystems = [
      "x86_64-linux"
      "aarch64-linux"
    ];

    forEachSupportedSystem = f:
      lib.genAttrs supportedSystems (
        system:
          f (let
            pkg = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).package;
          in {
            inherit pkg self system;
            pkgs = import inputs.nixpkgs {
              inherit system;
            };
          })
      );

    mkOutputs = {
      pkg,
      pkgs,
      ...
    }: let
      default = pkgs.rustPlatform.buildRustPackage {
        pname = pkg.name;
        inherit (pkg) version;
        src = ./.;
        cargoLock.lockFile = ./Cargo.lock;

        meta = {
          description = "A Nix binary cache for homelabs.";
          mainProgram = pkg.name;
        };
      };
    in {
      inherit default;

      docker = pkgs.dockerTools.buildLayeredImage {
        inherit (pkg) name;
        tag = pkg.version;
        contents = with pkgs; [(writeTextDir "/etc/ancr.toml" "") cacert];
        config.Cmd = ["${default}/bin/${pkg.name}" "--config" "/etc/ancr.toml"];
      };
    };
  in {
    checks = forEachSupportedSystem mkOutputs;

    devShells = forEachSupportedSystem (
      {
        pkg,
        pkgs,
        ...
      }: {
        default = pkgs.mkShell {
          packages = with pkgs; [alejandra cargo clippy rust-analyzer rustc rustfmt];
          shellHook = ''
            echo "> ${pkg.name}@${pkg.version}"
          '';
        };
      }
    );

    formatter = forEachSupportedSystem ({pkgs, ...}: pkgs.alejandra);
    nixosModules.default = ./nix/nixos.nix;
    packages = forEachSupportedSystem mkOutputs;
  };
}
