# Architecture and current implementation

This document describes Viloja's implemented boundaries and distinguishes them from planned capabilities. It is not a claim that every backend feature is production-ready.

## Design principles

1. **One application, multiple independent backends.** Shared UI does not imply a shared wire protocol.
2. **Capabilities are explicit.** The UI asks each backend what it can do instead of assuming feature parity.
3. **Security decisions stay visible.** Incoming transfers require user approval; trust and identity guarantees remain backend-specific.
4. **Graceful degradation.** An unavailable backend or unsupported operation should not prevent other backends from working.
5. **GTK-native, not guideline-bound.** Prefer GTK4/libadwaita semantics, accessibility, platform integration, and system appearance support; borrow useful interaction and visual principles from other platforms when they improve the task.

## Implemented architecture

### Application and shared contract

- `src/main.rs` is the application entry point and delegates to `ui::run()`.
- `src/ui/mod.rs` owns the GTK4/libadwaita application window, navigation, shared view state, backend event routing, and user actions.
- `src/ui/components.rs` contains reusable row rendering, device/transfer labels, formatting helpers, and backend capability presentation. Page composition remains in `src/ui/mod.rs` and will be separated incrementally.
- The shell exposes four persistent destinations: Nearby, Transfers, History, and Settings. The share composer is an in-window workflow route opened from Nearby or the header Share action.
- `src/backend.rs` defines the protocol-independent `SharingBackend` contract, backend/device/transfer identifiers, capabilities, lifecycle states, transfer snapshots, and typed errors.
- `src/backends/mod.rs` constructs the registered adapters. The GTK layer does not instantiate protocol implementations directly.
- Backends publish device, incoming-request, state, and transfer events through the shared event channel. The UI routes a selected device's send operation to the backend that discovered it.
- Operations return boxed futures so D-Bus, filesystem, and network work can be asynchronous without blocking GTK. The Valent adapter remains main-context-bound; Quick Share owns a Tokio runtime on a dedicated worker thread.

### Valent D-Bus adapter

`src/backends/valent.rs` owns the Valent service and ObjectManager identifiers, asynchronous session-bus acquisition, device decoding, signal subscriptions, service watching, and the outbound action call.

- Discovery and paired/connected state decoding were tested against Valent 1.0.0.alpha.49.
- Outbound sends activate the runtime-observed `share.uris` action with file URIs.
- The tested D-Bus interface exposes no transfer progress or completion event. Viloja therefore reports a Valent send as submitted, not completed.
- Pairing and trust are managed by Valent.
- Incoming-transfer events were not observed through the tested D-Bus interface; the adapter does not advertise receive capability.
- Live GNOME responsiveness, service restart, and remaining failure-path checks are still required.

### Quick Share adapter

`src/backends/quickshare.rs` integrates the locally patched `vendor/rqs_lib` implementation.

- mDNS discovery and outbound sends are handled by the library on a dedicated Tokio worker.
- Outgoing transfer events use the peer endpoint identifier supplied by the library, not a unique transfer identifier. Viloja keeps a FIFO queue per peer so terminal/progress events cannot overwrite a previous local transfer ID. The vendored manager currently processes outbound sends serially; this does not claim simultaneous network transfers.
- Incoming TCP peers are correlated separately from outgoing endpoints. Incoming requests require explicit Accept/Reject approval.
- The receiver rejects unsafe names, empty or oversized requests, and requests exceeding the configured file-count/aggregate-size limits.
- Accepted files are created as exclusive mode-0600 temporary files in `~/Downloads/Viloja`, whose application directory is mode 0700. The receiver checks the advertised byte length and syncs the file before publishing it with a same-directory hard link that cannot overwrite an existing destination.
- Exact temporary basenames are tracked for cleanup after failure, remote cancellation/disconnect, and application shutdown.
- The adapter reports library-provided byte progress and terminal states.
- Cryptographic digest verification, user-configurable receive destination, user-facing cancellation, resume, transfer history, and router-free transports are not implemented.

The receive path is source-level hardened and unit-tested, but it still requires live Android/Fedora validation. A byte-count match is not a cryptographic integrity check.

## Contract semantics

- A backend must publish state changes and device/transfer events through the supplied event sender.
- Backend errors carry a typed category and retryability flag. UI-facing messages are fixed safe summaries; raw backend details remain diagnostic-only.
- A successful send request returns a transfer identifier; it does not mean the transfer completed. Completion must arrive as a terminal transfer event when the backend exposes one.
- Failed transfer states carry an explicit retryable flag. The UI offers Retry only when the backend marks the failure retryable and the original file selection is still available in the session.
- Incoming requests begin in `AwaitingApproval`; no backend may silently auto-accept.
- Cancellation is capability-dependent. Unsupported operations must return an error without fabricating a cancelled state.
- Progress is unknown when the total is absent or zero and must never exceed 100 percent.
- Backend/device/transfer identifiers must be interpreted within their backend scope.

The fake contract tests validate the shared model only. They do not prove real network, device, filesystem, or GNOME behavior.

## Proposed layers and future work

### GNOME application layer

Owns navigation, device and transfer presentation, notifications, preferences, and user-facing error messages. It should not implement protocol-specific networking.

### Backend interface

The shared contract should continue to represent discovery, device state, backend status, incoming requests, outgoing sends, progress, and terminal outcomes. Unsupported operations must remain explicit.

### Independent backend adapters

Each adapter owns discovery, protocol messages, authentication, encryption, transfer negotiation, networking, and protocol-specific errors. New adapters require source, license, maintenance, security, and real-device review before adoption.

### Shared transfer model

The shared model can normalize sender/device labels, file metadata, progress, timestamps, and outcomes. It must not erase backend-specific security state or imply interchangeable trust models.

### Platform services

GNOME notifications, destination preferences, desktop actions, Nautilus integration, and other shell/file-manager integrations remain future work after core transfer reliability.

## Remaining stage gates

1. Complete real-device incoming receive and failure-path validation on Fedora/GNOME.
2. Add receiver integration tests for disk-full, permission failures, interrupted writes, disconnect, and restart.
3. Implement trustworthy per-file cryptographic integrity only when the protocol supplies an authenticated expected digest; see issue #42.
4. Implement user-facing cancellation and history only when their lifecycle semantics are defined.
5. Investigate router-free transports separately; same-LAN success is not proof of Wi-Fi Direct, hotspot, or Bluetooth file-transfer support.
