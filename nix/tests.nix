{
  pkgs,
  self,
  ...
}: {
  e2e = pkgs.testers.runNixOSTest (let
    p2pPort = 11001;
    srvPort = 11002;
    srvPortStr = toString srvPort;
    inherit (pkgs) cowsay;
    closure = pkgs.closureInfo {
      rootPaths = [cowsay];
    };
  in {
    name = "ancr-test-serve";

    containerDefaults = {
      imports = [self.nixosModules.default];

      boot.isContainer = true;

      environment = {
        systemPackages = with pkgs; [curl jq];
      };

      nix = {
        settings = {
          build-users-group = "";
          connect-timeout = 2;
          download-attempts = 2;

          extra-experimental-features = [
            "nix-command"
            "flakes"
          ];
        };
      };

      services.ancr = {
        enable = true;

        config = {
          cache = {
            compression = {
              level = "fastest"; # keep lightweight for tests
            };
          };

          p2p.port = p2pPort;

          server = {
            host = "0.0.0.0";
            port = srvPort;
          };
        };
      };
    };

    containers = let
      config = mod: {
        imports = [mod];
      };
    in {
      machine-1 = config {
        environment = {
          systemPackages = [cowsay];
          variables = {
            COWSAY_PATH = "${cowsay}";
          };
        };
      };

      machine-2 = config {
        services.ancr.config.cache.write = false;
      };

      machine-3 = config {};
    };

    testScript =
      # python
      ''
        start_all()
        for m in [machine_1, machine_2, machine_3]:
          m.wait_for_unit("multi-user.target");
          m.succeed("curl -sf localhost:${toString srvPortStr}/info");
          m.succeed("curl -sf localhost:${toString srvPortStr}/store/nix-cache-info");

        print("(1)", machine_1.succeed("ancr ls"));
        print("(2)", machine_2.succeed("ancr ls --json true"));
        print("(3)", machine_3.succeed("ancr ls --json true"));

        # push paths on one of the machines
        machine_1.succeed("nix-store --store local --load-db < ${closure}/registration")
        cowsay_path = machine_1.succeed("echo $COWSAY_PATH").strip()
        machine_1.succeed(f"ancr push {cowsay_path}")

        path = machine_1.succeed(
          f"nix path-info --json --json-format 2 {cowsay_path}"
          "| jq -r '.info | to_entries[] | .value.references | to_entries | last | .value'"
        ).strip();

        path = f"/nix/store/{path}"
        out = machine_1.succeed(f"ancr push {path}").strip()
        assert "+" not in out, f"Unexpected duplicate push, got {out!r}"

        # Try substituting on another machine
        machine_2.succeed(
          "nix-store --option substituters http://machine-1:${srvPortStr}/store?trusted=true "
          "--store /tmp/machine-2-store "
          f"--realise {cowsay_path}"
        )

        print(machine_3.execute("curl -sv http://machine-2:${srvPortStr}/store/2yyf4zwwag7l9bm8hx41vc9rdm2zjg1b.narinfo"))

        # Try substituting on 3rd machine via p2p
        machine_3.succeed(
          "nix-store -vvv "
          "--option substituters http://machine-2:${srvPortStr}/store "
          "--option require-sigs false "
          "--store /tmp/machine-3-store "
          f"--realise {cowsay_path}"
        )
      '';
  });
}
