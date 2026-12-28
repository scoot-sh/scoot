# For scoot up to 0.10.0, which was in Rust. Only the check of the upgrade from
# those packages uses this now (packaging/deb/README.md).
#
# scootgreet: the login screen for greetd, with its text login behind it.
#
# Built from the same release tag as every spec here (`v%%{version}`): one
# tag, one version for every binary (docs/versioning.md). The screen links
# libxkbcommon for its keyboard, like scootlaunch; runtime requirements for
# that soname are generated from the binary, so only the `-devel` name is
# written here. greetd and cage are programs it runs, not libraries it
# links, so they are written as plain requirements.
#
# The two scripts greetd runs come from the crate's templates
# (resources/scootgreet), filled in at build time by
# packaging/scootgreet/fill-scripts with this distribution's greeter user,
# agreety path and greetd console. The text login starts the scoot
# session (/usr/bin/scoot-session), or what SCOOTGREET_SESSION names in
# /etc/scootgreet/fallback.env, or the user's login shell when that
# program is not installed. Nothing here edits greetd's config: picking
# scootgreet stays the admin's step (the example under %%doc).
#
# No release is cut yet: see the Source0 note in scoot.spec, which applies
# here unchanged (the same release tarball, under the same name).

# greetd's greeter user, agreety and console, as each distribution's greetd
# packages them (rpm.yml checks all three after install):
#   Fedora:   greetd, /usr/bin/agreety in greetd itself, vt = 1
#   openSUSE: greeter, /usr/bin/agreety in greetd-agreety, vt = next
%if 0%{?suse_version}
%global         greeter_user greeter
%global         greetd_vt next
%else
%global         greeter_user greetd
%global         greetd_vt 1
%endif
%global         agreety %{_bindir}/agreety
# Fedora's brp-mangle-shebangs rewrites #!/bin/sh to #!/usr/bin/sh. Both
# work, but the scripts must stay byte for byte what fill-scripts wrote,
# which rpm.yml's check-installed compares.
%global         __brp_mangle_shebangs_exclude_from ^%{_bindir}/scootgreet-(greeter|fallback)$

Name:           scootgreet
Version:        0.10.0
Release:        1%{?dist}
# No -debuginfo/-debugsource subpackages: see scoot.spec.
%global         debug_package %{nil}
Summary:        Graphical login screen, with a text login behind it
License:        MIT
URL:            https://github.com/scoot-sh/scoot
Source0:        https://github.com/scoot-sh/scoot/releases/download/v%{version}/scoot-%{version}-vendored.tar.gz
BuildRequires:  cargo
BuildRequires:  gcc
BuildRequires:  libxkbcommon-devel
BuildRequires:  systemd-rpm-macros
# greetd runs the scripts and ships agreety; the greeter script runs the
# screen under cage. Before %%post too: greetd makes the greeter user that
# the tmpfiles.d entry names.
Requires:       greetd
Requires(post): greetd
Requires:       cage
%if 0%{?suse_version}
# openSUSE ships agreety on its own.
Requires:       greetd-agreety
%endif
# The session the text login starts by default. Without it the text login
# starts the user's login shell, so it is not required.
Recommends:     scoot

%description
scootgreet is a login screen for the greeter daemon this package
requires, in the look of the scoot desktop. It draws without a GPU, runs
under cage, and gives way to the text login the daemon ships whenever the
screen cannot start, crashes or stops answering. Its headless
`scootgreet login` logs a user in from a script, for VMs and agents. Pick
it with the example config under the package docs; the package never
edits the daemon's config.

%prep
# Same vendored-tarball layout as scoot.spec: ./source/, not ./Name-Version.
%setup -q -c -T
tar -xzf %{SOURCE0}

%build
# Offline: every dependency is in vendor/ through .cargo/config.toml.
export CARGO_NET_OFFLINE=true
cd source
cargo build --release --locked --offline -p scootgreet
sh packaging/scootgreet/fill-scripts --out greetd-files \
    --agreety %{agreety} --greeter-user %{greeter_user} --vt %{greetd_vt} \
    --session %{_bindir}/scoot-session

%install
cd source
install -Dm755 target/release/scootgreet %{buildroot}%{_bindir}/scootgreet
install -Dm755 greetd-files/scootgreet-greeter %{buildroot}%{_bindir}/scootgreet-greeter
install -Dm755 greetd-files/scootgreet-fallback %{buildroot}%{_bindir}/scootgreet-fallback
install -Dm644 greetd-files/scootgreet.conf %{buildroot}%{_tmpfilesdir}/scootgreet.conf
install -Dm644 greetd-files/greetd-config.toml.example greetd-config.toml.example
# Owned, not shipped: the tmpfiles.d entry makes it, for the greeter user.
install -dm700 %{buildroot}%{_sharedstatedir}/scootgreet

# Stripped explicitly: see scoot.spec (no find-debuginfo run strips them).
%{__strip} %{buildroot}%{_bindir}/scootgreet

%check
# Headless-safe: the binary starts, and both scripts parse.
cd source
./target/release/scootgreet --version
sh -n greetd-files/scootgreet-greeter
sh -n greetd-files/scootgreet-fallback

%post
# /var/lib/scootgreet now, not at the next boot. On openSUSE this is
# empty: systemd's file trigger applies new tmpfiles.d entries instead.
%tmpfiles_create scootgreet.conf

%files
%{_bindir}/scootgreet
%{_bindir}/scootgreet-greeter
%{_bindir}/scootgreet-fallback
%{_tmpfilesdir}/scootgreet.conf
# Owned as the tmpfiles.d entry makes it, so rpm -V matches.
%ghost %dir %attr(0700,%{greeter_user},%{greeter_user}) %{_sharedstatedir}/scootgreet
%license source/LICENSE source/NOTICE source/THIRD-PARTY-LICENSES
%doc source/greetd-config.toml.example

%changelog
* Mon Dec 28 2026 scoot-sh <packages@scoot.sh> - 0.10.0-1
- Built from the v0.10.0 release tag.

* Mon Dec 21 2026 scoot-sh <packages@scoot.sh> - 0.9.0-1
- Built from the v0.9.0 release tag.

* Sun Dec 20 2026 scoot-sh <packages@scoot.sh> - 0.8.1-1
- First RPM: the login screen, the two scripts the greeter daemon runs and the
  /var/lib/scootgreet tmpfiles.d entry.
