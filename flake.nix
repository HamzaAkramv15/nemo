{
  description = "neri: a lightweight pixel-art Wayland desktop for the niri compositor";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    # the modules live in their own repositories; the versions are those of modules.lock (the shell's
    # services, neri-agents, and the drawing library neri-px are part of this repository)
    neri-files = {
      url = "github:HamzaAkramv15/neri-files/v3.4.0";
      flake = false;
    };
    neri-view = {
      url = "github:HamzaAkramv15/neri-view/v3.4.0";
      flake = false;
    };
    neri-play = {
      url = "github:HamzaAkramv15/neri-play/v3.4.0";
      flake = false;
    };
    neri-shot = {
      url = "github:HamzaAkramv15/neri-shot/v3.4.0";
      flake = false;
    };
    neri-greet = {
      url = "github:HamzaAkramv15/neri-greet/v3.4.2";
      flake = false;
    };
  };

  outputs =
    { self, nixpkgs, ... }@inputs:
    let
      inherit (nixpkgs) lib;
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAll = f: lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
      version = lib.fileContents ./VERSION;
      # only what the build reads: a change to CI or the installer does not rebuild neri. The two config documents are read by
      # the build (`neri config example` is made from them); keys/: the
      # release keys are compiled into the shell (update.rs), so a check never trusts a file it is handed
      src = lib.fileset.toSource {
        root = ./.;
        fileset = lib.fileset.unions [
          ./LICENSE
          ./VERSION
          ./config
          ./docs/CONFIG.md
          ./docs/CONFIG.ru.md
          ./fonts
          ./keys
          (lib.fileset.difference ./shell (lib.fileset.maybeMissing ./shell/target))
        ];
      };
      modules = lib.getAttrs [
        "neri-files"
        "neri-view"
        "neri-play"
        "neri-shot"
        "neri-greet"
      ] inputs;
      packagesFor = pkgs: {
        neri = pkgs.callPackage ./nix/package.nix { inherit version src modules; };
      };
    in
    {
      packages = forAll (
        pkgs:
        packagesFor pkgs
        // {
          default = self.packages.${pkgs.stdenv.hostPlatform.system}.neri;
        }
      );

      # `nix flake check`: the package builds, the NixOS module evaluates (greetd runs neri-greet, the
      # portals, services and tools are set)
      checks = forAll (
        pkgs:
        let
          system = pkgs.stdenv.hostPlatform.system;
          c =
            (nixpkgs.lib.nixosSystem {
              modules = [
                self.nixosModules.default
                {
                  nixpkgs.hostPlatform = system;
                  programs.neri = {
                    enable = true;
                    loginScreen.user = "neri";
                  };
                  users.users.neri.isNormalUser = true;
                  fileSystems."/" = {
                    device = "/dev/null";
                    fsType = "ext4";
                  };
                  boot.loader.grub.enable = false;
                  system.stateVersion = "25.11";
                }
              ];
            }).config;
        in
        {
          inherit (self.packages.${system}) neri;
          nixos-module = pkgs.writeText "neri-nixos-module.json" (
            builtins.toJSON {
              greeter = c.services.greetd.settings.default_session.command;
              tmpfiles = c.systemd.tmpfiles.rules;
              portals = map (p: p.name) c.xdg.portal.extraPortals;
              packages = map (p: p.name) c.environment.systemPackages;
            }
          );
        }
      );

      nixosModules.default = import ./nix/nixos-module.nix self;
      homeManagerModules.default = import ./nix/hm-module.nix self;

      overlays.default = _final: prev: packagesFor prev;

      devShells = forAll (pkgs: {
        default = pkgs.mkShell {
          inputsFrom = [ self.packages.${pkgs.stdenv.hostPlatform.system}.neri ];
          packages = with pkgs; [
            cargo
            rustc
            clippy
            shellcheck
          ];
          # neri-play finds libmpv at run time
          LD_LIBRARY_PATH = lib.makeLibraryPath [ pkgs.mpv-unwrapped ];
        };
      });

      formatter = forAll (pkgs: pkgs.nixfmt);
    };
}
