# scoot and its apps, built from `src/`. Each program is compiled in a derivation of its own (`compiled`), and
# one derivation makes the packages of them, with an output for each: an install fetches only
# the program it asks for. On macOS there are two: scoot, which is only the client
# there, and scoot-look. See docs/PACKAGE.md.
{
  lib,
  stdenv,
  stdenvNoCC,
  callPackage,
  cacert,
  git,
  makeBinaryWrapper,
  mkShell,
  curl,
  libgbm,
  libglvnd,
  libinput,
  libxkbcommon,
  linux-pam,
  seatd,
  systemdLibs,
  xwayland,
  dejavu_fonts,
  jetbrains-mono,
  makeFontsConf,
  python3,
  runCommand,
  writeShellScriptBin,
  # What scripts/smoke-test.sh drives.
  fontconfig,
  foot,
  imagemagick,
  jq,
  procps,
  wayland-utils,
  xeyes,
  llvmPackages,
  # The repository's version; the build writes it into scootkit/version.blood.
  version,
  # The compiler: blood-nix's package (flake.nix).
  blood,
  # What the compiler may assume of the processor (BLOOD_CPU): "generic", or null
  # for the release's own choice. See "Which processors" in docs/PACKAGE.md.
  cpu ? "generic",
}:

let
  inherit (lib) fileset;
  inherit (stdenv.hostPlatform) isLinux;
  root = ../src;

  # What programs link with.
  libraries = lib.optionals isLinux [
    libxkbcommon
    linux-pam
  ];

  # The program, its entry, and what else its output holds. One table: the
  # outputs, the build, the install and the flake's names all follow it.
  programs = lib.filterAttrs (_: p: isLinux || p ? optOnMac) {
    scoot = {
      entry = "scoot.main";
      # The client alone waits for the socket and for files, not for its own code.
      optOnMac = "s";
      description =
        if isLinux then
          "Scrolling-tiling Wayland compositor"
        else
          "Remote-control client (`scoot msg`) for the scoot scrolling-tiling Wayland compositor";
      # Opened by name while it runs, so that --headless needs none of them.
      opens = lib.optionals isLinux [
        libgbm
        libglvnd
        libinput
        seatd
        systemdLibs
      ];
      # Xwayland is started by its name on PATH; one that is there already wins.
      install = ''
        install -m755 ${../resources/scoot-session} $scoot/bin/scoot-session
      ''
      + lib.optionalString isLinux ''
        wrapProgram $scoot/bin/scoot --suffix PATH : ${lib.makeBinPath [ xwayland ]}
      '';
    };
    scootbar = {
      entry = "scootbar.main";
      description = "Status bar";
    };
    # `opt`: with Blood's usual 3 these take more room than they need, and are no
    # faster than with this (docs/DISTRO.md).
    scootbg = {
      entry = "scootbg_main.main";
      opt = "2";
      description = "Wallpaper daemon";
      install = "wrapProgram $scootbg/bin/scootbg --suffix PATH : ${lib.makeBinPath [ curl ]}";
    };
    scootlaunch = {
      entry = "scootlaunch.main";
      opt = "2";
      description = "Launcher and menu";
    };
    scootnotify = {
      entry = "scootnotify_main.main";
      description = "Notification daemon";
    };
    # The checker lies beside the lock, which looks for it nowhere else.
    scootlock = {
      entry = "scootlock_main.main";
      opt = "s";
      description = "Screen locker";
      also.scootlock-check = "scootlock_check.main";
    };
    scootgreet = {
      entry = "greet_main.main";
      opt = "s";
      description = "Login screen for greetd";
    };
    scootlook = {
      entry = "scoot_look_main.main";
      binary = "scoot-look";
      # Home-manager renders looks with it on a Mac too.
      optOnMac = "s";
      description = "The look format tool";
    };
    scootportal = {
      entry = "portal.main";
      binary = "scoot-globalshortcuts-portal";
      description = "GlobalShortcuts portal backend";
    };
  };
  binaryOf = name: programs.${name}.binary or name;
  # Every binary: where it goes and what it starts from.
  binaries = lib.concatLists (
    lib.mapAttrsToList (
      output: p:
      let
        opt = if isLinux then p.opt or "3" else p.optOnMac;
      in
      [
        {
          inherit output;
          inherit (p) entry;
          inherit opt;
          name = binaryOf output;
        }
      ]
      ++ lib.mapAttrsToList (name: entry: {
        inherit
          output
          name
          entry
          opt
          ;
      }) (p.also or { })
    ) programs
  );

  # The members in src/. Bench and trial packages stay out, and so do tests: a
  # change to one of them builds nothing here.
  members = map (lib.removePrefix "src/") (
    lib.filter (lib.hasPrefix "src/") (
      lib.concatMap (m: if builtins.isList m then m else [ ]) (
        builtins.split "\"([^\"]+)\"" (builtins.readFile ../workspace.blood)
      )
    )
  );
  # The members that a member's package.blood takes by their path, but for those that only its tests take.
  neighbours =
    member:
    map (d: baseNameOf (lib.head d)) (
      lib.filter lib.isList (
        builtins.split "path: \"([^\"]+)\"" (
          lib.head (lib.splitString "test_deps:" (builtins.readFile (root + "/${member}/package.blood")))
        )
      )
    );
  # The folder whose package.blood has this entry.
  memberOf =
    entry:
    lib.findFirst (
      m: lib.hasInfix "entry: \"${entry}\"" (builtins.readFile (root + "/${m}/package.blood"))
    ) (throw "no package in src/ has the entry ${entry}") members;
  # The members that go into a program.
  closure =
    entry:
    lib.sort lib.lessThan (
      map (m: m.key) (
        lib.genericClosure {
          startSet = [ { key = memberOf entry; } ];
          operator = m: map (key: { inherit key; }) (neighbours m.key);
        }
      )
    );
  # Built side by side in one folder, as they lie in src/.
  workspace = builtins.toFile "workspace.blood" ''
    Workspace { members: [${lib.concatMapStringsSep ", " (m: "\"${m}\"") members}] }
  '';
  # What `of` these members are made of. Of the others only what they take: Blood holds package.lock against all.
  sources =
    of:
    fileset.toSource {
      inherit root;
      fileset = fileset.unions (
        map (m: root + "/${m}/package.blood") members
        ++ map (
          m:
          fileset.fileFilter (
            f: (f.hasExt "blood" || f.hasExt "c") && !(lib.hasSuffix "_tests.blood" f.name)
          ) (root + "/${m}")
        ) of
      );
    };

  # What a program runs at its start and in its common actions lies side by side
  # in it, so that one that rests has less of itself in memory: the kernel maps
  # 64 KB around every page that is touched. bench/package/order.py writes the lists.
  order =
    name:
    let
      list = root + "/order/${name}.txt";
    in
    lib.optionalString (
      isLinux && builtins.pathExists list
    ) "BLOOD_ORDER=${list} BLOOD_ORDER_SAID=$ordered/${name} ";
  # What links, given the C compiler and its words: it takes the list and counts
  # the names in it that are gone.
  link = "${stdenv.shell} ${root + "/link.sh"}";

  # Blood's own packages, as package.lock pins them: fetched once and checked by
  # Blood against the lock, then by Nix against this hash, which
  # `scripts/update-blood` writes.
  packages = stdenvNoCC.mkDerivation {
    name = "scoot-blood-packages";
    src = sources [ ];
    nativeBuildInputs = [
      blood
      git
      cacert
    ];
    buildPhase = ''
      cp ${workspace} workspace.blood
      cp ${../package.lock} package.lock
      export HOME=$TMPDIR BLOOD_PKG_CACHE=$out
      blood pkg fetch
      # The clone and what this one compiler derived: neither is the same twice.
      rm -rf $out/git $out/ffi-symbols
    '';
    dontInstall = true;
    dontFixup = true;
    outputHashMode = "recursive";
    outputHash = "sha256-0vV2N9tRmiX+zkBUuTbedntxoCKQfPaq11PBrwWcBJ8=";
  };

  record = lib.importJSON ./blood-release.json;

  # What whoever gets a program must get with it: our license, what we took from
  # others (../NOTICE), and the licenses of what is compiled in. One for all
  # programs; docs/PACKAGE.md, "Licenses".
  # In the repository, so that no build waits for a website; `scripts/update-blood`
  # writes them.
  licenses =
    assert lib.assertMsg (
      lib.fileContents (root + "/licenses/VERSION") == blood.version
    ) "src/licenses has those of another Blood than ${blood.version}: run scripts/update-blood";
    # The copy that is read without Nix (scripts/blood-sbom) says what this compiler is made from.
    assert lib.assertMsg (
      record.version == blood.version
      && record.assets.${stdenv.hostPlatform.system}.hash == (blood.toolchain or blood).src.outputHash
    ) "nix/blood-release.json is not what blood-nix has: run scripts/update-blood";
    map (name: "${root + "/licenses/${name}"}") [
      "LICENSE"
      "THIRD-PARTY-NOTICES.md"
      "UNICODE-LICENSE.txt"
      # Ours: what the linker adds to every program.
      "START-FILES.txt"
    ];
  notices = runCommand "scoot-blood-notices" { } ''
    mkdir $out
    cp ${../LICENSE} $out/LICENSE
    cp ${../NOTICE} $out/NOTICE
    line=------------------------------------------------------------
    {
      echo "The programs are compiled with Blood. Its runtime, its standard library and"
      echo "its packages are inside them, under these licenses."
      for text in ${toString licenses}; do printf '\n%s\n\n' $line; cat $text; done
      printf '\n%s\n\n' $line
      echo "The compositor's code for these Wayland protocols is made from their XML files."
      for xml in ${root + "/scoot-protocols/xml"}/*.xml; do
        printf '\n%s:\n' "$(basename $xml)"
        sed -n '/<copyright>/,/<\/copyright>/{s/<[/]*copyright>//;p}' $xml
      done
    } >$out/THIRD-PARTY-LICENSES
  '';

  # Compiles one of `binaries` into built/; `target` may name another machine. `told` is what a list
  # that is too old does (link.sh): with "--told" it warns, with "--held" the build fails.
  compile = told: b: ''
    runHook preBuild
    cp ${workspace} workspace.blood
    cp ${../package.lock} package.lock
    # Blood wants source in every member, also in one that this program is not made of.
    for member in ${toString (lib.subtractLists (closure b.entry) members)}; do touch $member/main.blood; done
    # scoot-look alone has no version.
    ${lib.optionalString (lib.elem "scootkit" (closure b.entry)) ''
      substituteInPlace scootkit/version.blood \
        --replace-fail 'VERSION: str = "0.0.0"' 'VERSION: str = "${version}"'
    ''}
    # Blood takes packages only from a folder that is its user's own.
    cp -r --no-preserve=mode,ownership ${packages} $TMPDIR/packages
    export HOME=$TMPDIR/home BLOOD_DB=$TMPDIR/store BLOOD_PKG_CACHE=$TMPDIR/packages
    export BLOOD_JOBS=$NIX_BUILD_CORES LIBRARY_PATH=${lib.makeLibraryPath libraries}
    ordered=$TMPDIR/ordered
    mkdir -p $HOME built $ordered
    ${order b.name}blood build ${b.entry} --release --opt=${b.opt} $target -o $PWD/built/${b.name}
    ${lib.optionalString (order b.name != "") "${link} ${told} $ordered ${b.name}"}
    runHook postBuild
  '';

  # What compiles and links one of `binaries`, and nothing else yet: `all` and `alone` install it. Each is a
  # derivation of its own that knows only its own sources, so a change to one program compiles that one, and
  # machines can share the work. The processor has a quarter more to do than when all were built one after another
  # and shared a store, but they are built beside each other, which takes no longer on four cores.
  # `given` is what a user's `overrideAttrs` says of the sources (`changes`). A patch may name any file, so then
  # each program gets them all.
  changes = [
    "src"
    "patches"
    "patchFlags"
    "prePatch"
    "postPatch"
  ];
  compiled = compiledWith { };
  compiledWith =
    given:
    lib.listToAttrs (
      map (
        b:
        lib.nameValuePair b.name (
          stdenv.mkDerivation (
            compiling b
            // lib.optionalAttrs (given != { }) { src = sources members; }
            // given
            // {
              pname = "${b.name}-compiled";
              inherit version;
              # Whoever builds this with a patch of his own keeps his build.
              buildPhase = compile "--told" b;
              installPhase = ''
                install -Dm755 -t $out/bin built/*
                cp -r $ordered $out/told
              '';
              # `all` does that, for the package that it lies in.
              dontFixup = true;
            }
          )
        )
      ) binaries
    );
  # What the build of a program takes, here and for other systems (./blood-distro.nix).
  compiling = b: {
    src = sources (closure b.entry);
    nativeBuildInputs = [ blood ];
    buildInputs = libraries;
    env = {
      BLOOD_OFFLINE = "1";
      NIX_NO_SELF_RPATH = "1";
      # Apple's own linker does well by itself, but for the order (bench/package/order-mac.py).
      BLOOD_CC = "${writeShellScriptBin "clang" ''
        for word in "$@"; do
          if [ "$word" = -c ]; then exec ${stdenv.cc}/bin/clang "$@"; fi
        done
        exec ${stdenv.cc}/bin/clang "$@" -Wl,-order_file,${root + "/order/mac/scoot.txt"}
      ''}/bin/clang";
    }
    // lib.optionalAttrs isLinux {
      # lld joins equal strings and pads less: 65 to 393 kB a program.
      BLOOD_CC = "${writeShellScriptBin "clang" ''
        for word in "$@"; do
          if [ "$word" = -c ]; then exec ${blood.cc}/bin/clang "$@"; fi
        done
        exec ${link} ${blood.cc}/bin/clang --ld-path=${llvmPackages.bintools}/bin/ld "$@"
      ''}/bin/clang";
    }
    # On x86-64 Blood takes a name it does not know for one with AVX2, without a word.
    //
      lib.throwIfNot
        (lib.elem cpu [
          null
          "generic"
        ])
        "cpu is ${toString cpu}: this build knows only \"generic\" and null"
        (lib.optionalAttrs (cpu != null) { BLOOD_CPU = cpu; });
  };

  # Puts these of `compiled` into built/ and ordered/.
  gather = compiled: list: ''
    runHook preBuild
    mkdir built ordered
    ${lib.concatMapStringsSep "\n" (b: ''
      cp ${compiled.${b.name}}/bin/${b.name} built/
      cp -r ${compiled.${b.name}}/told/. ordered/
    '') list}
    runHook postBuild
  '';

  all = stdenv.mkDerivation (final: {
    pname = "scoot-blood";
    inherit version;
    # The sources are `compiled`'s, and so are a user's patches (`changes`).
    dontUnpack = true;
    dontPatch = true;
    # `out` links to every program, so none may name `out`, not even as a
    # place to look for libraries: what wraps scoot would.
    env.NIX_NO_SELF_RPATH = "1";
    # `told`: how old the lists of the order of functions are, for bench/package/package.sh.
    outputs = [ "out" ] ++ lib.attrNames programs ++ lib.optional isLinux "told";
    nativeBuildInputs = lib.optional isLinux makeBinaryWrapper;
    buildInputs = libraries;
    buildPhase = gather (compiledWith (
      lib.intersectAttrs (lib.genAttrs changes (_: null)) final
    )) binaries;
    installPhase = ''
      runHook preInstall
      ${lib.optionalString isLinux "cp -r ordered $told"}
      ${lib.concatMapStringsSep "\n" (
        b: "install -Dm755 built/${b.name} ${placeholder b.output}/bin/${b.name}"
      ) binaries}
      mkdir -p $out/bin
      ${lib.concatMapStringsSep "\n" (
        b: "ln -s ${placeholder b.output}/bin/${b.name} $out/bin/${b.name}"
      ) binaries}
      for output in $out ${toString (map placeholder (lib.attrNames programs))}; do
        mkdir -p $output/share/licenses
        ln -s ${notices} $output/share/licenses/scoot-blood
      done
      runHook postInstall
    '';
    postFixup = lib.concatStringsSep "\n" (
      lib.mapAttrsToList (
        output: p:
        lib.optionalString ((p.opens or [ ]) != [ ]) ''
          patchelf --add-rpath ${lib.makeLibraryPath p.opens} ${placeholder output}/bin/${binaryOf output}
        ''
        + p.install or ""
      ) programs
    );
    # Neither the compiler nor its clang belongs on a user's disk.
    disallowedReferences = [
      blood
    ]
    ++ lib.optionals isLinux [
      blood.cc
      (blood.toolchain or blood)
    ]
    ++ [ packages ];
    meta = {
      description = "scoot and its apps, written in Blood";
      homepage = "https://github.com/scoot-sh/scoot";
      license = lib.licenses.mit;
      platforms = [
        "aarch64-linux"
        "x86_64-linux"
        "aarch64-darwin"
      ];
    };
    passthru = {
      inherit blood packages compiled;
    }
    // lib.optionalAttrs isLinux {
      # The bar finds a font on a stock NixOS.
      tests.fonts = callPackage ./scootui-nixos-fonts-check.nix { inherit (all) scootbar; };
      # The help and the keys that the site checks its examples with are the programs' own.
      tests.site =
        runCommand "scoot-site-copy"
          {
            nativeBuildInputs = [ python3 ];
            SCOOT_TEST_FONTS = testFonts;
            FONTCONFIG_FILE = makeFontsConf { fontDirectories = [ dejavu_fonts ]; };
            tree = lib.fileset.toSource {
              root = ../.;
              fileset = lib.fileset.unions [
                ../scripts/check-site-copy
                ../site/cli-help
                ../site/config-keys
                ../docs/examples/look-targets
                ../addons/looks
                ../looks
              ];
            };
          }
          ''
            mkdir bin
            for p in ${
              lib.concatMapStringsSep " " (o: "${all.${o}}/bin") (lib.attrNames programs)
            }; do ln -s "$p"/* bin/; done
            python3 $tree/scripts/check-site-copy bin | tee $out
          '';
      # What `alone` builds is what ships, to the byte.
      tests.alone = runCommand "scoot-alone" { } ''
        same=0
        ${lib.concatMapStringsSep "\n" (b: ''
          cmp ${all.${b.output}}/bin/${b.name} ${alone.${b.output}}/bin/${b.name} || exit 1
          same=$((same + 1))
        '') (lib.filter (b: b.output == "scootgreet" || b.output == "scootlook") binaries)}
        echo "$same programs built alone are the package's own" | tee $out
      '';
      # One session from start to end over IPC: a terminal, keys, pictures, a wallpaper.
      tests.smoke =
        runCommand "scoot-smoke-test"
          {
            nativeBuildInputs = [
              fontconfig
              foot
              imagemagick
              jq
              procps
              python3
              wayland-utils
              xeyes
            ];
            FONTCONFIG_FILE = makeFontsConf { fontDirectories = [ dejavu_fonts ]; };
            LANG = "C.UTF-8";
            # The script finds looks/ beside its own folder.
            tree = lib.fileset.toSource {
              root = ../.;
              fileset = lib.fileset.unions [
                ../scripts/smoke-test.sh
                ../looks
              ];
            };
          }
          ''
            export HOME=$TMPDIR/home XDG_RUNTIME_DIR=$TMPDIR/run SMOKE_PREFIX=$TMPDIR/smoke
            mkdir -m 700 "$HOME" "$XDG_RUNTIME_DIR"
            mkdir bin
            ln -s ${all.scoot}/bin/scoot ${all.scootbg}/bin/scootbg bin/
            SCOOT=$PWD/bin/scoot SMOKE_REQUIRE_SCOOTBG=1 bash $tree/scripts/smoke-test.sh 2>&1 | tee $out
          '';
    };
  });
  # Each program's package by itself, for a check in CI that runs only that one: it need not wait for the
  # nine others. The same bytes as in `all`; `tests.alone` holds it to that.
  alone = lib.mapAttrs (
    output: p:
    all.overrideAttrs (old: {
      pname = "${binaryOf output}-alone";
      outputs = [ "out" ];
      buildPhase = gather compiled (lib.filter (b: b.output == output) binaries);
      installPhase = ''
        runHook preInstall
        install -Dm755 -t $out/bin built/*
        mkdir -p $out/share/licenses
        ln -s ${notices} $out/share/licenses/scoot-blood
        runHook postInstall
      '';
      postFixup = ''
        ${output}=$out
        ${
          lib.optionalString ((p.opens or [ ]) != [ ]) ''
            patchelf --add-rpath ${lib.makeLibraryPath p.opens} $out/bin/${binaryOf output}
          ''
        }${p.install or ""}
      '';
      passthru = { };
      meta = all.meta // {
        inherit (p) description;
        mainProgram = binaryOf output;
      };
    })
  ) programs;
  one =
    output: p:
    all.${output}
    // {
      pname = binaryOf output;
      # The packages in Rust had it, and scootbar's was in the manual.
      override = throw "${binaryOf output}.override: since scoot is written in Blood, this package has no features to choose and every module is built in. Take the override out. See https://www.scoot.sh/reference/nix/#blood-instead-of-rust";
      meta = all.meta // {
        inherit (p) description;
        mainProgram = binaryOf output;
      };
    };
  # The fonts that tests and bench draw with (scootui/test_fonts.blood,
  # bench/fonts.sh). Both shells name the folder in SCOOT_TEST_FONTS.
  testFonts = runCommand "scoot-test-fonts" { } ''
    mkdir -p $out/dejavu $out/jetbrains-mono
    cp ${dejavu_fonts.minimal}/share/fonts/truetype/DejaVuSans.ttf $out/dejavu/
    cp ${jetbrains-mono}/share/fonts/truetype/JetBrainsMono-{Regular,Light,Bold}.ttf \
      "${jetbrains-mono}/share/fonts/truetype/JetBrainsMono[wght].ttf" \
      ${jetbrains-mono}/share/fonts/opentype/JetBrainsMono-Regular.otf $out/jetbrains-mono/
  '';
in
{
  # The table and what follows from it, for ./blood-distro.nix.
  inherit
    all
    compile
    compiling
    programs
    binaries
    ;
  inherit
    alone
    link
    notices
    testFonts
    ;
  # To check, test and build src/ by hand or in CI.
  shell = mkShell {
    inputsFrom = [
      all
      compiled.scoot
    ];
    packages = [
      git
      (lib.getBin curl)
    ];
    LIBRARY_PATH = lib.makeLibraryPath [
      libxkbcommon
      linux-pam
    ];
    SCOOT_TEST_FONTS = testFonts;
    # What the package links with, for bench/package/order.sh.
    BLOOD_CC = "${blood.cc}/bin/clang";
    LLD = "${llvmPackages.bintools}/bin/ld";
    # The tests' sockets lie here, and a socket's path has 107 bytes at most:
    # `nix develop` makes a folder of its own that is too long for some.
    shellHook = ''
      export TMPDIR=/tmp
      ${import ./blood-skill.nix { inherit lib blood; }}
    '';
  };
  packages = lib.mapAttrs' (output: p: lib.nameValuePair (binaryOf output) (one output p)) programs;
}
