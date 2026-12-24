{
  description = "Japanese statutory computation with Lean 4 proofs, compiled to Rust and WebAssembly";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    flake-parts.url = "github:hercules-ci/flake-parts";
    treefmt-nix.url = "github:numtide/treefmt-nix";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    crane.url = "github:ipetkov/crane";
    leanfran = {
      url = "github:conao3/lean-leanfran";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    leankeel = {
      url = "github:conao3/rust-leankeel";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.leanfran.follows = "leanfran";
    };
  };

  outputs =
    inputs@{ flake-parts, nixpkgs, ... }:
    flake-parts.lib.mkFlake { inherit inputs; } {
      systems = [
        "x86_64-linux"
        "aarch64-darwin"
      ];

      imports = [ inputs.treefmt-nix.flakeModule ];

      perSystem =
        { system, config, ... }:
        let
          pkgs = import nixpkgs {
            inherit system;
            overlays = [ inputs.rust-overlay.overlays.default ];
          };
          rust = pkgs.rust-bin.stable.latest.default.override {
            extensions = [
              "clippy"
              "rust-src"
              "rustfmt"
            ];
            targets = [ "wasm32-unknown-unknown" ];
          };
          inherit (pkgs) lib;
          version = "0.1.2";
          craneLib = (inputs.crane.mkLib pkgs).overrideToolchain rust;
          wasmArgs = {
            pname = "ritsuryo-wasm";
            inherit version;
            src = lib.fileset.toSource {
              root = ./.;
              fileset = lib.fileset.unions [
                ./Cargo.toml
                ./Cargo.lock
                ./crates/ritsuryo/Cargo.toml
                ./crates/ritsuryo/README.md
                ./crates/ritsuryo/src
                ./crates/ritsuryo-wasm/Cargo.toml
                ./crates/ritsuryo-wasm/src
              ];
            };
            strictDeps = true;
            doCheck = false;
            cargoExtraArgs = "--locked -p ritsuryo-wasm --target wasm32-unknown-unknown";
          };
          cargoArtifacts = craneLib.buildDepsOnly (
            wasmArgs // { buildPhaseCargoCommand = "cargoWithProfile build ${wasmArgs.cargoExtraArgs}"; }
          );
          wasmModule = craneLib.buildPackage (wasmArgs // { inherit cargoArtifacts; });
          # The wasm-bindgen output that the page imports from pkg/, built by the Makefile rule.
          wasmPkg =
            pkgs.runCommand "ritsuryo-wasm-pkg-${version}"
              {
                nativeBuildInputs = [
                  pkgs.wasm-bindgen-cli
                  pkgs.binaryen
                  pkgs.gnumake
                ];
                WASM_TARGET = "${wasmModule}/lib/ritsuryo_wasm.wasm";
              }
              ''
                make -f ${./Makefile} --old-file="$WASM_TARGET" wasm
                cp -r web/pkg $out
              '';
        in
        {
          _module.args.pkgs = pkgs;

          packages.web = pkgs.stdenvNoCC.mkDerivation {
            pname = "ritsuryo-web";
            inherit version;
            src = lib.fileset.toSource {
              root = ./web;
              fileset = lib.fileset.unions [
                ./web/index.html
                ./web/app.js
                ./web/form-logic.js
                ./web/style.css
                ./web/worker.js
                ./web/test.mjs
              ];
            };
            nativeCheckInputs = [ pkgs.nodejs ];
            postPatch = "cp -r ${wasmPkg} pkg";
            dontBuild = true;
            doCheck = true;
            checkPhase = ''
              runHook preCheck
              node test.mjs
              runHook postCheck
            '';
            installPhase = ''
              runHook preInstall
              mkdir $out
              cp -r index.html app.js form-logic.js worker.js style.css pkg $out/
              runHook postInstall
            '';
          };

          packages.default = pkgs.writeShellApplication {
            name = "ritsuryo-web";
            runtimeInputs = [ pkgs.static-web-server ];
            text = ''
              exec static-web-server --root ${config.packages.web} --port "''${PORT:-8080}" "$@"
            '';
            meta.description = "Serve the ritsuryo web page, which computes in WebAssembly";
          };

          devShells.default = pkgs.mkShell {
            packages = [
              rust
              pkgs.lean4
              inputs.leanfran.packages.${system}.leanfran
              # rust-leankeel runs its test suite in its own CI.
              (inputs.leankeel.packages.${system}.default.overrideAttrs { doCheck = false; })
              pkgs.wasm-bindgen-cli
              pkgs.binaryen
              pkgs.nodejs
              pkgs.gnumake
            ];
          };

          treefmt = {
            programs.nixfmt.enable = true;
            programs.rustfmt = {
              enable = true;
              package = rust;
              edition = "2024";
            };
            settings.formatter.rustfmt.excludes = [ "crates/ritsuryo/src/generated/**" ];
          };
        };
    };
}
