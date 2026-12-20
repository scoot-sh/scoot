# The two scripts greetd runs for scootgreet, filled in from the crate's
# own templates (crates/scootgreet/scripts): `scootgreet-greeter`, greetd's
# `default_session.command`, and `scootgreet-fallback`, the text login it
# `exec`s when the login screen fails. Shared by the NixOS module
# (nix/modules/scootgreet-nixos.nix) and its checks
# (nix/scootgreet-tests.nix), which run the scripts against stand-ins.
#
# Each `NAME=@NAME@` line of a template gets its value shell-quoted;
# nothing else is rewritten, so the bodies stay the crate's. A template
# without one of those lines, or with an `@name@` left outside a comment,
# fails evaluation by name: a script that would run with a hole in it
# never builds.
#
# Two additions, both needed only on NixOS:
# - an environment block before the first assignment of the greeter
#   script (`env`, plus `PATH` with `path` in front): greetd hands its
#   greeter only what its PAM service sets, which on NixOS has neither
#   `date` nor `sleep` (the fallback's wait), nor
#   `/run/current-system/sw/bin` (sessions' `TryExec` programs), nor the
#   console's keyboard layout for cage. The fallback inherits it through
#   `exec`;
# - with `restarts = false` (greetd's `restart` off, as nixpkgs sets it
#   beside `initial_session`), the fallback's ending is replaced: greetd
#   ends with its greeter and systemd would not start it again, so the
#   text login never ends without a session. It asks again 10 s after an
#   error, for as long as it takes, and agreety's own limit on wrong
#   passwords is lifted (`--max-failures`): it exits 0 both after a login
#   and once its tries are used up, and only the first may end the
#   script.
{
  lib,
  writeTextFile,
  stdenv,
}:
{
  # Absolute paths, and the command a text login starts.
  scootgreet,
  cage,
  agreety,
  session,
  log,
  env ? { },
  path ? null,
  restarts ? true,
  greeterTemplate ? builtins.readFile ../../crates/scootgreet/scripts/scootgreet-greeter,
  fallbackTemplate ? builtins.readFile ../../crates/scootgreet/scripts/scootgreet-fallback,
}:
let
  absolute =
    what: value:
    lib.hasPrefix "/" value
    || throw "scootgreet scripts: ${what} must be an absolute path, not `${value}`";

  fill =
    script: template: values:
    let
      names = lib.attrNames values;
      line = name: "\n${name}=@${name}@";
      missing = lib.filter (name: !(lib.hasInfix (line name) template)) names;
      text = builtins.replaceStrings (map line names) (map (
        name: "\n${name}=${lib.escapeShellArg values.${name}}"
      ) names) template;
      holes = lib.filter (l: !(lib.hasPrefix "#" l) && builtins.match ".*@[A-Za-z0-9_]+@.*" l != null) (
        lib.splitString "\n" text
      );
    in
    if missing != [ ] then
      throw "scootgreet scripts: ${script} has no `${lib.removePrefix "\n" (line (lib.head missing))}` line to fill in (crates/scootgreet/scripts/${script})"
    else if holes != [ ] then
      throw "scootgreet scripts: ${script} still has a hole after filling it in: ${lib.head holes}"
    else
      text;

  exports = lib.concatStrings (
    lib.optional (path != null) "PATH=${lib.escapeShellArg path}\${PATH:+:$PATH}; export PATH\n"
    ++ lib.mapAttrsToList (name: value: "${name}=${lib.escapeShellArg value}; export ${name}\n") env
  );
  envBlock = lib.optionalString (exports != "") (
    "# Set by the NixOS module (programs.scootgreet), for both scripts.\n" + exports
  );
  firstAssignment = "\nscootgreet=@scootgreet@";
  greeterWithEnv =
    if lib.hasInfix firstAssignment greeterTemplate then
      builtins.replaceStrings [ firstAssignment ] [ "\n${envBlock}scootgreet=@scootgreet@" ]
        greeterTemplate
    else
      throw "scootgreet scripts: scootgreet-greeter has no `scootgreet=@scootgreet@` line to put the environment before";

  # The template's ending, from its two agreety runs on: replaced whole
  # when greetd does not restart, and only if it is still exactly this
  # (a reworded ending fails evaluation instead of looping the wrong way).
  ending = ''
    # Twice: agreety gives up with an error when it finds a login another
    # greeter left half done, but cancels that login first. A zero status ends
    # it either way: a session is starting, or the attempts are used up and
    # greetd starts over.
    "$agreety" "$@" && exit 0
    "$agreety" "$@" && exit 0
    status=$?

    # Not at once. greetd ends with its greeter, and systemd gives up on a
    # greetd started five times within 30 s (greetd's own unit; 10 s by
    # default, as on NixOS): this console would then have no login at all. Five
    # waits of 10 s are past either limit.
    echo "The text login failed (status $status). Trying again in 10 seconds; Ctrl+Alt+F2 opens another console." >&2
    sleep 10
    exit "$status"
  '';
  loopingEnding = ''
    # Set by the NixOS module: greetd does not restart here (greetd's
    # `restart` is off, as nixpkgs sets it beside an autologin), so the text
    # login must never end without a session: greetd would end with it, and
    # this console would have no login until the next boot. agreety exits 0
    # after a login and once its tries are used up, so it gets as many tries
    # as it takes; after an error (a login another greeter left half done,
    # which agreety cancels) it runs again at once, then every 10 s.
    while :; do
        "$agreety" --max-failures 1000000000 "$@" && exit 0
        "$agreety" --max-failures 1000000000 "$@" && exit 0
        status=$?
        echo "The text login failed (status $status). Trying again in 10 seconds; Ctrl+Alt+F2 opens another console." >&2
        sleep 10
    done
  '';
  fallbackFor =
    if restarts then
      fallbackTemplate
    else if lib.hasSuffix ("\n" + ending) fallbackTemplate then
      lib.removeSuffix ending fallbackTemplate + loopingEnding
    else
      throw "scootgreet scripts: scootgreet-fallback no longer ends as nix/lib/scootgreet-scripts.nix expects, so it cannot be made to loop when greetd does not restart";

  write =
    name: text:
    writeTextFile {
      inherit name text;
      executable = true;
      checkPhase = ''
        ${stdenv.shellDryRun} "$target"
      '';
    };

  fallbackText =
    assert absolute "agreety" agreety;
    assert absolute "the session command" session;
    fill "scootgreet-fallback" fallbackFor { inherit agreety session; };
  fallback = write "scootgreet-fallback" fallbackText;

  greeterText =
    assert absolute "scootgreet" scootgreet;
    assert absolute "cage" cage;
    assert absolute "the log" log;
    fill "scootgreet-greeter" greeterWithEnv {
      inherit scootgreet cage log;
      fallback = "${fallback}";
    };
  greeter = write "scootgreet-greeter" greeterText;
in
{
  inherit
    greeter
    fallback
    greeterText
    fallbackText
    ;
}
