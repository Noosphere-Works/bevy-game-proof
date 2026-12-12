{
  description = "Nöetic Protocol Flake";

  inputs = {
    flake-parts.url = "github:hercules-ci/flake-parts";
    nixpkgs.url = "github:nixos/nixpkgs/nixos-unstable";
    # np:input:start
    forge = {
        url = "github:noosphere-works/forge";
        inputs.nixpkgs.follows = "nixpkgs";
      };
    # np:input:end

  };

  outputs =
    inputs:
    inputs.flake-parts.lib.mkFlake { inherit inputs; } {
      systems = [
        "x86_64-linux"
        "aarch64-darwin"
      ];

      perSystem =
        { pkgs, self', system, ... }:
        let
          inherit system;
          # np:let-binding:start
          agnostic-piece = inputs.forge.lib.rust.library {
              workspace = rust;
              crate = "agnostic";
            };
          game-piece = inputs.forge.lib.rust.bevy {
              workspace = rust;
              crate = "game";
            };
          logbook-piece = inputs.forge.lib.rust.library {
              workspace = rust;
              crate = "logbook";
            };
          pure-piece = inputs.forge.lib.rust.library {
              workspace = rust;
              crate = "pure";
            };
          rust = inputs.forge.lib.rust.workspace {
              inherit pkgs system;
              root = ./.;
            };
          # np:let-binding:end

        in
        {
          # np:package-output:start
          legacyPackages.npRelease.game = game-piece.release;
          packages.agnostic = agnostic-piece.package;
          packages.default = rust.defaultPackage;
          packages.game = game-piece.package;
          packages.logbook = logbook-piece.package;
          packages.pure = pure-piece.package;
          # np:package-output:end

          apps = {
          };

          devShells.default = pkgs.mkShell {
            # np:dev-shell-attribute:start
            NP_WINDOW_RUN_ENV = builtins.toJSON rust.window.runEnvironment;
            inputsFrom = [ rust.window.devInputs ];
            # np:dev-shell-attribute:end

            packages = with pkgs; [
              # np:dev-package:start
              cargo-shear
              crane
              flyctl
              rust.toolchain
              rust.wasmBindgen
              static-web-server
              gh
              git
              helix
              jujutsu
              just
              mprocs
              nixfmt
              # np:dev-package:end

            ];
          };

          # np:dev-shell:start
          # np:dev-shell:end

          formatter = pkgs.nixfmt;
        };
    };
}
