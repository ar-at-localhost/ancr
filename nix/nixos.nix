{
  config,
  lib,
  pkgs,
  ...
}: let
  inherit (lib) mkDefault mkEnableOption mkIf mkOption;

  pkg = pkgs.callPackage ./pkg.nix {};
  toml = pkgs.formats.toml {};
  cfg = config.services.ancr;
  providedConfig = cfg.config;
  fileName = "ancr.toml";
  configPath = "/etc/${fileName}";
  defaultP2PPort = 10000;
  defaultHost = "0.0.0.0";
  defaultPort = 10001;

  finalConfig =
    providedConfig
    // {
      p2p =
        (providedConfig.p2p or {})
        // {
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
  options.services.ancr = {
    enable = mkEnableOption "ancr Nix cache for homelabs.";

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
      extra-substituters = [sub];
      trusted-substituters = [sub];
    };

    networking.firewall.allowedTCPPorts = [finalConfig.p2p.port finalConfig.server.port];
    networking.firewall.allowedUDPPorts = [5353];

    systemd.services.ancr = let
      dep = "network-online.target";
    in {
      wantedBy = mkDefault ["multi-user.target"];
      wants = mkDefault [dep];
      after = mkDefault [dep];
      restartTriggers = [builtConfig];
      path = [config.nix.package];

      serviceConfig = {
        ExecStart = "${pkg}/bin/ancr";
        Restart = "always";
        RestartSec = "5s";
        Type = "simple";
      };
    };

    warnings = let
      base = "services.ancr.config";
    in
      (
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
