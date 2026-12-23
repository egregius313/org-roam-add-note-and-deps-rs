{ lib, rustPlatform, pkg-config, sqlite }:

rustPlatform.buildRustPackage {
  pname = "add-note-and-deps";
  version = "0.1.0";

  src = lib.cleanSource ./.;
  cargoLock.lockFile = ./Cargo.lock;

  nativeBuildInputs = [ pkg-config ];
  buildInputs = [ sqlite ];

  # nixpkgs forces system libgit2 during preConfigure; allow vendoring here.
  preBuild = ''
    export LIBGIT2_NO_VENDOR=0
  '';

  meta = {
    description = "Add org-roam notes and their dependencies to a Git repository";
    mainProgram = "add-note-and-deps";
    platforms = [ "x86_64-linux" "aarch64-linux" "aarch64-darwin" ];
  };
}
