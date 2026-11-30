# rquickshare POC harness (issue #2)

This is a **disposable experiment**, not application code. It lives outside the
Viloja package so it cannot change Viloja's dependency policy, CI, or shipped
binary. It uses only rquickshare's public API from the pinned upstream revision
`v0.11.5` (`2c5feed9`), vendored at `vendor/rqs_lib/` with three dependency-only
changes to remove AGPL/MPL transitive crates (upstream GPLv3 LICENSE retained).

## Safety rules

- Inbound files go only to the directory passed with `--download-dir`
  (default: a dedicated directory under the system temporary directory).
- Nothing is auto-accepted. An inbound request is accepted only when the
  operator passes `--accept-id` with an ID observed in the same harness run.
- The harness never writes into Viloja's source tree or the user's Downloads.
- Logs may contain IPs and device names; do not commit raw logs.

## Build

`protoc` is required for prost code generation:

```sh
dnf install protobuf-compiler
cargo build
```

The pinned `v0.11.5` revision declares `btleplug` unconditionally, so even
`default-features = false` still compiles Bluetooth support. This differs from
the current upstream `main` manifest; record the pinned revision in any result.

## Run

Discover endpoints and observe transfer events for three minutes:

```sh
timeout 180 ./target/debug/rquickshare-poc \
  --download-dir /tmp/viloja-rquickshare-poc-downloads
```

Submit one harmless file to an observed endpoint:

```sh
./target/debug/rquickshare-poc \
  --download-dir /tmp/viloja-rquickshare-poc-downloads \
  --send-to ENDPOINT_ID --file /path/to/harmless-test.txt
```

Authorize an observed transfer through the control file:

```sh
printf 'accept TRANSFER_ID\n' > /tmp/rqs-control.txt
printf 'reject TRANSFER_ID\n' > /tmp/rqs-control.txt
printf 'cancel TRANSFER_ID\n' > /tmp/rqs-control.txt
./target/debug/rquickshare-poc --control-file /tmp/rqs-control.txt
```

Ctrl-C or `quit` in the control file calls `RQS::stop()` and waits for tasks to
finish.

## Result so far (2026-11-30)

- Harness built from pinned `v0.11.5`; `protoc` installed as a build tool.
- With Quick Share enabled on the paired Android phone, mDNS discovery resolved
  one `Phone` endpoint on the same LAN (address redacted here).
- Outbound: a tiny harmless file was submitted and the library reported
  `SentIntroduction` → `SendingFiles` → `Finished`; the user confirmed receipt
  on the phone.
- Inbound: the harness observed `WaitingForUserConsent`, refused to accept until
  an operator wrote `accept <id>` to the control file, then reported
  `ReceivingFiles` → `Finished` and wrote the file only to the dedicated
  temporary download directory.
- Reject: an explicitly authorized `reject <id>` moved the transfer to
  `Rejected` and wrote no file.
- Cancel: an explicitly authorized `cancel <id>` during `ReceivingFiles` moved
  the transfer to `Cancelled`. **A partially written file remained in the
  download directory after both cancellation and clean shutdown.** Reported
  upstream as [Martichou/rquickshare#451](https://github.com/Martichou/rquickshare/issues/451).
- Harness-level mitigation: the harness records destination and file names from
  `WaitingForUserConsent` metadata and removes partial files after `Cancelled`,
  `Rejected`, or an unfinished clean shutdown. It only acts inside the dedicated
  download directory on single-component file names. This was revalidated on a
  live cancel: the transfer reached `Cancelled`, the harness logged removal of
  the partial file, and the download directory was empty afterward. This is a
  mitigation, not an upstream fix; issue #451 remains open upstream.
- Dependency review originally found an **AGPL-3.0 conflict** via `sys_metrics` v0.2.7 and an MPL-2.0 crate via `directories`. After the owner chose to patch the dependency rather than relicense Viloja, the harness uses `vendor/rqs_lib/`, which replaces those crates with `hostname` and `home`. The patched graph has no AGPL or MPL packages. Remaining adoption gates are the Git-sourced `mdns-sd` fork and a reviewed GPL-3.0 exception; see `docs/DEPENDENCY_AUDIT.md`.
- Feature comparison: upstream default features add `bluer` (BlueZ); with `default-features = false` the `bluer` crate is absent but `btleplug` is still compiled because the pinned revision declares it unconditionally. Both build here; no Bluetooth controller was available for runtime testing.
- The patched vendored fork was smoke-tested on the live peer: mDNS advertised
  as `Dell` and resolved the paired phone endpoint again.
- Disconnect/restart: toggling the phone's Quick Share visibility produced
  `ServiceRemoved` and then a new `ServiceResolved` for the same endpoint, with
  no crash. A subsequent `quit` call produced a clean `RQS::stop()`. Transfer-level
  disconnect during an active transfer was not specifically tested, although an
  earlier failed crypto handshake did emit a `Disconnected` state.

## Evidence required before adoption

- [ ] Discover a real Android Quick Share endpoint on the same Wi-Fi network.
- [ ] Send and receive a small file end-to-end.
- [ ] Accept, reject, cancel, disconnect, and shutdown behave safely.
- [ ] No partial file remains after failure, cancellation, or shutdown.
- [ ] GPL-3.0 and transitive dependency review passes before adding the library
      to the Viloja package (the current `deny.toml` allows only Apache-2.0,
      MIT, and Unicode-3.0 for third-party code).

Keep issue #2 open until those boxes have real-device evidence. A successful
build only proves the harness compiles.
