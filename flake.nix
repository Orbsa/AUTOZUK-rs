{
  description = "AUTOZUK — Inferno Wave Solver (Rust + WASM)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay.url = "github:oxalica/rust-overlay";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, rust-overlay, flake-utils, ... }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        overlays = [ (import rust-overlay) ];
        pkgs = import nixpkgs { inherit system overlays; };

        rustToolchain = pkgs.rust-bin.stable.latest.default.override {
          extensions = [ "rust-src" "rustfmt" "clippy" ];
          targets = [ "wasm32-unknown-unknown" ];
        };

        nativeBuildInputs = with pkgs; [
          rustToolchain
          wasm-pack
          binaryen          # wasm-opt for optimizing WASM
          nodejs            # for testing WASM in Node
          python3           # local dev server
        ];

      in
      {
        devShells.default = pkgs.mkShell {
          inherit nativeBuildInputs;

          RUST_BACKTRACE = "1";
          CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUSTFLAGS =
            "-C target-feature=+bulk-memory,+mutable-globals";

          shellHook = ''
            echo "🔧 AUTOZUK Rust + WASM dev shell"
            echo "   rustc: $(rustc --version)"
            echo "   wasm-pack: $(wasm-pack --version 2>/dev/null || echo 'not found')"
            echo ""
            echo "   Build WASM:  wasm-pack build --target web"
            echo "   Dev server:  python3 -m http.server 8080 --directory www"
          '';
        };

        packages.default = pkgs.rustPlatform.buildRustPackage {
          pname = "autozuk";
          version = "0.1.0";
          src = ./.;
          cargoLock.lockFile = ./Cargo.lock;
          nativeBuildInputs = with pkgs; [ pkg-config ];
        };

        packages.wasm = pkgs.stdenv.mkDerivation {
          name = "autozuk-wasm";
          src = ./.;
          nativeBuildInputs = [ pkgs.wasm-pack pkgs.binaryen ];
          buildPhase = ''
            wasm-pack build --target web --out-dir pkg --out-name autozuk
            wasm-opt -Oz pkg/autozuk_bg.wasm -o pkg/autozuk_bg.wasm
          '';
          installPhase = ''
            mkdir -p $out
            cp -r pkg $out/
          '';
        };
      }
    );
}
