# Architecture direction

This document describes the intended boundaries. It is not a claim that these components have been implemented.

## Design principles

1. **One application, multiple independent backends.** Shared UI does not imply a shared wire protocol.
2. **Capabilities are explicit.** The UI asks each backend what it can do instead of assuming feature parity.
3. **Security decisions stay visible.** Pairing, identity verification, incoming-transfer approval, and trust state must not be hidden behind convenience abstractions.
4. **Graceful degradation.** An unavailable backend or unsupported transport should not prevent other backends from working.
5. **GNOME-first.** Prefer GTK4, libadwaita, GNOME platform conventions, accessibility, and system color-scheme support.

## Implemented contract baseline

The repository currently defines a Rust contract in `src/backend.rs`. It is a protocol-independent starting point, not a production backend and not yet the interface consumed by the GTK pages.

The contract currently provides:

- `BackendId`, `DeviceId`, and `TransferId` identifiers, with device and transfer IDs scoped to a backend.
- `Device` metadata, device type, paired/reachable flags, and explicit backend capabilities.
- `BackendState` values for unavailable, stopped, starting, running, stopping, and failed states.
- `BackendEvent` variants for backend state, device discovery/update/loss, incoming requests, and transfer updates.
- `TransferSnapshot` with direction, lifecycle state, byte counts, and a bounded optional percentage.
- `SharingBackend` operations for start/stop, pairing/unpairing, outgoing requests, incoming decisions, and cancellation. Each operation returns an object-safe boxed future so adapters can await D-Bus, filesystem, or network work without blocking GTK; futures are not required to be `Send`, allowing main-context-bound GIO adapters.

### Current Valent protocol boundary

The current discovery prototype keeps Valent-specific D-Bus identifiers, ObjectManager calls, device decoding, signal subscriptions, and service-name watching in `src/backends/valent.rs`. The GTK application in `src/main.rs` obtains adapters only through the backend-neutral factory in `src/backends/mod.rs` and drives them through the shared `SharingBackend` contract; no protocol-specific adapter is constructed in the application layer. This is still one experimental adapter, not a validated multi-backend runtime.

Valent discovery and an outbound file-send operation are implemented through the shared adapter. The send operation activates the runtime-verified `share.uris` D-Bus action with an `as` parameter of `file://` URIs. A second, independent Quick Share adapter uses a patched local `rqs_lib` fork on its own Tokio thread and exposes only the verified outbound send path. All registered adapters are started, and the UI stores each device selection with its backend ID so a send is routed to the adapter that discovered it. Pairing remains delegated to Valent; receiving, cancellation, and transfer history remain unavailable in both adapters. The Quick Share adapter consumes `ack_bytes`/`total_bytes` from the library and emits `TransferUpdated`, so UI progress is real; Valent exposes no comparable events and remains submitted-only. Do not advertise unsupported actions.

### Contract semantics

- A backend must publish state changes and device/transfer events through the supplied event sender.
- Backend errors carry a typed category and retryability flag. UI-facing messages are fixed, safe summaries; raw backend details remain diagnostic-only and must not be displayed or copied into privacy-safe logs.
- Lifecycle and transfer operations are asynchronous. Dropping an unpolled or in-flight operation future is cancellation, not success; adapters should release or cancel their own in-progress resources when the future is dropped.
- A successful send request returns a transfer identifier; it does not mean the transfer completed. Completion must arrive as a terminal transfer event.
- Incoming requests begin in `AwaitingApproval`; the UI must obtain an explicit accept/reject decision before treating them as accepted.
- Cancellation is backend-capability-dependent. Unsupported directions and terminal transfers must return an error without fabricating a cancelled state.
- Progress is unknown when the total is absent or zero, and must never exceed 100 percent.
- Backend/device/transfer identifiers must be interpreted within their backend scope.

The contract tests exercise a fake implementation for these semantics. They validate the shared model and fake adapter only; they do not establish real network, device, filesystem-cleanup, or GNOME behavior.

## Proposed layers

### 1. GNOME application layer

Owns navigation, device and transfer presentation, notifications, preferences, and user-facing error messages. It should not implement protocol-specific networking.

### 2. Backend interface

A backend should expose a consistent application-level contract for:

- Starting and stopping discovery.
- Reporting device updates and backend status.
- Reporting supported actions and transport capabilities.
- Sending files and receiving incoming-transfer requests.
- Reporting progress and terminal outcomes.
- Cancelling operations when the underlying implementation safely supports it.

The interface should represent unsupported operations explicitly rather than silently emulating them.

### 3. Independent backend adapters

Each adapter owns the details of its integration, including discovery, protocol messages, authentication, encryption, transfer negotiation, networking, and protocol-specific errors. Initial candidates are Android Quick Share interoperability and KDE Connect.

Implementation choices—native Rust libraries, a maintained external process, or another integration boundary—must follow a source, licensing, maintenance, and security audit. Avoid duplicating a protocol implementation without a clear reason.

### 4. Shared transfer model

The shared model can normalize presentation fields such as sender/device label, file metadata, progress, timestamps, and outcome. It must not erase backend-specific security state or imply that two protocols have interchangeable trust models.

### 5. Platform services

Investigate GNOME notifications, file chooser and destination handling, desktop actions, and optional Nautilus integration. These are enhancements, not prerequisites for the first proof of concept.

## Initial milestone sequence

1. Document supported use cases and non-goals.
2. Audit candidate projects, protocol documentation, licenses, and dependencies.
3. Prove one backend can discover a device and complete a transfer.
4. Define the backend interface from real requirements.
5. Add the second backend without coupling its lifecycle to the first.
6. Build polished shared flows, error states, and settings.
7. Add optional shell/file-manager integration only after core transfers are reliable.

## Open questions

- Which maintained libraries or companion processes can legally and reliably provide each protocol?
- What permissions, background services, and firewall behavior are required?
- Which connection paths work without a shared router, and on which hardware?
- How should backend trust identities be represented without confusing users?
- What test devices and automated protocol fixtures can support regression testing?
