# Home Manager: programs.neri. The home half of what install.sh does. The shell edits its own files
# at run time (settings, keys, screens, portals), so those are seeded once and stay writable; only
# files the shell never writes are links. Based on the module TheCodedKid wrote for #1.
self:
{
  config,
  lib,
  pkgs,
  ...
}:

let
  cfg = config.programs.neri;
  run = import ./runtime.nix pkgs;
  cfgDir = config.xdg.configHome;
  share = "${cfg.package}/share/neri";
  json = pkgs.formats.json { };
  mimeOf =
    app:
    let
      line = lib.findFirst (lib.hasPrefix "MimeType=") "MimeType=" (
        lib.splitString "\n" (builtins.readFile "${self.inputs.${app}}/config/${app}.desktop")
      );
    in
    lib.filter (m: m != "") (lib.splitString ";" (lib.removePrefix "MimeType=" line));
  defaults = lib.genAttrs [ "neri-files" "neri-view" "neri-play" ] (app: "${app}.desktop");
in
{
  options.programs.neri = {
    enable = lib.mkEnableOption "neri, the pixel-art shell for niri";

    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.neri;
      defaultText = lib.literalExpression "neri.packages.\${system}.neri";
      description = "The neri package (built with updates handed to Nix).";
    };

    settings = lib.mkOption {
      inherit (json) type;
      default = { };
      example = lib.literalExpression ''
        {
          palette = "sakura";
          lang = "en";
          light = false;
        }
      '';
      description = ''
        Keys of {file}`~/.config/neri/shell.json` (camelCase, see docs/CONFIG.md). Merged into the
        file on every activation: these keys win, everything else set in the settings panel stays.
      '';
    };

    niriConfig = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = ''
        Connect neri to niri's {file}`~/.config/niri/config.kdl`, like install.sh: one include line
        at its top brings neri's part ({file}`~/.config/neri/niri/neri.kdl`: the shell, its keys,
        window rules, colours and niri look), and what you write below it wins. Without a config
        neri's starting one is written. A config.kdl that is a link into the Nix store (niri's
        config made by home-manager) is left alone: add
        `include optional=true "~/.config/neri/niri/neri.kdl"` to it yourself.
      '';
    };

    kitty = lib.mkOption {
      type = lib.types.bool;
      default = config.programs.kitty.enable;
      defaultText = lib.literalExpression "config.programs.kitty.enable";
      description = "Link neri's kitty look and include it from programs.kitty.";
    };

    defaultApplications = lib.mkOption {
      type = lib.types.bool;
      default = true;
      description = ''
        neri-files for folders, neri-view for pictures and neri-play for video and music in
        xdg.mimeApps (takes effect with `xdg.mimeApps.enable`).
      '';
    };

    extraPackages = lib.mkOption {
      type = lib.types.listOf lib.types.package;
      default = run.base ++ run.apps ++ run.tools;
      defaultText = lib.literalMD "the commands the shell calls (`neri doctor` lists them)";
      description = ''
        Programs the shell runs. On NixOS the system module installs them too; system services
        (NetworkManager, gvfs, udisks, polkit, greetd) belong there.
      '';
    };
  };

  config = lib.mkIf cfg.enable {
    home.packages = [ cfg.package ] ++ cfg.extraPackages;

    fonts.fontconfig.enable = true;
    xdg.configFile."fontconfig/conf.d/50-neri-pixel.conf".source = "${share}/50-neri-pixel.conf";

    # the file dialog and screen-share portal and «show in folder», where install.sh puts them
    xdg.dataFile = {
      "xdg-desktop-portal/portals/neri.portal".source =
        "${cfg.package}/share/xdg-desktop-portal/portals/neri.portal";
      "dbus-1/services/org.freedesktop.impl.portal.desktop.neri.service".source =
        "${cfg.package}/share/dbus-1/services/org.freedesktop.impl.portal.desktop.neri.service";
      "dbus-1/services/org.freedesktop.FileManager1.service".source =
        "${cfg.package}/share/dbus-1/services/org.freedesktop.FileManager1.service";
      "xdg-desktop-portal/portals/neri-agents.portal".source =
        "${cfg.package}/share/xdg-desktop-portal/portals/neri-agents.portal";
      "dbus-1/services/org.freedesktop.impl.portal.desktop.neriagents.service".source =
        "${cfg.package}/share/dbus-1/services/org.freedesktop.impl.portal.desktop.neriagents.service";
    };

    xdg.configFile."kitty/neri.conf" = lib.mkIf cfg.kitty { source = "${share}/neri.conf"; };
    programs.kitty.extraConfig = lib.mkIf cfg.kitty (lib.mkAfter "include neri.conf");

    xdg.mimeApps.defaultApplications = lib.mkIf cfg.defaultApplications (
      {
        "inode/directory" = defaults.neri-files;
      }
      // lib.genAttrs (mimeOf "neri-view") (_: defaults.neri-view)
      // lib.genAttrs (mimeOf "neri-play") (_: defaults.neri-play)
    );

    home.activation.neri = lib.hm.dag.entryAfter [ "writeBoundary" ] ''
      neri_cfg=${lib.escapeShellArg cfgDir}

      # settings: declared keys over what the panel saved
      ${lib.optionalString (cfg.settings != { }) ''
        neri_json="$neri_cfg/neri/shell.json"
        run mkdir -p "$neri_cfg/neri"
        # before neri 3.0 the file lay in ~/.config; the shell moves it too, this only comes first
        if [[ -f "$neri_cfg/neri-shell.json" && ! -e "$neri_json" ]]; then
          run mv "$neri_cfg/neri-shell.json" "$neri_json"
        fi
        if [[ ! -e "$neri_json" && ! -v DRY_RUN ]]; then
          echo '{}' >"$neri_json"
        fi
        if [[ -e "$neri_json" ]] && ! ${pkgs.jq}/bin/jq -e 'type == "object"' "$neri_json" >/dev/null 2>&1; then
          warnEcho "neri: $neri_json is not a JSON object, programs.neri.settings not applied"
        elif [[ ! -v DRY_RUN ]]; then
          ${pkgs.jq}/bin/jq --indent 2 -s '.[0] * .[1]' "$neri_json" ${json.generate "neri-shell-settings.json" cfg.settings} >"$neri_json.tmp" \
            && mv -f "$neri_json.tmp" "$neri_json"
        fi
      ''}

      # portals: the shell rewrites this file (settings → services), so a copy, once
      if [[ ! -e "$neri_cfg/xdg-desktop-portal/niri-portals.conf" ]]; then
        run ${pkgs.coreutils}/bin/install -Dm644 ${share}/niri-portals.conf "$neri_cfg/xdg-desktop-portal/niri-portals.conf"
      fi

      ${lib.optionalString cfg.niriConfig ''
        if [[ ! -v DRY_RUN ]]; then
          ${cfg.package}/bin/neri-shell niri connect || warnEcho "neri: niri's config.kdl was left as it is (neri niri status)"
        fi
      ''}

      # neri's part of niri (keys, window rules, its look) before the first login; the shell keeps it current
      if [[ ! -v DRY_RUN ]]; then
        ${cfg.package}/bin/neri-shell niri write || true
      fi
    '';
  };
}
