{ lib, pkgs }:
let
  moduleEval = pkgs.nixos [ ./nixos.nix ];

  optionsDoc = pkgs.nixosOptionsDoc {
    options = moduleEval.options.services.ancr;
    transformOptions = option: option // { declarations = [ ]; };
  };
in
pkgs.runCommand "ancr-options-doc.md" {} ''
  {
    cat <<'EOF'
  <!-- Generated from nix/nixos.nix by nix/options-doc.nix. Do not edit by hand. -->

  # NixOS module options

  This reference is generated from the **ancr** NixOS module. It lists the options under
  `services.ancr`, including their types, defaults, and descriptions.

  EOF
    cat ${optionsDoc.optionsCommonMark}
  } > $out
''
