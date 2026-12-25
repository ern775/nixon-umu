{
  inputs = {
    nixpkgs.url = "github:nixos/nixpkgs/nixpkgs-unstable";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs =
    {
      self,
      nixpkgs,
      flake-utils,
    }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        pkgs = nixpkgs.legacyPackages.${system};
        config = fromTOML (builtins.readFile ./Cargo.toml);
        pname = config.package.name;
      in
      {
        devShells.default = pkgs.mkShell {
          packages = with pkgs; [
            cargo
            rustc
            clippy
            rust-analyzer
            umu-launcher
          ];

          RUST_SRC_PATH = "${pkgs.rustPlatform.rustLibSrc}";

          shellHook = ''
            export PATH="$PWD/target/debug:$PATH"
          '';
        };

        packages.default = pkgs.rustPlatform.buildRustPackage {
          inherit pname;
          version = config.package.version;

          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;

          nativeBuildInputs = [
            pkgs.installShellFiles
            pkgs.makeWrapper
          ];

          postInstall = pkgs.lib.optionalString (pkgs.stdenv.buildPlatform.canExecute pkgs.stdenv.hostPlatform) ''
            installShellCompletion --cmd ${pname} \
              --bash <(COMPLETE=bash $out/bin/${pname}) \
              --fish <(COMPLETE=fish $out/bin/${pname}) \
              --zsh <(COMPLETE=zsh $out/bin/${pname})
          '';

          postFixup = ''
            wrapProgram $out/bin/${pname} \
              --suffix PATH : ${
                pkgs.lib.makeBinPath [
                  pkgs.umu-launcher
                  pkgs.mangohud
                ]
              } \
              --suffix XDG_DATA_DIRS : ${pkgs.mangohud}/share
          '';

          meta.mainProgram = pname;
          meta.license = pkgs.lib.licenses.gpl3Plus;

          doCheck = false;
        };
      }
    );
}
