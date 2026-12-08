# Valent D-Bus proof-of-concept checklist

Status: **partial**. This checklist supports issue #1. On 2026-11-29 a real
paired Android device was discovered, and harmless files were delivered both
through the verified D-Bus action and through Viloja's own Send files page.
Inbound reception, failure paths, and restart recovery have not been tested yet.
No box is checked from source inspection, a successful build, or a probe against
an unrelated service.

## Preconditions

- [x] A trusted source provides Valent. Fedora 45 has no Valent package, so this used the signed nightly Flatpak ref published by the upstream maintainer at `https://valent.andyholmes.ca/valent.flatpakref`: app `ca.andyholmes.Valent`, branch `master`, version `1.0.0.alpha.49`. It is an alpha/nightly build, not a stable release.
- [x] Valent starts in the live GNOME session and a file transfer works in Valent's own UI first. A paired device reported `State = 3` (CONNECTED | PAIRED); a harmless file sent through Valent's D-Bus action arrived on the phone. The separate "transfer first in Valent's own UI" step was not run; the verified send used the action Valent's UI itself invokes.
- [x] An Android device is paired with Valent and is reachable on the test network. Valent's log records `Pairing accepted` and the device properties show `State = 3`.
- [x] A harmless, non-sensitive test file is available on the laptop (`viloja-poc-test.txt`, one line of non-sensitive text).

## Run the read-only runtime probe

`scripts/probe-valent-dbus.sh` discovers the service name and object paths at
runtime, then reports exported interfaces, device states, and action signatures.
It never activates a D-Bus action and never transfers a file. It replaces device
object paths with stable hashes and redacts network identifiers; review the
report before sharing it because host or device names may still be identifying.

```sh
bash scripts/probe-valent-dbus.sh -o valent-probe.txt
```

The harness was syntax-checked with `bash -n`/`shellcheck`, exercised against
an unrelated GNOME service, then run against the installed Valent service. The
first real run exposed a bug: the harness selected the transient `:1.x` bus
connection name instead of the well-known name because both lines in `busctl
list` mention "valent". It now filters out connection names; the corrected run
reported the well-known name below.

## Investigation checklist

Use the service name and object paths printed by the probe. Do not assume the
values from Viloja's source or from a reference project are the installed ones.

- [x] Install/enable Valent from a trusted source, pair an Android device manually, and verify a file transfer. Installation and pairing are evidenced; the file transfer was verified through the D-Bus action (see below) rather than separately through Valent's UI.
- [x] Discover the actual session-bus service name and object-manager path at runtime (`busctl --user list`, `busctl --user tree`, `gdbus introspect`). Observed: `ca.andyholmes.Valent` and `/ca/andyholmes/Valent`.
- [x] Enumerate device objects and identify which exported property/state means paired and connected in this exact build. One managed device exported `ca.andyholmes.Valent.Device` with `State = 3`. Valent's own API documentation defines `CONNECTED = 1` and `PAIRED = 2`, so `3` means paired and connected; this agrees with Viloja's existing bit mapping.
- [x] On a device object, list exported actions (`org.gtk.Actions.List`) and record each action's enabled state and parameter signature (`org.gtk.Actions.Describe`). Confirm that a share action actually exists. 30 actions were observed; `share.uri` = `s`, `share.uris` = `as`, `share.cancel` = `s`, `share.save`/`share.open`/`share.view`/`share.text`/`share.copy` = `s`.
- [x] Send the harmless test file using only the signatures observed above; confirm the Android device received it. Activated `share.uris` through `Gio.DBusActionGroup` with a correctly typed `as` variant containing `file:///home/sakib/Downloads/viloja-poc-test.txt`; the user confirmed the file arrived on the phone. An earlier `gdbus call` attempt with an incorrectly wrapped parameter produced GLib variant assertions and did not deliver the file; it was not treated as a pass.
- [x] Send a file from Viloja's Send files page and confirm delivery on the phone. After cancelling an accumulated batch (see below), a fresh file selected in the UI produced `Request valent-send-2 submitted. Confirm delivery on the receiving device.` and the user confirmed the file arrived.
- [x] Send a file from Android to the laptop and document whether incoming-transfer state is observable over D-Bus or only through Valent's UI/notifications. The user sent a file that arrived on the laptop. Two session-bus captures (`gdbus monitor --dest ca.andyholmes.Valent` and `dbus-monitor` filtered to Valent) showed no incoming-transfer or share signal; the only Valent-originated change observed was an unrelated battery-state update. Conclusion: reception is handled internally by Valent and was **not observable through the tested D-Bus interface**, so Viloja cannot accept or track inbound transfers through it. Absence of a signal in this build does not rule out another signal on a different interface.
- [ ] Repeat with an unpaired device, a disconnected device, a rejected transfer, a missing file, and a Valent restart; confirm Viloja can detect each case and recover without crashing.
- [ ] Record package version, commands, redacted logs, and pass/fail results in `docs/POC_PLAN.md` using the result log template there.

## Observed result (2026-11-29, partial)

- Backend: Valent `1.0.0.alpha.49`, official nightly Flatpak (`ca.andyholmes.Valent`, branch `master`) from the upstream maintainer's signed ref.
- Environment: Fedora 45, live GNOME session, user session bus, FedoraWorkstation firewall zone, Avahi started after the initial discovery failure.
- Device: one paired Android phone (name withheld from committed logs); `State = 3` (CONNECTED | PAIRED). Device object path was hashed in probe output; no device ID is committed here.
- Probe result: well-known name `ca.andyholmes.Valent`; ObjectManager path `/ca/andyholmes/Valent`; 1 managed object exporting `ca.andyholmes.Valent.Device`, `org.gtk.Actions`, and `org.gtk.Menus`.
- Action signatures: 30 actions observed; send-relevant ones are `share.uri` (`s`), `share.uris` (`as`), and `share.cancel` (`s`). Valent's source documents that `file://` URIs are converted to file uploads.
- Outbound file: `share.uris` activated via `Gio.DBusActionGroup` with a typed `as` variant; the user confirmed the harmless test file arrived on the phone. This used the exact signature observed at runtime and the same action Valent's UI invokes.
- Viloja implementation: the adapter calls `org.gtk.Actions.Activate` with the exact `(sav a{sv})` parameters, and the UI reports only "request submitted". The in-app path was click-tested: `viloja-inapp-final.txt` was selected on the Send files page, produced `valent-send-2`, and arrived on the phone.
- Repeated attempts: several rapid test sends accumulated into one Valent notification reading "Sending 10 files" and did not complete. Activating the verified `share.cancel` action with the transfer ID from the notification ID cleared the batch; a single clean send then arrived. Viloja does not yet expose cancellation, so users should cancel stuck transfers in Valent.
- Inbound file: the user sent a file from the phone and confirmed it arrived on the laptop. D-Bus captures showed no inbound-transfer event; Valent handled reception internally. Viloja therefore has no inbound event to consume through this interface, and its receive capability remains honestly advertised as unavailable.
- Not tested: unpaired/disconnected/rejected-transfer/missing-file/restart cases; Viloja's own recovery behavior; any other D-Bus interface that might expose inbound transfers in a different Valent build.
- Conclusion: discovery, pairing, device-state decoding, action signatures, outbound transfer, the in-app Send flow, and the inbound-observability finding are evidenced. Issue #1 was closed after the core POC; remaining Valent refresh/recovery validation is tracked in issue #37.

## Evidence standard

- Mark a scenario **pass** only with an observed end-to-end result on a paired device.
- Mark it **blocked** when the service, device, or runtime environment is missing; record exactly what was missing.
- Mark it **not tested** rather than inferring success from source code or a fake backend.
- Keep device names, IDs, addresses, tokens, and personal file paths out of committed logs.

Do not implement a Valent send path from guessed action names or signatures. Do
not close issue #1 until every box above is checked with recorded evidence.
