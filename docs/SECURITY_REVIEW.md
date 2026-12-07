# Security review

Status: **partial static review of the current prototype**. This document is not a security certification and does not claim that file sharing is safe or complete.

Review basis: Viloja's current GTK4/libadwaita prototype, Valent session-D-Bus discovery, backend/transfer contracts, and privacy-safe diagnostics. The review must be repeated when real sending or receiving code is added.

## Current security boundary

- Viloja queries the user's session D-Bus for Valent device objects and displays discovered device names and connection state.
- Pairing and trust management remain the responsibility of Valent. Viloja does not implement identity verification or pairing.
- Viloja can submit outbound file URIs to a paired device through Valent's runtime-verified `share.uris` action, or through the independent Quick Share adapter's verified `SendInfo` path. Quick Share inbound transfers now surface an explicit Accept/Reject prompt; nothing is accepted automatically. Incoming file names are validated as single safe path components, unsafe requests are rejected, and partial files are cleaned on reject/cancel/failure/shutdown. The rebuilt UI flow still needs a final live-device confirmation.
- The send path validates that every selected entry is a readable regular file and converts local paths to `file://` URIs. It does not expose raw filesystem errors or device identifiers in the UI or diagnostics.
- The Quick Share adapter emits transfer progress from library-reported byte counters; it does not infer completion from the send request alone. Valent still has no completion signal through its D-Bus interface.
- Viloja does not currently implement its own encryption or transport protocol. Transport security is delegated to the external backend and has not been independently verified here.
- The backend transfer types and fake contract tests are models for future integration; they are not evidence that real transfers or filesystem cleanup work. One real outbound send was observed end-to-end during the POC, but the app has no completion or cancellation signal for it.

## Findings

### 1. Inbound approval and file handling — implemented for Quick Share, final live check pending

Quick Share inbound requests are surfaced only after filename validation; the UI requires an explicit Accept or Reject decision. Unsafe names are auto-rejected. Partial files are cleaned on reject, cancel, failure, and unfinished shutdown. Valent still has no inbound D-Bus event to approve, so its receive capability remains unavailable.

Path traversal rejection, filename validation, collision handling, safe file creation, and cleanup of partial files are **not implemented or testable** until a real receive path exists. Do not treat the absence of a receiver as proof that these future safeguards have passed.

### 2. Pairing, identity, and encryption — delegated / unverified

Pairing is managed in Valent, not by Viloja. The current source does not verify peer identities or implement encryption itself. The exact security properties depend on the installed Valent version and its protocol implementation; this review has not validated those properties on a live device.

### 3. Session D-Bus discovery

The application queries the session bus for a fixed Valent service name and ObjectManager path. It reads exported device properties and renders device names and connection state. Device IDs are used internally for selection but are not displayed in the UI or copied into diagnostic logs.

A missing service, failed session-bus connection, or failed discovery call is surfaced as an unavailable/error state. Automatic service appearance/disappearance recovery is implemented, but still requires runtime validation in a GNOME session.

A real inbound file was sent from the paired phone and arrived on the laptop, but session-bus captures showed no incoming-transfer event from Valent. Reception is handled inside Valent; Viloja has no inbound event to approve, reject, or track through this interface. This is evidence of absence for the tested build, not proof that no other interface exists.

### 4. Diagnostic logging

The backend error model now defines fixed user-facing summaries for device, network, permission, service, unsupported, invalid-request, and unknown failures. Retryability is represented separately from the raw backend detail. `BackendError::Display` emits only the safe summary; the raw detail field is retained for internal diagnostics and must not be shown directly or copied into privacy-safe logs.

This is currently a contract-level safeguard. The GTK UI and real Valent adapter do not yet consume the typed error model, so this does not claim that live transfer failures or retry actions are implemented.


The diagnostic logger accepts a closed set of event variants rather than arbitrary backend error strings, device names, addresses, tokens, or file paths. Discovery completion records only a numeric device count. The in-memory log is bounded to 500 entries.

Verbosity is session-only. Turning logging off prevents new events from being recorded; it does not erase entries already in memory. The Settings page provides a Clear diagnostics action to erase the in-memory entries and a Refresh diagnostics action to update the visible log. The copy/export action can still export earlier entries until they are cleared. Users should review copied diagnostics before sharing them.

## Required controls before inbound transfers ship

- [ ] Require an explicit user decision for every incoming transfer; default to no acceptance.
- [ ] Validate every received filename as a single safe path component. Reject absolute paths, separators, traversal components, control characters, and platform-reserved names.
- [ ] Resolve and validate the destination directory; defend against symlink and time-of-check/time-of-use path escapes.
- [ ] Create destination files without following symlinks and without overwriting existing files. Define predictable collision behavior.
- [ ] Write to uniquely created temporary files with restrictive permissions; atomically finalize only after successful verification.
- [ ] Remove temporary and partial files after rejection, failure, cancellation, disconnect, and application shutdown.
- [ ] Enforce reasonable file-count and size limits and handle disk-full / permission errors.
- [ ] Redact identifiers, paths, file names, addresses, tokens, and raw protocol errors from diagnostics by default.
- [ ] Add tests against traversal strings, symlink races, collisions, partial writes, cancellation, disconnect, and restart.
- [ ] Review the actual backend's pairing, identity verification, and encryption behavior and record its exact version.

## Validation still required

This is a source-level review only. It does not replace tests with an installed Valent service, a paired Android device, or a live GNOME session. Revisit the checklist as each real transfer capability is implemented. Keep issue #36 open until the required filesystem and lifecycle protections exist and are tested.
