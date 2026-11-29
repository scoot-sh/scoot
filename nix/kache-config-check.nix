# kache reads its config without `deny_unknown_fields` and ignores an
# unknown key silently (src/config.rs, "Deliberately NOT
# `deny_unknown_fields`"), so a misspelled or renamed safety key in
# nix/kache.toml would leave that daemon cleanup on with no message. This
# check fails instead: every key under `[cache]` must be a field of the
# pinned kache's `[cache]` file config (`struct CacheFileConfig`), checked against
# the source of the very kache the dev shell runs. A nixpkgs bump that
# renames one fails here, not on someone's target directory.
{
  runCommand,
  python3Minimal,
  kache,
}:
runCommand "kache-config-check"
  {
    nativeBuildInputs = [ python3Minimal ];
    config = ./kache.toml;
    source = kache.src;
  }
  ''
    python3 - <<'PY'
    import os, pathlib, re, sys, tomllib
    config = tomllib.load(open(os.environ["config"], "rb"))
    # `[cache]` is `struct CacheFileConfig`: src/config.rs in 1.x,
    # crates/kache-config/src/config.rs in 2.x.
    bodies = [
        m.group(1)
        for f in pathlib.Path(os.environ["source"]).rglob("*.rs")
        for m in re.finditer(r"struct CacheFileConfig \{(.*?)\n\}", f.read_text(errors="replace"), re.S)
    ]
    if len(bodies) != 1:
        sys.exit(f"kache ${kache.version}: expected one `struct CacheFileConfig`, found {len(bodies)}")
    fields = set(re.findall(r"pub(?:\(crate\))? (\w+): Option<", bodies[0]))
    unknown = [k for k in config.get("cache", {}) if k not in fields]
    others = [k for k in config if k != "cache"]
    if unknown or others or not config.get("cache"):
        sys.exit(f"nix/kache.toml: keys kache ${kache.version} does not read: {unknown + others}")
    print(f"ok: {len(config['cache'])} [cache] keys, all read by kache ${kache.version}")
    PY
    touch $out
  ''
