{
  description = "Standalone CLI workspace";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      eachSystem = f: nixpkgs.lib.genAttrs systems (system: f nixpkgs.legacyPackages.${system});
    in
    {
      packages = eachSystem (pkgs: {
        default = pkgs.rustPlatform.buildRustPackage {
          pname = "fornex-cli";
          version = "0.1.0";
          src = pkgs.lib.cleanSource ./.;
          cargoLock.lockFile = ./Cargo.lock;
          nativeBuildInputs = [ pkgs.makeWrapper ];
          postInstall = ''
            wrapProgram $out/bin/fornex-cli --prefix PATH : ${pkgs.lib.makeBinPath [ pkgs.libsecret ]}
          '';
          meta = {
            description = "Standalone CLI";
            license = pkgs.lib.licenses.mit;
            mainProgram = "fornex-cli";
            platforms = systems;
          };
        };
      });
      apps = eachSystem (pkgs: {
        default = {
          type = "app";
          program = "${self.packages.${pkgs.stdenv.hostPlatform.system}.default}/bin/fornex-cli";
        };
      });
      devShells = eachSystem (pkgs: {
        default = pkgs.mkShell {
          packages = with pkgs; [
            cargo
            rustc
            rustfmt
            clippy
            libsecret
            nixfmt
          ];
        };
      });
      formatter = eachSystem (pkgs: pkgs.nixfmt);
      checks = eachSystem (pkgs: {
        package = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
        lint = self.packages.${pkgs.stdenv.hostPlatform.system}.default.overrideAttrs (old: {
          nativeBuildInputs = (old.nativeBuildInputs or [ ]) ++ [
            pkgs.clippy
            pkgs.rustfmt
          ];
          checkPhase = ''
            runHook preCheck
            cargo fmt --all -- --check
            cargo clippy --workspace --all-targets --offline -- -D warnings
            runHook postCheck
          '';
          doCheck = true;
        });
      });
    };
}
