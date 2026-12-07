# Viloja

**A native GNOME app for nearby device discovery and wireless file sharing.**

Viloja aims to bring nearby-device file sharing and useful phone-to-desktop integration into one focused GNOME application. Its design goal is a polished GTK4/libadwaita experience with independent backends, so each supported sharing system can evolve without coupling the whole app to one protocol.

> **Status: early prototype with two independent outbound adapters.** The GTK4/libadwaita shell, Valent session-D-Bus discovery/send, and a Quick Share adapter built on a patched local `rqs_lib` fork are implemented. Both adapters start per session and sends are routed to the backend that discovered the selected device. Both send paths were verified end-to-end from the app UI with a paired Android device; see [the POC checklist](docs/VALENT_POC_CHECKLIST.md) and [POC plan](docs/POC_PLAN.md). Quick Share sends show real byte-based progress and completion in the UI; Valent sends still report submitted-only because that D-Bus interface exposes no progress. Quick Share inbound reception with explicit Accept/Reject is implemented and unit-tested, but the rebuilt UI flow still needs a final live-device check. Cancellation, history, and router-free transports are not implemented or not verified. Confirm delivery on the receiving device.

## Current prototype

- GNOME-native application window with Nearby, Send files, Transfers, History, and Settings pages.
- Native multi-file chooser and a Send action that submits files to the active backend.
- Explicit status text; requests are reported as submitted, never as completed without evidence.
- Backend-specific capabilities and status are intended to be represented honestly in the UI.

## Current backend limitations

The current Valent integration is experimental. Discovery and pairing state were verified against Valent 1.0.0.alpha.49 with one paired Android device. Outbound files are submitted through the runtime-verified `share.uris` action, but this D-Bus interface exposes no progress or completion events, so Viloja reports the request as submitted only. Pairing remains managed by Valent. Inbound reception, cancellation, history, router-free, hotspot, Wi-Fi Direct, and Bluetooth transfers are not implemented or not verified and are not advertised.

The application repeats these limitations on its main pages so users see them before attempting unavailable actions. These statements describe the current Valent prototype only; they are not claims about future backends.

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

The first Cargo build will download Rust dependencies. The application can submit files to a paired device through an active backend; it does not yet receive files or report transfer completion.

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

- **Nearby:** discovered devices and connection status.
- **Send files:** choose files and a destination device.
- **Incoming transfers:** review sender and file details, then accept or reject.
- **Transfers:** progress, cancellation, and clear error reporting.
- **Settings:** backend availability, receiving preferences, and privacy controls.
- **History:** a local record of completed and failed transfers, with controls to clear it.

These remain design goals unless explicitly listed in the current prototype section.

## UI/UX redesign brief

The design direction and page-by-page implementation guidance for the GNOME interface are documented in [the UI/UX redesign brief](docs/UI_UX_REDESIGN.md). It is a design reference, not a statement that planned receiving or history features are implemented.

## Architecture direction

Viloja will use a shared GNOME interface with separate backend implementations. A backend should report its capabilities and own its protocol-specific discovery, pairing, authentication, and transfer operations. The UI must not assume every backend supports the same features.

See [Architecture](docs/ARCHITECTURE.md), [Feasibility notes](docs/FEASIBILITY.md), and the [proof-of-concept plan](docs/POC_PLAN.md). The current implementation's security boundaries and unimplemented safeguards are recorded in the [security review](docs/SECURITY_REVIEW.md).

## License

Viloja is licensed under the **GNU General Public License v3.0 or later** (`GPL-3.0-or-later`). See [LICENSE](LICENSE) for the complete license text.
