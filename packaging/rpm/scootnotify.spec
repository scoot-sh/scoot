# For scoot up to 0.10.0, which was in Rust. Only the check of the upgrade from
# those packages uses this now (packaging/deb/README.md).
#
# scootnotify: the notification daemon for Wayland.
#
# Built from the same release tag as every spec here (`v%%{version}`): one
# tag, one version for every binary (docs/versioning.md). The daemon links
# nothing past the C library, so it carries no system-library
# dependencies; it speaks standard Wayland protocols, so it needs no
# versioned dependency on any compositor package. The systemd user unit
# restarts it on failure (`Restart=on-failure`, plus
# `RestartPreventExitStatus=3` so a taken name stops the unit instead of
# restarting against its owner, the same policy as the Nix home-manager
# module in nix/modules/scootnotify-home.nix).
#
# No release is cut yet: see the Source0 note in scoot.spec, which applies
# here unchanged (the same release tarball, under the same name).

Name:           scootnotify
Version:        0.10.0
Release:        1%{?dist}
# No -debuginfo/-debugsource subpackages: see scoot.spec.
%global         debug_package %{nil}
Summary:        Notification daemon for the scoot compositor
License:        MIT
URL:            https://github.com/scoot-sh/scoot
Source0:        https://github.com/scoot-sh/scoot/releases/download/v%{version}/scoot-%{version}-vendored.tar.gz
BuildRequires:  cargo
BuildRequires:  gcc
%if 0%{?suse_version}
BuildRequires:  systemd-rpm-macros
%else
BuildRequires:  systemd-rpm-macros
%endif

%description
scootnotify is the notification daemon for the scoot compositor, and
runs standalone under any desktop with a session bus. It shows one card
per notification on an on-demand popup surface, answers replacements
and dismissals, keeps a history ring with do-not-disturb and
per-sender rules, and also answers status queries over its control
socket. A missing config file is the built-in defaults: check one with
`scootnotify daemon --check`.

%prep
# Same vendored-tarball layout as scoot.spec: ./source/, not ./Name-Version.
%setup -q -c -T
tar -xzf %{SOURCE0}

%build
# Offline: every dependency is in vendor/ through .cargo/config.toml.
export CARGO_NET_OFFLINE=true
cd source
cargo build --release --locked --offline -p scootnotify

%install
cd source
install -Dm755 target/release/scootnotify %{buildroot}%{_bindir}/scootnotify
install -Dm644 packaging/rpm/scootnotify.service %{buildroot}%{_userunitdir}/scootnotify.service
install -Dm644 packaging/rpm/org.freedesktop.Notifications.service %{buildroot}%{_datadir}/dbus-1/services/org.freedesktop.Notifications.service

# Stripped explicitly: see scoot.spec (no find-debuginfo run strips them).
%{__strip} %{buildroot}%{_bindir}/scootnotify

%check
# Headless-safe: the binary starts, and the shipped example passes
# `daemon --check` (validating the config file needs no session bus).
cd source
./target/release/scootnotify --version
./target/release/scootnotify daemon --check
./target/release/scootnotify daemon --check --config packaging/rpm/notify.toml.example

%post
%systemd_user_post scootnotify.service

%preun
%systemd_user_preun scootnotify.service

%files
%{_bindir}/scootnotify
%{_userunitdir}/scootnotify.service
%{_datadir}/dbus-1/services/org.freedesktop.Notifications.service
%license source/LICENSE source/NOTICE source/THIRD-PARTY-LICENSES
%doc source/packaging/rpm/notify.toml.example

%changelog
* Mon Dec 28 2026 scoot-sh <packages@scoot.sh> - 0.10.0-1
- Built from the v0.10.0 release tag.

* Mon Dec 21 2026 scoot-sh <packages@scoot.sh> - 0.9.0-1
- Built from the v0.9.0 release tag.

* Fri Dec 04 2026 scoot-sh <packages@scoot.sh> - 0.8.1-1
- Built from the v0.8.1 release tag.

* Thu Dec 03 2026 scoot-sh <packages@scoot.sh> - 0.8.0-1
- Built from the v0.8.0 release tag.

* Sun Nov 08 2026 scoot-sh <packages@scoot.sh> - 0.7.24-1
- Built from the v0.7.24 release tag.

* Sat Nov 07 2026 scoot-sh <packages@scoot.sh> - 0.7.23-1
- Built from the v0.7.23 release tag.

* Sat Nov 07 2026 scoot-sh <packages@scoot.sh> - 0.7.22-1
- Built from the v0.7.22 release tag.

* Sat Nov 07 2026 scoot-sh <packages@scoot.sh> - 0.7.21-1
- Built from the v0.7.21 release tag.

* Sat Nov 07 2026 scoot-sh <packages@scoot.sh> - 0.7.20-1
- Built from the v0.7.20 release tag.

* Sat Nov 07 2026 scoot-sh <packages@scoot.sh> - 0.7.19-1
- Built from the v0.7.19 release tag.

* Sat Nov 07 2026 scoot-sh <packages@scoot.sh> - 0.7.18-1
- Built from the v0.7.18 release tag.

* Fri Nov 06 2026 scoot-sh <packages@scoot.sh> - 0.7.17-1
- Built from the v0.7.17 release tag.

* Fri Nov 06 2026 scoot-sh <packages@scoot.sh> - 0.7.16-1
- Built from the v0.7.16 release tag.

* Fri Nov 06 2026 scoot-sh <packages@scoot.sh> - 0.7.15-1
- Built from the v0.7.15 release tag.

* Fri Nov 06 2026 scoot-sh <packages@scoot.sh> - 0.7.14-1
- Built from the v0.7.14 release tag.

* Fri Nov 06 2026 scoot-sh <packages@scoot.sh> - 0.7.13-1
- Built from the v0.7.13 release tag.

* Fri Nov 06 2026 scoot-sh <packages@scoot.sh> - 0.7.12-1
- Built from the v0.7.12 release tag.

* Fri Nov 06 2026 scoot-sh <packages@scoot.sh> - 0.7.11-1
- Built from the v0.7.11 release tag.

* Thu Nov 05 2026 scoot-sh <packages@scoot.sh> - 0.7.10-1
- Built from the v0.7.10 release tag.

* Thu Nov 05 2026 scoot-sh <packages@scoot.sh> - 0.7.9-1
- Built from the v0.7.9 release tag.

* Thu Nov 05 2026 scoot-sh <packages@scoot.sh> - 0.7.8-1
- Built from the v0.7.8 release tag.

* Thu Nov 05 2026 scoot-sh <packages@scoot.sh> - 0.7.7-1
- Built from the v0.7.7 release tag.

* Thu Nov 05 2026 scoot-sh <packages@scoot.sh> - 0.7.6-1
- Built from the v0.7.6 release tag.

* Thu Nov 05 2026 scoot-sh <packages@scoot.sh> - 0.7.5-1
- Built from the v0.7.5 release tag.

* Thu Nov 05 2026 scoot-sh <packages@scoot.sh> - 0.7.4-1
- Built from the v0.7.4 release tag.

* Thu Nov 05 2026 scoot-sh <packages@scoot.sh> - 0.7.3-1
- Built from the v0.7.3 release tag.

* Wed Nov 04 2026 scoot-sh <packages@scoot.sh> - 0.7.2-1
- Built from the v0.7.2 release tag.

* Wed Nov 04 2026 scoot-sh <packages@scoot.sh> - 0.7.1-1
- Built from the v0.7.1 release tag.

* Wed Nov 04 2026 scoot-sh <packages@scoot.sh> - 0.7.0-1
- Built from the v0.7.0 release tag.

* Wed Nov 04 2026 scoot-sh <packages@scoot.sh> - 0.6.43-1
- Built from the v0.6.43 release tag.

* Wed Nov 04 2026 scoot-sh <packages@scoot.sh> - 0.6.42-1
- Built from the v0.6.42 release tag.

* Tue Nov 03 2026 scoot-sh <packages@scoot.sh> - 0.6.41-1
- Built from the v0.6.41 release tag.

* Tue Nov 03 2026 scoot-sh <packages@scoot.sh> - 0.6.40-1
- Built from the v0.6.40 release tag.

* Tue Nov 03 2026 scoot-sh <packages@scoot.sh> - 0.6.39-1
- Built from the v0.6.39 release tag.

* Tue Nov 03 2026 scoot-sh <packages@scoot.sh> - 0.6.38-1
- Built from the v0.6.38 release tag.

* Tue Nov 03 2026 scoot-sh <packages@scoot.sh> - 0.6.37-1
- Built from the v0.6.37 release tag.

* Tue Nov 03 2026 scoot-sh <packages@scoot.sh> - 0.6.36-1
- Built from the v0.6.36 release tag.

* Mon Nov 02 2026 scoot-sh <packages@scoot.sh> - 0.6.35-1
- Built from the v0.6.35 release tag.

* Mon Nov 02 2026 scoot-sh <packages@scoot.sh> - 0.6.34-1
- Built from the v0.6.34 release tag.

* Mon Nov 02 2026 scoot-sh <packages@scoot.sh> - 0.6.33-1
- Built from the v0.6.33 release tag.

* Mon Nov 02 2026 scoot-sh <packages@scoot.sh> - 0.6.32-1
- Built from the v0.6.32 release tag.

* Mon Nov 02 2026 scoot-sh <packages@scoot.sh> - 0.6.31-1
- Built from the v0.6.31 release tag.

* Sun Nov 01 2026 scoot-sh <packages@scoot.sh> - 0.6.30-1
- Built from the v0.6.30 release tag.

* Sun Nov 01 2026 scoot-sh <packages@scoot.sh> - 0.6.29-1
- Built from the v0.6.29 release tag.

* Sun Nov 01 2026 scoot-sh <packages@scoot.sh> - 0.6.28-1
- Built from the v0.6.28 release tag.

* Sun Nov 01 2026 scoot-sh <packages@scoot.sh> - 0.6.27-1
- Built from the v0.6.27 release tag.

* Sun Nov 01 2026 scoot-sh <packages@scoot.sh> - 0.6.26-1
- Built from the v0.6.26 release tag.

* Sun Nov 01 2026 scoot-sh <packages@scoot.sh> - 0.6.25-1
- Built from the v0.6.25 release tag.

* Sun Nov 01 2026 scoot-sh <packages@scoot.sh> - 0.6.24-1
- Built from the v0.6.24 release tag.

* Sun Nov 01 2026 scoot-sh <packages@scoot.sh> - 0.6.23-1
- Built from the v0.6.23 release tag.

* Sat Oct 31 2026 scoot-sh <packages@scoot.sh> - 0.6.22-1
- Built from the v0.6.22 release tag.

* Sat Oct 31 2026 scoot-sh <packages@scoot.sh> - 0.6.21-1
- Built from the v0.6.21 release tag.

* Sat Oct 31 2026 scoot-sh <packages@scoot.sh> - 0.6.20-1
- Built from the v0.6.20 release tag.

* Sat Oct 31 2026 scoot-sh <packages@scoot.sh> - 0.6.19-1
- Built from the v0.6.19 release tag.

* Sat Oct 31 2026 scoot-sh <packages@scoot.sh> - 0.6.18-1
- Built from the v0.6.18 release tag.

* Fri Oct 30 2026 scoot-sh <packages@scoot.sh> - 0.6.17-1
- Built from the v0.6.17 release tag.

* Fri Oct 30 2026 scoot-sh <packages@scoot.sh> - 0.6.16-1
- Built from the v0.6.16 release tag.

* Fri Oct 30 2026 scoot-sh <packages@scoot.sh> - 0.6.15-1
- Built from the v0.6.15 release tag.

* Thu Oct 29 2026 scoot-sh <packages@scoot.sh> - 0.6.14-1
- Built from the v0.6.14 release tag.

* Thu Oct 29 2026 scoot-sh <packages@scoot.sh> - 0.6.13-1
- Built from the v0.6.13 release tag.

* Thu Oct 29 2026 scoot-sh <packages@scoot.sh> - 0.6.12-1
- Built from the v0.6.12 release tag.

* Wed Oct 28 2026 scoot-sh <packages@scoot.sh> - 0.6.11-1
- Built from the v0.6.11 release tag.

* Wed Oct 28 2026 scoot-sh <packages@scoot.sh> - 0.6.10-1
- Built from the v0.6.10 release tag.

* Tue Oct 27 2026 scoot-sh <packages@scoot.sh> - 0.6.9-1
- Built from the v0.6.9 release tag.

* Tue Oct 27 2026 scoot-sh <packages@scoot.sh> - 0.6.8-1
- Built from the v0.6.8 release tag.

* Tue Oct 27 2026 scoot-sh <packages@scoot.sh> - 0.6.7-1
- Built from the v0.6.7 release tag.

* Tue Oct 27 2026 scoot-sh <packages@scoot.sh> - 0.6.6-1
- Built from the v0.6.6 release tag.

* Sun Oct 25 2026 scoot-sh <packages@scoot.sh> - 0.6.5-1
- Built from the v0.6.5 release tag.

* Sun Oct 25 2026 scoot-sh <packages@scoot.sh> - 0.6.4-1
- Built from the v0.6.4 release tag.

* Sun Oct 25 2026 scoot-sh <packages@scoot.sh> - 0.6.3-1
- Built from the v0.6.3 release tag.

* Sat Oct 24 2026 scoot-sh <packages@scoot.sh> - 0.6.2-1
- Built from the v0.6.2 release tag.

* Sat Oct 24 2026 scoot-sh <packages@scoot.sh> - 0.6.1-1
- Built from the v0.6.1 release tag.

* Fri Oct 23 2026 scoot-sh <packages@scoot.sh> - 0.6.0-1
- Built from the v0.6.0 release tag.

* Wed Oct 21 2026 scoot-sh <packages@scoot.sh> - 0.5.0-1
- Built from the v0.5.0 release tag.

* Tue Oct 20 2026 scoot-sh <packages@scoot.sh> - 0.4.1-1
- Built from the v0.4.1 release tag.

* Tue Oct 20 2026 scoot-sh <packages@scoot.sh> - 0.4.0-1
- Built from the v0.4.0 release tag.
