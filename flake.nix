{
  description = "uwui: its development shells";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    # Yuna, the compositor without a screen in which scripts/check.sh runs the windowed checks, its seat
    # taking a person's keys and pointer. Built from its source on this flake's nixpkgs, so that it draws
    # with the shell's own Mesa and adds no second nixpkgs to fetch, and with its own rust-overlay, so
    # that it raises its toolchain apart from this project's. Pinned by its revision, so that
    # `nix flake update` leaves it; raised in a commit of its own. CI keeps the build
    # (.github/actions/nix-shell).
    # Raised past its change of default tiling, it asks for what docs/debt.md says.
    yuna = {
      url = "github:Slime-Corp/Yuna/0b0d52ee21455174be6e9ddec513cff44ad4184b";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    # The applications of the market that scripts/market.sh measures, at the versions their figures
    # name: one revision of nixpkgs for all, the owner's system's when they were measured, moved only
    # to measure them again.
    market.url = "github:NixOS/nixpkgs/31ecbaca1bdefa45dffc409f0250bd8039ea0010";
  };

  outputs = { nixpkgs, rust-overlay, yuna, market, ... }:
    let
      # The development shells are for Linux on x86_64; on Windows and macOS, rustup installs the
      # toolchain (CONTRIBUTING.md), and CI builds and tests there without Nix.
      system = "x86_64-linux";
      pkgs = import nixpkgs {
        inherit system;
        overlays = [ rust-overlay.overlays.default ];
      };
      # Spotify, Cider and Steam are not free software.
      marketPkgs = import market { inherit system; config.allowUnfree = true; };
      references = ./references/hello-world;
      # The tools of scripts/measure.py: a headless sway, grim for its images, Python.
      measuring = [ pkgs.sway pkgs.grim pkgs.python3 ];
      # One shell for each "Hello, World!" of references/hello-world, named `hello-<folder>`: the
      # toolchain that builds it and the libraries that it loads, which its `shell.nix` lists, and
      # the tools that measure it.
      helloWorlds = builtins.listToAttrs (map (name: {
        name = "hello-${name}";
        value = let shell = import (references + "/${name}/shell.nix") pkgs;
        in pkgs.mkShell (shell // { packages = (shell.packages or [ ]) ++ measuring; });
      }) (builtins.attrNames (pkgs.lib.filterAttrs (_: type: type == "directory")
        (builtins.readDir references))));
    in {
      # scripts/market.sh builds each rival from here: `nix build .#market.<package>`.
      legacyPackages.${system}.market = marketPkgs;

      devShells.${system} = helloWorlds // rec {
        default = pkgs.mkShell {
          packages = [
            # The toolchain pinned in rust-toolchain.toml, the same one rustup users get.
            (pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml)
            pkgs.cargo-deny
            # Finds what breaks a program that uses the core, for scripts/check.sh.
            pkgs.cargo-semver-checks
            pkgs.lychee
            # Links the programs built for Linux, faster than rustc's own lld.
            pkgs.mold
            # Times a program's start, for scripts/uwui-program.sh.
            pkgs.hyperfine
            # The sandbox that scripts/agent-bench.py runs an agent in.
            pkgs.bubblewrap
            # Compresses a build for the web as servers send it, to weigh it against the budget.
            pkgs.brotli
            # A compositor without a screen that takes virtual input, in which scripts/host-cost.py
            # measures the desktop host.
            pkgs.sway
            # The compositor without a screen in which scripts/check.sh runs the windowed checks, on a
            # seat that takes virtual input; one of the series (scripts/compositors.sh).
            yuna.packages.${system}.yuna
            # The X11 server that the tests of references/x11 start in it, to hold uwui-x11's connection
            # beside x11rb's.
            pkgs.xwayland
            # The service of screen readers on Linux, AT-SPI, on a session bus of D-Bus of its own,
            # and a client of it in Python, through which scripts/check.sh reads and uses the
            # `application` example as a screen reader does.
            pkgs.at-spi2-core
            pkgs.dbus
            # gdbus, which turns AT-SPI on.
            pkgs.glib
            (pkgs.python3.withPackages (python: [ python.pygobject3 ]))
          ];

          # Where the client of AT-SPI finds the types of AT-SPI, GLib and D-Bus, and the AT-SPI's
          # bus and registry, which are not on the path.
          GI_TYPELIB_PATH = pkgs.lib.makeSearchPath "lib/girepository-1.0" [
            pkgs.at-spi2-core
            pkgs.glib
            pkgs.gobject-introspection
          ];
          SLIME_AT_SPI = "${pkgs.at-spi2-core}";

          # The official descriptions of X11's messages, in XML, which crates/uwui-x11-generator writes
          # uwui-x11's code from.
          UWUI_X11_XML = "${pkgs.xcb-proto}/share/xcb";

          # The desktop host opens the windowing system's libraries and the Vulkan loader at run time
          # instead of linking them, and fontique, in uwui, fontconfig, which finds the system's fonts.
          # NixOS has no global library directory, so the dynamic loader has to be told where they are.
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath [
            pkgs.wayland
            pkgs.libxkbcommon
            pkgs.libx11
            pkgs.libxcursor
            pkgs.libxi
            pkgs.libxcb
            pkgs.vulkan-loader
            pkgs.fontconfig
            pkgs.dbus.lib
          ];

          # The Vulkan driver of Mesa that renders on the CPU (lavapipe). scripts/check.sh points the
          # Vulkan loader at it (VK_DRIVER_FILES) so that GPU tests give the same results on every
          # machine and in CI, which has no GPU. The variables named `SLIME_` keep the names that the
          # tests read since SlimeEngine's repository held them.
          SLIME_LAVAPIPE_ICD = "${pkgs.mesa}/share/vulkan/icd.d/lvp_icd.x86_64.json";

          # Vulkan's validation layer, which hears the calls that the specification forbids:
          # scripts/check.sh and scripts/compositors.sh name its folder (VK_ADD_LAYER_PATH) to the
          # tests of what draws with Vulkan.
          SLIME_VULKAN_LAYERS = "${pkgs.vulkan-validation-layers}/share/vulkan/explicit_layer.d";

          # mold links what is built for Linux, in this shell only, so that a contributor without Nix
          # still builds with rustc's own linker. A `RUSTFLAGS` of one's own replaces it.
          CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUSTFLAGS = "-C link-arg=-fuse-ld=mold";

          # Without it, Nix's linker writes the checkout's own path, the home folder with it, in what
          # is built, as a place of its libraries.
          NIX_NO_SELF_RPATH = "1";
        };

        # The default shell and the series of headless compositors that scripts/compositors.sh runs the
        # desktop host's example in, kept apart so that the default shell does not grow:
        # `nix develop .#compositors`. CI's `compositors` workflow runs in it.
        compositors = default.overrideAttrs (shell: {
          nativeBuildInputs = shell.nativeBuildInputs ++ [
            # KDE's compositor and GNOME's, each run with a virtual output of its own.
            pkgs.kdePackages.kwin
            pkgs.mutter
            pkgs.niri
            # An X server without a screen, and the tool that gives it input through XTest.
            pkgs.xvfb
            pkgs.xdotool
            # Lists the protocols that each Wayland compositor gives.
            pkgs.wayland-utils
            # libei's C library, through which scripts/compositor-input.py gives KWin and Mutter their
            # input.
            pkgs.libei
          ];
          LD_LIBRARY_PATH = "${shell.LD_LIBRARY_PATH}:${pkgs.lib.makeLibraryPath [ pkgs.libei ]}";
          # Mesa's EGL, with which KWin and Mutter draw: outside NixOS, as on CI's runners, glvnd's
          # loader finds no driver of nixpkgs' own.
          SLIME_MESA_EGL = "${pkgs.mesa}/share/glvnd/egl_vendor.d/50_mesa.json";
          # Tells scripts/compositors.sh that it runs in this shell.
          SLIME_COMPOSITORS = "1";
        });

        # What scripts/fuzz.sh runs the fuzz targets in (fuzz/): the nightly toolchain that the
        # sanitizers need, and `cargo fuzz`. The nightly is pinned by its date, raised with
        # rust-overlay, and used for nothing else.
        fuzz = pkgs.mkShell {
          packages = [
            pkgs.rust-bin.nightly."2026-12-28".minimal
            pkgs.cargo-fuzz
          ];
          # Tells scripts/fuzz.sh that it runs in this shell.
          UWUI_FUZZ = "1";
        };

        # The default shell and the browser in which uwui-render's tests of WebGPU run, kept apart so
        # that the default shell does not grow: `nix develop .#web`, which `scripts/check.sh web`
        # enters by itself.
        web = default.overrideAttrs (shell: {
          nativeBuildInputs = shell.nativeBuildInputs ++ [
            # Gives a program built for the web its JavaScript, and runs its tests in the browser.
            # Of the version of the crate wasm-bindgen that Cargo.lock holds, or it refuses.
            pkgs.wasm-bindgen-cli_0_2_129
          ];
          CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER = "wasm-bindgen-test-runner";
          # What drives the browser, crates/uwui-render/webdriver.json saying how it is started.
          # ChromeDriver looks for a browser named `chrome` beside itself, then for the system's
          # Google Chrome, and in PATH last: a Chrome of another version, as on GitHub's machines,
          # would be taken before this shell's Chromium, and refused. A copy, for a link would have
          # it look where the link leads.
          CHROMEDRIVER = "${
            pkgs.runCommand "chromedriver-beside-chromium" { } ''
              mkdir $out
              cp ${pkgs.lib.getExe pkgs.chromedriver} $out/chromedriver
              ln -s ${pkgs.lib.getExe pkgs.chromium} $out/chrome
            ''
          }/chromedriver";
          # The seconds that the runner gives to all of a file's tests. Its own 20 are too few on a
          # machine under load.
          WASM_BINDGEN_TEST_TIMEOUT = "300";
          # Tells scripts/check.sh that it runs in this shell.
          SLIME_WEB = "1";
        });
      };
    };
}
