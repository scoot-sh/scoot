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
# (crates/scootgreet/scripts), filled in at build time by
# packaging/scootgreet/fill-scripts with this distribution's greeter user
# and agreety path. The text login starts the scoot session
# (/usr/bin/scoot-session). Nothing here edits greetd's config: picking
# scootgreet stays the admin's step (the example under %%doc).
#
# No release is cut yet: see the Source0 note in scoot.spec, which applies
# here unchanged (the same release tarball, under the same name).

# greetd's greeter user and agreety: `greetd` and /usr/bin/agreety on
# Fedora 44 (its greetd 0.10.3 package: the sysusers.d entry and the file
# list). openSUSE's are not probed (its greetd package did not resolve in
# a Tumbleweed container when this was written): `greeter`, as Arch and
# greetd's own example config name it, until a run says otherwise.
%if 0%{?suse_version}
%global         greeter_user greeter
%else
%global         greeter_user greetd
%endif
%global         agreety %{_bindir}/agreety

Name:           scootgreet
Version:        0.8.1
Release:        1%{?dist}
# No -debuginfo/-debugsource subpackages: see scoot.spec.
%global         debug_package %{nil}
Summary:        Login screen for greetd, with a text login behind it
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

%description
scootgreet is a greeter for greetd: a login screen in scoot's look that
draws without a GPU, run under cage, with greetd's text login (agreety)
taking over whenever the screen cannot start, crashes or stops
answering. Its headless `scootgreet login` logs a user in from a script,
for VMs and agents. Pick it as greetd's greeter with the example
greetd-config.toml.example; the package never edits greetd's config.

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
    --agreety %{agreety} --greeter-user %{greeter_user} \
    --session %{_bindir}/scoot-session

%install
cd source
install -Dm755 target/release/scootgreet %{buildroot}%{_bindir}/scootgreet
install -Dm755 greetd-files/scootgreet-greeter %{buildroot}%{_bindir}/scootgreet-greeter
install -Dm755 greetd-files/scootgreet-fallback %{buildroot}%{_bindir}/scootgreet-fallback
install -Dm644 greetd-files/scootgreet.conf %{buildroot}%{_tmpfilesdir}/scootgreet.conf
install -Dm644 greetd-files/greetd-config.toml.example greetd-config.toml.example

# Stripped explicitly: see scoot.spec (no find-debuginfo run strips them).
%{__strip} %{buildroot}%{_bindir}/scootgreet

%check
# Headless-safe: the binary starts, and both scripts parse.
cd source
./target/release/scootgreet --version
sh -n greetd-files/scootgreet-greeter
sh -n greetd-files/scootgreet-fallback

%post
# /var/lib/scootgreet now, not at the next boot.
%tmpfiles_create scootgreet.conf

%files
%{_bindir}/scootgreet
%{_bindir}/scootgreet-greeter
%{_bindir}/scootgreet-fallback
%{_tmpfilesdir}/scootgreet.conf
%license source/LICENSE source/NOTICE source/THIRD-PARTY-LICENSES
%doc source/greetd-config.toml.example

%changelog
* Sun Dec 20 2026 scoot-sh <packages@scoot.sh> - 0.8.1-1
- First RPM: the login screen, the two scripts greetd runs and the
  /var/lib/scootgreet tmpfiles.d entry.
