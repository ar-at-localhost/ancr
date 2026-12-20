{
  pkgs,
  self,
  ...
}: let
  p2pPort = 11001;
  srvPort = 11002;
  srvPortStr = toString srvPort;
  inherit (pkgs) alejandra bc cowsay jq nerdfetch tree;
  closure = pkgs.closureInfo {
    rootPaths = [alejandra bc cowsay jq nerdfetch tree];
  };
  debug = (builtins.getEnv "DEBUG") != "";

  defaultConfig = extraConfig: {
    imports = [self.nixosModules.default extraConfig];
    boot.isContainer = true;

    environment = {
      systemPackages = (with pkgs; [curl]) ++ [jq];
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

  mkTest = {
    mod ? {},
    name ? "base",
    script,
  }:
    pkgs.testers.runNixOSTest {
      name = "ancr-test-e2e${
        if name == ""
        then name
        else "-${name}"
      }";

      enableDebugHook = debug;
      sshBackdoor.enable = debug;
      containerDefaults = defaultConfig mod;

      containers = let
        mkMachine = mod: {
          imports = [mod];
        };

        pushClosure = config: ''
          ${config.nix.package}/bin/nix-store --store local --load-db < ${closure}/registration
        '';
      in {
        machine-1 = mkMachine ({config, ...}: {
          environment = {
            systemPackages = [bc cowsay];

            variables = {
              COWSAY_PATH = "${cowsay}";
            };
          };

          services.ancr = {
            autoPush = {
              enable = true;
              defaultPath = "${cowsay}";
              buildDeps = true;

              extraPaths = pkgs.writeShellScriptBin "extra-paths" ''
                echo "${bc}"
              '';
            };

            config.p2p.alias = "m1";
          };

          systemd.services.ancr-auto-push.preStart = pushClosure config;
        });

        machine-2 = mkMachine ({config, ...}: {
          environment = {
            systemPackages = [nerdfetch];
          };

          services.ancr = {
            autoPush = {
              enable = true;
              defaultPath = "${jq}";
              server = "m1";
            };

            config = {
              cache.write = false;
              p2p.alias = "m2";
            };
          };

          systemd.services.ancr-auto-push.preStart = pushClosure config;
        });

        machine-3 = mkMachine ({config, ...}: {
          environment = {
            systemPackages = [alejandra tree];
          };

          services.ancr = {
            autoPush = {
              enable = true;
              defaultPath = "${alejandra}";
              extraPaths = ''
                ${tree}
              '';
            };

            config.p2p.alias = "m3";
          };

          systemd.services.ancr-auto-push.preStart = pushClosure config;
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
          bc_path = machine_1.succeed("readlink -f $(which bc)").replace("/bin/bc", "").strip()
          cs_path = machine_1.succeed("readlink -f $(which cowsay)").replace("/bin/cowsay", "").strip()
          nf_path = machine_2.succeed("readlink -f $(which nerdfetch)").replace("/bin/nerdfetch", "").strip()
          af_path = machine_3.succeed("readlink -f $(which alejandra)").replace("/bin/alejandra", "").strip()
          jq_path = machine_3.succeed("readlink -f $(which jq)").replace("/bin/jq", "").strip()
          tr_path = machine_3.succeed("readlink -f $(which tree)").replace("/bin/tree", "").strip()

          machine_1.wait_until_succeeds("journalctl -u ancr | grep 'Saved:' | grep -q cowsay", tout)
          ${script}
        '';
    };
in {
  # Test substitution from servers
  subs = mkTest {
    name = "subs";

    script =
      #python
      ''
        # Try substituting on another machine
        machine_2.succeed(
          "nix-store --option substituters http://machine-1:${srvPortStr}/store?trusted=true "
          "--store /tmp/machine-2-store "
          f"--realise {cs_path}"
        )

        # Try substituting on 3rd machine via p2p
        machine_3.succeed(
          "nix-store --option substituters http://machine-2:${srvPortStr}/store?trusted=true "
          "--store /tmp/machine-3-store "
          f"--realise {cs_path}"
        )

        # Try substituting on 3rd machine via machine-2 with concurrent requests
        machine_2.succeed("nix-store --store local --load-db < ${closure}/registration")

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
      '';
  };

  # Test push to servers
  push = mkTest {
    name = "push";
    script =
      #python
      ''
        # Push to other machines, resolved via aliases
        machine_1.succeed(f"ancr push --server m3 {cs_path}")

        ## Auto Push
        # NARs pushed via autoPush from m2-2 to m-1 via server alias
        machine_3.wait_for_file(af_path.replace("/nix/store", "/var/lib/ancr/store/nar") + ".nar.xz", timeout = tout)
        machine_3.wait_for_file(tr_path.replace("/nix/store", "/var/lib/ancr/store/nar") + ".nar.xz", timeout = tout)
        # NARs pushed via autoPush
        machine_1.wait_for_file(bc_path.replace("/nix/store", "/var/lib/ancr/store/nar") + ".nar.xz", timeout = tout)
        machine_1.wait_for_file(jq_path.replace("/nix/store", "/var/lib/ancr/store/nar") + ".nar.xz", timeout = tout)

        ## Deduplication
        path = machine_1.succeed(
          f"nix path-info --json --json-format 2 {cs_path}"
          "| jq -r '.info | to_entries[] | .value.references | to_entries | last | .value'"
        ).strip();

        path = f"/nix/store/{path}"
        out = machine_1.succeed(f"ancr push {path}").strip()
        assert "+" not in out, f"Unexpected duplicate push, got {out!r}"
      '';
  };
}
