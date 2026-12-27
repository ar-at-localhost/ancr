{
  lib,
  pkgs,
  version,
}: let
  root = ../.;
  optionsDoc = import ./options-doc.nix { inherit lib pkgs; };
in
  pkgs.stdenvNoCC.mkDerivation {
    pname = "ancr-docs";
    inherit version;

    src = lib.fileset.toSource {
      inherit root;

      fileset = lib.fileset.unions [
        (root + "/book.toml")
        (root + "/docs")
      ];
    };

    nativeBuildInputs = [pkgs.mdbook];
    dontInstall = true;

    buildPhase = ''
      runHook preBuild
      mkdir -p docs/reference
      cp ${optionsDoc} docs/reference/nixos-module-options.md
      mdbook build --dest-dir "$out"
      runHook postBuild
    '';
  }
