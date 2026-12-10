Name:           viloja
Version:        0.1.0
Release:        1%{?dist}
Summary:        GNOME nearby-device discovery and wireless file sharing

License:        GPL-3.0-or-later
URL:            https://github.com/SakibShahariar/Viloja
Source0:        %{name}-%{version}.tar.gz

BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  gcc
BuildRequires:  protobuf-compiler
BuildRequires:  pkgconfig(dbus-1)
BuildRequires:  pkgconfig(gtk4)
BuildRequires:  pkgconfig(libadwaita-1)
Requires:       gtk4
Requires:       libadwaita

%description
Viloja is a native GTK4/libadwaita application for nearby device discovery and
wireless file sharing. The experimental Valent adapter discovers paired
devices and submits outbound file requests, which are reported as submitted
because the tested D-Bus interface exposes no progress or completion events.
The Quick Share adapter supports outbound transfers with byte-based progress
and incoming file requests with explicit user approval. Received files are
written to private temporary files, checked against their advertised sizes,
and finalized without overwriting existing files. Cryptographic digest
verification and live-device validation of the receive flow are not yet
available. Transfer cancellation controls, history, resume, and router-free
transports are not currently implemented.

%prep
%autosetup

%build
cargo build --release --locked

%install
install -Dpm 0755 target/release/viloja %{buildroot}%{_bindir}/viloja
install -Dpm 0644 data/viloja.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/io.github.SakibShahariar.Viloja.svg
install -Dpm 0644 data/io.github.SakibShahariar.Viloja.desktop %{buildroot}%{_datadir}/applications/io.github.SakibShahariar.Viloja.desktop
install -Dpm 0644 data/io.github.SakibShahariar.Viloja.metainfo.xml %{buildroot}%{_datadir}/metainfo/io.github.SakibShahariar.Viloja.metainfo.xml
install -Dpm 0644 data/io.github.SakibShahariar.Viloja.gschema.xml %{buildroot}%{_datadir}/glib-2.0/schemas/io.github.SakibShahariar.Viloja.gschema.xml

%files
%license LICENSE
%doc README.md
%{_bindir}/viloja
%{_datadir}/applications/io.github.SakibShahariar.Viloja.desktop
%{_datadir}/icons/hicolor/scalable/apps/io.github.SakibShahariar.Viloja.svg
%{_datadir}/metainfo/io.github.SakibShahariar.Viloja.metainfo.xml
%{_datadir}/glib-2.0/schemas/io.github.SakibShahariar.Viloja.gschema.xml

%changelog
* Sun Nov 29 2026 Sakib Shahariar <sakib209870@gmail.com> - 0.1.0-1
- Initial prototype packaging
