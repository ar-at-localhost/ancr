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
    cargoHash = "sha256-m4m1vXEzuWpMy+EVGve/0av12U8k+0tASoKbCVgGFZg=";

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
