{
  description = "gh-board - a GitHub Projects board in the terminal";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-26.11";
    flake-utils.url = "github:numtide/flake-utils";
    crane.url = "github:ipetkov/crane";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      flake-utils,
      rust-overlay,
      crane,
    }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        pkgs = import nixpkgs {
          inherit system;
          overlays = [ (import rust-overlay) ];
        };
        rustToolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
        craneLib = (crane.mkLib pkgs).overrideToolchain (_: rustToolchain);

        # The binary, for `nix profile add`. The tests are left to
        # `cargo test`.
        #
        # crane builds the dependencies in a derivation of their own, keyed on
        # Cargo.toml and Cargo.lock, so a change to our own code recompiles
        # only this crate rather than all of its dependencies.
        commonArgs = {
          src = pkgs.lib.fileset.toSource {
            root = ./.;
            fileset = pkgs.lib.fileset.unions [
              ./Cargo.toml
              ./Cargo.lock
              ./rust-toolchain.toml
              ./src
            ];
          };
          strictDeps = true;
          doCheck = false;
        };

        cargoArtifacts = craneLib.buildDepsOnly commonArgs;

        gh-board = craneLib.buildPackage (
          commonArgs
          // {
            inherit cargoArtifacts;

            nativeBuildInputs = [ pkgs.makeWrapper ];

            # The app talks to GitHub through `gh`. A `gh` already on PATH
            # wins; this one is the fallback.
            postInstall = ''
              wrapProgram $out/bin/gh-board \
                --suffix PATH : ${pkgs.lib.makeBinPath [ pkgs.gh ]}
            '';

            meta.mainProgram = "gh-board";
          }
        );
      in
      {
        packages = {
          inherit gh-board;
          default = gh-board;
        };

        devShells.default = pkgs.mkShell {
          buildInputs = with pkgs; [
            # cargo, rustc, clippy, rustfmt and rust-analyzer, pinned in
            # rust-toolchain.toml.
            rustToolchain
            cargo-watch
            cargo-insta
            lldb
            gh # the app's transport
          ];
        };
      }
    );
}
