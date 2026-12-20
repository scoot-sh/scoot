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
#   beside `initial_session`), the fallback's last line no longer promises
#   another try: systemd does not start greetd again, so only another
#   console is left.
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
      holes = lib.filter (l: !(lib.hasPrefix "#" l) && builtins.match ".*@[a-z]+@.*" l != null) (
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

  retry = "Trying again in 10 seconds; Ctrl+Alt+F2 opens another console.";
  noRetry = "Ctrl+Alt+F2 opens another console.";
  fallbackFor =
    if restarts then
      fallbackTemplate
    else if lib.hasInfix retry fallbackTemplate then
      builtins.replaceStrings [ retry ] [ noRetry ] fallbackTemplate
    else
      throw "scootgreet scripts: scootgreet-fallback no longer says `${retry}`, so it cannot be told that greetd does not restart";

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
