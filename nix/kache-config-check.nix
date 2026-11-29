# kache reads its config without `deny_unknown_fields`: it ignores an
# unknown key without a word (src/config.rs, "Deliberately NOT
# `deny_unknown_fields`"), and a value of the wrong type makes it ignore
# the whole file and run on its defaults, which delete target directories.
# Either mistake in nix/kache.toml would turn a daemon cleanup back on. This
# check fails instead, against the very kache the dev shell runs:
# - every key under `[cache]` must be a field of its `[cache]` file config
#   (`struct CacheFileConfig`), with a TOML value of that field's Rust type;
# - its own `kache doctor` must report the file read, not "is ignored".
# A nixpkgs bump that renames or retypes a key fails here, not on someone's
# target directory.
{
  runCommand,
  python3Minimal,
  kache,
}:
runCommand "kache-config-check"
  {
    nativeBuildInputs = [
      python3Minimal
      kache
    ];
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
    fields = dict(re.findall(r"pub(?:\(crate\))? (\w+): Option<(.+?)>,\s*$", bodies[0], re.M))

    def fits(value, rust):
        if rust == "bool":
            return isinstance(value, bool)
        if re.fullmatch(r"u(8|16|32|64|size)", rust):
            return isinstance(value, int) and not isinstance(value, bool) and value >= 0
        if rust == "String":
            return isinstance(value, str)
        return None  # a type this check does not know how to compare

    errors = []
    for key in config:
        if key != "cache":
            errors.append(f"[{key}]: only [cache] is checked")
    if not config.get("cache"):
        errors.append("no [cache] table")
    for key, value in config.get("cache", {}).items():
        if key not in fields:
            errors.append(f"{key}: not a key kache ${kache.version} reads")
            continue
        ok = fits(value, fields[key])
        if ok is None:
            errors.append(f"{key}: kache reads an Option<{fields[key]}>, which this check cannot compare")
        elif not ok:
            errors.append(f"{key} = {value!r}: kache ${kache.version} reads an Option<{fields[key]}>")
    if errors:
        sys.exit("nix/kache.toml:\n  " + "\n  ".join(errors))
    print(f"ok: {len(config['cache'])} [cache] keys, each read by kache ${kache.version} with its type")
    PY

    export HOME=$TMPDIR KACHE_CACHE_DIR=$TMPDIR/cache KACHE_RUNTIME_DIR=$TMPDIR/cache/run
    export KACHE_CONFIG=$config KACHE_HOST_CONFIG=
    kache doctor >doctor.txt 2>&1 || true
    if grep -q 'is ignored' doctor.txt || ! grep -q 'Config file .*✓' doctor.txt; then
      echo "kache ${kache.version} doctor does not accept nix/kache.toml:" >&2
      grep 'Config file' doctor.txt >&2 || cat doctor.txt >&2
      exit 1
    fi
    echo "ok: kache ${kache.version} doctor reads nix/kache.toml"
    touch $out
  ''
