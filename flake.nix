{
  description = "cocoa-way — dev shell for building from source (renderer-vs-transport isolation)";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { self, nixpkgs }:
    let
      system = "aarch64-darwin";
      pkgs = nixpkgs.legacyPackages.${system};
    in
    {
      devShells.${system}.default = pkgs.mkShell {
        # rustc/cargo from unstable satisfy edition 2024 (needs >= 1.85; the
        # README's "1.75+" predates the edition-2024 bump in Cargo.toml).
        nativeBuildInputs = [
          pkgs.rustc
          pkgs.cargo
          pkgs.pkg-config
        ];
        # The only pkg-config deps build.rs probes on macOS. Metal/AppKit/
        # QuartzCore/CoreGraphics/CoreText come from the darwin SDK in stdenv;
        # smithay is vendored with wayland_frontend only (no gbm/udev).
        buildInputs = [
          pkgs.libxkbcommon
          pkgs.pixman
        ];
      };
    };
}
