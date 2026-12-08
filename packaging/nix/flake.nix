{
  description = "ONYX desktop environment source flake";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      supportedSystems = [ "x86_64-linux" "aarch64-linux" ];
      forAllSystems = nixpkgs.lib.genAttrs supportedSystems;
    in {
      packages = forAllSystems (system:
        let pkgs = import nixpkgs { inherit system; };
        in {
          onyx = pkgs.rustPlatform.buildRustPackage {
            pname = "onyx";
            version = "0.1.0";
            src = ../..;
            cargoLock.lockFile = ../../Cargo.lock;
            nativeBuildInputs = [ pkgs.pkg-config pkgs.cmake ];
            buildInputs = [
              pkgs.gtk4
              pkgs.gdk-pixbuf
              pkgs.pango
              pkgs.cairo
              pkgs.graphene
              pkgs.wayland
              pkgs.libxkbcommon
            ];
            cargoBuildFlags = [ "--workspace" ];
            cargoTestFlags = [ "--workspace" ];
            doCheck = true;
          };
        });

      devShells = forAllSystems (system:
        let pkgs = import nixpkgs { inherit system; };
        in {
          default = pkgs.mkShell {
            packages = [
              pkgs.rustc
              pkgs.cargo
              pkgs.rustfmt
              pkgs.clippy
              pkgs.pkg-config
              pkgs.cmake
              pkgs.gtk4
              pkgs.gdk-pixbuf
              pkgs.pango
              pkgs.cairo
              pkgs.graphene
              pkgs.wayland
              pkgs.libxkbcommon
            ];
          };
        });
    };
}
