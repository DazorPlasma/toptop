{
  lib,
  rustPlatform,
  makeWrapper,
  pkg-config,
  python3,
  dust,
  mesa-demos,
  iproute2,
  nethogs,
  libxkbcommon,
  wayland,
  vulkan-loader,
  fontconfig,
  libGL,
  libx11,
  libxcursor,
  libxi,
  libxrandr,
}: let
  guiLibs = [
    libxkbcommon
    wayland
    vulkan-loader
    fontconfig
    libGL
    libx11
    libxcursor
    libxi
    libxrandr
  ];
in
  rustPlatform.buildRustPackage {
    pname = "toptop";
    version = (lib.importTOML ./Cargo.toml).package.version;

    src = lib.cleanSource ./.;

    cargoLock = {
      lockFile = ./Cargo.lock;
    };

    nativeBuildInputs = [
      makeWrapper
      pkg-config
      python3
    ];

    buildInputs = guiLibs;

    postInstall = ''
      for bin in toptop toptop-gui; do
        if [ -x "$out/bin/$bin" ]; then
          wrapProgram "$out/bin/$bin" \
            --prefix PATH : ${lib.makeBinPath [dust mesa-demos iproute2 nethogs]} \
            --prefix LD_LIBRARY_PATH : ${lib.makeLibraryPath guiLibs}
        fi
      done
    '';

    meta = with lib; {
      description = "modern CLI and GUI system monitor";
      homepage = "https://github.com/DazorPlasma/toptop";
      license = licenses.gpl3Plus;
      maintainers = [];
      mainProgram = "toptop";
      platforms = platforms.linux;
    };
  }
