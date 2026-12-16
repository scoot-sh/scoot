# Guest configuration for the scoot development VM.
#
# One job: hand a Rust/Wayland compositor a real DRM/KMS device, real libinput
# devices and a seat to sit on -- inside a VM that boots on macOS under QEMU/HVF.
#
# This imports NixOS's own qemu-vm module. With `virtualisation.host.pkgs` set
# to darwin pkgs (see flake.nix), `system.build.vm` is a *native Mac* launcher:
# it packs the store into an erofs image on the host at launch and boots the
# kernel directly. No bootloader, no disk image build, no nested VM.
{
  config,
  lib,
  pkgs,
  modulesPath,
  ...
}:

let
  # Libraries a Smithay/wlroots-style compositor links against. Their `.dev`
  # outputs are installed too, so a plain `cargo build` finds the .pc files via
  # PKG_CONFIG_PATH below. Linking still wants the dev shell (../flake.nix).
  compositorDeps = import ./compositor-deps.nix pkgs;
in
{
  imports = [ "${modulesPath}/virtualisation/qemu-vm.nix" ];

  # ------------------------------------------------------------------ vm ---
  virtualisation = {
    # Pack the store into erofs on the Mac at launch instead of building a
    # disk image on a Linux builder. Rebuilding after a config change is then
    # just the system closure, not a 9G image.
    useNixStoreImage = true;
    # ...but keep the store writable (overlay on the VM's own disk) so
    # `nix develop` and friends work inside the VM, and survive a reboot.
    writableStore = true;
    writableStoreUseTmpfs = false;

    diskSize = 32 * 1024; # writable root; cargo target dirs live here
    # 4 GiB was not enough: a single rustc building the scoot crate peaks at
    # ~3.7 GiB anon RSS, and the guest has no swap, so the OOM killer took
    # builds out repeatedly. Guest RAM costs the Mac about its size plus
    # ~350 MiB of QEMU overhead (`footprint <qemu pid>`), not double.
    memorySize = 16 * 1024;
    cores = 6;
    graphics = true;

    # Loopback only (the assertion below): root's and dev's passwords are
    # "root" and "dev", so nothing off the Mac may reach the guest's sshd.
    forwardPorts = [
      {
        from = "host";
        host.address = "127.0.0.1";
        host.port = 2222;
        guest.port = 22;
      }
    ];

    # $SCOOT_SRC is expanded by the launcher at runtime, not at build time.
    sharedDirectories.scoot = {
      source = "\"$SCOOT_SRC\"";
      target = "/mnt/scoot";
    };

    qemu.options = [
      # aarch64 `virt` has no default display adapter, and this is also the DRM
      # device scoot will drive. Deliberately no virgl: Cocoa has no host GL
      # passthrough, so Mesa lands on llvmpipe. KMS and input are still real.
      # max_outputs=2: a second fixed virtual head for multi-output and
      # hotplug-transition testing (per-head pull via the connector `force`
      # debugfs file + synthetic udev change events; heads are otherwise
      # always connected). Nobody watches the second head; verify via IPC.
      "-device virtio-gpu-pci,xres=1600,yres=1000,max_outputs=2"
      # Boot log and a root shell in the terminal you launched from, alongside
      # the graphical console in the QEMU window.
      "-serial mon:stdio"
    ];
  };

  assertions = [
    {
      # An empty host.address, the qemu-vm module's default, listens on
      # every interface of the Mac.
      assertion = lib.all (
        forward: forward.from != "host" || forward.host.address == "127.0.0.1"
      ) config.virtualisation.forwardPorts;
      message = "virtualisation.forwardPorts: bind every host-side port to 127.0.0.1, so only this Mac reaches the VM";
    }
  ];

  # ------------------------------------------------------------- graphics ---
  hardware.graphics.enable = true;

  # seatd hands a non-root compositor DRM master and input devices. libseat
  # picks this over its logind backend here, and that is load-bearing, not
  # incidental: logind gives an ssh login no seat at all (`Seat=`, `VTNr=0`),
  # so `LIBSEAT_BACKEND=logind scoot --tty` over ssh fails outright, while
  # seatd's VT-bound seat0 binds any client to the foreground VT regardless of
  # how its process was started. That is what makes the ssh `--tty` workflow
  # in vm/README.md work.
  services.seatd.enable = true;

  # Nothing owns the display by default -- scoot is meant to. sway and cage are
  # installed below purely as an "is the stack alive?" reference.
  services.xserver.enable = false;

  # ------------------------------------------------------------- accounts ---
  users.mutableUsers = false;
  users.users.dev = {
    isNormalUser = true;
    description = "scoot developer";
    password = "dev";
    extraGroups = [
      "wheel"
      "video"
      "render"
      "input"
      "seat"
    ];
    openssh.authorizedKeys.keyFiles = lib.optional (builtins.pathExists ./authorized_keys) ./authorized_keys;
  };
  users.users.root = {
    password = "root";
    openssh.authorizedKeys.keyFiles = lib.optional (builtins.pathExists ./authorized_keys) ./authorized_keys;
  };
  security.sudo.wheelNeedsPassword = false;

  # Log straight into a VT in the QEMU window so a compositor can be started.
  services.getty.autologinUser = "dev";

  users.motd = ''
    scoot dev VM -- the Mac checkout is at /mnt/scoot (9p, edit on the host)

      kmscube                 DRM/KMS + GLES smoke test (Ctrl-C quits)
      drm_info                what virtio-gpu exposes
      sudo libinput list-devices
      sway                    reference compositor; WLR_RENDERER=pixman is quicker here
      cd /mnt/scoot && cargo build      (CARGO_TARGET_DIR is already off 9p)

    ssh dev@localhost -p 2222 from the Mac.
  '';

  # ------------------------------------------------------------- services ---
  services.openssh = {
    enable = true;
    settings.PermitRootLogin = "yes";
    settings.PasswordAuthentication = true; # throwaway local VM
  };

  networking.hostName = "scoot-vm";
  networking.firewall.enable = false;
  time.timeZone = "UTC";

  nix.settings = {
    experimental-features = [
      "nix-command"
      "flakes"
    ];
    trusted-users = [
      "root"
      "dev"
    ];
    # Prebuilt scoot packages, pushed by CI on every merge to main
    # (https://linear.app/yackey-labs/issue/YAC-763). `extra-` appends to the
    # default cache.nixos.org entries rather than replacing them.
    extra-substituters = [ "https://scoot-sh.cachix.org" ];
    extra-trusted-public-keys = [
      "scoot-sh.cachix.org-1:QMj7CMw8uqZxrvqqm6SggdxTHz6Q4prt30ydDcXJXCo="
    ];
  };

  # /mnt/scoot is a 9p mount of the Mac checkout with no uid mapping, so it
  # shows up owned by the Mac's uid. Without this, both `git` and `nix flake`
  # (via its bundled libgit2) refuse to touch it: "not owned by current user".
  # A single-user disposable VM has no one to protect it from, hence the "*".
  programs.git = {
    enable = true;
    config = [ { safe.directory = "*"; } ];
  };

  # ---------------------------------------------------------- dev toolbox ---
  environment.systemPackages =
    (with pkgs; [
      # basics
      git
      vim
      htop
      tmux
      curl
      wget
      file
      tree
      ripgrep
      fd
      jq
      pciutils
      usbutils

      # wayland / drm smoke tests
      kmscube
      drm_info
      libinput
      wayland-utils
      wev
      wlr-randr
      grim
      sway
      cage
      foot
      # `--xwayland`'s X server: Smithay starts it as a bare `Xwayland` from
      # `PATH`, so a `--tty` login here needs it on the system profile or
      # runs Wayland-only (logged loudly). Most likely no new closure: sway's
      # wlroots is built with XWayland support, and so already references
      # it. The two tiny X clients are what the `--features xwayland` live
      # suites and scripts/smoke-test.sh's X-window half drive (procps's
      # `pkill`, the third tool they require, is in every NixOS profile).
      # Not in compositor-deps.nix: that list is link-time libraries, fed to
      # the package's buildInputs and the dev shell's LIBRARY_PATH; this is
      # a runtime executable.
      xwayland
      xeyes
      xclock
      # Reads specific pixels out of a `scoot msg screenshot` PNG --
      # scripts/smoke-test.sh's decoration checks need this to confirm the
      # focus ring/background actually rendered the configured colors, not
      # just that the compositor didn't crash.
      imagemagick

      # rust
      rustc
      cargo
      clippy
      rustfmt
      # One process per test, which `cargo test` cannot do: several suites
      # here note that `smithay::utils::SERIAL_COUNTER` is process-global and
      # shared with every other test in the same binary. Run alongside
      # `cargo test`, not instead of it -- nextest does not run doctests.
      cargo-nextest
      gcc
      gnumake
      pkg-config
    ])
    ++ compositorDeps
    ++ map (p: p.dev) (lib.filter (p: p ? dev) compositorDeps);

  # Make the system profile a usable pkg-config prefix, so `cargo build` works
  # in the VM without a dev shell.
  environment.pathsToLink = [
    "/lib/pkgconfig"
    "/share/pkgconfig"
  ];
  environment.variables = {
    PKG_CONFIG_PATH = "/run/current-system/sw/lib/pkgconfig:/run/current-system/sw/share/pkgconfig";
    # A couple of the compositor's -sys crates (xkbcommon-sys, pixman-sys)
    # probe via pkg-config for cflags but link with a bare -lfoo, which finds
    # nothing without an explicit search path outside a Nix dev shell (which
    # sets this itself). Everything in compositorDeps above is already in
    # systemPackages, so its libs are on the system profile.
    LIBRARY_PATH = "/run/current-system/sw/lib";
    EDITOR = "vim";
    # Keep build artifacts on the guest disk instead of writing them back
    # through 9p, which would be painfully slow.
    CARGO_TARGET_DIR = "/var/cargo-target";
  };
  systemd.tmpfiles.rules = [ "d /var/cargo-target 1777 root root -" ];

  # foot's only font otherwise is DejaVu Sans, which isn't monospace and warns
  # on every launch. This is the system default, not a per-invocation flag.
  fonts.packages = [ pkgs.jetbrains-mono ];
  environment.etc."xdg/foot/foot.ini".text = ''
    [main]
    font=JetBrains Mono:size=11
  '';

  # Every megabyte here is repacked into the erofs image on each launch.
  documentation.nixos.enable = false;
  documentation.man.enable = lib.mkDefault false;

  # Disposable VM: always track the nixpkgs it was built from.
  system.stateVersion = lib.trivial.release;
}
