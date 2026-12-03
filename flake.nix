{
  description = "Development tools for Silitics Rust libraries";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";

  outputs =
    { nixpkgs, ... }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
    in
    {
      devShells = nixpkgs.lib.genAttrs systems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
        in
        {
          default = pkgs.mkShell {
            packages = with pkgs; [
              git
              mise
              cargo-deny
              cargo-fuzz
              cargo-hack
              cargo-semver-checks
              curl
              taplo
              shellcheck
              clang
            ];
            # Fuzz targets link libFuzzer, which needs the C++ standard library at runtime.
            LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath [ pkgs.stdenv.cc.cc.lib ];
          };
        }
      );
    };
}
