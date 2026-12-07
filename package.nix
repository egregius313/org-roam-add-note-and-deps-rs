{ lib, rustPlatform, pkg-config, libgit2, sqlite }:

rustPlatform.buildRustPackage {
  pname = "add-note-and-deps";
  version = "0.1.0";

  src = lib.cleanSource ./.;
  cargoLock.lockFile = ./Cargo.lock;

  nativeBuildInputs = [ pkg-config ];
  buildInputs = [ libgit2 sqlite ];

  meta = {
    description = "Add org-roam notes and their dependencies to a Git repository";
    mainProgram = "add-note-and-deps";
    platforms = [ "x86_64-linux" "aarch64-linux" "aarch64-darwin" ];
  };
}
