{
  description = "An interactive desktop for Hyprland";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.11";
    flake-parts = {
      url = "github:hercules-ci/flake-parts";
      inputs.nixpkgs-lib.follows = "nixpkgs";
    };
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    { self, ... }@args:
    let
      inputs = (import ./.tack) { overrides = args.tackOverrides or { }; };
      inherit (inputs) flake-parts rust-overlay;
    in
    flake-parts.lib.mkFlake { inherit inputs; } {
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];
      perSystem =
        { pkgs, system, ... }:
        let
          overlays = [ (import rust-overlay) ];
          pkgsWithRust = import inputs.nixpkgs { inherit system overlays; };

          rustToolchain = pkgsWithRust.rust-bin.stable.latest.default.override {
            extensions = [
              "rust-src"
              "rust-analyzer"
            ];
          };
        in
        {
          formatter = pkgs.nixfmt;
          packages.default = pkgsWithRust.rustPlatform.buildRustPackage {
            pname = "hyprdesk";
            version = "0.1.0";
            src = ./.;
            cargoLock = {
              lockFile = ./Cargo.lock;
            };
            nativeBuildInputs = with pkgsWithRust; [
              pkg-config
              wrapGAppsHook4
            ];
            buildInputs = with pkgsWithRust; [
              gtk4
              gtk4-layer-shell
              glib
            ];
          };

          devShells.default = pkgsWithRust.mkShell {
            nativeBuildInputs = with pkgsWithRust; [
              rustToolchain
              pkg-config
              wrapGAppsHook4
            ];
            buildInputs = with pkgsWithRust; [
              gtk4
              gtk4-layer-shell
              glib
            ];

            shellHook = ''
              echo "🦀 hyprdesk Dev Environment Loaded"
              echo "Rust version: $(rustc --version)"
              if [ ! -f Cargo.toml ]; then
                echo "=> No Cargo.toml found. Run 'cargo init' to set up a new project."
              fi
              echo "Run 'direnv allow' to automatically load this environment."
            '';
          };
        };
    };
}
