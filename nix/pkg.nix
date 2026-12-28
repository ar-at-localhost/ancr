{
  lib,
  pkgs,
  ...
}: let
  root = ../.;
  inherit (builtins.fromTOML (builtins.readFile (root + "/Cargo.toml"))) package;
in
  pkgs.rustPlatform.buildRustPackage {
    inherit (package) version;
    pname = package.name;
    cargoHash = "sha256-K9ZM/87DwYNv8QqNGTFNwCVS1IAcXdVx8IHdak3sV7c=";

    meta = {
      description = "A Nix binary cache for homelabs.";
      mainProgram = package.name;
    };

    src = lib.fileset.toSource {
      inherit root;

      fileset = lib.fileset.unions [
        (root + "/Cargo.lock")
        (root + "/Cargo.toml")
        (root + "/src")
      ];
    };
  }
