{
  pkgs,
  self,
  ...
}: {
  e2e = pkgs.testers.runNixOSTest (let
    p2pPort = 11001;
    srvPort = 11002;
    srvPortStr = toString srvPort;
    inherit (pkgs) cowsay nerdfetch alejandra;
    closure = pkgs.closureInfo {
      rootPaths = [alejandra cowsay nerdfetch];
    };
    debug = (builtins.getEnv "DEBUG") != "";
  in {
    name = "ancr-test-e2e";
    enableDebugHook = debug;
    sshBackdoor.enable = debug;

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

        services.ancr = {
          config.p2p.alias = "m1";
          autoPush = {
            enable = false;
            defaultPath = "${cowsay}";
          };
        };
      };

      machine-2 = config {
        environment = {
          systemPackages = [nerdfetch];
        };

        services.ancr.config = {
          p2p.alias = "m2";
          cache.write = false;
        };
      };

      machine-3 = config ({config, ...}: {
        environment = {
          systemPackages = [alejandra];
        };

        services.ancr = {
          config.p2p.alias = "m3";

          autoPush = {
            enable = true;
            defaultPath = "${alejandra}";
          };
        };

        systemd.services.ancr-auto-push.preStart = ''
          ${config.nix.package}/bin/nix-store --store local --load-db < ${closure}/registration
        '';
      });
    };

    testScript =
      # python
      ''
        from datetime import timedelta
        tout = timedelta(seconds = 30);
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
        cur = machine_1.succeed(
          "journalctl -n1 -o export | grep -a -m1 '^__CURSOR=' | cut -d= -f2-"
        ).strip()
        machine_1.succeed("systemctl start ancr-auto-push");
        machine_1.wait_until_succeeds(f"journalctl -u ancr --after-cursor='{cur}' | grep 'Saved:' | grep -q cowsay", tout)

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

        # Try substituting on 3rd machine via p2p
        machine_3.succeed(
          "nix-store --option substituters http://machine-2:${srvPortStr}/store?trusted=true "
          "--store /tmp/machine-3-store "
          f"--realise {cowsay_path}"
        )

        # Try substituting on 3rd machine via machine-2 with concurrent requests
        machine_2.succeed("nix-store --store local --load-db < ${closure}/registration")
        nf_path = machine_2.succeed("readlink -f $(which nerdfetch)").replace("/bin/nerdfetch", "").strip()
        af_path = machine_3.succeed("readlink -f $(which alejandra)").replace("/bin/alejandra", "").strip()

        machine_3.succeed(
          "seq 1 5 | xargs -P 5 -I{} sh -c '"
          "nix-store --option substituters http://machine-2:${srvPortStr}/store?trusted=true "
          "   --store /tmp/machine-3-store-{} "
          f"  --realise {nf_path}'"
        )

        # Try substituting on machine-2 via machine-1 to observe copy
        machine_2.succeed(
          "nix-store --option substituters http://machine-1:${srvPortStr}/store?trusted=true "
          "--store /tmp/machine-2-store-alt "
          f"--realise {nf_path}"
        )

        # Auto written nars via pull-through peer
        machine_1.wait_for_file(nf_path.replace("/nix/store", "/var/lib/ancr/store/nar") + ".nar.xz", timeout = tout)
        # NARs pushed via autoPush
        machine_3.wait_for_file(af_path.replace("/nix/store", "/var/lib/ancr/store/nar") + ".nar.xz", timeout = tout)
      '';
  });
}
