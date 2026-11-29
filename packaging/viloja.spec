Name:           viloja
Version:        0.1.0
Release:        1%{?dist}
Summary:        Experimental nearby device discovery and file sharing for GNOME

License:        GPL-3.0-or-later
URL:            https://github.com/SakibShahariar/Viloja
Source0:        %{name}-%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  gcc
BuildRequires:  pkgconfig(gtk4)
BuildRequires:  pkgconfig(libadwaita-1)
Requires:       gtk4
Requires:       libadwaita

%description
Viloja is a native GTK4/libadwaita application for nearby device discovery and
wireless file sharing. This package contains an early prototype: the interface
and an experimental Valent session-D-Bus device query are implemented, but no
file sending or receiving is available yet.

%prep
%autosetup

%build
cargo build --release --locked

%install
install -Dpm 0755 target/release/viloja %{buildroot}%{_bindir}/viloja
install -Dpm 0644 data/viloja.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/io.github.SakibShahariar.Viloja.svg
install -Dpm 0644 data/io.github.SakibShahariar.Viloja.desktop %{buildroot}%{_datadir}/applications/io.github.SakibShahariar.Viloja.desktop
install -Dpm 0644 data/io.github.SakibShahariar.Viloja.metainfo.xml %{buildroot}%{_datadir}/metainfo/io.github.SakibShahariar.Viloja.metainfo.xml

%files
%license LICENSE
%doc README.md
%{_bindir}/viloja
%{_datadir}/applications/io.github.SakibShahariar.Viloja.desktop
%{_datadir}/icons/hicolor/scalable/apps/io.github.SakibShahariar.Viloja.svg
%{_datadir}/metainfo/io.github.SakibShahariar.Viloja.metainfo.xml

%changelog
* Sun Nov 29 2026 Sakib Shahariar <sakib209870@gmail.com> - 0.1.0-1
- Initial prototype packaging
