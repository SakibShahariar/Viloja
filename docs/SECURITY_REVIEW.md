# Security review

Status: **partial source-level review**. This document records implemented controls and remaining verification work; it is not a security certification.

Review basis: the current GTK4/libadwaita application, the Valent session-D-Bus adapter, the Quick Share adapter, and the vendored `rqs_lib` receive implementation.

## Current security boundary

- Valent pairing and trust remain the responsibility of Valent. Viloja does not implement its own peer identity verification or encryption.
- The Quick Share protocol implementation is vendored from `rquickshare` with the dependency changes recorded in `vendor/rqs_lib/PATCHES.md`. Its protocol security properties have not been independently audited.
- Quick Share incoming transfers require an explicit Accept/Reject decision. No incoming file is accepted automatically.
- Incoming names are validated both in the adapter and in the vendored receiver. Requests with empty/unsafe names, more than 256 files, or more than 1 TiB of advertised total data are rejected.
- The Quick Share download directory defaults to `~/Downloads/Viloja`. Its parent is created when needed; the application directory itself is checked to be a real directory (not a symlink) and restricted to mode 0700. The destination is not user-configurable yet.
- Accepted files are written to randomly named temporary files created exclusively with mode 0600. Existing files and symlinks are not followed or overwritten. A completed file is published with a same-directory hard link, which fails if the final destination already exists.
- The receiver checks that the number of bytes written equals the protocol-advertised file size and calls `sync_all` before finalization. This is a size check, **not cryptographic integrity verification**. The protocol metadata currently exposed by the vendored adapter does not provide a trusted expected SHA-256 digest. The UI labels completed Quick Share receives as “digest not verified” and outgoing sends as “receiver integrity not verified.”
- The adapter tracks the exact temporary basenames created by the vendored receiver. Partial files are removed after receive failure, remote cancellation/disconnect, and application shutdown. Rejected requests do not create destination files.
- Quick Share progress and completion are taken from backend events. Valent has no progress/completion signal through the tested D-Bus interface and is reported as submitted-only.
- Raw backend errors, device IDs, addresses, file paths, and file names must not be written to privacy-safe diagnostics by default.

## Implemented controls and evidence

### Incoming approval and request limits

- [x] Require an explicit user decision for incoming Quick Share file transfers.
- [x] Reject unsafe names, including empty names, traversal components, path separators, control characters, and names longer than 255 bytes.
- [x] Reject empty requests, more than 256 files, and advertised totals above 1 TiB.
- [x] Keep Valent receive capability disabled because the tested D-Bus interface does not expose incoming-transfer events.

Source: `src/backends/quickshare.rs`, `vendor/rqs_lib/src/hdl/inbound.rs`.

### Destination and file creation

- [x] Reject a download directory that is a symlink or not a directory; restrict the directory to mode 0700.
- [x] Create temporary receive files with exclusive creation and mode 0600.
- [x] Keep temporary files separate from their final destination names.
- [x] Verify the received byte count against the advertised size before finalization.
- [x] Publish completed files without overwriting an existing destination.
- [x] Track exact temporary basenames and remove partial files after failure, cancellation/disconnect, and shutdown.

Source: `src/backends/quickshare.rs`, `vendor/rqs_lib/src/hdl/info.rs`, `vendor/rqs_lib/src/hdl/inbound.rs`.

Automated tests currently cover unsafe names, the incoming request limits, FIFO outgoing-transfer correlation, and cleanup behavior that preserves completed files and does not follow a symlink. These tests do not simulate every network/filesystem race.

## Remaining findings

### 1. Cryptographic integrity — not implemented

The receiver checks the actual byte count against the advertised size, but does not compare a cryptographic digest. The current Quick Share protocol metadata exposed by this adapter does not provide a trusted expected digest. Do not describe a size match as cryptographic integrity. Track this separately in issue #42; do not invent a digest or imply peer authenticity from a checksum.

### 2. Pairing, identity, and encryption — delegated / unverified

Pairing is managed by Valent for that adapter. The Quick Share implementation performs its protocol handshake, but Viloja has not independently reviewed peer identity, authentication, or encryption guarantees for the exact vendored revision. Review the upstream protocol and validate the exact build before making security claims.

### 3. Filesystem and lifecycle integration — validation pending

- [ ] Exercise the receiver with a real Android Quick Share sender.
- [ ] Verify directory permissions and no-overwrite behavior on the supported Fedora filesystems.
- [ ] Exercise destination replacement/symlink races and hard-link failures.
- [ ] Exercise disk-full, permission, process interruption, remote disconnect, and shutdown during an active receive.
- [ ] Verify that no partial temporary files remain after each failure case.
- [ ] Confirm that a completed file is visible at the expected destination and that the UI reports the correct state.
- [ ] Run the receiver tests on Fedora 45 and a live GNOME session.

### 4. Transfer cancellation and recovery

The backend can report remote cancellation and cleans accepted partial files for that terminal event. Viloja does not yet expose a user-facing cancellation action, and local cancellation is not implemented. Do not advertise cancellation as a supported feature.

### 5. Diagnostics

The diagnostic logger uses a closed set of event variants rather than arbitrary backend strings, paths, identifiers, or file names. Keep this boundary intact when adding transfer error details. The typed backend error model has fixed user-facing summaries; raw detail must not be copied into visible status text or privacy-safe logs.

## Release gate

Keep issue #36 open until the real-device receive flow, filesystem failure paths, symlink/race behavior, and shutdown cleanup have been exercised. Keep issue #42 open until a trustworthy digest is available from the protocol or a compatible authenticated extension is implemented and verified.
