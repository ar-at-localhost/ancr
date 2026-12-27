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
      default = pkgs.callPackage ./nix/pkg.nix {};
    in {
      inherit default;
      docs = pkgs.callPackage ./nix/docs.nix {inherit (pkg) version;};
      docs-options = pkgs.callPackage ./nix/options-doc.nix {};

      docker = pkgs.dockerTools.buildLayeredImage {
        inherit (pkg) name;
        tag = pkg.version;
        contents = with pkgs; [(writeTextDir "/etc/ancr.toml" "") cacert];
        config.Cmd = ["${default}/bin/${pkg.name}" "--config" "/etc/ancr.toml"];
      };
    };
  in {
    checks = forEachSupportedSystem (
      args @ {pkgs, ...}:
        (mkOutputs args)
        // (
          import ./nix/tests.nix {inherit pkgs self;}
        )
    );

    devShells = forEachSupportedSystem (
      {
        pkg,
        pkgs,
        ...
      }: {
        default = pkgs.mkShell {
          packages = with pkgs; [alejandra cargo clippy mdbook rust-analyzer rustc rustfmt];
          shellHook = ''
            echo "> ${pkg.name}@${pkg.version}"
          '';
        };
      }
    );

    formatter = forEachSupportedSystem ({pkgs, ...}: pkgs.alejandra);
    nixosModules.default = ./nix/nixos.nix;

    overlays.default = final: _: {
      ancr = final.callPackage ./nix/pkg.nix {};
    };

    packages = forEachSupportedSystem mkOutputs;
  };
}
