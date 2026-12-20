#!/usr/bin/env python3
"""Debian control metadata for the scoot .debs (https://linear.app/yackey-labs/issue/YAC-589).

Renders the `DEBIAN/control` each .deb ships and checks the
`dpkg-shlibdeps` output the build feeds it against the `ldd`-derived
allow-list from the site's packaging page
(`site/src/content/docs/reference/packaging.md`). Stdlib only, like
`scripts/workspace-version`; tests in `test_deb.py`.

Dependency model (the ticket asks for `dpkg-shlibdeps` `$auto`, the
brief for the `ldd`-derived table): both. `build-deb.sh` runs
`dpkg-shlibdeps -O` over the staged binaries, so the `Depends` versions
are derived at build time, and this module refuses any shlibdeps package
name outside the table below -- a renamed or new system library fails
the build instead of shipping a wrong `Depends`. The coupled pair's
versioned dependency (`scoot` on its `scootbg`) is rendered from the
`scootbg` .deb this same run builds. Every package carries the
repository's one version, `[workspace.package] version` in the root
`Cargo.toml` (docs/versioning.md).
"""

import argparse
import re
import sys

MAINTAINER = "Steve Yackey <steveyackey@gmail.com>"
HOMEPAGE = "https://github.com/scoot-sh/scoot"
SECTION = "x11"
PRIORITY = "optional"
DEBIAN_REVISION = "1"

# Runtime sonames per binary, from `ldd` of a release build (the site
# packaging page's table). The Debian package names they resolve to on
# bookworm and newer (checked: bookworm, trixie, noble share all five):
# libc6 and libgcc-s1 arrive via dpkg-shlibdeps, not ldd (the C library
# is not listed as a DT_NEEDED soname of its own).
ALLOW = {
    # The compositor links five system libraries past libc; the bar,
    # the wallpaper daemon and the notification daemon link nothing
    # past it (measured: scootbg, scootbar and scootnotify are
    # libc-only on the release build); the launcher links
    # the keyboard library (measured: libxkbcommon.so.0 beside libc on
    # the release build; its libm.so.6 rides inside libc6 on Debian, so
    # shlibdeps emits no extra name for it).
    "scoot": {
        "libc6",
        "libgcc-s1",
        "libinput10",
        "libseat1",
        "libudev1",
        "libpixman-1-0",
        "libxkbcommon0",
    },
    "scootbg": {"libc6", "libgcc-s1"},
    "scootbar": {"libc6", "libgcc-s1"},
    "scootlaunch": {"libc6", "libgcc-s1", "libxkbcommon0"},
    "scootnotify": {"libc6", "libgcc-s1"},
    "scoot-globalshortcuts-portal": {"libc6", "libgcc-s1"},
    # The login screen links the keyboard library past libc, as the
    # launcher does (measured: readelf -d of the release build names
    # libxkbcommon.so.0, libgcc_s.so.1, libm.so.6 and libc.so.6).
    "scootgreet": {"libc6", "libgcc-s1", "libxkbcommon0"},
}

CRATE = {"scoot": "scoot", "scootbg": "scootbg", "scootbar": "scootbar", "scootlaunch": "scootlaunch", "scootnotify": "scootnotify", "scoot-globalshortcuts-portal": "scoot-globalshortcuts-portal", "scootgreet": "scootgreet"}

SHORT = {
    "scoot": "Scrolling-tiling Wayland compositor (auto CPU/GPU rendering, runs without a GPU)",
    "scootbg": "Wallpaper daemon for the scoot compositor",
    "scootbar": "Status bar for the scoot compositor",
    "scootlaunch": "Keyboard-first application launcher for the scoot compositor",
    "scootnotify": "Notification daemon for the scoot compositor",
    "scoot-globalshortcuts-portal": "GlobalShortcuts portal backend for the scoot compositor",
    "scootgreet": "Login screen for greetd, with a text login behind it",
}

LONG = {
    "scoot": (
        " scoot is a lightweight Wayland compositor with scrolling columns,\n"
        " a run-time renderer choice (CPU or GPU) and full IPC for agents\n"
        " and scripts.\n"
        " .\n"
        " This package ships the compositor, the greeter session launcher\n"
        " (scoot-session) and its wayland-sessions entry, the systemd user\n"
        " units the launcher starts (scoot.service, scoot-session.target,\n"
        " scoot-shutdown.target), the portal backend selection\n"
        " (scoot-portals.conf), the default\n"
        " configuration text (with the [wallpaper] handoff), and the\n"
        " license inventory. It writes nothing to a user's home."
    ),
    "scootbg": (
        " The wallpaper daemon scoot drives through its [wallpaper] section:\n"
        " solid colors and images on one output or every output, restored\n"
        " on login.\n"
        " .\n"
        " This package ships the daemon and the license inventory. It\n"
        " writes nothing to a user's home."
    ),
    "scootbar": (
        " The status bar for the scoot compositor: workspaces, window\n"
        " title, clock, volume, network, battery and more, on standard\n"
        " Wayland protocols, so it runs against any compositor release.\n"
        " .\n"
        " This package ships the bar, its systemd user unit and a starting\n"
        " configuration. It writes nothing to a user's home."
    ),
    "scootlaunch": (
        " The keyboard-first application launcher for the scoot\n"
        " compositor: desktop entries ranked as you type, on standard\n"
        " Wayland protocols, so it runs against any compositor release.\n"
        " .\n"
        " This package ships the launcher and the license inventory. It\n"
        " writes nothing to a user's home."
    ),
    "scootnotify": (
        " The notification daemon for the scoot compositor: the\n"
        " org.freedesktop.Notifications server, its card stack, and its\n"
        " control socket, on standard Wayland protocols, so it runs\n"
        " against any compositor release.\n"
        " .\n"
        " This package ships the daemon, its systemd user unit, the\n"
        " D-Bus activation file and a starting configuration. It\n"
        " writes nothing to a user's home."
    ),
    "scoot-globalshortcuts-portal": (
        " The GlobalShortcuts portal backend for the scoot compositor:\n"
        " the org.freedesktop.impl.portal.GlobalShortcuts server, which\n"
        " registers shortcuts with the compositor over its IPC and turns\n"
        " presses and releases into portal signals.\n"
        " .\n"
        " This package ships the backend, its systemd user unit, the\n"
        " D-Bus activation file and the xdg-desktop-portal backend file.\n"
        " It writes nothing to a user's home."
    ),
    "scootgreet": (
        " scootgreet is a greeter for greetd: a login screen in scoot's look\n"
        " that draws without a GPU, run under cage, with greetd's text login\n"
        " (agreety) taking over whenever it cannot start, crashes or stops\n"
        " answering. Its headless `scootgreet login` logs a user in from a\n"
        " script, for VMs and agents.\n"
        " .\n"
        " This package ships the binary, the two scripts greetd runs\n"
        " (scootgreet-greeter and scootgreet-fallback, whose text login\n"
        " starts /usr/bin/scoot-session), the tmpfiles.d entry for\n"
        " /var/lib/scootgreet and a greetd config example. It never edits\n"
        " greetd's config: pick it as greetd's greeter yourself."
    ),
}

# Extra control stanzas per package. `scoot`'s versioned `scootbg`
# dependency is the coupled pair from docs/versioning.md: every binary
# ships at the one version, so the pair installs at that version, filled
# with the scootbg .deb version this run builds.
SUGGESTS = {
    # The GPU scanout tier is compiled in and reached at run time (no
    # libgbm link dependency): `libgbm1`/`libdrm2` are auto-detected, never
    # required -- hence `Suggests`, not `Depends` (shlibdeps derives no
    # entry for them, and the allow-list below stays five libraries).
    "scoot": "libgbm1, libdrm2",
    "scootbg": None,
    # The bar draws text only with a font; without one it draws a plain
    # bar. DejaVu is what the shipped example config points at.
    "scootbar": "fonts-dejavu-core",
    # The panel refuses to open with no font to draw (it probes the
    # well-known paths, DejaVu first); the headless list and query
    # commands need none, so this stays a suggestion, not a dependency.
    "scootlaunch": "fonts-dejavu-core",
    # The cards draw text only with a font (it probes the well-known
    # paths, DejaVu first); without one the daemon stays headless and
    # the bus still serves, so this stays a suggestion, not a dependency.
    "scootnotify": "fonts-dejavu-core",
    # The backend draws nothing: no font needed.
    "scoot-globalshortcuts-portal": None,
    # The screen draws its text with a font (DejaVu first); with none it
    # still takes a login, showing only the field.
    "scootgreet": "fonts-dejavu-core",
}

# Programs a package runs rather than links, so dpkg-shlibdeps cannot
# derive them: scootgreet-greeter runs the screen under cage, and greetd
# runs the scripts and ships the text login (/usr/sbin/agreety).
RUNS = {
    "scootgreet": "greetd, cage",
}

# Weak dependencies: what the text login starts by default is the scoot
# session (/usr/bin/scoot-session, in the scoot package). Without it the
# text login starts the user's login shell, so scoot is recommended, not
# required: a greeter for another session is a real use.
RECOMMENDS = {
    "scootgreet": "scoot",
}


def workspace_version(source):
    """Read `[workspace.package] version = "X.Y.Z"` from the root
    Cargo.toml under source: the version every crate inherits."""
    path = f"{source}/Cargo.toml"
    with open(path) as f:
        text = f.read()
    table = re.search(r"(?ms)^\[workspace\.package\]\s*$(.*?)(?=^\[|\Z)", text)
    m = table and re.search(r'^version\s*=\s*"([^"]+)"', table.group(1), re.M)
    if not m:
        raise ValueError(f"no [workspace.package] version in {path}")
    return m.group(1)


# A build that is not a release carries a snapshot suffix on the upstream
# version (docs/versioning.md): `+git<YYYYMMDD>.<commit>`, so
# `0.2.0+git20261013.615608c-1` sorts above the 0.2.0 release it follows.
SNAPSHOT_RE = re.compile(r"^\+git[0-9]{8}\.[0-9a-f]{7,40}$")


def deb_version(source, package, revision=DEBIAN_REVISION, suffix=""):
    """`<workspace version><suffix>-<revision>` for a .deb built from
    source (`package` is accepted for the call sites' symmetry: every
    package has the same version). `suffix` is empty for a release, or a
    snapshot suffix `+git<YYYYMMDD>.<commit>`."""
    if package not in CRATE:
        raise ValueError(f"unknown package {package!r}")
    if suffix and not SNAPSHOT_RE.match(suffix):
        raise ValueError(f"snapshot suffix {suffix!r} is not +git<YYYYMMDD>.<commit>")
    return f"{workspace_version(source)}{suffix}-{revision}"


def check_depends(package, shlibdeps_output):
    """Every shlibdeps package name must be in the allow-list.

    Returns (depends, problems): the `Depends` value to render (the
    shlibdeps entries verbatim, derived not remembered) plus the list
    of names outside the table. A missing allow-list entry is fine (a
    feature dropped a library -- the install proof, `scoot --version`
    and the smoke test on the bare base, catches a dropped library
    instead); an extra shlibdeps name is a build failure with the
    README table to update.
    """
    names = parse_shlibdeps(shlibdeps_output)
    problems = [n for n, _ in names if n not in ALLOW[package]]
    depends = ", ".join(
        f"{n} ({c})" if c else n for n, c in names
    )
    return depends, problems


def parse_shlibdeps(output):
    """Parse `dpkg-shlibdeps -O` output into [(name, constraint)]."""
    m = re.search(r"^shlibs:Depends=(.*)$", output.strip(), re.M)
    if not m:
        raise ValueError(f"no shlibs:Depends line in: {output!r}")
    entries = []
    for part in m.group(1).split(","):
        part = part.strip()
        if not part:
            continue
        mm = re.match(r"^([A-Za-z0-9+.-]+)(?:\s*\(([^)]*)\))?$", part)
        if not mm:
            raise ValueError(f"cannot parse shlibdeps entry: {part!r}")
        entries.append((mm.group(1), mm.group(2) or ""))
    return entries


def render_control(package, source, arch, depends, scootbg_version=None,
                    revision=DEBIAN_REVISION, suffix=""):
    """Render the full DEBIAN/control text for one package."""
    # Note: no Standards-Version. That field lives in source
    # packaging (debian/control), not in an installed binary control:
    # bookworm's lintian flags it as `unknown-field` there.
    lines = [
        f"Package: {package}",
        f"Version: {deb_version(source, package, revision, suffix)}",
        f"Architecture: {arch}",
        f"Maintainer: {MAINTAINER}",
        f"Section: {SECTION}",
        f"Priority: {PRIORITY}",
        f"Homepage: {HOMEPAGE}",
    ]
    dep_list = [depends] if depends else []
    if package in RUNS:
        dep_list.append(RUNS[package])
    if package == "scoot":
        if scootbg_version is None:
            raise ValueError("scoot needs its scootbg version")
        dep_list.append(f"scootbg (= {scootbg_version})")
    if dep_list:
        lines.append(f"Depends: {', '.join(dep_list)}")
    if package in RECOMMENDS:
        lines.append(f"Recommends: {RECOMMENDS[package]}")
    if SUGGESTS[package]:
        lines.append(f"Suggests: {SUGGESTS[package]}")
    lines.append(f"Description: {SHORT[package]}")
    lines.append(LONG[package])
    return "\n".join(lines) + "\n"


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)

    c = sub.add_parser("control", help="print DEBIAN/control for a package")
    c.add_argument("--package", choices=sorted(CRATE), required=True)
    c.add_argument("--source", required=True)
    c.add_argument("--arch", required=True, help="amd64 or arm64")
    c.add_argument("--depends", default="", help="shlibdeps-derived Depends value")
    c.add_argument("--scootbg-version", default=None)
    c.add_argument("--revision", default=DEBIAN_REVISION)
    c.add_argument("--upstream-suffix", default="",
                   help="snapshot suffix for a non-release build: +git<YYYYMMDD>.<commit>")

    k = sub.add_parser("check-shlibdeps", help="check shlibdeps output against the allow-list")
    k.add_argument("--package", choices=sorted(CRATE), required=True)
    k.add_argument("output", help="the dpkg-shlibdeps -O stdout")

    v = sub.add_parser("versions", help="print each package's version (CI gate input)")
    v.add_argument("--source", required=True)

    args = ap.parse_args(argv)
    if args.cmd == "control":
        sys.stdout.write(
            render_control(
                args.package, args.source, args.arch,
                args.depends, args.scootbg_version, args.revision,
                args.upstream_suffix,
            )
        )
    elif args.cmd == "check-shlibdeps":
        depends, problems = check_depends(args.package, args.output)
        if problems:
            print(
                f"unexpected runtime dependency for {args.package}: "
                + ", ".join(problems)
                + " (update ALLOW and the README table, from ldd -- not memory)",
                file=sys.stderr,
            )
            return 1
        print(depends)
    elif args.cmd == "versions":
        version = workspace_version(args.source)
        for package in sorted(CRATE):
            print(f"{package} {version}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
