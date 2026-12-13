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
          pname = config.package.name;
          version = config.package.version;

          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;

          doCheck = false;
        };
      }
    );
}
