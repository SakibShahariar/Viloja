# Integration proof-of-concept plan

Status: partially executed. Both Valent and Quick Share proof-of-concept integrations were exercised on Fedora 45 and adopted as experimental adapters. The result logs below record what was verified and what remains untested; they are not a claim of production readiness.

## Decision gates

Do not treat a successful build as proof of a working backend. Each candidate must pass the real-device transfer gates below, and the licensing gate must pass before any dependency is adopted or distributed.

## POC A — Valent over the user session D-Bus

### Why this route

Valent's source exports each device as a D-Bus object and exports the device's `GActionGroup` at the same object path. Plugin actions are namespaced, for example `share.files` or `share.uri`. This may let Viloja use Valent as a separately installed service without linking its C libraries into the Rust process.

Source references:
- [Valent device manager](https://github.com/andyholmes/valent/blob/main/src/libvalent/device/valent-device-manager.c) — device object and action-group export.
- [Valent device](https://github.com/andyholmes/valent/blob/main/src/libvalent/device/valent-device.c) — actions are aggregated from plugins.
- [Valent device plugin](https://github.com/andyholmes/valent/blob/main/src/libvalent/device/valent-device-plugin.c) — plugin action names and D-Bus export behavior.

### Runtime investigation on Fedora GNOME

1. Install/enable Valent through a trusted package source, pair an Android device, and verify a file transfer manually in Valent first.
2. Find the actual session-bus name and object-manager path for the installed Valent build. Do not hard-code a guessed bus name:
   ```fish
   busctl --user list | grep -i valent
   ```
3. Introspect the discovered service and object-manager path with `gdbus introspect --session --dest SERVICE_NAME --object-path OBJECT_PATH`. Replace placeholders with values found in step 2.
4. Enumerate exported device objects and their properties. Confirm which property/state represents a paired, connected device.
5. On a device object, query its exported action group and inspect each action's parameter signature before invoking anything. Confirm the installed build actually exposes a share action and determine whether it accepts a URI, a file list, or another parameter type.
6. Use a harmless, non-sensitive test file. Invoke the share action only after checking its signature and enabled state. Confirm the Android device receives it.
7. Send a file from Android to the laptop and observe Valent's incoming-share path. Determine whether incoming transfers can be observed through D-Bus or whether the initial Viloja integration must rely on Valent's UI/notification flow.
8. Repeat with an unpaired device, a disconnected device, a rejected transfer, a missing file, and service shutdown. Capture errors and make sure Viloja can recover if Valent restarts.

### Pass criteria

- Discover devices without parsing localized UI text.
- Reliably distinguish paired/connected from unavailable devices.
- Send a local file with the correct action parameter signature.
- Document incoming-file behavior and its limitations.
- Detect missing service, device disconnect, rejected transfer, and service restart without crashing.
- Confirm behavior on the actual packaged version intended for users.

**Likely limitation:** this is an integration with Valent, not a standalone KDE Connect implementation. Viloja must explain clearly when Valent is missing or not paired, and must not imply it owns the underlying connection.

A read-only runtime probe and an evidence checklist for this POC live in [`docs/VALENT_POC_CHECKLIST.md`](VALENT_POC_CHECKLIST.md). The probe discovers service names and object paths at runtime; it does not activate actions or transfer files.

## POC B — rquickshare Rust library

### What source inspection confirms

The library crate is named `rqs_lib` (under `core_lib`). Its public API includes `RQS`, `EndpointInfo`, `Visibility`, `SendInfo`, `OutboundPayload`, and `ChannelMessage`. `RQS::run()` starts the listener and returns a sender for outbound requests. Discovery reports endpoints through a broadcast channel. Transfer messages distinguish library-to-UI events from UI-to-library actions; inbound transfer actions include accept, reject, and cancel, and outbound cancellation is also represented.

Source references:
- [Public runtime API](https://github.com/Martichou/rquickshare/blob/master/core_lib/src/lib.rs)
- [Outbound request model](https://github.com/Martichou/rquickshare/blob/master/core_lib/src/manager.rs)
- [Transfer event/action model](https://github.com/Martichou/rquickshare/blob/master/core_lib/src/channel.rs)
- [Outbound protocol implementation](https://github.com/Martichou/rquickshare/blob/master/core_lib/src/hdl/outbound.rs)
- [Inbound protocol implementation](https://github.com/Martichou/rquickshare/blob/master/core_lib/src/hdl/inbound.rs)
- [Library manifest and features](https://github.com/Martichou/rquickshare/blob/master/core_lib/Cargo.toml)

### Harness shape

Keep this experiment separate from the application UI. Use a small Rust CLI with a Tokio runtime and structured logs. It should:

1. Create `RQS` with an explicit download directory and an initial visibility setting.
2. Subscribe to transfer messages before starting transfers; start the runtime and discovery, then print discovered endpoint details with identifiers redacted where appropriate.
3. Present a deliberate confirmation step before accepting an inbound transfer. Save incoming files only to a dedicated temporary test directory.
4. Send one small, non-sensitive file to a selected endpoint using the exact public `SendInfo` / `OutboundPayload::Files` types and the endpoint's discovered address/ID.
5. Surface transfer state, completion, rejection, cancellation, and disconnect events from `ChannelMessage`; correlate events by transfer ID rather than assuming message order.
6. Stop discovery and call the runtime's asynchronous shutdown method on exit. Test Ctrl-C and receiver/channel closure.
7. Record compiler output, dependency tree, protocol logs with secrets and identifiers redacted, and Android/device/network versions.

Use the crate's own current example/application as the source of truth for constructing endpoint and send values; do not guess fields or invent a wrapper around private internals.

### Pass criteria

- Builds reproducibly on the supported Fedora/Rust toolchain.
- Discovers a real Android Quick Share endpoint on the same local network.
- Sends and receives a file end-to-end.
- Requires explicit approval for incoming transfers.
- Handles reject, cancel, disconnect, malformed/unexpected messages, and shutdown.
- No panic, leaked task, or leftover partial file after failure.
- License and transitive dependency review passes before adoption.

### Known constraints and blockers

- The library manifest enables its `experimental` feature by default; this activates optional Bluetooth-related dependencies. Test both default and intentionally selected feature sets rather than assuming Bluetooth is required or harmless.
- The documented implementation path is Wi-Fi LAN. A successful same-network test does not establish hotspot, Wi-Fi Direct, or Bluetooth file-transfer support.
- The crate is GPL-3.0 according to the project's license metadata. Viloja's distribution and linking strategy must be chosen with that obligation in mind; do not copy code or ship the dependency before the licensing review.
- The current public API appears designed around an event-driven UI. Confirm whether it is sufficiently stable and whether errors are observable enough for a polished GNOME app.

## Compare results before choosing

| Gate | Valent D-Bus | rquickshare |
| --- | --- | --- |
| Build/integration | Runtime dependency and D-Bus availability | Rust dependency, native system/dependency requirements |
| Discovery | Exported paired/connected device objects | Quick Share endpoint discovery |
| Outbound file | Share action and its signature | `SendInfo` with file payload |
| Inbound file | No incoming-transfer D-Bus event was observed in the tested Valent build; Viloja receive is unavailable through this interface | Explicit approval, private temporary files, size checks, no-overwrite finalization; live-device validation still pending |
| Cancellation/error recovery | Service/device lifecycle and submitted-only sends; no Viloja cancel action | Library state events and partial cleanup are implemented; user-facing cancellation and abnormal-shutdown validation remain open |
| User experience | May depend on Valent being installed and configured | Can be integrated more directly in Viloja |
| License gate | GPL-3.0-or-later compatibility review | GPL-3.0 compatibility review |
| Router-free connectivity | Unknown until tested with the specific setup | Not established by the documented Wi-Fi-LAN path |

## Result log template

For each test, record:

- Date and Viloja commit:
- Backend and exact version/commit:
- Fedora version, kernel, Rust/toolchain (for rquickshare):
- Android version and Quick Share/KDE Connect app version:
- Wi-Fi adapter and driver:
- Network topology (same router, no internet, laptop hotspot, etc.):
- Test case and file size:
- Result: pass / fail / blocked / not tested:
- Logs and error summary (redact names, IP/MAC addresses, tokens, and personal file paths):
- Follow-up issue:

### Result log: rquickshare harness POC (2026-11-30, partial)

- Date and Viloja commit: 2026-11-30, harness committed separately under `pocs/rquickshare/` (not part of the Viloja package).
- Backend and exact version/commit: `rqs_lib` v0.11.5 from upstream `Martichou/rquickshare` revision `v0.11.5` (`2c5feed9`); pinned in the harness lockfile.
- Fedora version, kernel, Rust/toolchain: Fedora 45, GNOME session, Rust 1.99.1; `protobuf-compiler` installed for prost codegen.
- Android version and Quick Share/KDE Connect app version: Android phone (model withheld here); Quick Share enabled with nearby visibility. Exact app version not recorded.
- Wi-Fi adapter and driver: not collected; transfers used the existing Wi-Fi LAN.
- Network topology: both devices on the same `192.168.0.0/24` network. Addresses and endpoint IDs are redacted here.
- Test case and file size: discover endpoint, send one small text file, receive one small text file with explicit approval; 37 bytes.
- Result: **pass** for discovery, outbound transfer, inbound approval gate, inbound write to a dedicated temporary directory, explicit rejection, and explicit cancellation at the protocol level. The outbound path was also clicked through Viloja's own Send files page: a Quick Share-labelled device was selected, `viloja-quickshare-ui.txt` was chosen, and the user confirmed both a submitted request and delivery on the phone. The library emitted `WaitingForUserConsent` → `ReceivingFiles` → `Finished` only after the operator wrote `accept <id>` to the harness control file; `reject <id>` produced `Rejected` with no file; `cancel <id>` during `ReceivingFiles` produced `Cancelled`. No transfer was auto-accepted.
- **Blocker found:** after cancellation, a partially written file remained in the dedicated download directory and was still present after a clean `RQS::stop()` (`quit` control command). File name and contents are not recorded here. Reported upstream as [Martichou/rquickshare#451](https://github.com/Martichou/rquickshare/issues/451). The harness now includes a documented mitigation that removes partial files after non-successful transfers, but this does not replace an upstream fix.
- Environment note: the pinned revision declares `btleplug` unconditionally, so `default-features = false` still compiles Bluetooth dependencies. This differs from upstream `main` and must be recorded in any adoption review.
- Harness mitigation added after the blocker: partial files are removed after `Cancelled`, `Rejected`, or an unfinished clean shutdown, restricted to the dedicated download directory and single safe path components. **Revalidated on a live cancel** after restarting the phone's Quick Share scan so it could see `Dell`: the transfer reached `Cancelled`, the harness logged removal of the partial file, and the download directory was empty afterward. The upstream library bug still stands; the mitigation is application-side, not an upstream fix.
- Dependency and feature review: with upstream default features the graph adds `bluer` v0.17.4 (BlueZ); with `default-features = false` `bluer` is absent but `btleplug` v0.11.8 is still compiled at this pinned revision. Both configurations build; no Bluetooth controller was available for runtime testing. Upstream initially pulled AGPL-3.0 `sys_metrics` and MPL-2.0 `option-ext`; after the owner chose to patch rather than relicense Viloja, the harness uses `vendor/rqs_lib/` with `hostname` and `home` replacements. The patched graph (220 packages) has no AGPL/MPL crates and still contains the Git-forked `mdns-sd`. A live smoke test confirmed the patched fork still advertises as `Dell` and resolves the phone endpoint. Details are in `docs/DEPENDENCY_AUDIT.md`.
- Disconnect/restart: toggling the phone's Quick Share visibility produced `ServiceRemoved`, then a new `ServiceResolved` for the same endpoint, with no crash; a subsequent `quit` produced a clean `RQS::stop()`. Transfer-level disconnect during an active transfer was not specifically tested, though an earlier crypto-handshake failure emitted `Disconnected`.
- Result: **not tested** for abnormal SIGKILL cleanup. Adoption still requires reviewed `deny.toml` exceptions for the GPL-3.0 fork and Git-sourced `mdns-sd`.
- Follow-up: issue #2 was subsequently closed after the adapter was adopted. The application-side receiver hardening and remaining live-device validation are tracked by issues #17, #26, and #36.

### Result log: Valent D-Bus POC (2026-11-29, partial)

- Date and Viloja commit: 2026-11-29, `f0ea3c5` (probe name-selection fix) plus later uncommitted checklist updates.
- Backend and exact version/commit: Valent `1.0.0.alpha.49`, official nightly Flatpak `ca.andyholmes.Valent` (branch `master`) from `https://valent.andyholmes.ca/valent.flatpakref`; upstream `andyholmes/valent` main branch.
- Fedora version, kernel, Rust/toolchain: Fedora 45; live GNOME session; Rust stable.
- Android version and Quick Share/KDE Connect app version: Android phone (model withheld from committed logs); KDE Connect app version not recorded.
- Wi-Fi adapter and driver: not collected; transfers used the existing Wi-Fi LAN.
- Network topology: both devices on the same `192.168.0.0/24` network; KDE Connect listener (1716) confirmed open on the phone. Avahi was started after initial discovery failed.
- Test case and file size: discover service/objects, read device state, enumerate action signatures, and send a one-line harmless text file to the phone.
- Result: **pass for discovery, pairing state, action signatures, outbound transfer, and the in-app Send flow**. Well-known name `ca.andyholmes.Valent`, ObjectManager `/ca/andyholmes/Valent`, one device with `State = 3` (CONNECTED | PAIRED), 30 actions including `share.uris` (`as`) and `share.cancel` (`s`). `share.uris` was activated with a typed `as` variant; the user confirmed delivery. Viloja's Send files page produced `valent-send-2` and `viloja-inapp-final.txt` arrived on the phone. An earlier malformed `gdbus call` attempt failed with GLib variant assertions and was not counted as a pass.
- Stuck batch: repeated rapid test sends accumulated into one Valent transfer shown as "Sending 10 files" and did not complete. Activating `share.cancel` with the transfer ID embedded in the notification ID cleared the batch; a single clean send then arrived. Viloja does not expose cancellation yet.
- Logs and error summary: probe reports were written to temporary files with hashed device paths; no device identifiers are committed. Valent logged successful pairing and a TOFU certificate acceptance; one earlier `handshake_fiber(): timed out waiting for peer` occurred before pairing.
- Result: **inbound reception delivered a file, but no inbound-transfer D-Bus event was observed.** Two session-bus captures recorded no incoming share/transfer signal from Valent; reception appears to be handled inside Valent. Viloja cannot accept or track inbound transfers through this interface.
- Result: **not tested** for rejected transfer, disconnected device, and service restart.
- Follow-up: issue #1 was closed after the core Valent POC. Complete the remaining inbound-observability and failure-path checks in `docs/VALENT_POC_CHECKLIST.md`; live service-refresh and recovery validation remains tracked in issue #37.

Both integrations remain experimental until the remaining live-device and failure-path checks are recorded. Do not advertise router-free operation; the demonstrated transfers use Wi-Fi LAN.


## Preparing hardware investigations without claiming support

Issues #31, #32, and #33 require the actual development machine and Android
device. The repository now includes
`scripts/collect-connectivity-capabilities.sh` to collect a repeatable Linux
preflight report for those tests:

```sh
bash scripts/collect-connectivity-capabilities.sh
```

The report records the kernel/distribution, PCI and USB adapter/driver
information, Wi-Fi supported interface modes, radio block state, and detected
Bluetooth controllers. MAC addresses are redacted in the script output. Review
the output before sharing it, because host or device names may still be
identifying.

This is preparation only. It does not test an Android peer, prove hotspot or
Wi-Fi Direct interoperability, establish Bluetooth transfer support, or
satisfy the real-device acceptance criteria for issues #31–#33. Those results
must remain **not tested** until the actual hardware experiments are run.
