# Viloja

**A native GNOME app for nearby device discovery and wireless file sharing.**

Viloja aims to bring nearby-device file sharing and useful phone-to-desktop integration into one focused GNOME application. Its design goal is a polished GTK4/libadwaita experience with independent backends, so each supported sharing system can evolve without coupling the whole app to one protocol.

> **Status: early prototype with two independent adapters.** Valent provides device discovery and outbound file submission; its tested D-Bus interface does not expose transfer progress or completion, so Viloja reports those requests as submitted only. The Quick Share adapter supports outbound transfers with byte-based progress and completion, plus inbound requests that require explicit Accept/Reject approval. Incoming files are written to private temporary files, then saved under `~/Downloads/Viloja` without overwriting an existing destination. The Quick Share receive flow still needs live-device validation. Cancellation, history, resume, and router-free transports are not implemented or not verified. Confirm delivery on the receiving device.

## Current prototype

- GNOME-native application being redesigned around two persistent destinations: Home and Activity, with Settings opened from the header menu.
- One Home workspace for nearby-device discovery, recipient selection, and a native multi-file send composer. Files and recipients can be chosen in either order; sending always requires explicit confirmation.
- Incoming Quick Share requests with sender/file details and explicit Accept/Reject actions. A global in-app attention banner and GNOME notification announce new requests without stealing focus; requests remain pending until an explicit decision.
- Live Quick Share transfer progress and terminal states; Valent sends remain submitted-only.
- Backend-specific capabilities and status are represented separately so unsupported operations are not presented as available.

## Current backend limitations

The Valent adapter is experimental. Discovery and pairing state were verified against Valent 1.0.0.alpha.49 with one paired Android device. Outbound files are submitted through the runtime-verified `share.uris` action, but this D-Bus interface exposes no progress or completion events, so Viloja reports the request as submitted only. Pairing remains managed by Valent; inbound reception through the tested D-Bus interface is unavailable.

The Quick Share adapter supports outbound sends with real progress events and incoming file requests with explicit approval. It validates names and request limits, writes to private temporary files, checks the received byte count against the advertised size, and finalizes files in `~/Downloads/Viloja` without overwriting an existing file. It does not yet verify a cryptographic digest; the UI labels completed Quick Share transfers accordingly. Its receive path still requires live-device validation. The mDNS service is now registered immediately at backend startup (issue #57); Android visibility and receive behavior still require live-device validation. Cancellation controls, transfer history, resume, hotspot, Wi-Fi Direct, Bluetooth file transfer, and router-free transfer are not implemented or verified.

These statements describe the current capabilities of each adapter; a feature supported by one backend must not be implied for another.

## Goals

- Feel at home on GNOME, using GTK4 and libadwaita.
- Explore support for Android Quick Share and KDE Connect as separate integrations.
- Present discovered devices, incoming requests, outgoing transfers, progress, errors, and history in one consistent UI.
- Keep protocol-specific discovery, authentication, networking, and transfer logic isolated behind backend interfaces.
- Prefer local-network transfers and investigate router-free options where the device and adapter support them.
- Be transparent about backend capabilities and limitations instead of promising every connection method everywhere.

## Run locally

On Fedora, install the native development dependencies and Rust toolchain:

```sh
sudo dnf install gcc pkg-config gtk4-devel libadwaita-devel protobuf-compiler
```

Then, from the repository root:

```sh
cargo run
```

The first Cargo build will download Rust dependencies. Quick Share supports incoming requests and reports byte-based progress and completion. Valent outbound requests are reported as submitted only because its D-Bus interface exposes no transfer-completion signal.

## Install for the current user

No published RPM or Flatpak package is available yet. To build a release binary from the committed lockfile and install a GNOME launcher for your user account:

```sh
./scripts/install-user.sh
```

The script installs the binary to `~/.local/bin/viloja`, the desktop entry and AppStream metadata from `data/` to `~/.local/share/applications/` and `~/.local/share/metainfo/`, and the bundled scalable icon from `data/viloja.svg` into the user's hicolor icon theme. It refreshes the desktop entry and icon caches when the corresponding tools are available. The native development dependencies above are needed to build; running the installed binary needs the GTK4 and libadwaita runtime libraries already present on a Fedora GNOME system.

Override the install prefix with `VILOJA_PREFIX`, and use `DESTDIR` for staged installs. For example:

```sh
DESTDIR=/tmp/viloja-stage VILOJA_PREFIX=/usr/local ./scripts/install-user.sh
```

To uninstall a default user-local install:

```sh
rm -f ~/.local/bin/viloja \
  ~/.local/share/applications/io.github.SakibShahariar.Viloja.desktop \
  ~/.local/share/metainfo/io.github.SakibShahariar.Viloja.metainfo.xml \
  ~/.local/share/icons/hicolor/scalable/apps/io.github.SakibShahariar.Viloja.svg
```

## Packaging

`packaging/viloja.spec` is a Fedora RPM spec for the prototype. It builds with `cargo build --release --locked` and installs the binary, desktop entry, AppStream metadata, icon, and license. Build a source archive from the revision you want to package, then run `rpmbuild`:

```sh
git archive --format=tar.gz --prefix=viloja-0.1.0/ -o viloja-0.1.0.tar.gz HEAD
rpmbuild -ba packaging/viloja.spec --define "_sourcedir $PWD"
```

The desktop entry and AppStream metadata are validated with `desktop-file-validate` and `appstreamcli validate --no-net` in CI. RPM spec syntax was checked locally with `rpmspec -P`, but building and installing the package on a Fedora GNOME system has not been verified; keep that validation open until it is run on the target environment. Flatpak/Flathub packaging is still under evaluation and is not provided yet.

## Planned experience

- **Home:** nearby devices and the file composer in one workspace. Users can begin by choosing a device or adding files.
- **Activity:** incoming approvals, active transfers, and recent session outcomes in one place. Activity is session-only until durable history is implemented.
- **Settings:** opened from the header menu; contains real receiving preferences, backend capability information, diagnostics, and About details.

The two-destination redesign is in progress. See [the master implementation plan](docs/REDESIGN_IMPLEMENTATION_PLAN.md) for the approved seven mockup references, interaction rules, architecture boundaries, phases, and acceptance checklist.

These remain design goals unless explicitly listed in the current prototype section.

## UI/UX redesign brief

The design direction and page-by-page implementation guidance for the GNOME interface are documented in [the UI/UX redesign brief](docs/UI_UX_REDESIGN.md). It is a design reference, not a statement that every proposed receiving, destination-setting, or history feature is implemented.

## Architecture direction

Viloja will use a shared GNOME interface with separate backend implementations. A backend should report its capabilities and own its protocol-specific discovery, pairing, authentication, and transfer operations. The UI must not assume every backend supports the same features.

For Android-to-Fedora discovery checks, see [Quick Share troubleshooting](docs/QUICK_SHARE_TROUBLESHOOTING.md). See [Architecture](docs/ARCHITECTURE.md), [Feasibility notes](docs/FEASIBILITY.md), and the [proof-of-concept plan](docs/POC_PLAN.md). The current implementation's security boundaries and unimplemented safeguards are recorded in the [security review](docs/SECURITY_REVIEW.md).

## License

Viloja is licensed under the **GNU General Public License v3.0 or later** (`GPL-3.0-or-later`). See [LICENSE](LICENSE) for the complete license text.
