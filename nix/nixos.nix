{
  config,
  lib,
  pkgs,
  ...
}: let
  inherit (lib) escapeShellArg getExe mkDefault mkEnableOption mkIf mkOption types;

  pkg = pkgs.callPackage ./pkg.nix {};
  toml = pkgs.formats.toml {};
  cfg = config.services.ancr;
  providedConfig = cfg.config;
  fileName = "ancr.toml";
  configPath = "/etc/${fileName}";
  defaultP2PAlias = config.networking.hostName;
  defaultP2PPort = 10000;
  defaultHost = "0.0.0.0";
  defaultPort = 10001;

  finalConfig =
    providedConfig
    // {
      cache =
        (providedConfig.cache or {})
        // {
          write = providedConfig.cache.write or true;
        };
      p2p =
        (providedConfig.p2p or {})
        // {
          alias = providedConfig.p2p.alias or defaultP2PAlias;
          port = providedConfig.p2p.port or defaultP2PPort;
        };
      server =
        (providedConfig.server or {})
        // {
          host = providedConfig.server.host or defaultHost;
          port = providedConfig.server.port or defaultPort;
        };
    };

  builtConfig = toml.generate fileName finalConfig;
in {
  options.services.ancr = let
    packageOpt = mkOption {
      description = ''
        `ancr` package override
        *Note*: Package must provide /bin/ancr - this is intentional constraint.
      '';
      default = pkg;
      type = types.package;
    };

    serverOpt = mkOption {
      description = "Target server (defaults to localhost)";
      type = types.nullOr types.str;
      default = null;
    };

    scheduleOpt = mkOption {
      description = "When to run the job (systemd calendar expression).";
      default = "daily";
      example = "weekly";
      type = types.either types.str (types.listOf types.str);
    };
  in {
    enable = mkEnableOption "ancr Nix cache for homelabs.";

    autoCleanup = {
      enable = mkEnableOption "Auto cleanup store";
      package = packageOpt;
      server = serverOpt;
      schedule = scheduleOpt;

      olderThan = mkOption {
        default = "90days";
        description = ''
          Delete paths older than the specified duration.
          Uses humantime format, e.g. 90days.
        '';
        type = lib.types.str;
      };
    };

    autoPush = {
      enable = mkEnableOption "ancr Auto push cache.";
      buildDeps = mkEnableOption "Push build deps as well";
      gcroots = mkEnableOption "Push all gcroots";
      package = packageOpt;
      server = serverOpt;
      schedule = scheduleOpt;

      defaultPath = mkOption {
        default = "/run/current-system";
        description = "Path to be pushed by default.";
        type = types.nullOr types.str;
      };

      extraPaths = mkOption {
        default = "";
        description = ''
          Additional paths to push

          You can specify them as text, where each line is a store path.
          You can also specify a package that, when executed, returns text
          in the shape described above.
        '';
        type = types.either types.str types.package;
      };
    };

    config = mkOption {
      inherit (toml) type;
      description = "Configuration (written to ${configPath})";
      default = {};
    };
  };

  config = mkIf cfg.enable {
    environment = {
      systemPackages = [pkg];
      etc."${fileName}".source = builtConfig;
    };

    nix.settings = let
      sub = "http://localhost:${toString finalConfig.server.port}/store"; # always use localhost
    in {
      extra-substituters = ["${sub}?trusted=true"];
      trusted-substituters = [sub];
    };

    networking.firewall.allowedTCPPorts = [finalConfig.p2p.port finalConfig.server.port];
    networking.firewall.allowedUDPPorts = [5353];

    systemd = {
      services = let
        serviceConfig = {
          IOSchedulingClass = mkDefault "idle";
          IOWeight = mkDefault 10;
          Nice = mkDefault 19;
          Type = "exec";
        };
      in {
        ancr = let
          dep = "network-online.target";
        in {
          wantedBy = mkDefault ["multi-user.target"];
          wants = mkDefault [dep];
          after = mkDefault [dep];
          restartTriggers = [builtConfig];
          path = [config.nix.package];

          serviceConfig = {
            ExecStart = "${pkg}/bin/ancr";
            Restart = "on-failure";
            RestartSec = "5s";
            Type = "simple";
          };
        };

        ancr-auto-cleanup = let
          enable = cfg.autoCleanup.enable;
          pkg = cfg.autoCleanup.package;
          server = cfg.autoCleanup.server;
          inherit (cfg.autoCleanup) olderThan schedule;
          ancr' = "${pkg}/bin/ancr cleanup --yes true";
          ancr =
            if server == null
            then ancr'
            else "${ancr'} --server ${escapeShellArg server}";
          deps = ["network-online.target" "ancr.service"] ++ (lib.optionals cfg.autoPush.enable ["ancr-auto-push.service"]);
        in {
          after = mkDefault deps;
          path = [config.nix.package];
          startAt = mkIf enable (mkDefault schedule);
          wants = mkDefault deps;
          inherit serviceConfig;

          script = ''
            ${ancr} -O ${escapeShellArg olderThan}
          '';
        };

        ancr-auto-push = let
          enable = cfg.autoPush.enable;
          pkg = cfg.autoPush.package;
          server = cfg.autoPush.server;
          inherit (cfg.autoPush) buildDeps extraPaths schedule;
          ancr' = "${pkg}/bin/ancr push${
            if buildDeps
            then " -I true"
            else ""
          }";
          ancr =
            if server == null
            then ancr'
            else "${ancr'} --server ${server}";
          deps = ["network-online.target" "ancr.service"];
          inherit (cfg) autoPush;
        in {
          after = mkDefault deps;
          path = [config.nix.package];
          startAt = mkIf enable (mkDefault schedule);
          wants = mkDefault deps;
          inherit serviceConfig;

          script = ''
            path="${autoPush.defaultPath}"
            [[ -L "$path" ]] && path="$(readlink -f -- "$path")"
            ${ancr} "$path" || true

            push_paths() {
              while IFS= read -r -d "$1" root; do
                [[ -z "$root" ]] && continue;
                if path="$(readlink -f -- "$root")" && [ -n "$path" ]; then
                  case "$path" in
                    /nix/store/*) ${ancr} "$path" || true ;;
                  esac
                fi
              done
            }

            ${lib.optionalString autoPush.gcroots ''
              push_paths "" < <(find /nix/var/nix/gcroots -type l -print0)
            ''}

            extra_paths=""
            ${
              if (builtins.isString extraPaths)
              then "extra_paths=${escapeShellArg extraPaths}"
              else "extra_paths=\"$(${getExe extraPaths})\" || exit"
            }

            push_paths $'\n' <<< "$extra_paths"
          '';
        };
      };

      timers = {
        ancr-auto-cleanup = mkIf cfg.autoCleanup.enable {
          timerConfig = {
            OnBootSec = "0min";
            Persistent = mkDefault true;
          };
        };

        ancr-auto-push = mkIf cfg.autoPush.enable {
          timerConfig = {
            OnBootSec = "0min";
            Persistent = mkDefault true;
          };
        };
      };
    };

    assertions = [
      {
        assertion = !cfg.autoPush.enable || (cfg.autoPush.server != null || finalConfig.cache.write);
        message = ''
          Auto push requires cache writing to be enabled.
          Set `services.ancr.config.cache.write` to `true`.
        '';
      }
    ];

    warnings = let
      base = "services.ancr.config";
    in
      (
        lib.optional (!(providedConfig ? p2p.alias))
        ''
          `${base}.p2p.alias` is not set, default value will be set to "${defaultP2PAlias}" from `config.networking.hostName`.
          Consider setting explicitly.
        ''
      )
      ++ (
        lib.optional (!(providedConfig ? p2p.port))
        "`${base}.p2p.port` is not set, default ${toString defaultP2PPort} will be used. Consider setting explicitly."
      )
      ++ (
        lib.optional (!(providedConfig ? server.host))
        "`${base}.server.host` is not set, default ${defaultHost} will be used. Consider setting explicitly."
      )
      ++ (
        lib.optional (!(providedConfig ? server.port))
        "`${base}.server.port` is not set, default ${toString defaultPort} will be used. Consider setting explicitly."
      );
  };
}
