{
  pkgs,
  markdown,
}:
pkgs.writeShellApplication {
  name = "docs-options";
  runtimeInputs = [pkgs.coreutils pkgs.git];
  text = ''
    if [ "$#" -ge 1 ]; then
      target="$1"
    else
      root="$(git rev-parse --show-toplevel)"
      target="$root/docs/reference/nixos-module-options.md"
    fi

    install -Dm644 ${markdown} "$target"
    echo "Updated $target"
  '';
}
