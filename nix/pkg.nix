{pkgs, ...}: let
  pkg = (builtins.fromTOML (builtins.readFile ../Cargo.toml)).package;
in
  pkgs.rustPlatform.buildRustPackage {
    pname = pkg.name;
    inherit (pkg) version;
    src = ../.;
    cargoLock.lockFile = ../Cargo.lock;

    meta = {
      description = "A Nix binary cache for homelabs.";
      mainProgram = pkg.name;
    };
  }
